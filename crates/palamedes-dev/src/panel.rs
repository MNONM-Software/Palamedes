//! What the tools show. Knows nothing about windows or GPUs.

use std::collections::BTreeMap;

use egui::{CollapsingHeader, Color32, Context, DragValue, LayerId, Pos2, Rect, Stroke, Ui};
use palamedes_render::{Frame, Picked, Size, Tag, Vec2};
use serde_json::{Number, Value};

use crate::protocol::{Change, Files, Mark, Selection, Status, ToGame};
use crate::{DevSession, jumps};

const HIGHLIGHT: Color32 = Color32::from_rgb(255, 210, 60);
const WIDTH: f32 = 230.0;

/// The image that is under the tools.
pub(crate) struct Scene<'a> {
    pub frame: &'a Frame,
    pub viewport: Size,
    /// The object at a point of the screen, in physical pixels.
    pub pick: &'a dyn Fn(Vec2) -> Option<Picked>,
    pub find: &'a dyn Fn(Tag) -> Option<Picked>,
}

/// What was asked for in a frame, by the person or by the agent, and only the window can do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Request {
    /// How many ticks to run at once.
    pub steps: u32,
    /// The game continues: forget the keys pressed during the pause.
    pub resumed: bool,
}

/// What the person asked for, and the `palamedes` program has to do.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Order {
    Save(Vec<Change>),
    Pin { change: Change, on: bool },
    Mark(Box<Mark>),
}

/// Whether what is done in the panel can be kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Program {
    Connected,
    /// Connected, but the game does not say which file has its tuning.
    WithoutFile,
    Missing,
}

/// The most ticks that can be asked at once: the window does not answer until they finish.
const MAX_STEPS: u32 = 600;

#[derive(Default)]
pub(crate) struct Panel {
    pub selected: Option<Tag>,
    /// The tuning of the file. Without a file, the one the game started with.
    saved: Option<Value>,
    pins: BTreeMap<String, Value>,
    /// The values of the file are used only the first time: later they would undo what is being
    /// tried.
    synced: bool,
    tuning_error: Option<String>,
    jump: Option<String>,
    /// The note being written.
    note: Option<Note>,
    /// How the last thing that was asked to the program ended.
    pub message: Option<Result<String, String>>,
    orders: Vec<Order>,
}

#[derive(Default)]
struct Note {
    text: String,
    /// The game was running, and must continue at the end.
    resume: bool,
    focused: bool,
}

