//! Box tile side surfaces, built from the temporary `vertImg` / `horiImg` sheets.

use crate::image_util::LRect;
use crate::level::Level;
use crate::render::stages::structs::{LayerFrames, RENDER_COLS, RENDER_ROWS};

pub(super) fn draw_vertical(frames: &mut LayerFrames, level: &Level, layer: usize) {
    let source = frames.vert_img.clone();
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
            frames.paint_layer(dp, &source, src, dest, None);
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
            frames.paint_layer(dp, &source, src, dest, None);
        }
    }
}

pub(super) fn draw_horizontal(frames: &mut LayerFrames, level: &Level, layer: usize) {
    let source = frames.hori_img.clone();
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
            frames.paint_layer(dp, &source, src, dest, None);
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
            frames.paint_layer(dp, &source, src, dest, None);
        }
    }
}
