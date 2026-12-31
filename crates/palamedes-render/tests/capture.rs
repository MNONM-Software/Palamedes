#![cfg(not(target_arch = "wasm32"))]

use std::sync::{Mutex, PoisonError};

use palamedes_render::{
    Camera, Color, Frame, Image, RenderError, Size, Sprite, TextureId, Textures, Vec2,
};

const BACKGROUND: Color = Color::rgb(38, 70, 83);
const CAMERA: Camera = Camera { center: Vec2::ZERO, min_visible_height: 8 };
const FRAME: Frame = Frame::new(BACKGROUND, CAMERA, vec![]);

/// One at a time: the Vulkan loader of the system may crash when several threads open and close it at
/// once, and tests run in parallel.
fn capture(textures: &Textures, frame: &Frame, size: Size) -> Result<Image, RenderError> {
    static TURN: Mutex<()> = Mutex::new(());
    // A test that failed does not make the others fail.
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    pollster::block_on(palamedes_render::capture(textures, frame, size))
}

#[test]
fn capture_has_the_exact_color_in_every_pixel() {
    // 33 pixels wide: rows need padding on the GPU, and it must not leak into the image.
    let size = Size { width: 33, height: 17 };
    let image = capture(&Textures::new(), &FRAME, size).expect("capture");
    assert_eq!(image.size, size);
    assert_eq!(image.pixels.len(), 33 * 17 * 4);
    assert!(image.pixels.as_chunks::<4>().0.iter().all(|pixel| *pixel == [38, 70, 83, 255]));
}

#[test]
fn png_keeps_size_and_pixels() {
    let size = Size { width: 5, height: 3 };
    let image = capture(&Textures::new(), &FRAME, size).expect("capture");
    let bytes = image.to_png().expect("encode");
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().expect("decode");
    let mut pixels = vec![0; reader.output_buffer_size().expect("size")];
    let info = reader.next_frame(&mut pixels).expect("frame");
    assert_eq!((info.width, info.height), (5, 3));
    assert_eq!(pixels, image.pixels);
}

#[test]
fn empty_capture_is_an_error() {
    let result = capture(&Textures::new(), &FRAME, Size { width: 0, height: 10 });
    assert!(matches!(result, Err(RenderError::InvalidSize { width: 0, height: 10, .. })));
}

/// 4x2 pixels, all different, with one transparent. Detects flips, swaps and mixed neighbors.
fn small_image() -> Image {
    let mut pixels: Vec<u8> = (0..8).flat_map(|i| [i * 30, 255 - i * 30, i * 10, 255]).collect();
    pixels[4..8].fill(0);
    Image { size: Size { width: 4, height: 2 }, pixels }
}

fn draw(positions: &[Vec2], camera: Camera, size: Size) -> Image {
    let mut textures = Textures::new();
    let texture = textures.add(small_image());
    let sprites = positions.iter().map(|&position| Sprite::new(texture, position)).collect();
    let frame = Frame::new(BACKGROUND, camera, sprites);
    capture(&textures, &frame, size).expect("capture")
}

/// What `small_image` must look like with its top left corner at `left`, `top` of the screen.
fn expected(size: Size, zoom: i64, left: i64, top: i64) -> Image {
    let image = small_image();
    let mut pixels = Vec::new();
    for y in 0..i64::from(size.height) {
        for x in 0..i64::from(size.width) {
            let (u, v) = ((x - left).div_euclid(zoom), (y - top).div_euclid(zoom));
            let texel = if (0..4).contains(&u) && (0..2).contains(&v) {
                image.pixels.as_chunks::<4>().0[(v * 4 + u) as usize]
            } else {
                [0; 4]
            };
            pixels.extend(if texel[3] == 0 { [38, 70, 83, 255] } else { texel });
        }
    }
    Image { size, pixels }
}

#[test]
fn sprite_is_sharp_and_upright_at_a_whole_zoom() {
    let size = Size { width: 40, height: 24 };
    // Zoom 3: the sprite covers 12x6 pixels around the center.
    assert_eq!(draw(&[Vec2::ZERO], CAMERA, size), expected(size, 3, 14, 9));
}

#[test]
fn sprite_stays_sharp_in_windows_with_odd_sizes() {
    for (width, height) in [(41, 25), (37, 29), (53, 31)] {
        let size = Size { width, height };
        // Rows count from the top, and the center goes to the lower whole pixel.
        let (left, bottom) = (i64::from(width / 2) - 6, i64::from(height / 2) - 3);
        let top = i64::from(height) - bottom - 6;
        assert_eq!(draw(&[Vec2::ZERO], CAMERA, size), expected(size, 3, left, top), "{size:?}");
    }
}

#[test]
fn world_goes_right_and_up() {
    let size = Size { width: 40, height: 24 };
    assert_eq!(draw(&[Vec2::new(2.0, 1.0)], CAMERA, size), expected(size, 3, 20, 6));
    // Moving the camera moves the world the other way.
    let camera = Camera { center: Vec2::new(2.0, 1.0), ..CAMERA };
    assert_eq!(draw(&[Vec2::ZERO], camera, size), expected(size, 3, 8, 12));
}

