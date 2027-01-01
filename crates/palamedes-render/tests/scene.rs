#![cfg(not(target_arch = "wasm32"))]

use std::sync::{Mutex, PoisonError};

use palamedes_render::{
    Camera, Camera3d, Clouds, Color, Corners, Frame, GroundCorner, Group, Haze, Image, Instance,
    Lamp, Light, Lighting, Look, Material, MaterialId, Model, Puff, Quality, RenderError, Scene,
    Shape, Size, Soil, Sprite, Sun, Textures, Vec2, Vec3, Water,
};

const SIZE: Size = Size { width: 80, height: 60 };
const SKY: Color = Color::rgb(38, 70, 83);
const WHITE: Color = Color::rgb(255, 255, 255);
const BLACK: Color = Color::rgb(0, 0, 0);

/// One at a time, like in `capture.rs`.
fn capture(textures: &Textures, frame: &Frame) -> Result<Image, RenderError> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    pollster::block_on(palamedes_render::capture(textures, frame, SIZE))
}

/// A `.glb` with one flat square, looking up, for each `(name, half of its side, color)`. All of
/// them use the same image, if there is one, repeated twice on each side. A `lamp` shines by itself,
/// a `screen` shines with the image, a `relief` has it as a normal map, and a `stain` has dark vertices.
fn glb(squares: &[(&str, f32, [f32; 3])], png: Option<&[u8]>) -> Vec<u8> {
    let mut data = Vec::new();
    let (mut nodes, mut meshes, mut materials) = (vec![], vec![], vec![]);
    let (mut views, mut accessors) = (vec![], vec![]);
    let mut add = |bytes: Vec<u8>, kind: &str, number: u32, count: usize, bounds: String| {
        views.push(format!(
            r#"{{"buffer":0,"byteOffset":{},"byteLength":{}}}"#,
            data.len(),
            bytes.len()
        ));
        accessors.push(format!(
            r#"{{"bufferView":{},"componentType":{number},"count":{count},"type":"{kind}"{bounds}}}"#,
            views.len() - 1
        ));
        data.extend(bytes);
        accessors.len() - 1
    };
    let floats = |values: &[f32]| values.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    for (index, (name, half, [r, g, b])) in squares.iter().enumerate() {
        let h = *half;
        let corners = [-h, 0.0, -h, -h, 0.0, h, h, 0.0, h, h, 0.0, -h];
        let bounds = format!(r#","min":[-{h},0,-{h}],"max":[{h},0,{h}]"#);
        let position = add(floats(&corners), "VEC3", 5126, 4, bounds);
        let normal = add(floats(&[0.0, 1.0, 0.0].repeat(4)), "VEC3", 5126, 4, String::new());
        let place = [0.0, 0.0, 0.0, 2.0, 2.0, 2.0, 2.0, 0.0];
        let place = add(floats(&place), "VEC2", 5126, 4, String::new());
        let stain = (*name == "stain").then(|| {
            let light = floats(&[0.25, 0.25, 0.25].repeat(4));
            format!(r#","COLOR_0":{}"#, add(light, "VEC3", 5126, 4, String::new()))
        });
        let stain = stain.unwrap_or_default();
        let triangles = [0_u32, 1, 2, 0, 2, 3].iter().flat_map(|v| v.to_le_bytes()).collect();
        let indices = add(triangles, "SCALAR", 5125, 6, String::new());
        nodes.push(format!(
            r#"{{"name":"{name}","mesh":{index},"translation":[{},0,0]}}"#,
            index * 100
        ));
        meshes.push(format!(
            r#"{{"primitives":[{{"attributes":{{"POSITION":{position},"NORMAL":{normal},"TEXCOORD_0":{place}{stain}}},"indices":{indices},"material":{index}}}]}}"#
        ));
        let (texture, shine) = match *name {
            "lamp" => ("", r#""emissiveFactor":[1,1,1],"#),
            "screen" => ("", r#""emissiveFactor":[1,1,1],"emissiveTexture":{"index":0},"#),
            "relief" => ("", r#""normalTexture":{"index":0},"#),
            _ if png.is_some() => (r#","baseColorTexture":{"index":0}"#, ""),
            _ => ("", ""),
        };
        materials.push(format!(
            r#"{{"name":"{name}",{shine}"pbrMetallicRoughness":{{"baseColorFactor":[{r},{g},{b},1],"metallicFactor":0{texture}}}}}"#
        ));
    }
    let images = png.map_or(String::new(), |png| {
        views.push(format!(
            r#"{{"buffer":0,"byteOffset":{},"byteLength":{}}}"#,
            data.len(),
            png.len()
        ));
        data.extend(png);
        let view = views.len() - 1;
        format!(
            r#","images":[{{"bufferView":{view},"mimeType":"image/png"}}],"textures":[{{"source":0}}]"#
        )
    });
    data.resize(data.len().next_multiple_of(4), 0);
    let list = |items: Vec<String>| items.join(",");
    let all = (0..squares.len()).map(|index| index.to_string()).collect();
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[{}]}}],"nodes":[{}],"meshes":[{}],"materials":[{}],"buffers":[{{"byteLength":{}}}],"bufferViews":[{}],"accessors":[{}]{images}}}"#,
        list(all),
        list(nodes),
        list(meshes),
        list(materials),
        data.len(),
        list(views),
        list(accessors)
    )
    .into_bytes();
    json.resize(json.len().next_multiple_of(4), b' ');
    let number = |value: usize| (value as u32).to_le_bytes();
    [
        b"glTF".as_slice(),
        &number(2),
        &number(28 + json.len() + data.len()),
        &number(json.len()),
        b"JSON",
        &json,
        &number(data.len()),
        b"BIN\0",
        &data,
    ]
    .concat()
}

