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

pub(in crate::render::stages::effect_stage) fn render_arm_growers(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let arm_grower = context
        .load_asset("ArmGrowerGraf")
        .ok_or_else(|| anyhow!("ArmGrowerGraf asset missing"))?;
    let soft_brush = if gradient_layer < 2 {
        Some(
            context
                .load_asset("softBrush1")
                .ok_or_else(|| anyhow!("softBrush1 asset missing"))?,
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

        // renderEffects.ls dispatch: random(100) and random(2) are both rolled.
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(2) == 1;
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

        let mdpnt = tile_center(view_tile);
        let mut pnt = mdpnt
            + Vec2::new(
                -11.0 + rng.random(21) as f32,
                -11.0 + rng.random(21) as f32,
            );
        let mut lastdir = 180.0 - 101.0 + rng.random(201) as f32;
        let mut points = vec![pnt];
        let mut queued: Vec<([Vec2; 4], LRect)> = Vec::new();

        while pnt.y < 30000.0 {
            let dir = lerp_f32(lastdir, 180.0 - 31.0 + rng.random(61) as f32, 0.75);
            let lastpnt = pnt;
            pnt += Vec2::from_clockwise_degrees(dir) * 30.0;
            lastdir = dir;

            let center = (lastpnt + pnt) * 0.5;
            let cx = lingo_integer(center.x) as f32;
            let cy = lingo_integer(center.y) as f32;
            let mut quad = rotate_to_quad(
                cx - 10.0,
                cy - 25.0,
                cx + 10.0,
                cy + 25.0,
                look_at_point(lastpnt, pnt),
            );
            if rng.random(2) == 1 {
                quad = flip_quad_h(quad);
            }
            points.push(pnt);
            let var = rng.random(13);
            let source_rect = LRect {
                l: (var - 1) * 20,
                t: 1,
                r: var * 20,
                b: 51,
            };

            if require_in_bounds {
                queued.push((quad, source_rect));
            } else {
                frames.paint_layer_quad(
                    d as usize,
                    arm_grower.as_ref(),
                    quad,
                    source_rect,
                    Some(color),
                );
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
            for (quad, source_rect) in queued {
                frames.paint_layer_quad(
                    d as usize,
                    arm_grower.as_ref(),
                    quad,
                    source_rect,
                    Some(color),
                );
            }
        }

        if points.len() > 2 {
            let count = points.len();
            for p in 1..count {
                let center = (points[p - 1] + points[p]) * 0.5;
                let cx = lingo_integer(center.x) as f32;
                let cy = lingo_integer(center.y) as f32;
                let quad = rotate_to_quad(
                    cx - 12.0,
                    cy - 36.0,
                    cx + 12.0,
                    cy + 36.0,
                    look_at_point(points[p - 1], points[p]),
                );
                if let Some(soft_brush) = soft_brush.as_ref() {
                    let blend = ((count - p + 1) as f32 / count as f32).powf(1.5);
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        d as usize,
                        soft_brush.as_ref(),
                        quad,
                        soft_brush.rect(),
                        0.5,
                        blend,
                    );
                }
            }
        }

        Ok(())
    })
}