#[test]
fn sprite_moves_by_single_screen_pixels() {
    let size = Size { width: 40, height: 24 };
    // A third of a world unit is one screen pixel at zoom 3.
    let position = Vec2::new(1.0 / 3.0, 0.0);
    assert_eq!(draw(&[position], CAMERA, size), expected(size, 3, 15, 9));
}

#[test]
fn neighbor_sprites_have_no_gap_between_them() {
    // Fully opaque tiles: the background must not show between them, with any camera position.
    let mut textures = Textures::new();
    let size = Size { width: 4, height: 4 };
    let texture = textures.add(Image { size, pixels: vec![255; 4 * 4 * 4] });
    let sprites: Vec<_> = (-5..=5)
        .flat_map(|x| (-5..=5).map(move |y| Vec2::new(x as f32 * 4.0, y as f32 * 4.0)))
        .map(|position| Sprite::new(texture, position))
        .collect();
    for step in 0..12 {
        let center = Vec2::new(step as f32 / 6.0, step as f32 / 7.0);
        let camera = Camera { center, ..CAMERA };
        let frame = Frame::new(BACKGROUND, camera, sprites.clone());
        let size = Size { width: 41, height: 25 };
        let image = capture(&textures, &frame, size).expect("capture");
        assert!(image.pixels.iter().all(|&value| value == 255), "gap at {center}");
    }
}

#[test]
fn later_sprites_are_drawn_on_top() {
    let mut textures = Textures::new();
    let size = Size { width: 1, height: 1 };
    let mut add = |value| textures.add(Image { size, pixels: vec![value, value, value, 255] });
    let (below, above) = (add(10), add(200));
    let sprites = [below, above].map(|texture| Sprite::new(texture, Vec2::splat(0.5))).to_vec();
    let frame = Frame::new(BACKGROUND, CAMERA, sprites);
    let size = Size { width: 8, height: 8 };
    let image = capture(&textures, &frame, size).expect("capture");
    let pixels = image.pixels.as_chunks::<4>().0;
    assert_eq!(pixels.iter().filter(|p| **p == [200, 200, 200, 255]).count(), 1);
    assert!(!pixels.contains(&[10, 10, 10, 255]));
}

#[test]
fn wrong_textures_are_errors() {
    let size = Size { width: 8, height: 8 };
    let texture: TextureId = Textures::new().add(small_image());
    let sprites = vec![Sprite::new(texture, Vec2::ZERO)];
    let frame = Frame { sprites, ..FRAME };
    let result = capture(&Textures::new(), &frame, size);
    assert!(matches!(result, Err(RenderError::UnknownTexture { index: 0, loaded: 0 })));

    let mut textures = Textures::new();
    textures.add(Image { size, pixels: vec![0; 3] });
    let result = capture(&textures, &FRAME, size);
    assert!(matches!(result, Err(RenderError::InvalidTexture { bytes: 3, .. })));
}

#[test]
fn png_can_be_read_back() {
    let image = small_image();
    assert_eq!(Image::from_png(&image.to_png().expect("encode")).expect("decode"), image);
    assert!(matches!(Image::from_png(b"not a png"), Err(RenderError::Decode(_))));
}

#[test]
fn a_thousand_sprites_keep_their_own_image_and_place() {
    // A 40x25 board, one pixel per sprite, alternating three images. More sprites than fit in the
    // initial buffer.
    let mut textures = Textures::new();
    let one = Size { width: 1, height: 1 };
    let colors = [[250, 0, 0, 255], [0, 250, 0, 255], [0, 0, 250, 255]];
    let ids = colors.map(|color| textures.add(Image { size: one, pixels: color.to_vec() }));
    let size = Size { width: 40, height: 25 };
    let camera = Camera { center: Vec2::new(20.0, 12.0), min_visible_height: 25 };
    let sprites = (0..1000)
        .map(|index| {
            let (x, y) = ((index % 40) as f32, 24.0 - (index / 40) as f32);
            Sprite::new(ids[index % 3], Vec2::new(x + 0.5, y + 0.5))
        })
        .collect();
    let frame = Frame::new(BACKGROUND, camera, sprites);
    let image = capture(&textures, &frame, size).expect("capture");
    for (index, pixel) in image.pixels.as_chunks::<4>().0.iter().enumerate() {
        assert_eq!(*pixel, colors[index % 3], "sprite {index}");
    }
}

/// Draws one image turned by `angle` in the center of a 60x60 screen, at zoom 3.
fn draw_turned(image: Image, angle: f32) -> Image {
    let mut textures = Textures::new();
    let texture = textures.add(image);
    let sprites = vec![Sprite::new(texture, Vec2::ZERO).rotated(angle)];
    let camera = Camera { center: Vec2::ZERO, min_visible_height: 20 };
    let frame = Frame::new(BACKGROUND, camera, sprites);
    let size = Size { width: 60, height: 60 };
    capture(&textures, &frame, size).expect("capture")
}

