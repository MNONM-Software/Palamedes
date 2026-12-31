#![cfg(not(target_arch = "wasm32"))]

use std::sync::{Mutex, PoisonError};

use palamedes_render::{
    Camera, Color, Frame, Image, Light, Lighting, RenderError, Size, Sprite, Textures, Vec2,
};

const WHITE: Color = Color::rgb(255, 255, 255);
const BLACK: Color = Color::rgb(0, 0, 0);
const GRAY: Color = Color::rgb(100, 100, 100);
/// Zoom 2 in a window of 80x48: 40x24 of the world.
const CAMERA: Camera = Camera { center: Vec2::ZERO, min_visible_height: 24 };
const SIZE: Size = Size { width: 80, height: 48 };
const LIGHT: Light =
    Light { position: Vec2::ZERO, height: 4.0, radius: 8.0, color: WHITE, intensity: 1.0 };

/// One at a time: see `capture.rs`.
fn capture(textures: &Textures, frame: &Frame, size: Size) -> Result<Image, RenderError> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    pollster::block_on(palamedes_render::capture(textures, frame, size))
}

/// A gray floor.
fn lit(ambient: Color, lights: &[Light]) -> Frame {
    let lighting = Some(Lighting::new(ambient, lights.to_vec()));
    Frame { lighting, ..Frame::new(GRAY, CAMERA, vec![]) }
}

fn draw(frame: &Frame) -> Image {
    capture(&Textures::new(), frame, SIZE).expect("capture")
}

/// The color at a place of the world, with `CAMERA`.
fn at(image: &Image, x: f32, y: f32) -> [u8; 3] {
    let point = CAMERA.to_screen(Vec2::new(x, y), image.size).floor().as_ivec2();
    let index = (point.y * image.size.width as i32 + point.x) as usize;
    let [r, g, b, _] = image.pixels.as_chunks::<4>().0[index];
    [r, g, b]
}

fn close(value: u8, expected: u8) -> bool {
    value.abs_diff(expected) <= 2
}

fn solid(side: u32, pixel: [u8; 4]) -> Image {
    Image { size: Size { width: side, height: side }, pixels: pixel.repeat((side * side) as usize) }
}

#[test]
fn white_light_everywhere_changes_nothing() {
    let mut textures = Textures::new();
    let texture = textures.add(solid(5, [200, 90, 30, 255]));
    let sprites = vec![Sprite::new(texture, Vec2::new(3.3, 1.7)).rotated(0.6)];
    let plain = Frame::new(GRAY, CAMERA, sprites);
    let lighting = Some(Lighting::new(WHITE, vec![]));
    let lit = Frame { lighting, ..plain.clone() };
    // Odd sizes too: the light must match the scene pixel by pixel.
    for (width, height) in [(80, 48), (81, 53), (37, 29)] {
        let size = Size { width, height };
        let [plain, lit] = [&plain, &lit].map(|f| capture(&textures, f, size).expect("capture"));
        let far = plain.pixels.iter().zip(&lit.pixels).filter(|(a, b)| a.abs_diff(**b) > 1).count();
        assert_eq!(far, 0, "{size:?}");
    }
}

#[test]
fn a_light_shines_inside_of_its_radius() {
    let image = draw(&lit(BLACK, &[LIGHT]));
    assert!(close(at(&image, 0.5, 0.5)[0], 100), "{:?}", at(&image, 0.5, 0.5));
    let halfway = at(&image, 4.5, 0.5)[0];
    assert!((40..70).contains(&halfway), "{halfway}");
    assert_eq!(at(&image, 8.5, 0.5), [0; 3]);
    assert_eq!(at(&image, 7.5, 7.5), [0; 3]);
}

#[test]
fn it_is_where_it_should_be_and_has_its_color() {
    let position = Vec2::new(10.0, 5.0);
    let image = draw(&lit(BLACK, &[Light { position, color: Color::rgb(255, 0, 0), ..LIGHT }]));
    let [r, g, b] = at(&image, 10.5, 5.5);
    assert!(close(r, 100) && g == 0 && b == 0, "{r} {g} {b}");
    for (x, y) in [(-10.0, 5.0), (10.0, -5.0), (-10.0, -5.0)] {
        assert_eq!(at(&image, x, y), [0; 3]);
    }
}

