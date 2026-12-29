use anyhow::Result;

use crate::geometry::{tile_center, IVec2, Vec2, TILE_SIZE};
use crate::image_util::ColorRGB;
use crate::level::{GeoType, LevelObject};
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;
use crate::render::stages::structs::{BlackGooMask, RENDER_COLS, RENDER_ROWS};

mod gpu;
use gpu::{render_black_goo_coverage, BlackGooInstance};

pub(in crate::render::stages::effect_stage) fn render_black_goo(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<BlackGooMask> {
    render_goo(context, true)
}

/// Shared implementation for BlackGoo and Super BlackGoo. Super BlackGoo is
/// the same blob effect without the final per-tile active pass.
pub(super) fn render_goo(
    context: &mut EffectContext<'_>,
    include_active_tiles: bool,
) -> Result<BlackGooMask> {
    let level = context.level_on_render.level;
    let effect = context.effect;
    let view_origin = context.view_tile_origin;
    let blob = context
        .load_asset("blob")
        .ok_or_else(|| anyhow::anyhow!("blob asset missing"))?;

    let mut green_instances = Vec::new();
    let mut red_instances = Vec::new();

    // The overlay used to be initialized black and then had white rectangles
    // filled for out-of-level tiles. The packed representation only needs the
    // inverse of that mask: pixels outside the level are holes (goo = 0).
    let tile_row_words = RENDER_COLS.div_ceil(32);
    let mut in_bounds = vec![0u32; RENDER_ROWS * tile_row_words];
    for q in 0..RENDER_COLS {
        for c in 0..RENDER_ROWS {
            let view_tile = IVec2::new(q as i32, c as i32);
            let world_tile = view_tile + view_origin;
            if level.within_level_bounds(world_tile) {
                in_bounds[c * tile_row_words + q / 32] |= 1u32 << (q % 32);
            }
        }
    }

    for q in 0..RENDER_COLS {
        for c in 0..RENDER_ROWS {
            let view_tile = IVec2::new(q as i32, c as i32);
            let world_tile = view_tile + view_origin;
            if !level.within_level_bounds(world_tile) {
                continue;
            }
            let strength = effect
                .matrix
                .get_value(world_tile.x as usize, world_tile.y as usize);
            if strength == 0.0 {
                let base = tile_center(view_tile) + Vec2::new(-10.0, -10.0);
                for d in 1..=10 {
                    for e in 1..=10 {
                        let point = base + Vec2::new((d * 2) as f32, (e * 2) as f32);
                        green_instances.push(make_instance(point, 6, 11, &mut *context.rng));
                        red_instances.push(make_instance(point, 7, 14, &mut *context.rng));
                    }
                }
            } else {
                let flags = level.cell_flags(world_tile, 0);
                let wall = flags.intersects(LevelObject::SHORTCUT_MARK | LevelObject::SHORTCUT)
                    && level.cell_geo(world_tile, 1) == GeoType::Solid;
                if wall {
                    let point = tile_center(view_tile);
                    green_instances.push(make_instance(point, 4, 9, &mut *context.rng));
                    red_instances.push(make_instance(point, 7, 9, &mut *context.rng));
                    green_instances.push(make_instance(point, 4, 9, &mut *context.rng));
                    red_instances.push(make_instance(point, 7, 9, &mut *context.rng));
                }
            }
        }
    }

    if include_active_tiles {
        for_each_effect_tile(context, |tile_context, world_tile, _strength| {
            let view_tile = tile_context.view_tile(world_tile);
            let frames = &mut *tile_context.frames;
            let rng = &mut *tile_context.rng;
            let base = tile_center(view_tile) + Vec2::new(-10.0, -10.0);
            for d in 1..=10 {
                for e in 1..=10 {
                    let point = base + Vec2::new((d * 2) as f32, (e * 2) as f32);
                    if frames.layers[0].pixel(point) == ColorRGB::WHITE {
                        green_instances.push(make_instance(point, 6, 11, rng));
                        red_instances.push(make_instance(point, 7, 14, rng));
                    }
                }
            }
            Ok(())
        })?;
    }

    let width = RENDER_COLS * TILE_SIZE;
    let height = RENDER_ROWS * TILE_SIZE;
    let coverage =
        render_black_goo_coverage(blob.as_ref(), &green_instances, &red_instances, width, height)?;

    let mut red_goo = BlackGooMask::new(width, height);
    let layer0 = &mut context.frames.layers[0];
    let layer0_data = layer0.pixels_mut();
    let green_coverage = &coverage.green;
    let red_coverage = &coverage.red;

    for tile_y in 0..RENDER_ROWS {
        for tile_x in 0..RENDER_COLS {
            let word = in_bounds[tile_y * tile_row_words + tile_x / 32];
            if (word >> (tile_x % 32)) & 1 == 0 {
                continue;
            }
            let y0 = tile_y * TILE_SIZE;
            let x0 = tile_x * TILE_SIZE;
            for y in y0..y0 + TILE_SIZE {
                for x in x0..x0 + TILE_SIZE {
                    let index = y * width + x;
                    let goo_green = green_coverage[index] == 0;
                    let goo_red = red_coverage[index] == 0;
                    if goo_red {
                        layer0_data[index] = ColorRGB::RED;
                        red_goo.set(x, y);
                    } else if goo_green {
                        layer0_data[index] = ColorRGB::new(0, 255, 0);
                    }
                }
            }
        }
    }

    Ok(red_goo)
}

fn make_instance(
    center: Vec2,
    half: i32,
    jitter_limit: i32,
    rng: &mut Rng,
) -> BlackGooInstance {
    let jitter = |rng: &mut Rng| {
        let first = rng.random(jitter_limit);
        rng.random(first)
    };
    let l = center.x.round() as i32 - half - jitter(rng);
    let t = center.y.round() as i32 - half - jitter(rng);
    let r = center.x.round() as i32 + half + jitter(rng);
    let b = center.y.round() as i32 + half + jitter(rng);
    BlackGooInstance::new(l, t, r - l, b - t)
}
