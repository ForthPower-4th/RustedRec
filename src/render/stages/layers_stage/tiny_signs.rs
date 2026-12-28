//! Runtime generation of the Tiny Signs texture.

use std::sync::Arc;

use crate::database;
use crate::render::do_render::AssetStore;
use crate::image_util::{ColorRGB, ImageRGB, LRect};
use crate::level::Level;
use crate::render::rng::Rng;

const TILE_SIGN_CELL: i32 = 8;

fn uses_tiny_signs(level: &Level) -> bool {
    let Some(info) = database::material_database().get_by_name("Tiny Signs") else {
        return false;
    };
    for layer in 0..3 {
        for x in 0..level.get_width() {
            for y in 0..level.get_height() {
                let cell = level.get_level_cell(layer, x, y);
                if level.material_id(cell) == info.id {
                    return true;
                }
            }
        }
    }
    false
}

fn generate(rng: &mut Rng, assets: &AssetStore) -> ImageRGB {
    let tiny_signs = assets.load_member("tinySigns");
    let mut image = ImageRGB::filled(200, 200, ColorRGB::new(0, 255, 0));
    let mut language = 2i32;
    let red_offsets = [(-1, -1), (-1, 0), (0, -1)];
    let blue_offsets = [(1, 1), (1, 0), (0, 1)];

    for c in 0..25 {
        for q in 0..25 {
            let center_x = q as i32 * TILE_SIGN_CELL + 4;
            let center_y = c as i32 * TILE_SIGN_CELL + 4;
            let text_count = match language {
                1 => 20,
                2 => 14,
                _ => 1,
            };
            let mut gt_x = rng.random(text_count);
            let mut gt_y = language;
            if rng.random(50) == 1 {
                language = 2;
            } else if rng.random(80) == 1 {
                language = 1;
            }
            if rng.random(7) == 1 {
                if rng.random(3) == 1 {
                    gt_x = 1;
                    gt_y = 3;
                } else {
                    let max_x = rng.random(7);
                    gt_x = rng.random(max_x);
                    gt_y = 3;
                    if rng.random(5) == 1 {
                        language = 2;
                    } else if rng.random(10) == 1 {
                        language = 1;
                    }
                }
            }
            let source = LRect {
                l: (gt_x - 1) * 6,
                t: (gt_y - 1) * 6,
                r: gt_x * 6,
                b: gt_y * 6,
            };
            for (dx, dy) in red_offsets {
                image.paint(
                    tiny_signs.as_ref(),
                    source,
                    LRect {
                        l: center_x - 3 + dx,
                        t: center_y - 3 + dy,
                        r: center_x + 3 + dx,
                        b: center_y + 3 + dy,
                    },
                    Some(ColorRGB::new(255, 0, 0)),
                );
            }
            for (dx, dy) in blue_offsets {
                image.paint(
                    tiny_signs.as_ref(),
                    source,
                    LRect {
                        l: center_x - 3 + dx,
                        t: center_y - 3 + dy,
                        r: center_x + 3 + dx,
                        b: center_y + 3 + dy,
                    },
                    Some(ColorRGB::new(0, 0, 255)),
                );
            }
            image.paint(
                tiny_signs.as_ref(),
                source,
                LRect {
                    l: center_x - 3,
                    t: center_y - 3,
                    r: center_x + 3,
                    b: center_y + 3,
                },
                Some(ColorRGB::new(0, 255, 0)),
            );
        }
    }
    image
}

pub(super) fn maybe_generate(level: &Level, rng: &mut Rng, assets: &AssetStore) {
    if uses_tiny_signs(level) {
        let image = generate(rng, assets);
        assets.set_member_override("Tiny SignsTexture", Arc::new(image));
    }
}