/// From 100 meters above, with the sun also above. Up on the screen is -Z.
fn above(groups: Vec<Group>) -> Frame {
    let scene = Scene {
        camera: Camera3d::around(Vec3::ZERO, 100.0, 0.0, std::f32::consts::FRAC_PI_2),
        sun: Sun {
            direction: Vec3::Y,
            color: WHITE,
            intensity: 1.0,
            ambient: BLACK,
            ground: BLACK,
        },
        groups,
        moving: vec![],
        lamps: vec![],
        puffs: vec![],
        view_distance: 1000.0,
        look: Look::default(),
        quality: Quality::default(),
    };
    let camera = Camera { center: Vec2::ZERO, min_visible_height: 60 };
    Frame { scene: Some(scene), ..Frame::new(SKY, camera, vec![]) }
}

fn scene(frame: &mut Frame) -> &mut Scene {
    frame.scene.as_mut().expect("a scene")
}

fn at(image: &Image, x: u32, y: u32) -> [u8; 3] {
    let start = ((y * image.size.width + x) * 4) as usize;
    [image.pixels[start], image.pixels[start + 1], image.pixels[start + 2]]
}

fn close(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3)
}

/// Linear, as glTF writes the colors. In sRGB it is 188.
const GRAY: [f32; 3] = [0.5; 3];

#[test]
fn a_model_shows_its_color_over_the_background() {
    let mut textures = Textures::new();
    let bytes = glb(&[("floor", 10.0, GRAY), ("tint_wall", 10.0, GRAY)], None);
    let mut models = Model::from_glb(&bytes).expect("models");
    assert_eq!(models.keys().collect::<Vec<_>>(), ["floor", "tint_wall"]);
    // Side by side in the file, but each one starts at its own origin.
    let [floor, wall] = ["floor", "tint_wall"].map(|name| {
        let model = models.remove(name).expect("a model");
        assert_eq!(model.triangles(), 2);
        textures.add_model(model)
    });
    assert_eq!(wall.size(), Vec3::new(20.0, 0.0, 20.0));
    let red = Color::rgb(255, 0, 0);
    let copy = |model, x| Instance::new(model, Vec3::new(x, 0.0, 0.0)).tinted(red);
    let image =
        capture(&textures, &above(vec![Group::new(vec![copy(floor, -15.0), copy(wall, 15.0)])]))
            .expect("capture");
    assert_eq!(at(&image, 40, 2), [SKY.r, SKY.g, SKY.b]);
    // Only the material that asks for it takes the color of the copy. A bit of shine is added.
    let (plain, tinted) = (at(&image, 28, 30), at(&image, 52, 30));
    assert!(plain.iter().all(|value| (186..=200).contains(value)), "{plain:?}");
    assert!((186..=200).contains(&tinted[0]) && tinted[1] < 70, "{tinted:?}");
}

#[test]
fn what_is_closer_covers_what_is_behind_in_any_order() {
    let mut textures = Textures::new();
    let bytes = glb(&[("a", 10.0, [1.0, 0.0, 0.0]), ("b", 10.0, [0.0, 0.0, 1.0])], None);
    let mut models = Model::from_glb(&bytes).expect("models");
    let [red, blue] =
        ["a", "b"].map(|name| textures.add_model(models.remove(name).expect("model")));
    let high = Vec3::new(0.0, 5.0, 0.0);
    for (top, bottom) in [(red, blue), (blue, red)] {
        let copies = vec![Instance::new(top, high), Instance::new(bottom, Vec3::ZERO)];
        let image = capture(&textures, &above(vec![Group::new(copies)])).expect("capture");
        let [r, _, b] = at(&image, 40, 30);
        assert_eq!(r > b, top == red);
    }
}

#[test]
fn what_is_high_gives_shadow_and_what_moves_too() {
    let mut textures = Textures::new();
    let bytes = glb(&[("floor", 40.0, GRAY), ("roof", 5.0, GRAY)], None);
    let mut models = Model::from_glb(&bytes).expect("models");
    let [floor, roof] =
        ["floor", "roof"].map(|name| textures.add_model(models.remove(name).expect("a model")));
    let floor = Group::new(vec![Instance::new(floor, Vec3::ZERO)]);
    let roof = Instance::new(roof, Vec3::new(0.0, 10.0, 0.0));
    let mut frame = above(vec![floor.clone()]);
    // From the right, so that the shadow is 10 meters to the left.
    scene(&mut frame).sun.direction = Vec3::new(1.0, 1.0, 0.0);
    let (shade, sunny) = ((32, 30), (54, 30));
    let empty = capture(&textures, &frame).expect("capture");
    assert_eq!(at(&empty, shade.0, shade.1), at(&empty, sunny.0, sunny.1));

    scene(&mut frame).moving = vec![roof];
    let moving = capture(&textures, &frame).expect("capture");
    // Without ambient light, only a bit of shine is left.
    assert!(at(&moving, shade.0, shade.1)[0] < 60, "{:?}", at(&moving, shade.0, shade.1));
    assert_eq!(at(&moving, sunny.0, sunny.1), at(&empty, sunny.0, sunny.1));

    scene(&mut frame).moving = vec![];
    scene(&mut frame).groups = vec![floor, Group::new(vec![roof])];
    assert_eq!(capture(&textures, &frame).expect("capture"), moving);
}

#[test]
fn images_repeat_and_keep_their_place() {
    // Red, green, blue and white, from the top left corner.
    let pixels =
        [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [255, 255, 255, 255]].concat();
    let png = Image { size: Size { width: 2, height: 2 }, pixels }.to_png().expect("png");
    let mut textures = Textures::new();
    // The image goes twice on each side: 20 meters each one.
    let mut models =
        Model::from_glb(&glb(&[("floor", 20.0, [1.0; 3])], Some(&png))).expect("models");
    let floor = textures.add_model(models.remove("floor").expect("a model"));
    let image =
        capture(&textures, &above(vec![Group::new(vec![Instance::new(floor, Vec3::ZERO)])]))
            .expect("capture");
    // One meter is 0.82 pixels, so each color covers 8.
    let color = |x: f32, z: f32| {
        at(&image, (40.0 + x * 0.824) as u32, (30.0 + z * 0.824) as u32).map(|value| value > 128)
    };
    for (x, z) in [(-15.0, -15.0), (5.0, -15.0), (-15.0, 5.0), (5.0, 5.0)] {
        assert_eq!(color(x, z), [true, false, false], "red at {x}, {z}");
        assert_eq!(color(x + 10.0, z), [false, true, false], "green at {x}, {z}");
        assert_eq!(color(x, z + 10.0), [false, false, true], "blue at {x}, {z}");
        assert_eq!(color(x + 10.0, z + 10.0), [true; 3], "white at {x}, {z}");
    }
}

