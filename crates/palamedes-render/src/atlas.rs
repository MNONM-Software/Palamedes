//! Joins every image into one, so that all sprites can be drawn with a single command.

use crate::{Image, RenderError, Size, Textures};

/// The largest texture that every WebGL2 browser supports. Used on PC too: a game with too many
/// images must fail on the developer's machine, not in a player's browser.
const MAX_SIDE: u32 = 2048;

/// The relief of a pixel that faces the viewer.
const FLAT: [u8; 4] = [128, 128, 255, 255];

/// Where an image ended up inside the atlas, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Region {
    pub x: u32,
    pub y: u32,
    pub size: Size,
}

pub(crate) struct Atlas {
    pub image: Image,
    /// Where each pixel of `image` faces, in the same places.
    pub relief: Image,
    /// In the same order as the images of `Textures`.
    pub regions: Vec<Region>,
}

impl Atlas {
    pub fn new(textures: &Textures) -> Result<Self, RenderError> {
        let images = &textures.images;
        for image in images {
            let Size { width, height } = image.size;
            let bytes = image.pixels.len();
            let valid_sides = (1..=MAX_SIDE).contains(&width) && (1..=MAX_SIDE).contains(&height);
            if !valid_sides || bytes as u64 != u64::from(width) * u64::from(height) * 4 {
                return Err(RenderError::InvalidTexture { width, height, bytes, max: MAX_SIDE });
            }
        }
        let sizes: Vec<Size> = images.iter().map(|image| image.size).collect();
        // The smallest power of two where everything fits.
        let (side, regions) = (0..=MAX_SIDE.ilog2())
            .map(|power| 1 << power)
            .find_map(|side| Some((side, pack(&sizes, side)?)))
            .ok_or(RenderError::AtlasFull { images: images.len(), max: MAX_SIDE })?;

        for (image, relief) in images.iter().zip(&textures.reliefs) {
            let Some(relief) = relief else { continue };
            if relief.size != image.size || relief.pixels.len() != image.pixels.len() {
                return Err(RenderError::InvalidRelief {
                    image: image.size,
                    relief: relief.size,
                    bytes: relief.pixels.len(),
                });
            }
        }
        let image = join(images.iter().map(Some), &regions, side, [0; 4]);
        let relief = join(textures.reliefs.iter().map(Option::as_ref), &regions, side, FLAT);
        Ok(Self { image, relief, regions })
    }
}

/// Copies each image to its region. What is left has the color `empty`.
fn join<'a>(
    images: impl Iterator<Item = Option<&'a Image>>,
    regions: &[Region],
    side: u32,
    empty: [u8; 4],
) -> Image {
    let mut pixels = empty.repeat(side as usize * side as usize);
    for (image, region) in images.zip(regions) {
        let Some(image) = image else { continue };
        let row_bytes = image.size.width as usize * 4;
        for (row, source) in image.pixels.chunks_exact(row_bytes).enumerate() {
            let start = ((region.y as usize + row) * side as usize + region.x as usize) * 4;
            pixels[start..start + row_bytes].copy_from_slice(source);
        }
    }
    Image { size: Size { width: side, height: side }, pixels }
}

/// Places the images in rows, tallest first. Returns `None` if they do not fit.
fn pack(sizes: &[Size], side: u32) -> Option<Vec<Region>> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&index| std::cmp::Reverse(sizes[index].height));

    let mut regions = vec![Region { x: 0, y: 0, size: Size { width: 0, height: 0 } }; sizes.len()];
    let (mut x, mut y, mut row_height) = (0, 0, 0);
    for index in order {
        let size = sizes[index];
        if x + size.width > side {
            (x, y, row_height) = (0, y + row_height, 0);
        }
        if size.width > side || y + size.height > side {
            return None;
        }
        regions[index] = Region { x, y, size };
        x += size.width;
        row_height = row_height.max(size.height);
    }
    Some(regions)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn textures(sizes: &[(u32, u32)]) -> Textures {
        let mut textures = Textures::new();
        for (index, &(width, height)) in sizes.iter().enumerate() {
            let pixels = vec![index as u8 + 1; (width * height * 4) as usize];
            textures.add(Image { size: Size { width, height }, pixels });
        }
        textures
    }

    #[test]
    fn every_image_is_copied_whole_and_none_overlap() {
        let sizes = [(32, 32), (7, 50), (1, 1), (64, 3), (32, 32), (13, 21)];
        let atlas = Atlas::new(&textures(&sizes)).expect("atlas");
        let pixels = atlas.image.pixels.as_chunks::<4>().0;
        for (index, (region, &(width, height))) in atlas.regions.iter().zip(&sizes).enumerate() {
            assert_eq!(region.size, Size { width, height });
            for y in region.y..region.y + height {
                for x in region.x..region.x + width {
                    let pixel = pixels[(y * atlas.image.size.width + x) as usize];
                    assert_eq!(pixel, [index as u8 + 1; 4]);
                }
            }
        }
    }

    #[test]
    fn a_full_atlas_uses_all_the_space() {
        assert!(Atlas::new(&textures(&[(1024, 1024); 4])).is_ok());
    }

    #[test]
    fn too_many_images_are_an_error() {
        let result = Atlas::new(&textures(&[(1024, 1024); 5]));
        assert!(matches!(result, Err(RenderError::AtlasFull { images: 5, max: 2048 })));
    }

    #[test]
    fn a_game_without_images_is_valid() {
        assert!(Atlas::new(&Textures::new()).is_ok());
    }
}
