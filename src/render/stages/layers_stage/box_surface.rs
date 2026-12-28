//! Box tile side surfaces, built from the temporary `vertImg` / `horiImg` sheets.

use crate::image_util::{ImageRGB, LRect};
use crate::level::Level;
use crate::render::stages::structs::{LayerFrames, RENDER_COLS, RENDER_ROWS};

pub(super) fn draw_vertical(frames: &mut LayerFrames, level: &Level, layer: usize) {
    // Split the borrow so the source sheet stays readable while the layer
    // images are painted; cloning it would copy a full render-sized bitmap.
    let LayerFrames { vert_img, layers, .. } = frames;
    let source: &ImageRGB = vert_img;
    let height = level.get_height() as i32 * 20;
    let base = layer * 10;
    for col in 0..=RENDER_COLS as i32 {
        for q in 1..=10 {
            if q == 10 {
                continue;
            }
            let dp = base + 10 - q;
            let dest = LRect {
                l: col * 20 + 15,
                t: 0,
                r: col * 20 + 20,
                b: height,
            };
            let src = LRect {
                l: col * 20 + 20 - q as i32,
                t: 0,
                r: col * 20 + 21 - q as i32,
                b: height,
            };
            if let Some(target) = layers.get_mut(dp) {
                target.paint(source, src, dest, None);
            }
        }
    }
    for col in 0..=RENDER_COLS as i32 {
        for q in 1..=10 {
            if q == 10 {
                continue;
            }
            let dp = base + 10 - q;
            let left = (col - 1) * 20;
            let dest = LRect {
                l: left,
                t: 0,
                r: left + 5,
                b: height,
            };
            let src = LRect {
                l: left + q as i32,
                t: 0,
                r: left + q as i32 + 1,
                b: height,
            };
            if let Some(target) = layers.get_mut(dp) {
                target.paint(source, src, dest, None);
            }
        }
    }
}

pub(super) fn draw_horizontal(frames: &mut LayerFrames, level: &Level, layer: usize) {
    let LayerFrames { hori_img, layers, .. } = frames;
    let source: &ImageRGB = hori_img;
    let width = level.get_width() as i32 * 20;
    let base = layer * 10;
    for row in 0..=RENDER_ROWS as i32 {
        for q in 1..=10 {
            if q == 10 {
                continue;
            }
            let dp = base + 10 - q;
            let dest = LRect {
                l: 0,
                t: row * 20 + 15,
                r: width,
                b: row * 20 + 20,
            };
            let src = LRect {
                l: 0,
                t: row * 20 + 20 - q as i32,
                r: width,
                b: row * 20 + 21 - q as i32,
            };
            if let Some(target) = layers.get_mut(dp) {
                target.paint(source, src, dest, None);
            }
        }
    }
    for row in 0..=RENDER_ROWS as i32 {
        for q in 1..=10 {
            if q == 10 {
                continue;
            }
            let dp = base + 10 - q;
            let top = (row - 1) * 20;
            let dest = LRect {
                l: 0,
                t: top,
                r: width,
                b: top + 5,
            };
            let src = LRect {
                l: 0,
                t: top + q as i32,
                r: width,
                b: top + q as i32 + 1,
            };
            if let Some(target) = layers.get_mut(dp) {
                target.paint(source, src, dest, None);
            }
        }
    }
}