impl Panel {
    pub fn show(
        &mut self,
        ctx: &Context,
        session: &mut dyn DevSession,
        scene: &Scene,
        program: Program,
    ) -> (Request, Vec<Order>) {
        self.select(ctx, scene);
        let mut request = Request::default();
        let left = (ctx.content_rect().right() - WIDTH - 30.0).max(0.0);
        egui::Window::new("Palamedes").default_pos([left, 10.0]).default_width(WIDTH).show(
            ctx,
            |ui| {
                request = controls(ui, session);
                self.program(ui, program);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.selection(ui, scene);
                    self.mark(ui, session, scene, program, &mut request);
                    self.tuning(ui, session, program);
                    self.state(ui, session);
                });
            },
        );
        (request, std::mem::take(&mut self.orders))
    }

    /// The data files arrived.
    pub fn files(&mut self, files: Files, session: &mut dyn DevSession) {
        self.pins = files.pins;
        let Some(tuning) = files.tuning else { return };
        let now = session.tuning();
        // Through the game, so that both are written the same way: 140 becomes 140.0.
        match session.set_tuning(tuning) {
            Ok(()) => {
                self.saved = Some(session.tuning());
                let untouched = !std::mem::replace(&mut self.synced, true);
                if !untouched {
                    // It came from the game itself, so it cannot be rejected.
                    self.tuning_error = session.set_tuning(now).err();
                }
            }
            Err(cause) => self.tuning_error = Some(format!("In the file: {cause}")),
        }
    }

    pub fn status(&self, session: &dyn DevSession, scene: &Scene) -> Status {
        let tuning = session.tuning();
        let mut unsaved = Vec::new();
        if let Some(saved) = &self.saved {
            differences(saved, &tuning, &mut String::new(), &mut unsaved);
        }
        let selection = self.selected.map(|tag| Selection {
            name: tag.name.to_owned(),
            id: tag.id,
            position: (scene.find)(tag).map(|picked| picked.position.to_array()),
        });
        let (tick, paused) = (session.ticks(), session.is_paused());
        Status { tick, paused, selection, tuning, unsaved }
    }

    /// Does what the agent asks, except what only the window can do.
    pub fn obey(
        &mut self,
        ask: &ToGame,
        session: &mut dyn DevSession,
        request: &mut Request,
    ) -> Result<(), String> {
        match ask {
            ToGame::Status | ToGame::State | ToGame::Capture => {}
            ToGame::Pause => session.pause(),
            ToGame::Resume => {
                session.resume();
                request.resumed = true;
            }
            ToGame::Step { ticks } => {
                if !(1..=MAX_STEPS).contains(ticks) {
                    return Err(format!("`ticks` must be between 1 and {MAX_STEPS}"));
                }
                request.steps = *ticks;
            }
            ToGame::SetTuning(Change { path, value }) => {
                let mut tuning = session.tuning();
                let place = tuning.pointer_mut(path).ok_or_else(|| {
                    format!("There is no `{path}` in the tuning. Call `status` to see it")
                })?;
                *place = value.clone();
                session
                    .set_tuning(tuning)
                    .map_err(|cause| format!("The game rejected `{path}`: {cause}"))?;
            }
        }
        Ok(())
    }

    fn program(&self, ui: &mut Ui, program: Program) {
        if program == Program::Missing {
            ui.weak("Not connected. To save, run `palamedes dev` in the folder of the game");
        }
        match &self.message {
            Some(Ok(message)) => ui.weak(message),
            Some(Err(cause)) => ui.colored_label(Color32::LIGHT_RED, cause),
            None => return,
        };
    }

    fn mark(
        &mut self,
        ui: &mut Ui,
        session: &mut dyn DevSession,
        scene: &Scene,
        program: Program,
        request: &mut Request,
    ) {
        ui.separator();
        let connected = program != Program::Missing;
        let Some(note) = &mut self.note else {
            if ui.add_enabled(connected, egui::Button::new("Mark this moment")).clicked() {
                self.note = Some(Note { resume: !session.is_paused(), ..Note::default() });
                session.pause();
            }
            return;
        };
        let hint = "What is wrong, or what you want here";
        let edit = egui::TextEdit::multiline(&mut note.text).hint_text(hint).desired_rows(3);
        let edit = ui.add(edit.desired_width(f32::INFINITY));
        if !std::mem::replace(&mut note.focused, true) {
            edit.request_focus();
        }
        let (mut save, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            let ready = connected && !note.text.trim().is_empty();
            save = ui.add_enabled(ready, egui::Button::new("Save mark")).clicked();
            cancel = ui.button("Cancel").clicked();
        });
        if !save && !cancel {
            return;
        }
        let Some(note) = self.note.take() else { return };
        if save {
            // Without the recording the mark is still useful.
            let recording = session.recording().transpose().unwrap_or_else(|cause| {
                self.message = Some(Err(cause));
                None
            });
            self.orders.push(Order::Mark(Box::new(Mark {
                note: note.text.trim().to_owned(),
                status: self.status(session, scene),
                state: session.state(),
                recording,
            })));
        }
        if note.resume {
            session.resume();
            request.resumed = true;
        }
    }

    /// Selects with a click on the game, and outlines what is selected.
    fn select(&mut self, ctx: &Context, scene: &Scene) {
        let scale = ctx.pixels_per_point();
        let click = ctx.input(|input| {
            input.pointer.primary_pressed().then(|| input.pointer.interact_pos()).flatten()
        });
        if let Some(point) = click.filter(|_| !ctx.is_pointer_over_egui()) {
            let point = Vec2::new(point.x, point.y) * scale;
            self.selected = (scene.pick)(point).map(|picked| picked.tag);
        }
        if let Some(picked) = self.selected.and_then(scene.find) {
            let corner = |side: f32| {
                let position = picked.position + picked.size / 2.0 * side;
                let point = scene.frame.camera.to_screen(position, scene.viewport) / scale;
                Pos2::new(point.x, point.y)
            };
            ctx.layer_painter(LayerId::background()).rect_stroke(
                Rect::from_two_pos(corner(-1.0), corner(1.0)),
                2.0,
                Stroke::new(2.0, HIGHLIGHT),
                egui::StrokeKind::Outside,
            );
        }
    }

    fn selection(&self, ui: &mut Ui, scene: &Scene) {
        ui.separator();
        let Some(tag) = self.selected else {
            ui.weak("Click an object of the game to select it");
            return;
        };
        ui.colored_label(HIGHLIGHT, format!("{} {}", tag.name, tag.id));
        match (scene.find)(tag) {
            Some(picked) => {
                ui.label(format!("At {:.1}, {:.1}", picked.position.x, picked.position.y))
            }
            None => ui.weak("It is not on the screen now"),
        };
    }

    fn tuning(&mut self, ui: &mut Ui, session: &mut dyn DevSession, program: Program) {
        let mut tuning = session.tuning();
        let saved = self.saved.get_or_insert_with(|| tuning.clone()).clone();
        CollapsingHeader::new("Tuning").default_open(true).show(ui, |ui| {
            let mut knobs = Knobs {
                saved: &saved,
                pins: &self.pins,
                can_pin: program == Program::Connected,
                changed: false,
                pin: None,
            };
            knobs.show(ui, &mut tuning, &mut String::new());
            let Knobs { mut changed, pin, .. } = knobs;
            if let Some((change, on)) = pin {
                self.orders.push(Order::Pin { change, on });
            }
            let mut unsaved = Vec::new();
            differences(&saved, &tuning, &mut String::new(), &mut unsaved);
            ui.horizontal(|ui| {
                let can_save = !unsaved.is_empty() && program == Program::Connected;
                if ui.add_enabled(can_save, egui::Button::new("Save")).clicked() {
                    self.orders.push(Order::Save(unsaved.clone()));
                }
                if ui.add_enabled(!unsaved.is_empty(), egui::Button::new("Undo")).clicked() {
                    tuning = saved.clone();
                    changed = true;
                }
            });
            if program == Program::WithoutFile {
                ui.weak("To save, the game must implement `Game::tuning_file`");
            }
            if changed {
                self.tuning_error = session.set_tuning(tuning).err();
            }
            if let Some(error) = &self.tuning_error {
                ui.colored_label(Color32::LIGHT_RED, format!("The game rejected it: {error}"));
            }
        });
    }

    fn state(&mut self, ui: &mut Ui, session: &dyn DevSession) {
        let state = session.state();
        if let Some((path, distance)) = jumps::find(&state) {
            let tick = session.ticks();
            self.jump = Some(format!(
                "`{path}` moved {distance:.0} units in tick {tick}. If it is a jump, use \
                 `teleport_to`"
            ));
        }
        if let Some(jump) = &self.jump {
            ui.colored_label(HIGHLIGHT, jump);
        }
        CollapsingHeader::new("State").show(ui, |ui| view(ui, &state));
    }
}

