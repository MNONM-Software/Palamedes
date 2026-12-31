//! Joins every image into one texture, so that all sprites can be drawn with a single command. If they
//! do not fit in one layer, the texture has several.

use crate::{Image, RenderError, Size, Textures};

/// The largest texture that every WebGL2 browser supports. Used on PC too: a game with too many
/// images must fail on the developer's machine, not in a player's browser.
const MAX_SIDE: u32 = 2048;

/// Each one takes 16 MB of the graphics card, and as much for the relief. Browsers support many more, but
/// not every card has the memory.
const MAX_LAYERS: u32 = 8;

/// The relief of a pixel that faces the viewer.
const FLAT: [u8; 4] = [128, 128, 255, 255];

/// Where an image ended up inside the atlas, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Region {
    pub layer: u32,
    pub x: u32,
    pub y: u32,
    pub size: Size,
}

pub(crate) struct Atlas {
    /// Of every layer.
    pub size: Size,
    pub layers: u32,
    /// The pixels of each layer, one after the other.
    pub colors: Vec<u8>,
    /// Where each pixel of `colors` faces, in the same places.
    pub relief: Vec<u8>,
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
        // The smallest power of two where everything fits. Only the largest one may have more layers.
        let (side, (regions, layers)) = (0..=MAX_SIDE.ilog2())
            .map(|power| 1 << power)
            .find_map(|side| {
                let most = if side == MAX_SIDE { MAX_LAYERS } else { 1 };
                Some((side, pack(&sizes, side, most)?))
            })
            .ok_or(RenderError::AtlasFull {
                images: images.len(),
                max: MAX_SIDE,
                layers: MAX_LAYERS,
            })?;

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
        let colors = join(images.iter().map(Some), &regions, side, layers, [0; 4]);
        let reliefs = textures.reliefs.iter().map(Option::as_ref);
        let relief = join(reliefs, &regions, side, layers, FLAT);
        Ok(Self { size: Size { width: side, height: side }, layers, colors, relief, regions })
    }
}

/// Copies each image to its region. What is left has the color `empty`.
fn join<'a>(
    images: impl Iterator<Item = Option<&'a Image>>,
    regions: &[Region],
    side: u32,
    layers: u32,
    empty: [u8; 4],
) -> Vec<u8> {
    let side = side as usize;
    let mut pixels = empty.repeat(side * side * layers as usize);
    for (image, region) in images.zip(regions) {
        let Some(image) = image else { continue };
        let row_bytes = image.size.width as usize * 4;
        for (row, source) in image.pixels.chunks_exact(row_bytes).enumerate() {
            let rows = region.layer as usize * side + region.y as usize + row;
            let start = (rows * side + region.x as usize) * 4;
            pixels[start..start + row_bytes].copy_from_slice(source);
        }
    }
    pixels
}

/// Places the images in rows, tallest first, and says how many layers they need. Returns `None` if they
/// are more than `most`.
fn pack(sizes: &[Size], side: u32, most: u32) -> Option<(Vec<Region>, u32)> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&index| std::cmp::Reverse(sizes[index].height));

    let nowhere = Region { layer: 0, x: 0, y: 0, size: Size { width: 0, height: 0 } };
    let mut regions = vec![nowhere; sizes.len()];
    let (mut layer, mut x, mut y, mut row_height) = (0, 0, 0, 0);
    for index in order {
        let size = sizes[index];
        if x + size.width > side {
            (x, y, row_height) = (0, y + row_height, 0);
        }
        if y + size.height > side {
            (layer, x, y, row_height) = (layer + 1, 0, 0, 0);
        }
        if size.width > side || size.height > side || layer == most {
            return None;
        }
        regions[index] = Region { layer, x, y, size };
        x += size.width;
        row_height = row_height.max(size.height);
    }
    Some((regions, layer + 1))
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

    /// Every image is whole in its place, so none covers another one.
    fn check(sizes: &[(u32, u32)], layers: u32) {
        let atlas = Atlas::new(&textures(sizes)).expect("atlas");
        assert_eq!(atlas.layers, layers);
        let Size { width: side, height } = atlas.size;
        assert_eq!(atlas.colors.len() as u32, side * height * layers * 4);
        assert_eq!(atlas.relief.len(), atlas.colors.len());
        let pixels = atlas.colors.as_chunks::<4>().0;
        for (index, (region, &(width, height))) in atlas.regions.iter().zip(sizes).enumerate() {
            assert_eq!(region.size, Size { width, height });
            for y in region.y..region.y + height {
                for x in region.x..region.x + width {
                    let pixel = pixels[((region.layer * side + y) * side + x) as usize];
                    assert_eq!(pixel, [index as u8 + 1; 4]);
                }
            }
        }
    }

    #[test]
    fn every_image_is_copied_whole_and_none_overlap() {
        check(&[(32, 32), (7, 50), (1, 1), (64, 3), (32, 32), (13, 21)], 1);
    }

    #[test]
    fn a_full_atlas_uses_all_the_space() {
        check(&[(1024, 1024); 4], 1);
    }

    #[test]
    fn what_does_not_fit_goes_to_another_layer() {
        check(&[(1024, 1024), (2048, 1024), (1024, 1024), (30, 40), (2048, 2000)], 3);
    }

    #[test]
    fn too_many_images_are_an_error() {
        let full = [(2048, 2048); MAX_LAYERS as usize];
        assert!(Atlas::new(&textures(&full)).is_ok());
        let result = Atlas::new(&textures(&[&full[..], &[(1, 1)]].concat()));
        assert!(matches!(result, Err(RenderError::AtlasFull { images: 9, max: 2048, layers: 8 })));
    }

    #[test]
    fn a_game_without_images_is_valid() {
        assert!(Atlas::new(&Textures::new()).is_ok());
    }
}
