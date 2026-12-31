//! The files of a game. The only place that writes them.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use palamedes_dev::protocol::{Change, Files, Mark};
use serde_json::{Map, Value, json};

const PINS: &str = "pinned.json";
const MARKS: &str = "marks";
const RECORDING: &str = "recording.json";
/// From this size on, a recording is large, and only the newest ones are kept.
const LARGE_RECORDING: u64 = 10 << 20;
const LARGE_RECORDINGS: usize = 2;
/// Folders with nothing written by a person.
const SKIPPED: [&str; 4] = ["target", "dist", ".git", "node_modules"];

/// Messages for a person: they say what to do.
type Result<T> = std::result::Result<T, String>;

/// The pinned values of each data file, by its name.
type Pins = BTreeMap<String, BTreeMap<String, Value>>;

#[derive(Clone, Debug)]
pub struct Project {
    root: PathBuf,
}

impl Project {
    pub fn new(root: &Path) -> Result<Self> {
        let root = root.canonicalize().map_err(|e| cannot("open", root, &e))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn files(&self, tuning_file: Option<&str>) -> Result<Files> {
        let Some(file) = tuning_file else { return Ok(Files::default()) };
        let path = self.data_file(file)?;
        let pins = read_pins(&pins_of(&path))?.remove(&name_of(&path)).unwrap_or_default();
        Ok(Files { tuning: Some(read_json(&path)?), pins })
    }

    /// Changes values of a data file, and leaves the rest as it was. A pinned value that the person
    /// changes stays pinned, with the new value.
    pub fn save(&self, file: &str, changes: &[Change]) -> Result<()> {
        let path = self.data_file(file)?;
        let mut data = read_json(&path)?;
        for Change { path: place, value } in changes {
            let old = data.pointer_mut(place).ok_or_else(|| {
                format!("`{file}` has no `{place}`. Add it to the file and open the game again")
            })?;
            // The panel only changes these two. Texts can be commands or paths.
            if !(old.is_number() && value.is_number() || old.is_boolean() && value.is_boolean()) {
                return Err(format!(
                    "Cannot save `{place}` of `{file}`: only a number can replace a number, and a \
                     switch a switch. Edit the file by hand"
                ));
            }
            *old = shortest(value);
        }
        write_json(&path, &data)?;

        let pins_path = pins_of(&path);
        let mut pins = read_pins(&pins_path)?;
        let mut changed = false;
        for Change { path: place, value } in changes {
            if let Some(pin) = pins.get_mut(&name_of(&path)).and_then(|pins| pins.get_mut(place)) {
                *pin = shortest(value);
                changed = true;
            }
        }
        if changed { write_json(&pins_path, &json!(pins)) } else { Ok(()) }
    }

    pub fn pin(&self, file: &str, change: &Change, on: bool) -> Result<()> {
        if on {
            self.save(file, std::slice::from_ref(change))?;
        }
        let path = self.data_file(file)?;
        let pins_path = pins_of(&path);
        let mut pins = read_pins(&pins_path)?;
        let of_file = pins.entry(name_of(&path)).or_default();
        if on {
            of_file.insert(change.path.clone(), shortest(&change.value));
        } else {
            of_file.remove(&change.path);
        }
        pins.retain(|_, of_file| !of_file.is_empty());
        write_json(&pins_path, &json!(pins))
    }

    /// Creates the folder of a mark, and returns it relative to the project.
    pub fn add_mark(&self, mark: &Mark, image: Option<&[u8]>) -> Result<String> {
        let marks = self.root.join(MARKS);
        fs::create_dir_all(&marks).map_err(|e| cannot("create", &marks, &e))?;
        let last = numbered(&marks)?.last().map_or(0, |(number, _)| *number);
        let name = format!("{MARKS}/{:03}", last + 1);
        let folder = self.root.join(&name);
        fs::create_dir(&folder).map_err(|e| cannot("create", &folder, &e))?;

        write_json(
            &folder.join("mark.json"),
            &json!({ "note": mark.note, "status": mark.status }),
        )?;
        write_json(&folder.join("state.json"), &mark.state)?;
        if let Some(recording) = &mark.recording {
            write(&folder.join(RECORDING), recording.as_bytes())?;
            forget_large_recordings(&marks)?;
        }
        if let Some(image) = image {
            write(&folder.join("capture.png"), image)?;
        }
        Ok(name)
    }

    /// The notes of every mark, from the oldest.
    pub fn marks(&self) -> Result<Value> {
        let folder = self.root.join(MARKS);
        if !folder.exists() {
            return Ok(json!([]));
        }
        let marks = numbered(&folder)?.into_iter().map(|(_, path)| {
            let mut files = names(&path)?;
            files.sort();
            let mut mark = Map::new();
            mark.insert("folder".into(), json!(format!("{MARKS}/{}", name_of(&path))));
            mark.insert("files".into(), json!(files));
            if let Value::Object(note) = read_json(&path.join("mark.json"))? {
                mark.extend(note);
            }
            Ok(Value::Object(mark))
        });
        marks.collect::<Result<Vec<_>>>().map(Value::Array)
    }

    /// Saves an image that is only for the agent to look at.
    pub fn save_capture(&self, image: &[u8]) -> Result<PathBuf> {
        let folder = self.root.join("target/palamedes");
        fs::create_dir_all(&folder).map_err(|e| cannot("create", &folder, &e))?;
        let path = folder.join("capture.png");
        write(&path, image)?;
        Ok(path)
    }

    /// Checks that every pinned value is still in its file. Returns how many there are.
    pub fn check(&self) -> Result<usize> {
        let mut files = Vec::new();
        find_pins(&self.root, &mut files)?;
        let mut count = 0;
        let mut problems = Vec::new();
        for pins_path in files {
            for (file, pins) in read_pins(&pins_path)? {
                let path = pins_path.with_file_name(&file);
                let data = read_json(&path)?;
                for (place, pinned) in pins {
                    count += 1;
                    let now = data.pointer(&place);
                    if !now.is_some_and(|now| same(now, &pinned)) {
                        let now = now.map_or("missing".into(), Value::to_string);
                        problems.push(format!(
                            "`{place}` of `{}` is pinned to {pinned} and now is {now}",
                            path.strip_prefix(&self.root).unwrap_or(&path).display()
                        ));
                    }
                }
            }
        }
        if problems.is_empty() {
            return Ok(count);
        }
        Err(format!(
            "{}. Put the pinned value back, or unpin it from the game",
            problems.join(". ")
        ))
    }

    /// A data file named by a game. It must exist, and be inside the project.
    fn data_file(&self, file: &str) -> Result<PathBuf> {
        let relative = Path::new(file);
        let inside = relative.components().all(|part| matches!(part, Component::Normal(_)));
        let json = relative.extension().is_some_and(|extension| extension == "json");
        let path = self.root.join(relative);
        let real = path.canonicalize().map_err(|e| {
            format!(
                "{}. Open `palamedes` in the folder of the game, and check its `tuning_file`",
                cannot("open", &path, &e)
            )
        })?;
        // Hidden files configure programs, and some say which commands to run. The place where a
        // link ends counts too.
        let target = real.strip_prefix(&self.root).ok().filter(|target| !is_hidden(target));
        if inside && json && !is_hidden(relative) && target.is_some() {
            Ok(real)
        } else {
            Err(format!(
                "`{file}` is not a visible JSON file inside `{}`. Put the data of the game in a \
                 folder such as `assets/data`",
                self.root.display()
            ))
        }
    }
}

/// Whether changing `path` would change something pinned.
pub fn touches_pin<'a>(pins: &'a BTreeMap<String, Value>, path: &str) -> Option<&'a str> {
    let within = |inner: &str, outer: &str| {
        inner.strip_prefix(outer).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    pins.keys().find(|pin| within(pin, path) || within(path, pin)).map(String::as_str)
}