/// Flat and looking up, with the image twice on each side, as the ones of `glb`.
fn square(shape: &mut Shape, material: MaterialId, tint: Color, [x, y]: [f32; 2], half: f32) {
    let corners = [[-1.0, -1.0], [-1.0, 1.0], [1.0, 1.0], [1.0, -1.0]].map(|[east, south]| {
        let place = Vec2::new(east + 1.0, south + 1.0);
        (Vec3::new(x + east * half, y, south * half), place)
    });
    shape.polygon(material, tint, &corners);
}

/// An image with two colors: one at the left and the other at the right.
fn halves(left: [u8; 3], right: [u8; 3]) -> Vec<u8> {
    let pixels = (0..64 * 64).flat_map(|index| {
        let [r, g, b] = if index % 64 < 32 { left } else { right };
        [r, g, b, 255]
    });
    Image { size: Size { width: 64, height: 64 }, pixels: pixels.collect() }.to_png().expect("png")
}

#[test]
fn a_relief_turns_the_light_of_a_flat_piece() {
    // Half looks to the left and half to the right.
    let png = halves([38, 128, 218], [218, 128, 218]);
    let pieces = [("relief", 1.0, [0.5; 3]), ("plain", 1.0, [0.5; 3])];
    let mut models = Model::from_glb(&glb(&pieces, Some(&png))).expect("models");
    let mut textures = Textures::new();
    let id = textures.add_model(models.remove("relief").expect("relief"));
    let light = |turn: f32, sun: Vec3| {
        let copy = Instance::new(id, Vec3::ZERO).scaled(20.0).turned(turn);
        let mut frame = above(vec![Group::new(vec![copy])]);
        let own = scene(&mut frame);
        own.sun = Sun { direction: sun, ambient: BLACK, ground: BLACK, ..own.sun };
        let image = capture(&textures, &frame).expect("capture");
        // The image is repeated twice on each side, so its halves change at the middle.
        [at(&image, 36, 25), at(&image, 44, 25)].map(|[red, _, _]| red)
    };
    let from_left = Vec3::new(-0.7, 0.7, 0.0);
    let [right_half, left_half] = light(0.0, from_left);
    assert!(left_half > right_half + 60, "{left_half} {right_half}");
    let [right_half, left_half] = light(0.0, Vec3::new(0.7, 0.7, 0.0));
    assert!(right_half > left_half + 60, "{left_half} {right_half}");
    // It turns with its copy.
    let [left_half, right_half] = light(std::f32::consts::PI, from_left);
    assert!(right_half > left_half + 60, "{left_half} {right_half}");
    // And what has no sun does not get it from the relief.
    let [first, second] = light(0.0, Vec3::new(-0.99, -0.1, 0.0));
    assert_eq!([first, second], [0, 0]);
}

#[test]
fn a_copy_spins_around_its_front_with_its_light() {
    let mut models = Model::from_glb(&glb(&[("blade", 10.0, [1.0; 3])], None)).expect("models");
    let mut textures = Textures::new();
    let id = textures.add_model(models.remove("blade").expect("blade"));
    let shown = |turn: f32, spin: f32| {
        let copy = Instance::new(id, Vec3::ZERO).turned(turn).spun(spin);
        let mut frame = above(vec![Group::new(vec![copy])]);
        scene(&mut frame).sun.direction = Vec3::new(-0.8, 0.6, 0.0);
        let image = capture(&textures, &frame).expect("capture");
        let is_sky = |x, y| close(at(&image, x, y), [SKY.r, SKY.g, SKY.b]);
        let wide = (0..SIZE.width).filter(|&x| !is_sky(x, 30)).count();
        let high = (0..SIZE.height).filter(|&y| !is_sky(40, y)).count();
        (wide, high, at(&image, 40, 30)[0])
    };
    let (wide, high, light) = shown(0.0, 0.0);
    assert_eq!(wide, high);
    // To its left it looks at the sun, and it is seen narrower. To the right it gets dark.
    let (narrow, same, bright) = shown(0.0, 0.9);
    assert!(narrow + 4 < wide && same == high && bright > light + 20, "{narrow} {same} {bright}");
    let (_, _, dark) = shown(0.0, -0.9);
    assert!(dark + 60 < light, "{dark} {light}");
    // Once turned, it spins around where its front is then.
    let (wide, narrow, _) = shown(std::f32::consts::FRAC_PI_2, 0.9);
    assert!(narrow + 4 < wide, "{narrow} {wide}");
}

#[test]
fn what_shines_can_have_an_image_and_vertices_can_have_stains() {
    let png = halves([255; 3], [0; 3]);
    let glb = glb(&[("screen", 1.0, [0.0; 3]), ("stain", 1.0, [1.0; 3])], Some(&png));
    let mut models = Model::from_glb(&glb).expect("models");
    let mut textures = Textures::new();
    let screen = textures.add_model(models.remove("screen").expect("screen"));
    let copy = Instance::new(screen, Vec3::ZERO).scaled(20.0);
    let image = capture(&textures, &above(vec![Group::new(vec![copy])])).expect("capture");
    let [dark, bright] = [at(&image, 36, 25), at(&image, 44, 25)].map(|[red, _, _]| red);
    assert!(bright > 200 && dark < 40, "{bright} {dark}");

    let stain = textures.add_model(models.remove("stain").expect("stain"));
    let copy = Instance::new(stain, Vec3::ZERO).scaled(20.0);
    let mut frame = above(vec![Group::new(vec![copy])]);
    let own = scene(&mut frame);
    own.sun = Sun { intensity: 0.0, ambient: WHITE, ground: WHITE, ..own.sun };
    let image = capture(&textures, &frame).expect("capture");
    // A quarter of the light, in sRGB.
    let [red, _, _] = at(&image, 44, 25);
    assert!(red.abs_diff(137) < 4, "{red}");
}