#[test]
fn lights_add_up_and_stop_at_twice_the_color() {
    let dim = Light { intensity: 0.4, ..LIGHT };
    let ambient = Color::rgb(51, 51, 51);
    assert!(close(at(&draw(&lit(ambient, &[dim])), 0.5, 0.5)[0], 60));
    assert!(close(at(&draw(&lit(ambient, &[dim, dim])), 0.5, 0.5)[0], 100));
    assert!(close(at(&draw(&lit(ambient, &[LIGHT; 300])), 0.5, 0.5)[0], 200));
}

#[test]
fn a_light_without_size_or_strength_draws_nothing() {
    let values = [0.0, -3.0, f32::NAN];
    let lights: Vec<Light> = values
        .iter()
        .flat_map(|&v| [Light { radius: v, ..LIGHT }, Light { intensity: v, ..LIGHT }])
        .collect();
    let image = draw(&lit(BLACK, &lights));
    assert!(image.pixels.as_chunks::<4>().0.iter().all(|pixel| *pixel == [0, 0, 0, 255]));
}

#[test]
fn the_light_has_pixels_as_large_as_the_art() {
    // Also with the camera between two pixels of the art.
    for center in [Vec2::ZERO, Vec2::new(0.5, 0.0)] {
        let mut frame = lit(BLACK, &[LIGHT]);
        frame.camera.center = center;
        let image = draw(&frame);
        let start = (center.x * 2.0) as usize;
        for row in image.pixels.as_chunks::<4>().0.chunks(SIZE.width as usize) {
            assert!(row[start..].as_chunks::<2>().0.iter().all(|[a, b]| a == b), "{center}");
        }
    }
}

#[test]
fn unlit_sprites_keep_their_colors_and_go_on_top() {
    let mut textures = Textures::new();
    let wall = textures.add(solid(6, [200, 200, 200, 255]));
    let flame = textures.add(solid(2, [250, 120, 10, 255]));
    let frame = Frame {
        sprites: vec![Sprite::new(wall, Vec2::ZERO)],
        unlit: vec![Sprite::new(flame, Vec2::ZERO)],
        ..lit(BLACK, &[])
    };
    let image = capture(&textures, &frame, SIZE).expect("capture");
    assert_eq!((at(&image, 0.5, 0.5), at(&image, 2.5, 0.5)), ([250, 120, 10], [0; 3]));
    // Without lights it is only the order.
    let image = capture(&textures, &Frame { lighting: None, ..frame }, SIZE).expect("capture");
    assert_eq!((at(&image, 0.5, 0.5), at(&image, 2.5, 0.5)), ([250, 120, 10], [200; 3]));
}

#[test]
fn a_tilted_pixel_shines_more_when_it_faces_the_light() {
    let mut textures = Textures::new();
    // Halfway between right and the viewer.
    let tilted = solid(2, [218, 128, 218, 255]);
    let texture = textures.add_with_relief(solid(2, [100, 100, 100, 255]), tilted);
    let quarter = std::f32::consts::FRAC_PI_2;
    // Each turn makes it face one side: right, up, left and down.
    for (turns, side) in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y].into_iter().enumerate() {
        let sprite = Sprite::new(texture, Vec2::ZERO).rotated(turns as f32 * quarter);
        let brightness = |position: Vec2| {
            let light = Light { position, radius: 20.0, ..LIGHT };
            let frame = Frame { sprites: vec![sprite], ..lit(BLACK, &[light]) };
            at(&capture(&textures, &frame, SIZE).expect("capture"), 0.5, 0.5)[0]
        };
        let (facing, behind) = (brightness(side * 5.0), brightness(side * -5.0));
        let beside = brightness(side.perp() * 5.0);
        assert!(facing > beside + 20 && beside > behind + 20, "{side}: {facing} {beside} {behind}");
    }
}

