use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    IVec2, LRect, Vec2, flip_quad_h, grid_pos, lerp_f32, lingo_integer, look_at_point,
    move_to_point, rotate_to_quad, tile_center,
};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_spinets(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let spinets_graf = context
        .load_asset("spinetsGraf")
        .ok_or_else(|| anyhow::anyhow!("spinetsGraf asset missing"))?;
    let spinets_grad = if gradient_layer < 2 {
        Some(
            context
                .load_asset("spinetsGrad")
                .ok_or_else(|| anyhow::anyhow!("spinetsGrad asset missing"))?,
        )
    } else {
        None
    };
    let soft_brush = if gradient_layer < 2 {
        Some(
            context
                .load_asset("softBrush1")
                .ok_or_else(|| anyhow::anyhow!("softBrush1 asset missing"))?,
        )
    } else {
        None
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let effect = tile_context.effect;
        let origin = tile_context.view_tile_origin;

        // renderEffects.ls dispatch: random(100) < strength and random(3) > 1.
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(3) > 1;
        if !(passes_strength && passes_coin) {
            return Ok(());
        }

        let d = match layer_mode {
            EffectLayerMode::All => rng.random(29),
            EffectLayerMode::First => rng.random(9),
            EffectLayerMode::Second => rng.random(10) - 1 + 10,
            EffectLayerMode::Third => rng.random(10) - 1 + 20,
            EffectLayerMode::FirstAndSecond => rng.random(19),
            EffectLayerMode::SecondAndThird => rng.random(20) - 1 + 10,
        };
        let lr = 1 + i32::from(d > 9) + i32::from(d > 19);
        if level.cell_geo(world_tile, (lr - 1) as usize) != GeoType::Air {
            return Ok(());
        }

        let width = level.get_width() as i32;
        let height = level.get_height() as i32;
        let middle = tile_center(view_tile);
        let mut pnt = middle
            + Vec2::new(
                (-11 + rng.random(21)) as f32,
                (-11 + rng.random(21)) as f32,
            );
        let mut lastdir = 180.0 - 61.0 + rng.random(121) as f32;
        let mut blnd = 1.0f32;
        let mut blnd2 = 1.0f32;
        let mut wdth = 0.5f32;
        let mut searchbase = 50.0f32;
        let mut queued: Vec<([Vec2; 4], LRect, f32)> = Vec::new();

        while pnt.y < 30000.0 {
            let dir = 180.0 - 61.0 + rng.random(121) as f32;
            let dir = lerp_f32(lastdir, dir, 0.35);
            let lastpnt = pnt;
            pnt += Vec2::from_clockwise_degrees(dir) * 30.0;

            if searchbase > 0.0 {
                let mut movedir = Vec2::ZERO;
                for tst in [(-1, 0), (1, 0), (1, 1), (0, 1), (-1, 1)] {
                    let tstpnt = grid_pos(lastpnt)
                        + origin
                        + IVec2::new(tst.0, tst.1);
                    if tstpnt.x >= 0
                        && tstpnt.x < width - 2
                        && tstpnt.y >= 0
                        && tstpnt.y < height - 2
                    {
                        movedir += Vec2::new(tst.0 as f32, tst.1 as f32)
                            * effect
                                .matrix
                                .get_value(tstpnt.x as usize, tstpnt.y as usize);
                    }
                }
                pnt += movedir / 100.0 * searchbase;
                searchbase -= 1.5;
                pnt = lastpnt + move_to_point(lastpnt, pnt, 30.0);
            }

            lastdir = dir;
            let mid = (lastpnt + pnt) * 0.5;
            let cx = lingo_integer(mid.x);
            let cy = lingo_integer(mid.y);
            let mut quad = rotate_to_quad(
                cx as f32 - 10.0 * wdth,
                cy as f32 - 25.0,
                cx as f32 + 10.0 * wdth,
                cy as f32 + 25.0,
                look_at_point(lastpnt, pnt),
            );
            if rng.random(2) == 1 {
                quad = flip_quad_h(quad);
            }
            wdth += (rng.random(1000) as f32 / 1000.0) / 5.0;
            if wdth > 1.0 {
                wdth = 1.0;
            }
            let variant = rng.random(13);
            let source_rect = LRect {
                l: (variant - 1) * 20,
                t: 1,
                r: variant * 20,
                b: 51,
            };
            if require_in_bounds {
                queued.push((quad, source_rect, blnd));
            } else {
                frames.paint_layer_quad(
                    d as usize,
                    spinets_graf.as_ref(),
                    quad,
                    source_rect,
                    Some(color),
                );
                if let Some(grad) = spinets_grad.as_ref() {
                    frames.paint_root_effect_color_quad(
                        gradient_layer == 0,
                        d as usize,
                        grad.as_ref(),
                        quad,
                        source_rect,
                        0.5,
                        blnd,
                    );
                }
            }
            blnd *= 0.85;

            if blnd2 > 0.0 {
                let mid = (lastpnt + pnt) * 0.5;
                let cx = lingo_integer(mid.x);
                let cy = lingo_integer(mid.y);
                let quad = rotate_to_quad(
                    cx as f32 - 12.0,
                    cy as f32 - 36.0,
                    cx as f32 + 12.0,
                    cy as f32 + 36.0,
                    look_at_point(lastpnt, pnt),
                );
                if let Some(soft) = soft_brush.as_ref() {
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        d as usize,
                        soft.as_ref(),
                        quad,
                        soft.rect(),
                        0.5,
                        blnd2,
                    );
                }
                blnd2 -= 0.15;
            }

            let tlpos = grid_pos(pnt) + origin;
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
            for (quad, source_rect, blnd) in queued {
                frames.paint_layer_quad(
                    d as usize,
                    spinets_graf.as_ref(),
                    quad,
                    source_rect,
                    Some(color),
                );
                if let Some(grad) = spinets_grad.as_ref() {
                    frames.paint_root_effect_color_quad(
                        gradient_layer == 0,
                        d as usize,
                        grad.as_ref(),
                        quad,
                        source_rect,
                        0.5,
                        blnd,
                    );
                }
            }
        }
        Ok(())
    })
}
