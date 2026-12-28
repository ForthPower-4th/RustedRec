//! Bevel preprocessing for `Standard` / `VariedStandard` props.
//!
//! C# does not bake the bevel into the prop bitmap.  It builds a white
//! silhouette from the bitmap, then repeatedly copies that silhouette through
//! red/blue offset masks and finally masks the result back to the prop quad.
//! The result is a canvas-sized marker image (green body, red upper-left edge,
//! blue lower-right edge, white transparency); the later color pass turns the
//! markers into the final palette.  Keeping the composition in canvas space is
//! what makes the highlight direction stay correct when the prop is rotated.

use crate::image_util::{ColorRGB, ImageRGB, LRect};
use crate::geometry::Vec2;

const RED: ColorRGB = ColorRGB::new(255, 0, 0);
const GREEN: ColorRGB = ColorRGB::new(0, 255, 0);
const BLUE: ColorRGB = ColorRGB::new(0, 0, 255);
const WHITE: ColorRGB = ColorRGB::WHITE;
const BLACK: ColorRGB = ColorRGB::BLACK;

/// C# `DRBevelColors`: upper-left shifts paint red, lower-right shifts blue.
const BEVEL_OFFSETS: [((i32, i32), ColorRGB); 6] = [
    ((-1, -1), RED),
    ((0, -1), RED),
    ((-1, 0), RED),
    ((1, 1), BLUE),
    ((0, 1), BLUE),
    ((1, 0), BLUE),
];

/// Process one cropped Bevel source image into a canvas-sized marker image.
///
/// `source_rect` identifies the slice/variation inside the Bevel atlas.  The
/// returned image is white (transparent) outside the original prop quad and
/// carries green/red/blue markers inside the silhouette, matching C#'s
/// `colortreatment == "bevel"` branch in `renderProps`.
pub(crate) fn process(
    source: &ImageRGB,
    source_rect: LRect,
    quad: [Vec2; 4],
    canvas_width: usize,
    canvas_height: usize,
    bevel: usize,
) -> ImageRGB {
    let width = source_rect.r - source_rect.l;
    let height = source_rect.b - source_rect.t;
    if width <= 0 || height <= 0 {
        return ImageRGB::filled(canvas_width, canvas_height, WHITE);
    }
    let width_usize = width as usize;
    let height_usize = height as usize;

    // C# converts the bitmap to 1 bit and then makes the silhouette.  In the
    // resulting image the prop pixels are white and everything else is black.
    let mut silhouette = ImageRGB::filled(width_usize, height_usize, BLACK);
    for y in 0..height_usize {
        let sy = source_rect.t + y as i32;
        if sy < 0 || sy >= source.height as i32 {
            continue;
        }
        for x in 0..width_usize {
            let sx = source_rect.l + x as i32;
            if sx < 0 || sx >= source.width as i32 {
                continue;
            }
            if source.pixels()[sy as usize * source.width + sx as usize] != WHITE {
                silhouette.set_pixel(x as i32, y as i32, WHITE);
            }
        }
    }

    let silhouette_rect = LRect {
        l: 0,
        t: 0,
        r: width,
        b: height,
    };
    let pixel = ImageRGB::filled(1, 1, BLACK);
    let pixel_rect = LRect {
        l: 0,
        t: 0,
        r: 1,
        b: 1,
    };

    let mut output = ImageRGB::filled(canvas_width, canvas_height, WHITE);
    output.paint_quad(&pixel, quad, pixel_rect, Some(GREEN));

    for step in 1..=bevel {
        let step = step as i32;
        for &((dx, dy), color) in &BEVEL_OFFSETS {
            let shift = Vec2::new((dx * step) as f32, (dy * step) as f32);
            let shifted = quad.map(|point| point + shift);
            output.paint_quad(&silhouette, shifted, silhouette_rect, Some(color));
        }
    }

    // C# copies the last silhouette at the original quad with white ink.  Its
    // white pixels are transparent, so this turns the area outside the real
    // silhouette (but inside the quad) white again.
    output.paint_quad(&silhouette, quad, silhouette_rect, Some(WHITE));

    // C# builds a final 1-bit mask from the original quad and uses it to clear
    // everything outside the quad.  This is important: shifted bevel copies
    // may extend beyond the quad, but they must not reach the layer.
    let mut inside_quad = ImageRGB::filled(canvas_width, canvas_height, WHITE);
    inside_quad.paint_quad(&pixel, quad, pixel_rect, None);
    for y in 0..canvas_height {
        for x in 0..canvas_width {
            if inside_quad.get_or_white(x as i32, y as i32) == WHITE {
                output.set_pixel(x as i32, y as i32, WHITE);
            }
        }
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source_block() -> ImageRGB {
        let mut image = ImageRGB::filled(5, 5, WHITE);
        image.fill_rect(1, 1, 3, 3, ColorRGB::new(80, 80, 80));
        image
    }

    #[test]
    fn bevel_marks_the_silhouette_and_clears_the_outside() {
        let source = source_block();
        let output = super::process(
            &source,
            LRect {
                l: 0,
                t: 0,
                r: 5,
                b: 5,
            },
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(5.0, 0.0),
                Vec2::new(5.0, 5.0),
                Vec2::new(0.0, 5.0),
            ],
            5,
            5,
            1,
        );

        assert_eq!(output.width, 5);
        assert_eq!(output.height, 5);
        assert_eq!(output.pixels()[0], WHITE);
        assert_eq!(output.pixels()[2 * 5 + 2], GREEN);
        let palette = ColorRGB::new(255, 0, 0);
        let blue = ColorRGB::new(0, 0, 255);
        assert!(output.pixels().contains(&palette));
        assert!(output.pixels().contains(&blue));
        assert!(!output.pixels().contains(&BLACK));
    }
}