fn controls(ui: &mut Ui, session: &mut dyn DevSession) -> Request {
    let mut request = Request::default();
    ui.horizontal(|ui| {
        if session.is_paused() {
            if ui.button("Resume").clicked() {
                session.resume();
                request.resumed = true;
            }
        } else if ui.button("Pause").clicked() {
            session.pause();
        }
        request.steps = u32::from(ui.button("+1 tick").clicked());
        ui.label(format!("Tick {}", session.ticks()));
    });
    request
}

/// The parts of a list or an object, with their names.
fn parts(value: &mut Value) -> Vec<(String, &mut Value)> {
    match value {
        Value::Object(fields) => {
            fields.iter_mut().map(|(name, value)| (name.clone(), value)).collect()
        }
        Value::Array(items) => {
            items.iter_mut().enumerate().map(|(index, value)| (index.to_string(), value)).collect()
        }
        _ => Vec::new(),
    }
}

/// Every value that is not the same in both, with its place. `path` is where they are.
fn differences(old: &Value, new: &Value, path: &mut String, found: &mut Vec<Change>) {
    let mut new = new.clone();
    if !new.is_object() && !new.is_array() {
        if *old != new {
            found.push(Change { path: path.clone(), value: new });
        }
        return;
    }
    for (name, part) in parts(&mut new) {
        let parent = enter(path, &name);
        let old = old.pointer(&path[parent..]).unwrap_or(&Value::Null);
        differences(old, part, path, found);
        path.truncate(parent);
    }
}

/// Adds a name to a JSON pointer, and returns the length it had.
fn enter(path: &mut String, name: &str) -> usize {
    let parent = path.len();
    path.push('/');
    path.push_str(&name.replace('~', "~0").replace('/', "~1"));
    parent
}

/// Shows the tuning, and collects what is done with it.
struct Knobs<'a> {
    saved: &'a Value,
    pins: &'a BTreeMap<String, Value>,
    can_pin: bool,
    changed: bool,
    pin: Option<(Change, bool)>,
}

