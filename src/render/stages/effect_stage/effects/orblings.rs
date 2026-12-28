use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    deg_to_vec_fac2, grid_pos, lerp_f32, lerp_vector, tile_center, Vec2, LRect,
};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_orblings(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let blob = context
        .load_asset("blob")
        .ok_or_else(|| anyhow!("blob asset missing"))?;
    let soft_brush = context
        .load_asset("softBrush1")
        .ok_or_else(|| anyhow!("softBrush1 asset missing"))?;

    let restrict_f = |value: f32, low: f32, high: f32| {
        if value < low {
            low
        } else if value > high {
            high
        } else {
            value
        }
    };
    let restrict_i = |value: i32, low: i32, high: i32| {
        if value < low {
            low
        } else if value > high {
            high
        } else {
            value
        }
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let origin = tile_context.view_tile_origin;
        let level = tile_context.level_on_render.level;
        let level_on_render = tile_context.level_on_render;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let lsls = layer_mode.layer_indices();

        // renderEffects.ls dispatch: both rolls are evaluated before the &&.
        let strength_roll = rng.random(100) as f32;
        let third_roll = rng.random(3);
        if !(strength_roll < strength && third_roll == 1) {
            return Ok(());
        }

        let lsl = lsls[(rng.random(lsls.len() as i32) - 1) as usize];
        let mut layer = (lsl as i32) * 10 + rng.random(9) - 1;
        if layer == 5 {
            layer += 1;
        }
        if level.cell_geo(world_tile, lsl) != GeoType::Air {
            return Ok(());
        }

        let mut midpoint = tile_center(view_tile);
        midpoint += Vec2::new(
            lerp_f32(-10.0, 10.0, rng.random(100) as f32 / 100.0),
            lerp_f32(-10.0, 10.0, rng.random(100) as f32 / 100.0),
        );
        let mut repeatflag = true;
        let mut qd = midpoint;
        let mut points = vec![qd];
        let mut orbangle =
            lerp_f32(135.0, 225.0, rng.random(100) as f32 / 100.0);
        while repeatflag {
            qd += deg_to_vec_fac2(orbangle, 20.0, 20.0);
            orbangle = lerp_f32(135.0, 225.0, rng.random(100) as f32 / 100.0);
            points.push(qd);
            let cell = grid_pos(qd) + origin;
            if !level.within_sky_bounds(cell) {
                if require_in_bounds {
                    return Ok(());
                }
                repeatflag = false;
            }
            if level.cell_geo(cell, lsl) == GeoType::Solid {
                repeatflag = false;
            }
        }

        let mut totaldist = 0.0f32;
        for t in 2..=points.len() {
            let a = points[t - 1];
            let b = points[t - 2];
            totaldist += ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
        }
        let randomintensity =
            lerp_f32(0.5, 0.7, rng.random(100) as f32 / 100.0);
        let mut totalt = 1i32;

        for t in 1..=points.len() {
            if t == 1 {
                let pt = points[t - 1];
                if rng.random(15) == 1 {
                    let orb = level_on_render
                        .load_member("orblingGraf")
                        .ok_or_else(|| anyhow!("orblingGraf asset missing"))?;
                    let rect = LRect::from_points(
                        pt - Vec2::new(5.0, 7.0),
                        pt + Vec2::new(5.0, 7.0),
                    );
                    frames.paint_layer(
                        layer as usize,
                        orb.as_ref(),
                        orb.rect(),
                        rect,
                        Some(color),
                    );
                } else {
                    let rect = LRect::from_points(
                        pt - Vec2::new(5.0, 5.0),
                        pt + Vec2::new(5.0, 5.0),
                    );
                    frames.paint_layer(
                        layer as usize,
                        blob.as_ref(),
                        blob.rect(),
                        rect,
                        Some(color),
                    );
                }
                if gradient_layer < 2 {
                    let rect = LRect::from_points(
                        pt - Vec2::new(10.0, 10.0),
                        pt + Vec2::new(10.0, 10.0),
                    );
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        layer as usize,
                        soft_brush.as_ref(),
                        rect.quad(),
                        soft_brush.rect(),
                        0.0,
                        1.0,
                    );
                }
            }
            if t > 1 {
                let a = points[t - 1];
                let b = points[t - 2];
                let dist = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
                for t2 in 1..=dist.floor() as i32 {
                    let lerppercent = totalt as f32 / totaldist;
                    let qdsize = lerp_f32(
                        1.0,
                        lerp_f32(2.0, 4.0, strength / 100.0),
                        lerppercent,
                    );
                    let intensitylerp =
                        lerp_f32(randomintensity, 0.0, lerppercent);
                    let qdsize = restrict_f(
                        qdsize
                            + lerp_f32(
                                -2.0,
                                2.0,
                                rng.random(100) as f32 / 100.0,
                            ),
                        1.0,
                        6.0,
                    );
                    let center = lerp_vector(b, a, t2 as f32 / dist);
                    let rect = LRect::from_points(
                        center - Vec2::new(qdsize, qdsize),
                        center + Vec2::new(qdsize, qdsize),
                    );
                    frames.paint_layer(
                        layer as usize,
                        blob.as_ref(),
                        blob.rect(),
                        rect,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            layer as usize,
                            blob.as_ref(),
                            rect.quad(),
                            blob.rect(),
                            0.0,
                            intensitylerp,
                        );
                    }
                    if t2 == 1 {
                        let center = lerp_vector(b, a, t2 as f32 / dist);
                        let rect = LRect::from_points(
                            center - Vec2::new(qdsize * 1.5, qdsize * 1.5),
                            center + Vec2::new(qdsize * 1.5, qdsize * 1.5),
                        );
                        if t == 2 {
                            let qdsize = restrict_f(qdsize, 1.0, 2.0);
                            let center = lerp_vector(b, a, t2 as f32 / dist);
                            let rect = LRect::from_points(
                                center - Vec2::new(qdsize * 2.0, qdsize * 2.0),
                                center + Vec2::new(qdsize * 2.0, qdsize * 2.0),
                            );
                            if rng.random(2) == 1 {
                                frames.paint_layer(
                                    restrict_i(layer - 1, 0, 29) as usize,
                                    blob.as_ref(),
                                    blob.rect(),
                                    rect,
                                    Some(color),
                                );
                            }
                        } else {
                            let depth = restrict_i(layer - 1, 0, 29);
                            frames.paint_layer(
                                depth as usize,
                                blob.as_ref(),
                                blob.rect(),
                                rect,
                                Some(color),
                            );
                            if gradient_layer < 2 {
                                frames.paint_effect_color_quad(
                                    gradient_layer == 0,
                                    depth as usize,
                                    blob.as_ref(),
                                    rect.quad(),
                                    blob.rect(),
                                    0.5,
                                    lerp_f32(0.3, 0.0, lerppercent),
                                );
                            }
                        }
                    }
                    totalt += 1;
                }
            }
        }
        Ok(())
    })
}
