use anyhow::{Context, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{LRect, Vec2, grid_pos, look_at_point, tile_center};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_left_facing_kelp(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let source = context
        .load_asset("sidekelpgraf")
        .context("sidekelpgraf asset missing")?;
    let gradient = if gradient_layer < 2 {
        Some(
            context
                .load_asset("sidekelpgrad")
                .context("sidekelpgrad asset missing")?,
        )
    } else {
        None
    };
    let soft_brush = if gradient_layer < 2 {
        Some(
            context
                .load_asset("softBrush1")
                .context("softBrush1 asset missing")?,
        )
    } else {
        None
    };

    for_each_effect_tile(context, |context, world_tile, strength| {
        let view_tile = context.view_tile(world_tile);
        let origin = context.view_tile_origin;
        let level = context.level_on_render.level;
        let solid_matrix = context.solid_matrix;
        let rng = &mut *context.rng;

        // renderEffects.ls dispatch: random(100) < strength and random(2) = 1.
        // Both draws happen before the effect-specific RNG work.
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(2) == 1;
        if !(passes_strength && passes_coin) {
            return Ok(());
        }

        let frames = &mut *context.frames;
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

        let middle = tile_center(view_tile);
        let mut pnt =
            middle + Vec2::new(-11.0 + rng.random(21) as f32, -11.0 + rng.random(21) as f32);
        let mut last_dir = 180.0 - 101.0 + rng.random(201) as f32;
        let mut blnd = 1.0f32;
        let _blnd2 = 1.0f32;
        let mut queued: Vec<([Vec2; 4], LRect, f32)> = Vec::new();
        let mut last_pnt = pnt;

        while pnt.y < 30000.0 {
            let dir = 180.0 - 31.0 + rng.random(61) as f32;
            let dir = crate::geometry::lerp_f32(last_dir, dir, 0.75);
            last_pnt = pnt;
            pnt += Vec2::from_clockwise_degrees(dir) * 30.0;
            last_dir = dir;

            let rctr = (last_pnt + pnt) * 0.5;
            let quad = LRect::from_point_offset(rctr, -30, -25, 30, 25)
                .rotated_quad(look_at_point(last_pnt, pnt));
            let var = rng.random(13);
            let source_rect = LRect {
                l: (var - 1) * 40,
                t: 1,
                r: var * 40,
                b: 51,
            };

            if require_in_bounds {
                queued.push((quad, source_rect, blnd));
            } else {
                frames.paint_layer_quad(
                    d as usize,
                    source.as_ref(),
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

            blnd *= 0.85;
            let tlpos = grid_pos(pnt) + origin;
            if require_in_bounds && !level.within_sky_bounds(tlpos) {
                return Ok(());
            }
            if !level.within_level_bounds(tlpos) {
                break;
            }
            if solid_matrix.solid_at(tlpos, (lr - 1) as usize) {
                break;
            }
        }

        if require_in_bounds {
            for (quad, source_rect, blend) in queued {
                frames.paint_layer_quad(
                    d as usize,
                    source.as_ref(),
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

        if _blnd2 > 0.0 {
            let rctr = (last_pnt + pnt) * 0.5;
            let quad = LRect::from_point_offset(rctr, -12, -36, 12, 36)
                .rotated_quad(look_at_point(last_pnt, pnt));
            if let Some(soft_brush) = soft_brush.as_ref() {
                frames.paint_effect_color_quad(
                    gradient_layer == 0,
                    d as usize,
                    soft_brush.as_ref(),
                    quad,
                    soft_brush.rect(),
                    0.5,
                    _blnd2,
                );
            }
        }

        Ok(())
    })
}
