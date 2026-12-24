use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    flip_quad_h, grid_pos, lerp_f32, lingo_integer, look_at_point, rotate_to_quad, tile_center,
    LRect, Vec2,
};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_meat_growers(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let bush = context
        .load_asset("meatGrowGraf")
        .ok_or_else(|| anyhow!("meatGrowGraf asset missing"))?;
    let gradient = if gradient_layer < 2 {
        Some(
            context
                .load_asset("meatGrowGrad")
                .ok_or_else(|| anyhow!("meatGrowGrad asset missing"))?,
        )
    } else {
        None
    };

    for_each_effect_tile(context, |context, world_tile, strength| {
        let view_tile = context.view_tile(world_tile);
        let origin = context.view_tile_origin;
        let level = context.level_on_render.level;
        let solid_matrix = context.solid_matrix;
        let frames = &mut *context.frames;
        let rng = &mut *context.rng;

        // renderEffects.ls (line 380): both random calls are evaluated (`&`).
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(3) > 1;
        if !(passes_strength && passes_coin) {
            return Ok(());
        }

        // NautilloEffects.ls (line 246)
        let d = match layer_mode {
            EffectLayerMode::All => rng.random(29),
            EffectLayerMode::First => rng.random(9),
            EffectLayerMode::Second => rng.random(10) - 1 + 10,
            EffectLayerMode::Third => rng.random(10) - 1 + 20,
            EffectLayerMode::FirstAndSecond => rng.random(19),
            EffectLayerMode::SecondAndThird => rng.random(20) - 1 + 10,
        };
        // NautilloEffects.ls (line 246)
        let lr = 1 + i32::from(d > 9) + i32::from(d > 19);
        // NautilloEffects.ls (line 332)
        if level.cell_geo(world_tile, (lr - 1) as usize) != GeoType::Air {
            return Ok(());
        }

        // NautilloEffects.ls (line 251)
        let mdpnt = tile_center(view_tile);
        // NautilloEffects.ls (line 252)
        let mut pnt = mdpnt
            + Vec2::new(
                -11.0 + rng.random(21) as f32,
                -11.0 + rng.random(21) as f32,
            );
        // NautilloEffects.ls (line 255)
        let mut lastdir = 180.0 - 100.0 + rng.random(200) as f32;
        // NautilloEffects.ls (lines 256-263)
        let mut blnd = 1.0f32;
        let mut blnd2 = 1.0f32;
        let mut wdth = 0.3f32;
        let mut queued: Vec<([Vec2; 4], LRect, f32)> = Vec::new();

        // NautilloEffects.ls (line 321)
        while pnt.y < 30000.0 {
            // NautilloEffects.ls (line 266)
            let dir = lerp_f32(lastdir, 180.0 - 200.0 + rng.random(400) as f32, 0.25);
            // NautilloEffects.ls (lines 268-269)
            let lastpnt = pnt;
            pnt += Vec2::from_clockwise_degrees(dir) * 30.0;

            // NautilloEffects.ls (line 273)
            lastdir = dir;
            // NautilloEffects.ls (lines 275-277)
            let center = (lastpnt + pnt) * 0.5;
            let cx = lingo_integer(center.x) as f32;
            let cy = lingo_integer(center.y) as f32;
            let mut quad = rotate_to_quad(
                cx - 30.0 * wdth,
                cy - 25.0,
                cx + 30.0 * wdth,
                cy + 25.0,
                look_at_point(lastpnt, pnt),
            );
            // NautilloEffects.ls (lines 281-280)
            if rng.random(2) == 1 {
                quad = flip_quad_h(quad);
            }
            // NautilloEffects.ls (lines 283-286)
            wdth += (rng.random(1000) as f32 / 1000.0) / 5.0;
            if wdth > 1.0 {
                wdth = 1.0;
            }
            // NautilloEffects.ls (line 288)
            let var = rng.random(13);
            let source_rect = LRect {
                l: (var - 1) * 60,
                t: 1,
                r: var * 60,
                b: 51,
            };

            // NautilloEffects.ls (lines 295-294)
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
            // NautilloEffects.ls (line 297)
            blnd *= 0.9;
            // NautilloEffects.ls (lines 307-306): computes the brush quad but does
            // not call copyPixelsToEffectColor.
            if blnd2 > 0.0 {
                blnd2 -= 0.15;
            }
            // NautilloEffects.ls (line 309)
            let tlpos = grid_pos(pnt) + origin;
            // NautilloEffects.ls (lines 313-312)
            if require_in_bounds && !level.within_sky_bounds(tlpos) {
                return Ok(());
            }
            // NautilloEffects.ls (lines 319-318)
            if !level.within_level_bounds(tlpos) {
                break;
            } else if solid_matrix.solid_at(tlpos, (lr - 1) as usize) {
                break;
            }
        }

        // NautilloEffects.ls (lines 329-327)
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