/// A game usually keeps numbers with 32 bits: 0.1 arrives as 0.10000000149011612. Writes what the
/// person sees.
fn shortest(value: &Value) -> Value {
    let short = value.as_f64().filter(|_| value.is_f64()).and_then(|long| {
        let single = long as f32;
        (f64::from(single) == long).then(|| single.to_string().parse::<f64>().ok()).flatten()
    });
    short.map_or_else(|| value.clone(), Value::from)
}

/// 140 and 140.0 are the same for a game.
fn same(a: &Value, b: &Value) -> bool {
    a == b || (a.is_number() && a.as_f64() == b.as_f64())
}

/// Whether any part of a path starts with a dot.
fn is_hidden(path: &Path) -> bool {
    path.components().any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
}

fn pins_of(data_file: &Path) -> PathBuf {
    data_file.with_file_name(PINS)
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn read_pins(path: &Path) -> Result<Pins> {
    if !path.exists() {
        return Ok(Pins::new());
    }
    serde_json::from_value(read_json(path)?)
        .map_err(|e| format!("`{}` does not have the expected shape: {e}", path.display()))
}

fn find_pins(folder: &Path, found: &mut Vec<PathBuf>) -> Result<()> {
    for name in names(folder)? {
        let path = folder.join(&name);
        // Links are not followed: they could make a circle.
        let kind = fs::symlink_metadata(&path).map_err(|e| cannot("read", &path, &e))?;
        if kind.is_dir() && !SKIPPED.contains(&name.as_str()) {
            find_pins(&path, found)?;
        } else if kind.is_file() && name == PINS {
            found.push(path);
        }
    }
    Ok(())
}

/// The folders whose name is a number, in order.
/// Deletes the large recordings of the oldest marks. Their notes, states and captures stay: a game
/// with a large state would fill the disk.
fn forget_large_recordings(marks: &Path) -> Result<()> {
    let large = numbered(marks)?.into_iter().rev().filter_map(|(_, mark)| {
        let path = mark.join(RECORDING);
        let size = fs::metadata(&path).ok()?.len();
        (size >= LARGE_RECORDING).then_some(path)
    });
    for path in large.skip(LARGE_RECORDINGS) {
        fs::remove_file(&path).map_err(|e| cannot("delete", &path, &e))?;
    }
    Ok(())
}

fn numbered(folder: &Path) -> Result<Vec<(u32, PathBuf)>> {
    let mut found: Vec<_> = names(folder)?
        .into_iter()
        .filter_map(|name| Some((name.parse().ok()?, folder.join(name))))
        .collect();
    found.sort();
    Ok(found)
}

fn names(folder: &Path) -> Result<Vec<String>> {
    let entries = fs::read_dir(folder).map_err(|e| cannot("read", folder, &e))?;
    entries
        .map(|entry| {
            let entry = entry.map_err(|e| cannot("read", folder, &e))?;
            Ok(entry.file_name().to_string_lossy().into_owned())
        })
        .collect()
}

fn read_json(path: &Path) -> Result<Value> {
    let text = fs::read_to_string(path).map_err(|e| cannot("read", path, &e))?;
    serde_json::from_str(&text).map_err(|e| format!("Fix `{}`: {e}", path.display()))
}

fn write_json(path: &Path, value: &Value) -> Result<()> {
    write(path, format!("{value:#}\n").as_bytes())
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).map_err(|e| cannot("write", path, &e))
}

