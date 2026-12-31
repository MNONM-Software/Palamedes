//! Fails if two images are not almost equal: `cargo run -p examples --bin same_image a.png b.png`.
//! Used by `tools/check_web.sh`.

use palamedes_render::Image;

/// What a channel may differ. Each graphics driver rounds in its own way.
const TOLERANCE: u8 = 8;
/// The part of the pixels that may differ more than that.
const MAX_PART: f64 = 0.01;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let [first, second] = &std::env::args().skip(1).collect::<Vec<_>>()[..] else {
        return Err("Give two PNG files".into());
    };
    let (a, b) =
        (Image::from_png(&std::fs::read(first)?)?, Image::from_png(&std::fs::read(second)?)?);
    if a.size != b.size {
        return Err(format!("`{first}` is {:?} and `{second}` is {:?}", a.size, b.size).into());
    }
    let pixels = a.pixels.as_chunks::<4>().0.iter().zip(b.pixels.as_chunks::<4>().0);
    let total = pixels.len();
    let different =
        pixels.filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > TOLERANCE)).count();
    let part = different as f64 / total as f64;
    println!("{:.2} % of the pixels are different", part * 100.0);
    if part > MAX_PART {
        return Err(format!("`{first}` and `{second}` do not look the same: open both").into());
    }
    Ok(())
}