#[test]
fn a_shape_made_by_the_game_is_drawn_as_a_model() {
    let pixels = [[255, 90, 0, 255], [0, 255, 0, 255], [40, 0, 255, 255], [255; 4]].concat();
    let png = Image { size: Size { width: 2, height: 2 }, pixels }.to_png().expect("png");
    let bytes = glb(&[("floor", 20.0, GRAY), ("tint_roof", 5.0, GRAY)], Some(&png));
    let red = Color::rgb(200, 60, 40);
    let (mut textures, mut made) = (Textures::new(), Textures::new());
    let mut models = Model::from_glb(&bytes).expect("models");
    let copies = [("floor", 0.0), ("tint_roof", 10.0)].map(|(name, height)| {
        let model = textures.add_model(models.remove(name).expect("a model"));
        Instance::new(model, Vec3::new(0.0, height, 0.0)).tinted(red)
    });
    let mut frame = above(vec![Group::new(copies.to_vec())]);
    // The roof gives shadow to a side.
    scene(&mut frame).sun.direction = Vec3::new(1.0, 1.0, 0.0);
    let expected = capture(&textures, &frame).expect("capture");

    // Only with materials: there are no models at all.
    let mut materials = Material::from_glb(&bytes).expect("materials");
    let [floor, roof] = ["floor", "tint_roof"]
        .map(|name| made.add_material(materials.remove(name).expect("a material")));
    let mut shape = Shape::new();
    square(&mut shape, floor, Color::WHITE, [0.0, 0.0], 20.0);
    square(&mut shape, roof, red, [0.0, 10.0], 5.0);
    scene(&mut frame).groups = vec![Group::with_shape(vec![], shape)];
    let image = capture(&made, &frame).expect("capture");
    let apart = image.pixels.iter().zip(&expected.pixels).map(|(a, b)| a.abs_diff(*b)).max();
    assert!(apart <= Some(1), "{apart:?}");
}

#[test]
fn what_is_painted_lets_see_what_is_below() {
    // The right half of the image is transparent.
    let pixels =
        (0..64 * 64).flat_map(|index| [255, 255, 255, if index % 64 < 32 { 255 } else { 0 }]);
    let image = Image { size: Size { width: 64, height: 64 }, pixels: pixels.collect() };
    let mut materials =
        Material::from_glb(&glb(&[("line", 1.0, [1.0; 3])], Some(&image.to_png().expect("png"))))
            .expect("materials");
    let mut textures = Textures::new();
    let plain = textures.add_material(Material::plain(WHITE));
    let line = textures.add_material(materials.remove("line").expect("line"));
    // 60 meters of black floor, and something painted at its same height.
    let draw = |material: MaterialId, tints: [Color; 2], high: Option<f32>| {
        let mut shape = Shape::new();
        square(&mut shape, plain, BLACK, [0.0, 0.0], 30.0);
        let corners = [[-1.0, -1.0], [-1.0, 1.0], [1.0, 1.0], [1.0, -1.0]].map(|[x, z]| {
            let tint = tints[usize::from(x > 0.0)];
            (Vec3::new(x * 20.0, 0.0, z * 20.0), Vec2::new((x + 1.0) / 2.0, z), tint)
        });
        shape.paint(material, &corners);
        if let Some(high) = high {
            square(&mut shape, plain, Color::rgb(255, 0, 0), [0.0, high], 4.0);
        }
        let mut frame = above(vec![Group::with_shape(vec![], shape)]);
        let own = scene(&mut frame);
        own.sun = Sun { intensity: 0.0, ambient: WHITE, ground: WHITE, ..own.sun };
        let image = capture(&textures, &frame).expect("capture");
        [at(&image, 30, 30), at(&image, 40, 30), at(&image, 50, 30)]
    };
    let [left, _, right] = draw(line, [WHITE; 2], None);
    assert!(left[0] > 200 && right[0] < 20, "{left:?} {right:?}");
    // From nothing to everything, and half of the light in the middle.
    let [left, middle, right] = draw(plain, [WHITE.with_alpha(0), WHITE], None);
    assert!(left[0] < middle[0] && middle[0] < right[0], "{left:?} {middle:?} {right:?}");
    assert!(close(draw(plain, [WHITE.with_alpha(0); 2], None)[1], [0; 3]));
    // It is added before, but what is higher hides it.
    let [_, middle, right] = draw(plain, [WHITE; 2], Some(1.0));
    assert!(middle[0] > 150 && middle[1] < 20 && right[1] > 200, "{middle:?} {right:?}");
}

/// Two triangles of 60 meters, flat, that change from one side to the other.
fn two_sides<T>(corner: impl Fn(Vec3, bool) -> T) -> ([T; 4], [[u32; 3]; 2]) {
    let corners = [[-1.0, -1.0], [-1.0, 1.0], [1.0, 1.0], [1.0, -1.0]];
    let corners = corners.map(|[x, z]| corner(Vec3::new(x, 0.0, z) * 30.0, x > 0.0));
    (corners, [[0, 1, 2], [0, 2, 3]])
}

