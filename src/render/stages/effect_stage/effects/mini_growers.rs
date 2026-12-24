use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{LRect, Vec2, grid_pos, lingo_integer, tile_center};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_mini_growers(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let pxl = context
        .load_asset("pxl")
        .ok_or_else(|| anyhow::anyhow!("pxl asset missing"))?;
    let (huge_mask, huge_mask_mask) = if gradient_layer < 2 {
        let huge_mask = context
            .load_asset("hugeFlowerMask")
            .ok_or_else(|| anyhow::anyhow!("hugeFlowerMask asset missing"))?;
        let huge_mask_mask = context
            .load_asset("hugeFlowerMaskMask")
            .ok_or_else(|| anyhow::anyhow!("hugeFlowerMaskMask asset missing"))?;
        (Some(huge_mask), Some(huge_mask_mask))
    } else {
        (None, None)
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let origin = tile_context.view_tile_origin;

        // renderEffects.ls dispatch: random(100) < strength and random(2) = 1.
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(2) == 1;
        if !(passes_strength && passes_coin) {
            return Ok(());
        }

        let d = match layer_mode {
            EffectLayerMode::All => rng.random(30) - 1,
            EffectLayerMode::First => rng.random(10) - 1,
            EffectLayerMode::Second => rng.random(10) - 1 + 10,
            EffectLayerMode::Third => rng.random(10) - 1 + 20,
            EffectLayerMode::FirstAndSecond => rng.random(20) - 1,
            EffectLayerMode::SecondAndThird => rng.random(20) - 1 + 10,
        };
        let lr = 1 + i32::from(d > 9) + i32::from(d > 19);
        if level.cell_geo(world_tile, (lr - 1) as usize) != GeoType::Air {
            return Ok(());
        }

        let middle = tile_center(view_tile);
        let headpos = middle
            + Vec2::new(
                (-11 + rng.random(21)) as f32,
                (-11 + rng.random(21)) as f32,
            );
        let mut pnt = headpos;
        let mut h = pnt.y;
        let mut queued: Vec<LRect> = Vec::new();

        while h < 30000.0 {
            h += 1.0;
            pnt.x = pnt.x - 2.0 + rng.random(3) as f32;
            let rect = LRect {
                l: lingo_integer(pnt.x) - 1,
                t: lingo_integer(h),
                r: lingo_integer(pnt.x),
                b: lingo_integer(h) + 2,
            };
            if require_in_bounds {
                queued.push(rect);
            } else {
                frames.paint_layer(
                    d as usize,
                    pxl.as_ref(),
                    pxl.rect(),
                    rect,
                    Some(color),
                );
            }
            let tlpos = grid_pos(Vec2::new(pnt.x, h)) + origin;
            if require_in_bounds && !level.within_sky_bounds(tlpos) {
                return Ok(());
            }
            if !level.within_level_bounds(tlpos) {
                break;
            } else if solid_matrix.solid_at(tlpos, (lr - 1) as usize) {
                break;
            }
        }

        if require_in_bounds {
            for rect in queued {
                frames.paint_layer(
                    d as usize,
                    pxl.as_ref(),
                    pxl.rect(),
                    rect,
                    Some(color),
                );
            }
        }
        if let (Some(huge_mask), Some(huge_mask_mask)) =
            (huge_mask.as_ref(), huge_mask_mask.as_ref())
        {
            let dest_rect = LRect {
                l: lingo_integer(headpos.x) - 37,
                t: lingo_integer(headpos.y) - 37,
                r: lingo_integer(headpos.x) + 37,
                b: lingo_integer(h) + 10,
            };
            frames.paint_effect_color_quad(
                gradient_layer == 0,
                d as usize,
                huge_mask_mask.as_ref(),
                dest_rect.quad(),
                huge_mask.rect(),
                0.8,
                1.0,
            );
        }
        Ok(())
    })
}