fn cannot(verb: &str, path: &Path, cause: &std::io::Error) -> String {
    format!("Cannot {verb} `{}`: {cause}", path.display())
}

#[cfg(test)]
mod tests {
    use palamedes_dev::protocol::Status;

    use super::*;

    /// A folder that is deleted at the end.
    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> (Self, Project) {
            let root =
                std::env::temp_dir().join(format!("palamedes-{name}-{}", std::process::id()));
            fs::create_dir_all(root.join("data")).expect("create");
            let text =
                "{\n  \"speed\": 140,\n  \"blink\": 96.0,\n  \"deep\": { \"b\": 1, \"a\": 2 }\n}\n";
            fs::write(root.join("data/walker.json"), text).expect("write");
            let project = Project::new(&root).expect("project");
            (Self(root), project)
        }

        fn read(&self, file: &str) -> String {
            fs::read_to_string(self.0.join(file)).expect("read")
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const FILE: &str = "data/walker.json";

    fn change(path: &str, value: Value) -> Change {
        Change { path: path.into(), value }
    }

    #[test]
    fn saving_keeps_the_order_and_writes_short_numbers() {
        let (temp, project) = Temp::new("save");
        let changes = [change("/speed", json!(0.1_f32)), change("/deep/a", json!(7))];
        project.save(FILE, &changes).expect("save");
        let text = temp.read(FILE);
        assert!(text.contains("\"speed\": 0.1,\n  \"blink\": 96.0,"), "{text}");
        assert!(text.find("\"b\": 1") < text.find("\"a\": 7"), "{text}");
        assert!(project.save(FILE, &[change("/nothing", json!(1))]).is_err());
    }

    #[test]
    fn only_json_files_of_the_project_can_be_written() {
        let (temp, project) = Temp::new("inside");
        fs::write(temp.0.join("data/code.rs"), "").expect("write");
        for file in ["../x.json", "/etc/passwd", "data/../data/walker.json", "data/code.rs", ""] {
            assert!(project.save(file, &[]).is_err(), "{file}");
        }
    }

    #[test]
    fn hidden_files_cannot_be_read_or_written() {
        let (temp, project) = Temp::new("hidden");
        fs::create_dir_all(temp.0.join(".claude")).expect("create");
        for file in [".mcp.json", ".claude/settings.json", "data/.secret.json"] {
            fs::write(temp.0.join(file), "{\"speed\": 1}").expect("write");
            assert!(project.files(Some(file)).is_err(), "{file}");
            assert!(project.save(file, &[change("/speed", json!(2))]).is_err(), "{file}");
            assert!(project.pin(file, &change("/speed", json!(2)), true).is_err(), "{file}");
            assert_eq!(temp.read(file), "{\"speed\": 1}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_does_not_reach_a_hidden_file() {
        let (temp, project) = Temp::new("link");
        fs::write(temp.0.join(".mcp.json"), "{\"speed\": 1}").expect("write");
        std::os::unix::fs::symlink("../.mcp.json", temp.0.join("data/link.json")).expect("link");
        assert!(project.save("data/link.json", &[change("/speed", json!(2))]).is_err());
        assert_eq!(temp.read(".mcp.json"), "{\"speed\": 1}");
    }

    #[test]
    fn a_project_inside_a_hidden_folder_works() {
        let (temp, _) = Temp::new("outside");
        fs::create_dir_all(temp.0.join(".hidden/data")).expect("create");
        fs::copy(temp.0.join(FILE), temp.0.join(".hidden").join(FILE)).expect("copy");
        let project = Project::new(&temp.0.join(".hidden")).expect("project");
        assert_eq!(project.save(FILE, &[change("/speed", json!(2))]), Ok(()));
    }

    #[test]
    fn only_numbers_and_switches_are_saved() {
        let (temp, project) = Temp::new("kinds");
        let text = "{\"command\": \"cargo\", \"speed\": 1, \"on\": true}";
        fs::write(temp.0.join(FILE), text).expect("write");
        for (path, value) in [
            ("/command", json!("evil")),
            ("/command", json!(1)),
            ("/speed", json!("evil")),
            ("/on", json!(1)),
            ("", json!({})),
        ] {
            assert!(project.save(FILE, &[change(path, value)]).is_err(), "{path}");
            assert_eq!(temp.read(FILE), text);
        }
        let changes = [change("/speed", json!(2)), change("/on", json!(false))];
        assert_eq!(project.save(FILE, &changes), Ok(()));
    }

    #[test]
    fn a_pin_saves_follows_the_person_and_is_checked() {
        let (temp, project) = Temp::new("pin");
        project.pin(FILE, &change("/speed", json!(200.0)), true).expect("pin");
        assert!(temp.read(FILE).contains("\"speed\": 200.0"));
        project.save(FILE, &[change("/speed", json!(210.0))]).expect("save");
        assert_eq!(project.files(Some(FILE)).expect("files").pins["/speed"], json!(210.0));
        assert_eq!(project.check(), Ok(1));

        fs::write(temp.0.join(FILE), "{\"speed\": 210}").expect("write");
        assert_eq!(project.check(), Ok(1), "210 and 210.0 are the same");
        fs::write(temp.0.join(FILE), "{\"speed\": 90}").expect("write");
        let error = project.check().expect_err("changed");
        assert!(error.contains("pinned to 210.0 and now is 90"), "{error}");

        project.pin(FILE, &change("/speed", json!(90)), false).expect("unpin");
        assert_eq!(project.check(), Ok(0));
    }

    #[test]
    fn a_pin_protects_what_contains_it_but_not_its_neighbours() {
        let pins = BTreeMap::from([("/deep/speed".to_owned(), json!(1))]);
        assert!(touches_pin(&pins, "/deep/speed").is_some());
        assert!(touches_pin(&pins, "/deep").is_some());
        assert!(touches_pin(&pins, "").is_some());
        assert!(touches_pin(&pins, "/deep/speed2").is_none());
        assert!(touches_pin(&pins, "/dee").is_none());
    }

    #[test]
    fn marks_are_numbered_and_listed() {
        let (temp, project) = Temp::new("marks");
        assert_eq!(project.marks(), Ok(json!([])));
        let tuning = json!({});
        let status = Status { tick: 9, paused: true, selection: None, tuning, unsaved: vec![] };
        let mut mark = Mark {
            note: "Muy rápido".into(),
            status,
            state: json!({ "life": 3 }),
            recording: Some("{}".into()),
        };
        assert_eq!(project.add_mark(&mark, Some(b"png")).as_deref(), Ok("marks/001"));
        mark.recording = None;
        assert_eq!(project.add_mark(&mark, None).as_deref(), Ok("marks/002"));
        // Deleting a mark that was solved does not reuse the number of a later one.
        fs::remove_dir_all(temp.0.join("marks/001")).expect("remove");
        assert_eq!(project.add_mark(&mark, None).as_deref(), Ok("marks/003"));

        let marks = project.marks().expect("marks");
        assert_eq!(marks[0]["folder"], "marks/002");
        assert_eq!(marks[0]["note"], "Muy rápido");
        assert_eq!(marks[0]["status"]["tick"], 9);
        assert_eq!(marks[1]["files"], json!(["mark.json", "state.json"]));
    }

    #[test]
    fn only_the_newest_large_recordings_stay() {
        let (temp, project) = Temp::new("large");
        let status =
            Status { tick: 1, paused: true, selection: None, tuning: json!({}), unsaved: vec![] };
        let large = " ".repeat(LARGE_RECORDING as usize);
        for recording in ["{}", &large, &large, "{}", &large] {
            let mark = Mark {
                note: String::new(),
                status: status.clone(),
                state: json!({}),
                recording: Some(recording.into()),
            };
            project.add_mark(&mark, None).expect("mark");
        }
        let has = |number: u32| temp.0.join(format!("marks/{number:03}/{RECORDING}")).exists();
        assert_eq!([1, 2, 3, 4, 5].map(has), [true, false, true, true, true]);
        assert!(temp.0.join("marks/002/state.json").exists());
    }
}