#[test]
fn the_materials_of_a_ground_mix_and_take_the_light_of_their_slope() {
    let mut textures = Textures::new();
    let [red, blue] = [Color::rgb(200, 0, 0), Color::rgb(0, 0, 200)]
        .map(|color| textures.add_material(Material::plain(color)));
    let soils = [red, blue].map(|material| Soil { material, size: 4.0 });
    let draw = |normal: Vec3, tint: Color| {
        let (corners, triangles) = two_sides(|position, is_right| {
            let parts = if is_right { [0.0, 3.0, 0.0, 0.0] } else { [1.0, 0.0, 0.0, 0.0] };
            GroundCorner { position, normal, parts, tint }
        });
        let mut shape = Shape::new();
        shape.ground(&soils, &corners, triangles);
        let image = capture(&textures, &above(vec![Group::with_shape(vec![], shape)]));
        let image = image.expect("capture");
        [at(&image, 17, 30), at(&image, 40, 30), at(&image, 63, 30)]
    };
    let [left, middle, right] = draw(Vec3::Y, WHITE);
    assert!(left[0] > 150 && left[2] < 90 && right[2] > 150 && right[0] < 90, "{left:?} {right:?}");
    assert!(middle[0] > 90 && middle[2] > 90, "{middle:?}");
    // The sun is above: what looks to a side gets less.
    let [slope, ..] = draw(Vec3::new(1.0, 1.0, 0.0), WHITE);
    assert!(slope[0] + 20 < left[0], "{slope:?} {left:?}");
    let [tinted, ..] = draw(Vec3::Y, Color::rgb(120, 255, 255));
    assert!(tinted[0] + 50 < left[0], "{tinted:?} {left:?}");
}

#[test]
fn the_water_hides_the_floor_where_it_is_deep() {
    let mut textures = Textures::new();
    let floor = textures.add_material(Material::plain(Color::rgb(220, 60, 40)));
    let green = Color::rgb(0, 120, 60);
    let draw = |deep: f32, waves: f32, time: f32| {
        let mut shape = Shape::new();
        square(&mut shape, floor, WHITE, [0.0, -1.0], 30.0);
        let (corners, triangles) =
            two_sides(|place, is_right| (place, if is_right { deep } else { 0.0 }));
        shape.water(&corners, triangles);
        let mut frame = above(vec![Group::with_shape(vec![], shape)]);
        let own = scene(&mut frame);
        // The sun is at a side, to not see it in the water.
        own.sun.direction = Vec3::new(1.0, 1.0, 0.0);
        own.look.water = Water { color: green, clear: 1.0, size: 6.0, waves, time };
        capture(&textures, &frame).expect("capture")
    };
    let image = draw(20.0, 0.0, 0.0);
    let (shore, deep) = (at(&image, 17, 30), at(&image, 62, 30));
    assert!(shore[0] > 120 && deep[0] < 60 && deep[1] > 60, "{shore:?} {deep:?}");
    let dry = at(&draw(0.0, 0.0, 0.0), 62, 30);
    assert!(dry[0] > 120 && dry[1] < 90, "{dry:?}");
    // The waves move, and a mirror does not change.
    assert_ne!(draw(20.0, 1.0, 0.0).pixels, draw(20.0, 1.0, 3.0).pixels);
}

#[test]
fn a_lamp_on_a_hill_lights_the_hill_and_not_what_is_below() {
    let mut textures = Textures::new();
    let gray = textures.add_material(Material::plain(Color::rgb(200, 200, 200)));
    let draw = |floor: f32, lamp: f32| {
        let mut shape = Shape::new();
        square(&mut shape, gray, WHITE, [0.0, floor], 30.0);
        let mut frame = above(vec![Group::with_shape(vec![], shape)]);
        let own = scene(&mut frame);
        own.sun.intensity = 0.0;
        let position = Vec3::Y * lamp;
        own.lamps = vec![Lamp { position, reach: 20.0, color: WHITE, walls: None, turn: 0.0 }];
        at(&capture(&textures, &frame).expect("capture"), 40, 30)[0]
    };
    let flat = draw(0.0, 0.0);
    assert!(flat > 120, "{flat}");
    assert!(draw(25.0, 25.0) > 120 && draw(-30.0, -30.0) > 120);
    let (below, near) = (draw(25.0, 0.0), draw(0.0, 0.2));
    assert!(below < 10 && flat.abs_diff(near) < 4, "{below} {near} {flat}");
}

#[test]
fn a_group_can_have_copies_and_a_shape() {
    let (mut textures, copies, _) = floor_and("tint_wall");
    let blue = textures.add_material(Material::plain(Color::rgb(0, 0, 200)));
    let mut shape = Shape::new();
    square(&mut shape, blue, Color::WHITE, [0.0, 2.0], 6.0);
    let both = Group::with_shape(copies.instances().to_vec(), shape);
    let empty = Group::new(vec![]);
    let image = capture(&textures, &above(vec![empty, both])).expect("capture");
    let alone = capture(&textures, &above(vec![copies])).expect("capture");
    let [r, _, b] = at(&image, 40, 30);
    assert!(b > 180 && r < 80, "{:?}", at(&image, 40, 30));
    assert_eq!(at(&image, 30, 30), at(&alone, 30, 30));
}

#[test]
fn from_far_away_the_simple_model_is_used() {
    let bytes = glb(&[("near", 10.0, [1.0, 0.0, 0.0]), ("simple", 10.0, [0.0, 0.0, 1.0])], None);
    let mut models = Model::from_glb(&bytes).expect("models");
    let (near, simple) =
        (models.remove("near").expect("near"), models.remove("simple").expect("far"));
    for (distance, is_simple) in [(300.0, false), (50.0, true)] {
        let mut textures = Textures::new();
        let model = textures.add_model(near.clone().with_far(simple.clone(), distance));
        let copy = Instance::new(model, Vec3::ZERO);
        let mut frame = above(vec![Group::new(vec![copy])]);
        let still = capture(&textures, &frame).expect("capture");
        assert_eq!(at(&still, 40, 30)[2] > 128, is_simple);
        scene(&mut frame).groups = vec![];
        scene(&mut frame).moving = vec![copy];
        assert_eq!(capture(&textures, &frame).expect("capture"), still);
    }
}

