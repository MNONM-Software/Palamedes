//! Simple images made by code, to play before there is any art.

use palamedes_render::{Color, Image, Size};

pub fn rectangle(width: u32, height: u32, color: Color) -> Image {
    shape(width, height, color, |_, _| true)
}

pub fn circle(side: u32, color: Color) -> Image {
    let radius = side as f32 / 2.0;
    shape(side, side, color, |x, y| {
        (x as f32 + 0.5 - radius).hypot(y as f32 + 0.5 - radius) <= radius
    })
}

/// `is_inside` receives each pixel, from the top left corner.
fn shape(width: u32, height: u32, color: Color, is_inside: impl Fn(u32, u32) -> bool) -> Image {
    let Color { r, g, b, a } = color;
    let pixels = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| if is_inside(x, y) { [r, g, b, a] } else { [0; 4] })
        .collect();
    Image { size: Size { width, height }, pixels }
}