impl Knobs<'_> {
    fn show(&mut self, ui: &mut Ui, value: &mut Value, path: &mut String) {
        for (name, part) in parts(value) {
            let parent = enter(path, &name);
            if part.is_object() || part.is_array() {
                CollapsingHeader::new(&name).default_open(true).show(ui, |ui| {
                    self.show(ui, part, path);
                });
            } else {
                ui.horizontal(|ui| self.row(ui, &name, part, path));
            }
            path.truncate(parent);
        }
    }

    fn row(&mut self, ui: &mut Ui, name: &str, value: &mut Value, path: &str) {
        if self.saved.pointer(path) == Some(value) {
            ui.label(name);
        } else {
            ui.colored_label(HIGHLIGHT, name).on_hover_text("Not saved");
        }
        self.changed |= match value {
            Value::Number(number) => edit_number(ui, number),
            Value::Bool(on) => ui.checkbox(on, "").changed(),
            other => {
                ui.weak(other.to_string());
                return;
            }
        };
        let pinned = self.pins.contains_key(path);
        let button = egui::Button::new(if pinned { "Pinned" } else { "Pin" }).small();
        let help = "Saves this value, and the agent cannot change it without asking you";
        let clicked =
            ui.add_enabled(self.can_pin, button.selected(pinned)).on_hover_text(help).clicked();
        if clicked {
            let change = Change { path: path.to_owned(), value: value.clone() };
            self.pin = Some((change, !pinned));
        }
    }
}

/// Dragging applies at once. Typing applies at the end: writing 140 must not pass through 1 and 14.
fn knob(ui: &mut Ui, value: DragValue) -> bool {
    ui.add(value.update_while_editing(false)).on_hover_text("Drag, or click to type").changed()
}

fn edit_number(ui: &mut Ui, number: &mut Number) -> bool {
    if let Some(mut whole) = number.as_i64() {
        let changed = knob(ui, DragValue::new(&mut whole).speed(0.1));
        if changed {
            *number = whole.into();
        }
        return changed;
    }
    let Some(mut decimal) = number.as_f64() else { return false };
    // Dragging changes about 1% per pixel, for both small and large values.
    let speed = (decimal.abs() * 0.01).max(0.001);
    let changed = knob(ui, DragValue::new(&mut decimal).speed(speed).max_decimals(3));
    match Number::from_f64(decimal).filter(|_| changed) {
        Some(new) => {
            *number = new;
            true
        }
        None => false,
    }
}