#[test]
fn an_image_looks_the_same_in_any_layer() {
    // Its pixels are all different, and so is where they face.
    let picture = |step: u8| Image {
        size: Size { width: 3, height: 2 },
        pixels: (1..7).flat_map(|i| [i * step, 250 - i * step, i * 20, 255]).collect(),
    };
    let draw = |fillers: usize, lighting: Option<Lighting>| {
        let mut textures = Textures::new();
        // Larger than the picture, so they go first and leave it alone in the last layer.
        for _ in 0..fillers {
            textures.add(solid(2048, [255, 0, 0, 255]));
        }
        let texture = textures.add_with_relief(picture(30), picture(17));
        let place = Vec2::new(-2.0, 0.0);
        let sprites = vec![
            Sprite::new(texture, place).rotated(0.4),
            Sprite::new(texture, -place).sized(Vec2::new(6.0, 5.0)),
        ];
        let frame = Frame { lighting, ..Frame::new(GRAY, CAMERA, sprites) };
        capture(&textures, &frame, SIZE).expect("capture")
    };
    let light = || Some(Lighting::new(GRAY, vec![LIGHT]));
    assert_ne!(draw(0, None).pixels, draw(0, light()).pixels);
    // Two layers, and five and one more, that the web takes for a cube.
    for fillers in [1, 5] {
        assert_eq!(draw(fillers, None), draw(0, None), "{fillers} without lights");
        assert_eq!(draw(fillers, light()), draw(0, light()), "{fillers} with lights");
    }
}

#[test]
fn a_relief_of_another_size_is_an_error() {
    let mut textures = Textures::new();
    textures.add_with_relief(solid(4, [255; 4]), solid(3, [255; 4]));
    let error = capture(&textures, &lit(BLACK, &[]), SIZE).expect_err("sizes differ");
    assert!(matches!(error, RenderError::InvalidRelief { .. }));
    assert!(error.to_string().contains("4x4") && error.to_string().contains("3x3"), "{error}");
}

/// A white square of 5 over a dark floor, with all of the light.
fn shining(bloom: f32, vignette: f32) -> Image {
    let mut textures = Textures::new();
    let texture = textures.add(solid(5, [255; 4]));
    let lighting = Some(Lighting { bloom, vignette, ..Lighting::new(WHITE, vec![]) });
    let sprites = vec![Sprite::new(texture, Vec2::new(0.5, 0.5))];
    let frame = Frame { lighting, ..Frame::new(Color::rgb(20, 20, 20), CAMERA, sprites) };
    capture(&textures, &frame, SIZE).expect("capture")
}

#[test]
fn bloom_spills_what_is_bright_around_it() {
    let image = shining(1.0, 0.0);
    let [near, middle, far] = [4.5, 9.5, 19.5].map(|x| at(&image, x, 0.5)[0]);
    assert!(near > 40 && near > middle && middle > 22, "{near} {middle}");
    assert!(close(far, 20), "{far}");
    // The same to every side.
    for (x, y) in [(-3.5, 0.5), (0.5, 4.5), (0.5, -3.5)] {
        assert!(at(&image, x, y)[0].abs_diff(near) <= 12, "{x} {y}");
    }
}

#[test]
fn what_is_not_bright_has_no_bloom() {
    let lighting = Some(Lighting { bloom: 1.0, ..Lighting::new(WHITE, vec![]) });
    let image = draw(&Frame { lighting, ..Frame::new(GRAY, CAMERA, vec![]) });
    assert!(close(at(&image, 0.5, 0.5)[0], 100));
}

#[test]
fn the_vignette_darkens_the_corners_and_not_the_middle() {
    let vignette = |vignette| {
        let lighting = Some(Lighting { vignette, ..Lighting::new(WHITE, vec![]) });
        let image = draw(&Frame { lighting, ..Frame::new(GRAY, CAMERA, vec![]) });
        [(0.5, 0.5), (19.5, 11.5), (-19.5, -11.5)].map(|(x, y)| at(&image, x, y)[0])
    };
    let [middle, right, left] = vignette(1.0);
    assert!(close(middle, 100) && right < 10 && left < 10, "{middle} {right} {left}");
    let [_, half, _] = vignette(0.5);
    assert!((45..60).contains(&half), "{half}");
    // Not a number: as if it was not there.
    assert_eq!(vignette(f32::NAN).map(|value| close(value, 100)), [true; 3]);
}

#[test]
fn what_has_no_light_has_no_vignette_either() {
    let mut textures = Textures::new();
    let texture = textures.add(solid(2, [200, 200, 200, 255]));
    let lighting = Some(Lighting { bloom: 1.0, vignette: 1.0, ..Lighting::new(WHITE, vec![]) });
    let unlit = vec![Sprite::new(texture, Vec2::new(19.0, 11.0))];
    let frame = Frame { lighting, unlit, ..Frame::new(GRAY, CAMERA, vec![]) };
    let image = capture(&textures, &frame, SIZE).expect("capture");
    assert_eq!(at(&image, 19.5, 11.5), [200; 3]);
}