#[test]
fn a_game_can_ask_for_less_work() {
    let (textures, floor, wall) = floor_and("wall");
    let wall = Group::new(vec![Instance::new(wall, Vec3::new(0.0, 20.0, 0.0))]);
    let mut frame = above(vec![floor, wall]);
    scene(&mut frame).sun.direction = Vec3::new(1.0, 1.0, 0.0);
    let best = capture(&textures, &frame).expect("capture");
    let mut with = |quality| {
        scene(&mut frame).quality = quality;
        capture(&textures, &frame).expect("capture")
    };
    let darkest = |image: &Image| image.pixels.chunks(4).map(|pixel| pixel[0]).min();
    assert_eq!(darkest(&best), Some(0), "there is no shadow");
    let sunny = with(Quality { shadows: 0, ..Quality::default() });
    // The darkest is the background, at the sides of the floor.
    let dark = darkest(&sunny);
    assert!(dark >= Some(SKY.r - 2), "without shadows there is still one: {dark:?}");
    for quality in [
        Quality { smooth: false, ..Quality::default() },
        Quality { shadows: 1024, ..Quality::default() },
        Quality { scale: 0.5, ..Quality::default() },
        Quality { smooth: false, shadows: 512, scale: 0.7, detail: 0.5 },
    ] {
        let image = with(quality);
        assert_eq!(image.size, best.size);
        // Only the edges change.
        let pairs = image.pixels.chunks(4).zip(best.pixels.chunks(4));
        let other = pairs.filter(|(a, b)| a[0].abs_diff(b[0]) > 12).count();
        assert!(other * 10 < best.pixels.len() / 4, "{quality:?}: {other}");
    }
}

#[test]
fn sprites_are_drawn_over_the_scene_with_their_exact_colors() {
    let mut textures = Textures::new();
    let green = [10, 200, 30, 255];
    let square = Image { size: Size { width: 8, height: 8 }, pixels: green.repeat(64) };
    let square = textures.add(square);
    let mut models = Model::from_glb(&glb(&[("floor", 40.0, GRAY)], None)).expect("models");
    let floor = textures.add_model(models.remove("floor").expect("a model"));
    let frame = Frame {
        sprites: vec![Sprite::new(square, Vec2::new(-20.0, 0.0))],
        unlit: vec![Sprite::new(square, Vec2::new(20.0, 0.0))],
        ..above(vec![Group::new(vec![Instance::new(floor, Vec3::ZERO)])])
    };
    let image = capture(&textures, &frame).expect("capture");
    assert_eq!(at(&image, 20, 30), green[..3]);
    assert_eq!(at(&image, 60, 30), green[..3]);
    assert!(at(&image, 40, 30)[0] > 180);
}

#[test]
fn what_is_far_fades_into_the_background() {
    let mut textures = Textures::new();
    let mut models = Model::from_glb(&glb(&[("floor", 10.0, GRAY)], None)).expect("models");
    let floor = textures.add_model(models.remove("floor").expect("a model"));
    let mut frame = above(vec![Group::new(vec![Instance::new(floor, Vec3::ZERO)])]);
    scene(&mut frame).view_distance = 101.0;
    let image = capture(&textures, &frame).expect("capture");
    assert!(close(at(&image, 40, 30), [SKY.r, SKY.g, SKY.b]), "{:?}", at(&image, 40, 30));
}

/// A gray floor of 80 meters, and something else of 10 meters, seen from above.
fn floor_and(name: &str) -> (Textures, Group, palamedes_render::ModelId) {
    let mut textures = Textures::new();
    let bytes = glb(&[("floor", 40.0, GRAY), (name, 5.0, GRAY)], None);
    let mut models = Model::from_glb(&bytes).expect("models");
    let [floor, other] =
        ["floor", name].map(|name| textures.add_model(models.remove(name).expect("a model")));
    (textures, Group::new(vec![Instance::new(floor, Vec3::ZERO)]), other)
}

/// Without sun, only what each test adds is seen.
fn at_night(groups: Vec<Group>) -> Frame {
    let mut frame = above(groups);
    scene(&mut frame).sun.intensity = 0.0;
    frame.clear_color = BLACK;
    frame
}

#[test]
fn a_corner_gets_less_light_from_around() {
    let (textures, floor, roof) = floor_and("roof");
    let roof = Group::new(vec![Instance::new(roof, Vec3::new(0.0, 2.0, 0.0))]);
    let mut frame = at_night(vec![floor, roof]);
    scene(&mut frame).sun.ambient = Color::rgb(200, 200, 200);
    // The roof ends 4 pixels from the middle.
    let (beside, away) = ((46, 30), (62, 30));
    let open = capture(&textures, &frame).expect("capture");
    assert_eq!(at(&open, beside.0, beside.1), at(&open, away.0, away.1));
    scene(&mut frame).look.corners = Some(Corners { strength: 1.0, reach: 6.0 });
    let shaded = capture(&textures, &frame).expect("capture");
    let (beside, away) = (at(&shaded, beside.0, beside.1), at(&shaded, away.0, away.1));
    assert!(beside[0] + 5 < away[0], "{beside:?} {away:?}");
    assert!(close(away, at(&open, 62, 30)), "{away:?}");
}

#[test]
fn clouds_cover_part_of_the_sun_and_move() {
    let (textures, floor, _) = floor_and("other");
    let mut frame = above(vec![floor]);
    let clear = capture(&textures, &frame).expect("capture");
    let mut below = |cover, shade, offset| {
        let offset = Vec2::new(offset, 0.0);
        scene(&mut frame).look.clouds = Some(Clouds { cover, shade, size: 20.0, offset });
        capture(&textures, &frame).expect("capture")
    };
    assert_eq!(below(0.5, 0.0, 0.0), clear);
    let some = below(0.5, 1.0, 0.0);
    let floor = |image: &Image| {
        let places = (12..48).flat_map(|y| (12..68).map(move |x| (x, y)));
        places.map(|(x, y)| at(image, x, y)[0]).collect::<Vec<_>>()
    };
    let (low, high) = (floor(&some).into_iter().min(), floor(&some).into_iter().max());
    assert!(low < Some(80) && high > Some(180), "{low:?} {high:?}");
    assert_ne!(below(0.5, 1.0, 10.0), some);
}

