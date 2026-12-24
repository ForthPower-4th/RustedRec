use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    flip_quad_h, grid_pos, lerp_f32, lingo_integer, look_at_point, move_to_point, rotate_to_quad,
    tile_center, IVec2, LRect, Vec2,
};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_coral_growers(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let bush = context
        .load_asset("coralBushGraf")
        .ok_or_else(|| anyhow!("coralBushGraf asset missing"))?;
    let gradient = if gradient_layer < 2 {
        Some(
            context
                .load_asset("coralBushGrad")
                .ok_or_else(|| anyhow!("coralBushGrad asset missing"))?,
        )
    } else {
        None
    };

    for_each_effect_tile(context, |context, world_tile, strength| {
        let view_tile = context.view_tile(world_tile);
        let origin = context.view_tile_origin;
        let level = context.level_on_render.level;
        let solid_matrix = context.solid_matrix;
        let effect = context.effect;
        let frames = &mut *context.frames;
        let rng = &mut *context.rng;

        // renderEffects.ls (line 372): both random calls are evaluated (`&`).
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(3) > 1;
        if !(passes_strength && passes_coin) {
            return Ok(());
        }

        // NautilloEffects.ls (line 476)
        let d = match layer_mode {
            EffectLayerMode::All => rng.random(29),
            EffectLayerMode::First => rng.random(9),
            EffectLayerMode::Second => rng.random(10) - 1 + 10,
            EffectLayerMode::Third => rng.random(10) - 1 + 20,
            EffectLayerMode::FirstAndSecond => rng.random(19),
            EffectLayerMode::SecondAndThird => rng.random(20) - 1 + 10,
        };
        // NautilloEffects.ls (line 476)
        let lr = 1 + i32::from(d > 9) + i32::from(d > 19);
        // NautilloEffects.ls (line 571)
        if level.cell_geo(world_tile, (lr - 1) as usize) != GeoType::Air {
            return Ok(());
        }

        let matrix_width = effect.matrix.get_width() as i32;
        let matrix_height = effect.matrix.get_height() as i32;
        // NautilloEffects.ls (line 481)
        let mdpnt = tile_center(view_tile);
        // NautilloEffects.ls (line 482)
        let mut pnt = mdpnt
            + Vec2::new(
                -11.0 + rng.random(21) as f32,
                -11.0 + rng.random(21) as f32,
            );
        // NautilloEffects.ls (line 485)
        let mut lastdir = 180.0 - 10.0 + rng.random(20) as f32;
        // NautilloEffects.ls (lines 486-493)
        let mut blnd = 1.0f32;
        let mut blnd2 = 1.0f32;
        let mut wdth = 0.35f32;
        let mut searchbase = 100.0f32;
        let mut queued: Vec<([Vec2; 4], LRect, f32)> = Vec::new();

        // NautilloEffects.ls (line 562)
        while pnt.y < 30000.0 {
            // NautilloEffects.ls (line 496)
            let dir = lerp_f32(lastdir, 180.0 - 30.0 + rng.random(60) as f32, 0.35);
            // NautilloEffects.ls (lines 498-499)
            let lastpnt = pnt;
            pnt += Vec2::from_clockwise_degrees(dir) * 30.0;

            // NautilloEffects.ls (lines 512-511)
            if searchbase > 0.0 {
                let mut movedir = Vec2::ZERO;
                for tst in [
                    IVec2::new(-1, 0),
                    IVec2::new(1, 0),
                    IVec2::new(1, 1),
                    IVec2::new(0, 1),
                    IVec2::new(-1, 1),
                ] {
                    // NautilloEffects.ls (line 504)
                    let tstpnt = grid_pos(lastpnt) + origin + tst;
                    // NautilloEffects.ls (line 507)
                    if tstpnt.x >= 0
                        && tstpnt.x < matrix_width - 2
                        && tstpnt.y >= 0
                        && tstpnt.y < matrix_height - 2
                    {
                        // NautilloEffects.ls (line 506)
                        movedir += Vec2::new(tst.x as f32, tst.y as f32)
                            * effect
                                .matrix
                                .get_value(tstpnt.x as usize, tstpnt.y as usize);
                    }
                }
                // NautilloEffects.ls (lines 509-511)
                pnt += (movedir / 100.0) * searchbase;
                searchbase -= 1.5;
                pnt = lastpnt + move_to_point(lastpnt, pnt, 30.0);
            }

            // NautilloEffects.ls (line 514)
            lastdir = dir;
            // NautilloEffects.ls (lines 516-518)
            let center = (lastpnt + pnt) * 0.5;
            let cx = lingo_integer(center.x) as f32;
            let cy = lingo_integer(center.y) as f32;
            let mut quad = rotate_to_quad(
                cx - 15.0 * wdth,
                cy - 25.0,
                cx + 15.0 * wdth,
                cy + 25.0,
                look_at_point(lastpnt, pnt),
            );
            // NautilloEffects.ls (lines 522-521)
            if rng.random(2) == 1 {
                quad = flip_quad_h(quad);
            }
            // NautilloEffects.ls (lines 524-527)
            wdth += (rng.random(1000) as f32 / 1000.0) / 5.0;
            if wdth > 1.0 {
                wdth = 1.0;
            }
            // NautilloEffects.ls (line 529)
            let var = rng.random(13);
            let source_rect = LRect {
                l: (var - 1) * 20,
                t: 1,
                r: var * 20,
                b: 51,
            };

            // NautilloEffects.ls (lines 536-535)
            if require_in_bounds {
                queued.push((quad, source_rect, blnd));
            } else {
                frames.paint_layer_quad(
                    d as usize,
                    bush.as_ref(),
                    quad,
                    source_rect,
                    Some(color),
                );
                if let Some(gradient) = gradient.as_ref() {
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        d as usize,
                        gradient.as_ref(),
                        quad,
                        source_rect,
                        0.5,
                        blnd,
                    );
                }
            }
            // NautilloEffects.ls (line 538)
            blnd *= 0.7;
            // NautilloEffects.ls (lines 548-547): computes the brush quad but does
            // not call copyPixelsToEffectColor.
            if blnd2 > 0.0 {
                blnd2 -= 0.15;
            }
            // NautilloEffects.ls (line 550)
            let tlpos = grid_pos(pnt) + origin;
            // NautilloEffects.ls (lines 554-553)
            if require_in_bounds && !level.within_sky_bounds(tlpos) {
                return Ok(());
            }
            // NautilloEffects.ls (lines 560-559)
            if !level.within_level_bounds(tlpos) {
                break;
            } else if solid_matrix.solid_at(tlpos, (lr - 1) as usize) {
                break;
            }
        }

        // NautilloEffects.ls (lines 569-567)
        if require_in_bounds {
            for (quad, source_rect, blend) in queued {
                frames.paint_layer_quad(
                    d as usize,
                    bush.as_ref(),
                    quad,
                    source_rect,
                    Some(color),
                );
                if let Some(gradient) = gradient.as_ref() {
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        d as usize,
                        gradient.as_ref(),
                        quad,
                        source_rect,
                        0.5,
                        blend,
                    );
                }
            }
        }

        Ok(())
    })
}
