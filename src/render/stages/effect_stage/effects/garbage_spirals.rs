use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    give_dir_for_90_degr_to_line, grid_pos, lerp_f32, lingo_integer, look_at_point, move_to_point,
    rotate_to_quad, tile_center, IVec2, LRect, Vec2,
};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;
use crate::render::stages::structs::LayerFrames;

pub(in crate::render::stages::effect_stage) fn render_garbage_spirals(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();

    let pxl = context
        .load_asset("pxl")
        .ok_or_else(|| anyhow!("pxl asset missing"))?;

    let paint_quad = |frames: &mut LayerFrames, depth: i32, quad: [Vec2; 4]| {
        frames.paint_layer_quad(depth, pxl.as_ref(), quad, pxl.rect(), Some(color));
    };
    let paint_gradient = |frames: &mut LayerFrames,
                          depth: i32,
                          quad: [Vec2; 4],
                          blend: f32| {
        if gradient_layer < 2 {
            frames.paint_effect_color_quad(
                gradient_layer == 0,
                depth,
                pxl.as_ref(),
                quad,
                pxl.rect(),
                0.5,
                blend,
            );
        }
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let origin = tile_context.view_tile_origin;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let effect = tile_context.effect;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;

        // renderEffects.ls dispatch: random(100) and random(6) are both rolled.
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(6) == 1;
        if !(passes_strength && passes_coin) {
            return Ok(());
        }

        let mut frontwall = 1i32;
        let mut backwall = 29i32;
        let d0 = match layer_mode {
            EffectLayerMode::All => {
                let d = rng.random(29);
                if d <= 5 {
                    backwall = 5;
                } else {
                    frontwall = 6;
                }
                d
            }
            EffectLayerMode::First => {
                let d = rng.random(9);
                if d <= 5 {
                    backwall = 5;
                } else {
                    frontwall = 6;
                }
                d
            }
            EffectLayerMode::Second => rng.random(10) - 1 + 10,
            EffectLayerMode::Third => rng.random(10) - 1 + 20,
            EffectLayerMode::FirstAndSecond => {
                let d = rng.random(19);
                if d <= 5 {
                    backwall = 5;
                } else {
                    frontwall = 6;
                }
                d
            }
            EffectLayerMode::SecondAndThird => rng.random(20) - 1 + 10,
        };
        let lr = 1 + i32::from(d0 > 9) + i32::from(d0 > 19);
        if level.cell_geo(world_tile, (lr - 1) as usize) != GeoType::Air {
            return Ok(());
        }

        let mdpnt = tile_center(view_tile);
        let mut pnt = mdpnt
            + Vec2::new(
                -11.0 + rng.random(21) as f32,
                -11.0 + rng.random(21) as f32,
            );
        let mut dir = rng.random(360) as f32;
        let mut diradd = 40.0 + rng.random(20) as f32;
        if rng.random(2) == 1 {
            diradd = -diradd;
        }
        let mut grav = -0.7f32;
        let mut spiralwait = 15.0 + rng.random(15) as f32;
        let mut spiral = 1.0f32;
        let mut searchbase = -8.0f32;
        let losespiraltime = 60.0 + rng.random(300) as f32;
        let mut spiralfac = lerp_f32(
            0.95,
            0.91,
            (strength / 100.0) * (rng.random(1000) as f32 / 1000.0),
        );
        let dpthspeed =
            lerp_f32(-1.0, 1.0, rng.random(1000) as f32 / 1000.0) / 20.0;
        let mut d = d0 as f32;
        let initial_d = d0;
        let mut conpoints: Vec<(Vec2, f32, f32)> = vec![(pnt, d, 0.0)];
        let mut points: Vec<(Vec2, f32, f32)> = vec![(pnt, d, 1.0)];
        let mut cntr = 0i32;
        let width = level.get_width() as i32;
        let height = level.get_height() as i32;
        let search_dirs = [
            IVec2::new(-1, 0),
            IVec2::new(1, 0),
            IVec2::new(1, 1),
            IVec2::new(0, 1),
            IVec2::new(-1, 1),
        ];

        while pnt.y < 30000.0 {
            cntr += 1;
            dir += diradd;
            diradd *= spiralfac;
            spiralfac += 0.0013;
            if spiralfac > 0.993 {
                spiralfac = 0.993;
            }
            let lastpnt = pnt;
            let spiral_sqrt = spiral.powf(0.5);
            pnt += Vec2::from_clockwise_degrees(dir) * 3.0 * spiral_sqrt;
            spiralwait -= 1.0;

            if spiralwait < 0.0 {
                let mut movedir = Vec2::ZERO;
                for dst in 1..=7 {
                    for tst in search_dirs {
                        let tstpnt = grid_pos(lastpnt) + origin + tst * dst;
                        if tstpnt.x >= 0
                            && tstpnt.x < width - 2
                            && tstpnt.y >= 0
                            && tstpnt.y < height - 2
                        {
                            movedir += Vec2::new(tst.x as f32, tst.y as f32)
                                * effect
                                    .matrix
                                    .get_value(tstpnt.x as usize, tstpnt.y as usize);
                        }
                    }
                }
                pnt += (movedir / 4600.0) * searchbase * (1.0 - spiral_sqrt);
                searchbase += 0.15;
                if searchbase > 12.0 {
                    searchbase = 12.0;
                }
                pnt.y += grav * (1.0 - spiral_sqrt);
                grav += 0.2 * (1.0 - spiral_sqrt);
                spiral -= 1.0 / losespiraltime;
                if spiral < 0.0 {
                    spiral = 0.0;
                    d += dpthspeed;
                    if d < frontwall as f32 {
                        d = frontwall as f32;
                    } else if d > backwall as f32 {
                        d = backwall as f32;
                    }
                }
            }

            if (rng.random(1000) as f32) < spiral.powi(4) * 1000.0 {
                conpoints.push((pnt, d, cntr as f32));
            }
            pnt = lastpnt + move_to_point(lastpnt, pnt, 3.0);
            points.push((pnt, d, spiral));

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

        let conpoint_count = conpoints.len();
        for cntr_idx in 1..=conpoint_count {
            let a = conpoints[(rng.random(conpoint_count as i32) - 1) as usize].0;
            let blnd = 1.0
                - (conpoints[cntr_idx - 1].2 / points.len() as f32)
                    .clamp(0.0, 1.0)
                    .powf(1.3);
            let used =
                lingo_integer(conpoints[cntr_idx - 1].1).clamp(frontwall, backwall);
            if rng.random(10) == 1 {
                let depth_roll = rng.random(100);
                let inner = rng.random(depth_roll);
                let qd = LRect {
                    l: lingo_integer(a.x),
                    t: lingo_integer(a.y),
                    r: lingo_integer(a.x + 1.0),
                    b: lingo_integer(a.y + inner as f32),
                };
                frames.paint_layer(initial_d, pxl.as_ref(), pxl.rect(), qd, Some(color));
                paint_gradient(frames, used, qd.quad(), blnd);
            } else {
                let b = conpoints[(rng.random(conpoint_count as i32) - 1) as usize].0;
                let dir2 = move_to_point(a, b, 1.0);
                let perp = give_dir_for_90_degr_to_line(-dir2, dir2) * 0.5;
                let qd = [a - perp, a + perp, b + perp, b - perp];
                paint_quad(frames, initial_d, qd);
                paint_gradient(frames, used, qd, blnd);
            }
        }

        let point_count = points.len();
        let mut lastpnt = points[0].0;
        let mut lastused = initial_d;
        for q in 1..=point_count {
            let pnt_q = points[q - 1].0;
            let center = (lastpnt + pnt_q) * 0.5;
            let cx = lingo_integer(center.x) as f32;
            let cy = lingo_integer(center.y) as f32;
            let qd = rotate_to_quad(
                cx - 1.0,
                cy - 2.0,
                cx + 1.0,
                cy + 2.0,
                look_at_point(lastpnt, pnt_q),
            );
            let used = lingo_integer(points[q - 1].1).clamp(frontwall, backwall);
            let ratio = (q as f32 / point_count as f32).clamp(0.0, 1.0);
            let blnd = lerp_f32(1.0 - ratio.powf(1.3), 0.5, points[q - 1].2);

            paint_quad(frames, used, qd);
            paint_gradient(frames, used, qd, blnd);
            if lastused != used {
                paint_quad(frames, lastused, qd);
                paint_gradient(frames, lastused, qd, blnd);
            }
            lastused = used;
            lastpnt = pnt_q;
        }

        Ok(())
    })
}