#[test]
fn haze_stays_near_the_floor() {
    let (textures, floor, roof) = floor_and("roof");
    let roof = Group::new(vec![Instance::new(roof, Vec3::new(0.0, 60.0, 0.0))]);
    let mut frame = at_night(vec![floor, roof]);
    let color = Color::rgb(200, 100, 50);
    scene(&mut frame).look.haze = Some(Haze { color, distance: 0.5, height: 5.0 });
    let image = capture(&textures, &frame).expect("capture");
    let (high, low) = (at(&image, 40, 30), at(&image, 66, 30));
    assert!(close(low, [200, 100, 50]), "{low:?}");
    assert!(high[0] < 30, "{high:?}");
}

#[test]
fn a_lamp_lights_the_floor_until_its_walls() {
    let (textures, floor, _) = floor_and("other");
    let mut frame = at_night(vec![floor]);
    let dark = capture(&textures, &frame).expect("capture");
    assert_eq!(at(&dark, 40, 30), [0; 3]);
    let lamp = Lamp { position: Vec3::ZERO, reach: 30.0, color: WHITE, walls: None, turn: 0.0 };
    scene(&mut frame).lamps = vec![lamp];
    let image = capture(&textures, &frame).expect("capture");
    // To each side, 10 meters are 8 pixels.
    let around =
        |image: &Image| [(32, 30), (48, 30), (40, 22), (40, 38)].map(|(x, y)| at(image, x, y)[0]);
    assert!(around(&image).iter().all(|value| *value > 80), "{:?}", around(&image));
    assert!(at(&image, 40, 30)[0] > around(&image)[0]);
    assert!(at(&image, 70, 30)[0] < 10);

    // To -X, -Z, +X and +Z. Up on the screen is -Z.
    let far = 1000.0;
    for (wall, walls) in
        [[5.0, far, far, far], [far, far, 5.0, far], [far, 5.0, far, far], [far, far, far, 5.0]]
            .into_iter()
            .enumerate()
    {
        scene(&mut frame).lamps = vec![Lamp { walls: Some(walls), ..lamp }];
        let image = capture(&textures, &frame).expect("capture");
        for (side, value) in around(&image).into_iter().enumerate() {
            assert_eq!(value > 80, side != wall, "wall {wall}, side {side}: {value}");
        }
        // A quarter to the left: -X goes to +Z, and -Z to -X.
        let turn = std::f32::consts::FRAC_PI_2;
        scene(&mut frame).lamps = vec![Lamp { walls: Some(walls), turn, ..lamp }];
        let image = capture(&textures, &frame).expect("capture");
        // In `around`: -X, +X, -Z and +Z.
        let turned = [3, 2, 0, 1][wall];
        for (side, value) in around(&image).into_iter().enumerate() {
            assert_eq!(value > 80, side != turned, "wall {wall}, side {side}: {value}");
        }
    }
}

#[test]
fn what_shines_can_be_turned_off_and_spills_around() {
    let (textures, floor, lamp) = floor_and("lamp");
    let high = Instance::new(lamp, Vec3::new(0.0, 1.0, 0.0));
    let mut frame = at_night(vec![floor.clone(), Group::new(vec![high.lit(0.0)])]);
    let off = capture(&textures, &frame).expect("capture");
    assert_eq!(at(&off, 40, 30), [0; 3]);
    scene(&mut frame).groups = vec![floor.clone(), Group::new(vec![high])];
    let on = capture(&textures, &frame).expect("capture");
    assert_eq!((at(&on, 40, 30), at(&on, 47, 30)), ([255; 3], [0; 3]));
    scene(&mut frame).look.glow = 1.0;
    let glowing = capture(&textures, &frame).expect("capture");
    assert!(at(&glowing, 45, 30)[0] > 10, "{:?}", at(&glowing, 45, 30));

    // The background is bright, but it does not shine.
    scene(&mut frame).groups = vec![floor];
    frame.clear_color = WHITE;
    let plain = capture(&textures, &frame).expect("capture");
    scene(&mut frame).look.glow = 0.0;
    assert_eq!(capture(&textures, &frame).expect("capture"), plain);
}

#[test]
fn a_puff_lets_see_what_is_behind_and_hides_behind_what_is_solid() {
    let (textures, floor, roof) = floor_and("roof");
    let mut frame = above(vec![floor.clone()]);
    scene(&mut frame).sun.ambient = WHITE;
    let clear = capture(&textures, &frame).expect("capture");
    let red = Color::rgb(255, 0, 0);
    let puff =
        |high, color| Puff { position: Vec3::Y * high, size: 30.0, color, lit: 0.0, shape: 3.0 };
    let mut with = |groups: Vec<Group>, puffs: Vec<Puff>| {
        scene(&mut frame).groups = groups;
        scene(&mut frame).puffs = puffs;
        capture(&textures, &frame).expect("capture")
    };
    let green = |image: &Image| at(image, 40, 30)[1];
    let thick = with(vec![floor.clone()], vec![puff(5.0, red)]);
    let thin = with(vec![floor.clone()], vec![puff(5.0, red.with_alpha(100))]);
    assert!(green(&thick) < 90, "{}", green(&thick));
    assert!(green(&thick) + 30 < green(&thin) && green(&thin) + 15 < green(&clear));
    // Its border is soft, and its corners are nothing.
    assert_eq!(at(&thick, 29, 19), at(&clear, 29, 19));
    // Something solid over it.
    let high = Group::new(vec![Instance::new(roof, Vec3::Y * 30.0)]);
    let covered = with(vec![floor.clone(), high], vec![puff(5.0, red)]);
    assert!(close(at(&covered, 40, 30), at(&clear, 40, 30)), "{:?}", at(&covered, 40, 30));
    // The highest one is seen, no matter which one came first.
    let blue = Color::rgb(0, 0, 255);
    let first = with(vec![floor.clone()], vec![puff(5.0, red), puff(9.0, blue)]);
    assert_eq!(with(vec![floor], vec![puff(9.0, blue), puff(5.0, red)]), first);
    let [r, _, b] = at(&first, 40, 30);
    assert!(b > r + 40, "{r} {b}");
}

