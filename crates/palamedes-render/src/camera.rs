use glam::{Mat4, Vec2, Vec4};

use crate::Size;

/// Where the player looks, in world units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub center: Vec2,
    /// How much of the world must fit vertically. Art grows by the largest whole number that
    /// still shows this much, so a window that is not an exact multiple shows a bit more.
    pub min_visible_height: u32,
}

impl Camera {
    /// Screen pixels per art pixel. Always whole, so that every art pixel has the same size.
    pub(crate) fn zoom(&self, viewport: Size) -> u32 {
        (viewport.height / self.min_visible_height.max(1)).max(1)
    }

    /// How much of the world is visible in a window of this size, in world units.
    pub fn visible_size(&self, viewport: Size) -> Vec2 {
        Vec2::new(viewport.width as f32, viewport.height as f32) / self.zoom(viewport) as f32
    }

    /// Where the world origin is, in screen pixels from the bottom left corner. Always whole, also
    /// when the window has an odd size.
    fn translation(&self, viewport: Size) -> Vec2 {
        let size = Vec2::new(viewport.width as f32, viewport.height as f32);
        (size / 2.0).floor() - (self.center * self.zoom(viewport) as f32).round()
    }

    /// The world position of a point of the screen, in physical pixels from the top left corner.
    pub fn to_world(&self, point: Vec2, viewport: Size) -> Vec2 {
        let from_bottom = Vec2::new(point.x, viewport.height as f32 - point.y);
        (from_bottom - self.translation(viewport)) / self.zoom(viewport) as f32
    }

    /// The opposite of [`Self::to_world`].
    pub fn to_screen(&self, position: Vec2, viewport: Size) -> Vec2 {
        let from_bottom = position * self.zoom(viewport) as f32 + self.translation(viewport);
        Vec2::new(from_bottom.x, viewport.height as f32 - from_bottom.y)
    }

    /// From world to clip space. Whole world positions land on whole screen pixels.
    pub(crate) fn view_projection(&self, viewport: Size) -> Mat4 {
        let zoom = self.zoom(viewport) as f32;
        let size = Vec2::new(viewport.width as f32, viewport.height as f32);
        let translation = self.translation(viewport);
        let scale = 2.0 * zoom / size;
        let offset = 2.0 * translation / size - Vec2::ONE;
        Mat4::from_cols(
            Vec4::new(scale.x, 0.0, 0.0, 0.0),
            Vec4::new(0.0, scale.y, 0.0, 0.0),
            Vec4::new(0.0, 0.0, 1.0, 0.0),
            Vec4::new(offset.x, offset.y, 0.0, 1.0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zoom(width: u32, height: u32) -> u32 {
        Camera { center: Vec2::ZERO, min_visible_height: 360 }.zoom(Size { width, height })
    }

    #[test]
    fn zoom_is_the_largest_whole_number_that_fits() {
        assert_eq!(zoom(1920, 1080), 3);
        assert_eq!(zoom(1280, 720), 2);
        assert_eq!(zoom(1280, 1079), 2);
    }

    #[test]
    fn a_point_of_the_screen_goes_to_the_world_and_back() {
        let camera = Camera { center: Vec2::new(10.3, -4.0), min_visible_height: 360 };
        for viewport in [Size { width: 1280, height: 720 }, Size { width: 1281, height: 1083 }] {
            let point = Vec2::new(300.0, 41.0);
            let world = camera.to_world(point, viewport);
            assert!((camera.to_screen(world, viewport) - point).length() < 0.001);
            // The same position that is used to draw.
            let clip = camera.view_projection(viewport).transform_point3(world.extend(0.0));
            let drawn = Vec2::new(
                (clip.x + 1.0) / 2.0 * viewport.width as f32,
                (1.0 - clip.y) / 2.0 * viewport.height as f32,
            );
            assert!((drawn - point).length() < 0.01);
        }
    }

    #[test]
    fn zoom_never_goes_below_one() {
        assert_eq!(zoom(300, 200), 1);
    }
}