/// The same image after a quarter turn to the left: its right column becomes the top row.
fn quarter_turn(image: &Image) -> Image {
    let Size { width, height } = image.size;
    let old = image.pixels.as_chunks::<4>().0;
    let pixels = (0..width)
        .flat_map(|y| (0..height).map(move |x| (x * width + width - 1 - y) as usize))
        .flat_map(|index| old[index])
        .collect();
    Image { size: Size { width: height, height: width }, pixels }
}

#[test]
fn quarter_turns_are_exact() {
    let mut turned = small_image();
    for quarters in 1..=4 {
        turned = quarter_turn(&turned);
        let angle = quarters as f32 * std::f32::consts::FRAC_PI_2;
        assert_eq!(draw_turned(small_image(), angle), draw_turned(turned.clone(), 0.0), "{angle}");
        assert_eq!(draw_turned(small_image(), angle - std::f32::consts::TAU), {
            draw_turned(turned.clone(), 0.0)
        });
    }
}

#[test]
fn a_quarter_turn_keeps_every_row_of_an_image_with_an_odd_side() {
    let pixels: Vec<u8> = (1..=6).flat_map(|i| [i * 40, 0, 0, 255]).collect();
    let image = Image { size: Size { width: 3, height: 2 }, pixels };
    for quarters in 1..4 {
        let angle = quarters as f32 * std::f32::consts::FRAC_PI_2;
        let drawn = draw_turned(image.clone(), angle);
        for color in image.pixels.as_chunks::<4>().0 {
            let count = drawn.pixels.as_chunks::<4>().0.iter().filter(|p| *p == color).count();
            assert_eq!(count, 9, "{color:?} at {angle}");
        }
    }
}

#[test]
fn a_turned_sprite_is_whole_and_stays_on_the_grid_of_the_art() {
    const COLOR: [u8; 4] = [200, 100, 50, 255];
    let mut textures = Textures::new();
    let size = Size { width: 12, height: 4 };
    let texture = textures.add(Image { size, pixels: COLOR.repeat(48) });
    // 72 angles in one image, each one in its own cell of 20x20 pixels of the art. Zoom 3.
    let sprites = (0..72)
        .map(|step| {
            let cell = Vec2::new((step % 9) as f32 * 20.0 + 10.0, (step / 9) as f32 * 20.0 + 10.0);
            Sprite::new(texture, cell).rotated(step as f32 * std::f32::consts::TAU / 72.0)
        })
        .collect();
    let camera = Camera { center: Vec2::new(90.0, 80.0), min_visible_height: 160 };
    let frame = Frame::new(BACKGROUND, camera, sprites);
    let screen = Size { width: 540, height: 480 };
    let drawn = capture(&textures, &frame, screen).expect("capture");
    let pixels = drawn.pixels.as_chunks::<4>().0;

    let mut painted = [0_u32; 72];
    for (row, column) in (0..160).flat_map(|row| (0..180).map(move |column| (row, column))) {
        let first = pixels[row * 3 * 540 + column * 3];
        for (y, x) in (0..3).flat_map(|y| (0..3).map(move |x| (y, x))) {
            assert_eq!(pixels[(row * 3 + y) * 540 + column * 3 + x], first, "{column}, {row}");
        }
        // Rows count from the top, and cells from the bottom.
        painted[(159 - row) / 20 * 9 + column / 20] += u32::from(first == COLOR);
    }
    for (step, count) in painted.into_iter().enumerate() {
        assert!(count.abs_diff(48) <= 6, "{count} pixels at step {step}");
    }
}

#[test]
fn a_sprite_can_have_another_size_and_color() {
    let mut textures = Textures::new();
    let white = [255, 255, 255, 255];
    let half = [255, 255, 255, 128];
    let pixels = [white, half].concat();
    let image = textures.add(Image { size: Size { width: 2, height: 1 }, pixels });
    let sprite =
        Sprite::new(image, Vec2::ZERO).sized(Vec2::new(6.0, 4.0)).colored(Color::rgb(255, 128, 0));
    let frame = Frame::new(Color::rgb(0, 0, 0), CAMERA, vec![sprite]);
    let size = Size { width: 8, height: 8 };
    let captured = capture(&textures, &frame, size).expect("capture");
    let at = |x: usize, y: usize| {
        let start = (y * 8 + x) * 4;
        [0, 1, 2].map(|channel| captured.pixels[start + channel])
    };
    assert_eq!(at(1, 2), [255, 128, 0], "the first pixel takes half of it");
    assert_eq!(at(3, 5), [255, 128, 0]);
    assert_eq!(at(4, 2)[2], 0);
    assert!(at(4, 2)[0].abs_diff(128) <= 1, "{:?}", at(4, 2));
    for (x, y) in [(0, 3), (7, 3), (3, 1), (3, 6)] {
        assert_eq!(at(x, y), [0, 0, 0], "outside, at {x}, {y}");
    }
}