#[test]
fn fire_shines_at_night_and_smoke_covers_it() {
    let (textures, floor, _) = floor_and("other");
    let mut frame = at_night(vec![floor]);
    let fire = Puff {
        position: Vec3::Y * 2.0,
        size: 24.0,
        color: Color::rgb(255, 120, 30),
        lit: 1.0,
        shape: 0.0,
    };
    let smoke = Puff { position: Vec3::Y * 12.0, size: 40.0, lit: 0.0, ..fire };
    let mut with = |puffs: Vec<Puff>, glow| {
        scene(&mut frame).puffs = puffs;
        scene(&mut frame).look.glow = glow;
        capture(&textures, &frame).expect("capture")
    };
    assert_eq!(at(&with(vec![smoke], 1.0), 40, 30), [0; 3]);
    let plain = with(vec![fire], 0.0);
    let [r, g, b] = at(&plain, 40, 30);
    assert!(r > 180 && g < r && b < g, "{r} {g} {b}");
    // Out of it there is nothing, until it spills.
    let places = || (0..SIZE.height).flat_map(|y| (0..SIZE.width).map(move |x| (x, y)));
    let out: Vec<_> = places().filter(|&(x, y)| at(&plain, x, y) == [0; 3]).collect();
    let spilled =
        |image: &Image| -> u32 { out.iter().map(|&(x, y)| u32::from(at(image, x, y)[0])).sum() };
    let glowing = spilled(&with(vec![fire], 1.0));
    assert!(glowing > 500, "{glowing}");
    let covered = with(vec![fire, smoke], 1.0);
    assert!(spilled(&covered) < glowing / 2, "{} {glowing}", spilled(&covered));
    assert!(at(&covered, 40, 30)[0] + 40 < r, "{:?}", at(&covered, 40, 30));
}

#[test]
fn the_look_changes_the_light_and_its_colors() {
    let (textures, floor, _) = floor_and("other");
    let mut frame = above(vec![floor]);
    scene(&mut frame).sun.color = Color::rgb(255, 160, 90);
    let plain = capture(&textures, &frame).expect("capture");
    let mut with = |look: Look| {
        scene(&mut frame).look = look;
        capture(&textures, &frame).expect("capture")
    };
    let darker = with(Look { exposure: 0.5, ..Look::default() });
    assert!(at(&darker, 40, 30)[0] + 30 < at(&plain, 40, 30)[0]);
    let [r, g, b] = at(&with(Look { saturation: 0.0, ..Look::default() }), 40, 30);
    assert!(r.abs_diff(g) <= 1 && g.abs_diff(b) <= 1, "{r} {g} {b}");
    let round = with(Look { vignette: 0.8, ..Look::default() });
    assert!(close(at(&round, 40, 30), at(&plain, 40, 30)));
    assert!(at(&round, 1, 1)[0] + 10 < at(&plain, 1, 1)[0]);
}

#[test]
fn wrong_models_and_frames_are_errors() {
    let model = |bytes: &[u8]| Model::from_glb(bytes);
    assert!(matches!(model(b"not a model"), Err(RenderError::Model(_))));
    let good = glb(&[("floor", 1.0, GRAY)], None);
    assert!(matches!(model(&good[..good.len() - 20]), Err(RenderError::Model(_))));
    let twice = glb(&[("floor", 1.0, GRAY), ("floor", 1.0, GRAY)], None);
    assert!(model(&twice).expect_err("same name").to_string().contains("`floor`"));

    // Three pixels wide: the smaller versions of the image cannot be made.
    let odd = Image { size: Size { width: 3, height: 3 }, pixels: vec![255; 36] };
    let odd = glb(&[("floor", 1.0, GRAY)], Some(&odd.to_png().expect("png")));
    let mut textures = Textures::new();
    let floor = textures.add_model(model(&odd).expect("models").remove("floor").expect("a model"));
    let frame = above(vec![Group::new(vec![Instance::new(floor, Vec3::ZERO)])]);
    let result = capture(&textures, &frame);
    assert!(matches!(result, Err(RenderError::InvalidModelImage { width: 3, height: 3, .. })));
    assert!(matches!(capture(&Textures::new(), &frame), Err(RenderError::SceneWithoutModels)));

    let mut one = Textures::new();
    one.add_model(model(&good).expect("models").remove("floor").expect("a model"));
    let mut two = one.clone();
    let second = two.add_model(model(&good).expect("models").remove("floor").expect("a model"));
    let copy = Instance::new(second, Vec3::ZERO);
    let unknown = above(vec![Group::new(vec![copy])]);
    let expected =
        |result| matches!(result, Err(RenderError::UnknownModel { index: 1, loaded: 1 }));
    assert!(expected(capture(&one, &unknown)));
    let mut moving = above(vec![]);
    scene(&mut moving).moving = vec![copy];
    assert!(expected(capture(&one, &moving)));

    let mut shape = Shape::new();
    let mut materials = Textures::new();
    materials.add_material(Material::plain(WHITE));
    let other = materials.add_material(Material::plain(WHITE));
    square(&mut shape, other, WHITE, [0.0, 0.0], 1.0);
    let result = capture(&one, &above(vec![Group::with_shape(vec![], shape)]));
    assert!(matches!(result, Err(RenderError::UnknownMaterial { index: 1, loaded: 0 })));
    assert!(matches!(Material::from_glb(b"not a model"), Err(RenderError::Model(_))));
    assert!(Material::from_glb(&twice).expect_err("same name").to_string().contains("`floor`"));

    let light =
        Light { position: Vec2::ZERO, height: 1.0, radius: 1.0, color: WHITE, intensity: 1.0 };
    let lit = Frame { lighting: Some(Lighting::new(BLACK, vec![light])), ..above(vec![]) };
    assert!(matches!(capture(&one, &lit), Err(RenderError::LightingOverScene)));
}