fn view(ui: &mut Ui, value: &Value) {
    let mut value = value.clone();
    for (name, part) in parts(&mut value) {
        if part.is_object() || part.is_array() {
            CollapsingHeader::new(&name).show(ui, |ui| view(ui, part));
        } else {
            ui.label(format!("{name}: {part}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use egui::{Event, PointerButton, RawInput};
    use palamedes_render::{Camera, Color};
    use serde_json::json;

    use super::*;

    const RUNNING: Request = Request { steps: 0, resumed: true };

    struct FakeSession {
        paused: bool,
        tuning: Value,
    }

    impl DevSession for FakeSession {
        fn ticks(&self) -> u64 {
            7
        }
        fn is_paused(&self) -> bool {
            self.paused
        }
        fn pause(&mut self) {
            self.paused = true;
        }
        fn resume(&mut self) {
            self.paused = false;
        }
        fn state(&self) -> Value {
            json!({ "life": 3 })
        }
        fn tuning(&self) -> Value {
            self.tuning.clone()
        }
        fn set_tuning(&mut self, tuning: Value) -> Result<(), String> {
            if !tuning["speed"].is_number() {
                return Err("`speed` is not a number".into());
            }
            self.tuning = tuning;
            Ok(())
        }
        fn recording(&self) -> Option<Result<String, String>> {
            Some(Ok("recording".into()))
        }
    }

    const TAG: Tag = Tag { name: "walker", id: 0 };

    struct Test {
        ctx: Context,
        panel: Panel,
        session: FakeSession,
        program: Program,
        orders: Vec<Order>,
    }

    impl Test {
        fn new() -> Self {
            let session = FakeSession { paused: false, tuning: json!({ "speed": 140.0 }) };
            let mut test = Self {
                ctx: Context::default(),
                panel: Panel::default(),
                session,
                program: Program::Connected,
                orders: vec![],
            };
            test.settle();
            test
        }

        /// The sections open little by little, and move what is below them.
        fn settle(&mut self) {
            for _ in 0..30 {
                self.frame(vec![]);
            }
        }

        /// Shows one frame, and returns every text on the screen with its place.
        fn frame(&mut self, events: Vec<Event>) -> (Request, Vec<(String, Pos2)>) {
            let viewport = Size { width: 800, height: 720 };
            let camera = Camera { center: Vec2::ZERO, min_visible_height: 360 };
            let frame = Frame::new(Color::rgb(0, 0, 0), camera, vec![]);
            let picked = Picked { tag: TAG, position: Vec2::ZERO, size: Vec2::splat(32.0) };
            // The object is in the center of the screen.
            let pick =
                |point: Vec2| ((point - Vec2::new(400.0, 360.0)).length() < 32.0).then_some(picked);
            let find = |_| Some(picked);
            let scene = Scene { frame: &frame, viewport, pick: &pick, find: &find };
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(800.0, 720.0)));
            let input = RawInput { screen_rect, events, ..Default::default() };
            let mut request = Request::default();
            let output = self.ctx.run_ui(input, |ui| {
                let (now, orders) =
                    self.panel.show(ui.ctx(), &mut self.session, &scene, self.program);
                // As in `DevTools::update`: egui may repeat a frame.
                request.steps = request.steps.max(now.steps);
                request.resumed |= now.resumed;
                self.orders.extend(orders);
            });
            let texts = output.shapes.iter().filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => {
                    Some((text.galley.text().to_owned(), text.visual_bounding_rect().center()))
                }
                _ => None,
            });
            let texts = texts.collect();
            output.drop_without_applying_deltas();
            (request, texts)
        }

        fn button(pos: Pos2, pressed: bool) -> Event {
            let (button, modifiers) = (PointerButton::Primary, Default::default());
            Event::PointerButton { pos, button, pressed, modifiers }
        }

        fn click(&mut self, pos: Pos2) -> Request {
            self.frame(vec![Event::PointerMoved(pos)]);
            self.frame(vec![Self::button(pos, true)]);
            self.frame(vec![Self::button(pos, false)]).0
        }

        fn place(&mut self, text: &str) -> Pos2 {
            self.settle();
            let (_, texts) = self.frame(vec![]);
            let found = texts.iter().find(|(shown, _)| shown == text);
            found.unwrap_or_else(|| panic!("`{text}` is not in {texts:?}")).1
        }
    }

    #[test]
    fn a_click_on_the_game_selects_and_another_outside_clears() {
        let mut test = Test::new();
        test.click(Pos2::new(410.0, 350.0));
        assert_eq!(test.panel.selected, Some(TAG));
        test.place("walker 0");
        // Using the tools keeps the selection.
        let pause = test.place("Pause");
        test.click(pause);
        assert_eq!(test.panel.selected, Some(TAG));
        test.click(Pos2::new(100.0, 600.0));
        assert_eq!(test.panel.selected, None);
    }

    #[test]
    fn the_buttons_pause_step_and_resume() {
        let mut test = Test::new();
        let pause = test.place("Pause");
        assert_eq!(test.click(pause), Request::default());
        assert!(test.session.paused);
        let step = test.place("+1 tick");
        assert_eq!(test.click(step), Request { steps: 1, resumed: false });
        let resume = test.place("Resume");
        assert_eq!(test.click(resume), RUNNING);
        assert!(!test.session.paused);
    }

    #[test]
    fn dragging_a_number_changes_the_tuning_and_undo_restores_it() {
        let mut test = Test::new();
        let from = test.place("140");
        test.frame(vec![Event::PointerMoved(from)]);
        test.frame(vec![Test::button(from, true)]);
        let to = from + egui::vec2(30.0, 0.0);
        test.frame(vec![Event::PointerMoved(to)]);
        test.frame(vec![Event::PointerMoved(to + egui::vec2(10.0, 0.0))]);
        test.frame(vec![Test::button(to, false)]);
        let speed = test.session.tuning["speed"].as_f64().expect("number");
        assert!((150.0..300.0).contains(&speed), "{speed}");

        let undo = test.place("Undo");
        test.click(undo);
        assert_eq!(test.session.tuning, json!({ "speed": 140.0 }));
    }

    #[test]
    fn a_number_can_be_typed_and_applies_only_when_finished() {
        let mut test = Test::new();
        let speed = test.place("140");
        test.click(speed);
        test.frame(vec![Event::Text("187.5".into())]);
        test.frame(vec![]);
        assert_eq!(test.session.tuning, json!({ "speed": 140.0 }), "still typing");
        test.frame(vec![Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }]);
        test.frame(vec![]);
        assert_eq!(test.session.tuning, json!({ "speed": 187.5 }));
    }

    fn change(path: &str, value: Value) -> Change {
        Change { path: path.into(), value }
    }

    #[test]
    fn only_what_changed_is_saved() {
        let mut test = Test::new();
        test.session.tuning = json!({ "speed": 200.0 });
        test.program = Program::Missing;
        let save = test.place("Save");
        test.click(save);
        assert_eq!(test.orders, [], "there is nobody to save it");
        test.program = Program::Connected;
        let save = test.place("Save");
        test.click(save);
        assert_eq!(test.orders, [Order::Save(vec![change("/speed", json!(200.0))])]);
    }

    #[test]
    fn differences_have_their_place() {
        let mut found = Vec::new();
        let old = json!({ "a": [1, { "b/c": 2 }], "d": true });
        let new = json!({ "a": [1, { "b/c": 3 }], "d": false });
        differences(&old, &new, &mut String::new(), &mut found);
        assert_eq!(found, [change("/a/1/b~1c", json!(3)), change("/d", json!(false))]);
        assert_eq!(new.pointer(&found[0].path), Some(&json!(3)));
    }

    #[test]
    fn a_value_is_pinned_and_released() {
        let mut test = Test::new();
        let pin = test.place("Pin");
        test.click(pin);
        let change = change("/speed", json!(140.0));
        assert_eq!(test.orders, [Order::Pin { change: change.clone(), on: true }]);
        test.panel.pins.insert("/speed".into(), json!(140.0));
        test.orders.clear();
        let pin = test.place("Pinned");
        test.click(pin);
        assert_eq!(test.orders, [Order::Pin { change, on: false }]);
    }

    #[test]
    fn the_file_is_used_when_connecting_but_does_not_undo_what_is_being_tried() {
        let mut test = Test::new();
        let files =
            |speed: f64| Files { tuning: Some(json!({ "speed": speed })), pins: BTreeMap::new() };
        test.panel.files(files(90.0), &mut test.session);
        assert_eq!(test.session.tuning, json!({ "speed": 90.0 }));
        test.session.tuning = json!({ "speed": 95.0 });
        test.panel.files(files(91.0), &mut test.session);
        assert_eq!(test.session.tuning, json!({ "speed": 95.0 }));
        assert_eq!(test.panel.saved, Some(json!({ "speed": 91.0 })));
    }

    #[test]
    fn a_mark_pauses_while_it_is_written_and_then_continues() {
        let mut test = Test::new();
        test.click(Pos2::new(410.0, 350.0));
        let mark = test.place("Mark this moment");
        test.click(mark);
        assert!(test.session.paused);
        test.settle();
        test.frame(vec![Event::Text("too fast".into())]);
        let save = test.place("Save mark");
        assert_eq!(test.click(save), RUNNING);
        assert!(!test.session.paused);
        let [Order::Mark(mark)] = &test.orders[..] else { panic!("{:?}", test.orders) };
        assert_eq!(mark.note, "too fast");
        assert_eq!(mark.recording.as_deref(), Some("recording"));
        assert!(mark.status.paused);
        let position = Some([0.0, 0.0]);
        assert_eq!(
            mark.status.selection,
            Some(Selection { name: "walker".into(), id: 0, position })
        );
    }

    #[test]
    fn the_agent_controls_the_game_and_gets_clear_errors() {
        let mut test = Test::new();
        let mut request = Request::default();
        let mut obey = |ask| test.panel.obey(&ask, &mut test.session, &mut request);
        assert_eq!(obey(ToGame::Pause), Ok(()));
        assert_eq!(obey(ToGame::SetTuning(change("/speed", json!(50)))), Ok(()));
        assert!(obey(ToGame::SetTuning(change("/sped", json!(50)))).is_err());
        assert!(obey(ToGame::SetTuning(change("/speed", json!("fast")))).is_err());
        assert!(obey(ToGame::Step { ticks: 0 }).is_err());
        assert_eq!(obey(ToGame::Step { ticks: 60 }), Ok(()));
        assert_eq!(request, Request { steps: 60, resumed: false });
        assert!(test.session.paused);
        assert_eq!(test.session.tuning, json!({ "speed": 50 }));
    }
}
