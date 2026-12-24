use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    deg_to_vec_fac2, grid_pos, lerp_f32, lerp_vector, lingo_integer, move_to_point,
    rotate_to_quad, rotate_to_quad_fix, sphere_depth, tile_center, vec_to_rad, Vec2, LRect,
};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_mama_orblings(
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

    for_each_effect_tile(context, |tile_context, world_tile, _strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let origin = tile_context.view_tile_origin;
        let level = tile_context.level_on_render.level;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let lsls = layer_mode.layer_indices();

        let lsl = lsls[(rng.random(lsls.len() as i32) - 1) as usize];
        let mut layer = (lsl as i32) * 10 + rng.random(9) - 1;
        if layer == 5 {
            layer += 2;
        } else if layer == 6 {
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
        let mut lerpgradual = 0.0f32;
        while repeatflag {
            let distlerp = lerp_f32(40.0, 60.0, lerpgradual);
            lerpgradual = restrict_f(lerpgradual + 0.1, 0.0, 1.0);
            qd += deg_to_vec_fac2(orbangle, distlerp, distlerp);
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
        let mut totalt = 0i32;

        for i in 1..=points.len() {
            if i == 1 {
                let headcount = lingo_integer(
                    lerp_f32(3.0, 5.0, rng.random(100) as f32 / 100.0),
                );
                // Lingo integer division: `360 / headcount`.
                let headangleamount = (360 / headcount) as f32;
                let baseangle = vec_to_rad(move_to_point(
                    points[0],
                    points[1],
                    1.0,
                )) * 180.0
                    / std::f32::consts::PI
                    + 45.0;
                let rand = rng.random(100) as f32 / 100.0;
                for j in 1..=headcount {
                    let headangle =
                        (headangleamount * j as f32 + baseangle) % 360.0;
                    let dist = lingo_integer(lerp_f32(70.0, 40.0, rand));
                    let head = points[0]
                        + deg_to_vec_fac2(headangle, dist as f32, dist as f32);
                    // Lingo integer division: `dist / 4`.
                    let divisor = (dist / 4) as f32;
                    for k in 1..=(dist / 4) {
                        let percent = k as f32 / divisor;
                        let qd2 = lerp_vector(points[0], head, percent);
                        let thicknesspercent = if percent < 0.5 {
                            4.0 * percent * percent * percent
                        } else {
                            1.0 - ((-2.0 * percent + 2.0).powi(3)) / 2.0
                        };
                        let thicknessmax = lerp_f32(8.0, 5.0, rand);
                        let thicknessmin = lerp_f32(4.0, 2.0, rand);
                        let thickness_base = lerp_f32(
                            thicknessmax,
                            thicknessmin,
                            thicknesspercent,
                        );
                        let thickness_raw = thickness_base
                            + lerp_f32(
                                -3.0,
                                3.0,
                                rng.random(100) as f32 / 100.0,
                            );
                        let thickness = restrict_f(thickness_raw, 2.0, 20.0);
                        // `restrict` returns the integer low bound when clamped
                        // to 2, so the reference's `thickness / 5` is integer
                        // division (0) in that case.
                        let thickness2 = if thickness_raw < 2.0 {
                            0.0
                        } else {
                            sphere_depth(thickness, thickness - thickness / 5.0)
                        };
                        let quad = rotate_to_quad(
                            qd2.x - thickness,
                            qd2.y - thickness,
                            qd2.x + thickness,
                            qd2.y + thickness,
                            rng.random(360) as f32,
                        );
                        frames.paint_layer_quad(
                            layer as usize,
                            blob.as_ref(),
                            quad,
                            blob.rect(),
                            Some(color),
                        );
                        if gradient_layer < 2 {
                            frames.paint_effect_color_quad(
                                gradient_layer == 0,
                                restrict_i(layer, 0, 29) as usize,
                                blob.as_ref(),
                                quad,
                                blob.rect(),
                                0.0,
                                lerp_f32(0.0, 0.6, percent),
                            );
                        }
                        if thickness2 > 1.0 {
                            let under = LRect::from_points(
                                qd2 - Vec2::new(thickness2, thickness2),
                                qd2 + Vec2::new(thickness2, thickness2),
                            );
                            frames.paint_layer(
                                restrict_i(layer - 1, 0, 29) as usize,
                                blob.as_ref(),
                                blob.rect(),
                                under,
                                Some(color),
                            );
                            let inner = LRect::from_points(
                                qd2 - Vec2::new(thickness, thickness),
                                qd2 + Vec2::new(thickness, thickness),
                            );
                            if gradient_layer < 2 {
                                frames.paint_effect_color_quad(
                                    gradient_layer == 0,
                                    restrict_i(layer - 1, 0, 29) as usize,
                                    blob.as_ref(),
                                    inner.quad(),
                                    blob.rect(),
                                    0.0,
                                    lerp_f32(0.0, 0.6, percent) * 0.9,
                                );
                            }
                        }
                    }
                    let thickness = lerp_f32(10.0, 6.0, rand);
                    let quad = rotate_to_quad_fix(
                        head.x - thickness,
                        head.y - thickness,
                        head.x + thickness,
                        head.y + thickness,
                        rng.random(360) as f32,
                    );
                    frames.paint_layer_quad(
                        restrict_i(layer - 2, 0, 29) as usize,
                        blob.as_ref(),
                        quad,
                        blob.rect(),
                        Some(color),
                    );
                    let quad = rotate_to_quad_fix(
                        head.x - 20.0,
                        head.y - 20.0,
                        head.x + 20.0,
                        head.y + 20.0,
                        rng.random(360) as f32,
                    );
                    if gradient_layer < 2 {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            restrict_i(layer - 2, 0, 29) as usize,
                            soft_brush.as_ref(),
                            quad,
                            soft_brush.rect(),
                            0.0,
                            1.0,
                        );
                    }
                }
            } else {
                let a = points[i - 1];
                let b = points[i - 2];
                let dist = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
                for j in 1..=dist.floor() as i32 {
                    let percent = j as f32 / dist;
                    let totalpercent = totalt as f32 / totaldist;
                    let intensity = if totalpercent < 0.2 {
                        lerp_f32(0.001, 0.6, totalpercent / 0.2)
                    } else {
                        lerp_f32(0.6, 0.001, (totalpercent - 0.2) / 0.7)
                    };
                    let mut thickness = lerp_f32(
                        lerp_f32(
                            2.0,
                            8.0,
                            (i as f32 - 1.0) / points.len() as f32,
                        ),
                        lerp_f32(2.0, 8.0, i as f32 / points.len() as f32),
                        1.0 - percent,
                    );
                    thickness += lerp_f32(
                        -2.0,
                        2.0,
                        rng.random(100) as f32 / 100.0,
                    );
                    if percent > 0.95 || percent < 0.05 {
                        thickness *= 1.5;
                    }
                    let thickness2 = sphere_depth(
                        thickness,
                        thickness - thickness / 4.0,
                    );
                    let qd = lerp_vector(b, a, percent);
                    let under = LRect::from_points(
                        qd - Vec2::new(thickness2, thickness2),
                        qd + Vec2::new(thickness2, thickness2),
                    );
                    let quad = rotate_to_quad_fix(
                        qd.x - thickness,
                        qd.y - thickness,
                        qd.x + thickness,
                        qd.y + thickness,
                        rng.random(360) as f32,
                    );
                    frames.paint_layer_quad(
                        layer as usize,
                        blob.as_ref(),
                        quad,
                        blob.rect(),
                        Some(color),
                    );
                    frames.paint_layer(
                        restrict_i(layer - 1, 0, 29) as usize,
                        blob.as_ref(),
                        blob.rect(),
                        under,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            restrict_i(layer, 0, 29) as usize,
                            blob.as_ref(),
                            quad,
                            blob.rect(),
                            0.0,
                            intensity,
                        );
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            restrict_i(layer - 1, 0, 29) as usize,
                            blob.as_ref(),
                            quad,
                            blob.rect(),
                            0.0,
                            intensity * 0.9,
                        );
                    }
                    totalt += 1;
                }

                let mut thickness = lerp_f32(
                    4.0,
                    10.0,
                    (i as f32 - 1.0) / points.len() as f32,
                );
                thickness += lerp_f32(
                    -2.0,
                    3.0,
                    rng.random(100) as f32 / 100.0,
                );
                let base = points[i - 2];
                let quad = rotate_to_quad_fix(
                    base.x - thickness,
                    base.y - thickness,
                    base.x + thickness,
                    base.y + thickness,
                    rng.random(360) as f32,
                );
                frames.paint_layer_quad(
                    restrict_i(layer - 2, 0, 29) as usize,
                    blob.as_ref(),
                    quad,
                    blob.rect(),
                    Some(color),
                );
                thickness *= 2.0;
                let quad = rotate_to_quad_fix(
                    base.x - thickness,
                    base.y - thickness,
                    base.x + thickness,
                    base.y + thickness,
                    rng.random(360) as f32,
                );
                if gradient_layer < 2 {
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        restrict_i(layer - 2, 0, 29) as usize,
                        soft_brush.as_ref(),
                        quad,
                        soft_brush.rect(),
                        0.0,
                        lerp_f32(0.5, 0.3, i as f32 / points.len() as f32),
                    );
                }
            }
        }
        Ok(())
    })
}
