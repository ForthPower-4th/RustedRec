use anyhow::Result;

use crate::database::prop::PropRenderTime;
use crate::database::prop_database::PropInit;
use crate::image_util::{ImageRGB, LRect};
use crate::level::{GeoType, Level};
use crate::render::rng::Rng;
use crate::geometry;
use crate::render::stages::prop_stage::GeneratedProp;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, Vec2, rotate_to_quad};
use crate::render::do_render::AssetStore;
use super::{DrawItem, rocks};

/// Port of C# `drawLargeTrashTypeTile`. The whole tile is one RNG scope; all
/// depth writes happen inside it. The nested pipe draw has its own per-tile
/// scope, matching the C#/old pipeline save-restore.
pub(super) fn draw_large_trash_type_tile(
    frames: &mut LayerFrames,
    front: &mut ImageRGB,
    level: &Level,
    layer: usize,
    item: DrawItem,
    material_fixes: bool,
    trash_props: &[&'static PropInit],
    generated_props: &mut Vec<GeneratedProp>,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let mut scope = rng.scoped(crate::render::seed::for_cell(
        level.tile_seed as u32,
        level.get_width(),
        layer,
        item.ax,
        item.ay,
    ));
    let rng = &mut *scope;

    let gx = item.ax as i32;
    let gy = item.ay as i32;
    let mut distance = -1i32;
    'search: for dist in 1..=5 {
        for (dx, dy) in [(-1, 0), (0, -1), (1, 0), (0, 1)] {
            if level.cell_geo(IVec2::new(gx + dx * dist, gy + dy * dist), layer)
                != GeoType::Solid
            {
                distance = dist;
                break 'search;
            }
        }
    }
    if distance == -1 {
        distance = 5;
    }

    if distance < 5 {
        rocks::draw_pipe_material(frames, level, layer, item, "Trash", material_fixes, rng, assets)?;
    }
    if distance < 3 {
        generate_trash_props(item, layer, distance, trash_props, generated_props, rng, assets);
    }

    if distance > 2 {
        let base_dp = layer as i32 * 10;
        let mid = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
        if rng.random(5) <= distance {
            let var = rng.random(14) as i32;
            let rct = LRect {
                l: mid.x as i32 - 30,
                t: mid.y as i32 - 30,
                r: mid.x as i32 + 30,
                b: mid.y as i32 + 30,
            };
            // C# draws a 20x20 red underlay on the base depth before the
            // optional base bigJunk (which goes through the front image).
            frames.layers[base_dp as usize].fill_rect(
                mid.x as i32 - 10,
                mid.y as i32 - 10,
                20,
                20,
                crate::image_util::ColorRGB::RED,
            );
            let image = assets.load_member("bigJunk");
            let quad = rct.rotated_quad(rng.random(360) as f32);
            let src = LRect {
                l: (var - 1) * 60,
                t: 1,
                r: var * 60,
                b: 61,
            };
            front.paint_quad(image.as_ref(), quad, src, None);
        }

        let image = assets.load_member("bigJunk");
        for _ in 0..distance {
            let target_depth = base_dp + rng.random(10) - 1;
            let offset = Vec2::new(-11.0 + rng.random(21) as f32, -11.0 + rng.random(21) as f32);
            let pos = mid + offset;
            let var = rng.random(14) as i32;
            let rct = LRect {
                l: pos.x as i32 - 30,
                t: pos.y as i32 - 30,
                r: pos.x as i32 + 30,
                b: pos.y as i32 + 30,
            };
            let quad = rct.rotated_quad(rng.random(360) as f32);
            let src = LRect {
                l: (var - 1) * 60,
                t: 1,
                r: var * 60,
                b: 61,
            };
            if (0..crate::render::stages::structs::LAYER_COUNT as i32).contains(&target_depth) {
                frames.paint_layer_quad(target_depth as usize, image.as_ref(), quad, src, None);
            }
        }
    }
    Ok(())
}

/// C# `drawLargeTrashTypeTile`/`drawMegaTrashTypeTile` generated-prop loop.
/// The caller chooses the pool; the random sequence is otherwise identical.
pub(super) fn generate_trash_props(
    item: DrawItem,
    layer: usize,
    distance: i32,
    pool: &[&'static PropInit],
    generated_props: &mut Vec<GeneratedProp>,
    rng: &mut Rng,
    _assets: &mut AssetStore
) {
    // C# evaluates the `for` condition on every iteration, so `random(2)` is
    // consumed once per check, including the final failing check.
    let mut q = 1;
    while q <= distance + rng.random(2) - 1 {
        let inner = rng.random(10);
        let outer = rng.random(inner);
        let r3 = rng.random(3);
        let base_depth = layer as i32 * 10;
        // C# adds `random(3)` here (the translated expression is an
        // `op_add`), not subtracts it.
        let depth = (base_depth + outer - 1 + r3).clamp(0, 29);
        let middle = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
        let pos = middle + Vec2::new(-11.0 + rng.random(21) as f32, -11.0 + rng.random(21) as f32);

        if !pool.is_empty() {
            let index = (rng.random(pool.len() as i32) - 1) as usize;
            let prop = pool[index];
            if let Some(size) = prop.pixel_size {
                let half_w = size.width as f32 / 2.0;
                let half_h = size.height as f32 / 2.0;
                let angle = rng.random(360) as f32;
                let quad = rotate_to_quad(
                    pos.x - half_w,
                    pos.y - half_h,
                    pos.x + half_w,
                    pos.y + half_h,
                    angle,
                );
                let seed = rng.random(1000) as usize;
                generated_props.push(GeneratedProp {
                    init: prop,
                    quad,
                    depth,
                    seed,
                    render_time: PropRenderTime::PreEffects,
                });
            }
        }
        q += 1;
    }
}
