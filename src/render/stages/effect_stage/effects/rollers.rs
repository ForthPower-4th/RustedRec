use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    grid_pos, lingo_integer, look_at_point, move_to_point, rotate_to_quad, tile_center, LRect, Vec2,
};
use crate::image_util::ColorRGB;
use crate::level::GeoType;
use crate::render::image::Ink;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;
use crate::render::stages::structs::LayerFrames;

pub(in crate::render::stages::effect_stage) fn render_rollers(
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
    let rust_dot = context
        .load_asset("rustDot")
        .ok_or_else(|| anyhow!("rustDot asset missing"))?;

    enum Queued {
        Rail {
            used: i32,
            quad: [Vec2; 4],
        },
        Seed {
            seedlr: i32,
            rect: LRect,
            second: Option<i32>,
        },
    }

    let paint_rail = |frames: &mut LayerFrames, used: i32, quad: [Vec2; 4]| {
        frames.paint_layer_quad(used, pxl.as_ref(), quad, pxl.rect(), Some(color));
    };
    let paint_dot_seed = |frames: &mut LayerFrames, seedlr: i32, rect: LRect| {
        frames.paint_layer_copy(
            seedlr,
            rust_dot.as_ref(),
            rust_dot.rect(),
            rect,
            Ink::BackgroundTransparent,
            Some(color),
        );
        if gradient_layer < 2 {
            frames.paint_effect_color_quad(
                gradient_layer == 0,
                seedlr,
                rust_dot.as_ref(),
                rect.quad(),
                rust_dot.rect(),
                0.8,
                1.0,
            );
        }
    };
    let paint_pt_seed = |frames: &mut LayerFrames,
                          seedlr: i32,
                          rect: LRect,
                          seed_color: ColorRGB| {
        frames.paint_layer(seedlr, pxl.as_ref(), pxl.rect(), rect, Some(seed_color));
    };
    let paint_pt_seed_gradient = |frames: &mut LayerFrames, seedlr: i32, rect: LRect| {
        if gradient_layer < 2 {
            frames.paint_effect_color_quad(
                gradient_layer == 0,
                seedlr,
                pxl.as_ref(),
                rect.quad(),
                pxl.rect(),
                0.8,
                1.0,
            );
        }
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let origin = tile_context.view_tile_origin;
        let level = tile_context.level_on_render.level;
        let solid_matrix = tile_context.solid_matrix;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;

        // renderEffects.ls dispatch: random(100) and random(5) are both rolled.
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(5) == 1;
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
        let mut diradd = (10 + rng.random(30)) as f32 * 0.3;
        if rng.random(2) == 1 {
            diradd = -diradd;
        }
        let mut dspeed = (-11 + rng.random(21)) as f32 / 100.0;
        let mut d = d0 as f32;
        let mut lastused = d0;
        let mut grav = 0.7f32;
        let mut points: Vec<(Vec2, i32)> = vec![(pnt, d0)];
        let mut seedchance = 1.0f32;
        let mut queued: Vec<Queued> = Vec::new();

        while pnt.y < 30000.0 {
            dir = dir - 11.0 + rng.random(21) as f32 + diradd;
            dspeed = (dspeed + (-11.0 + rng.random(21) as f32) / 1000.0).clamp(-0.1, 0.1);
            d += dspeed;
            if d < frontwall as f32 {
                d = frontwall as f32;
                dspeed = rng.random(10) as f32 / 100.0;
            } else if d > backwall as f32 {
                d = backwall as f32;
                dspeed = -(rng.random(10) as f32) / 100.0;
            }
            let lastpnt = pnt;
            pnt += Vec2::from_clockwise_degrees(dir) * 5.0;
            pnt.y += grav;
            grav += 0.001;

            let center = (lastpnt + pnt) * 0.5;
            let cx = lingo_integer(center.x) as f32;
            let cy = lingo_integer(center.y) as f32;
            let qd = rotate_to_quad(
                cx - 1.5,
                cy - 3.5,
                cx + 1.5,
                cy + 3.5,
                look_at_point(lastpnt, pnt),
            );
            let used = lingo_integer(d).clamp(frontwall, backwall);

            if seedchance > 0.0 {
                for _ in 0..8 {
                    if (rng.random(1000) as f32) < seedchance.powf(1.5) * 1000.0 {
                        let seed_pos = pnt
                            + move_to_point(
                                pnt,
                                lastpnt,
                                pnt.distance(lastpnt) * rng.random(1000) as f32 / 1000.0,
                            )
                            + Vec2::from_clockwise_degrees(rng.random(360) as f32)
                                * rng.random(3) as f32;
                        let mut seedlr = (used - 2 + rng.random(3)).clamp(frontwall, backwall);
                        let seed_rect = LRect::from_point_offset(seed_pos, 0, 0, 0, 0);
                        if require_in_bounds {
                            let mut second = None;
                            if rng.random(3) > 1 {
                                second = Some((seedlr - 1).clamp(frontwall, backwall));
                            }
                            queued.push(Queued::Seed {
                                seedlr,
                                rect: seed_rect,
                                second,
                            });
                        } else {
                            paint_dot_seed(frames, seedlr, seed_rect.inflated(2));
                            if rng.random(3) > 1 {
                                seedlr = (seedlr - 1).clamp(frontwall, backwall);
                                let dest = seed_rect.inflated(1);
                                paint_pt_seed(frames, seedlr, dest, color);
                                paint_pt_seed_gradient(frames, seedlr, dest);
                            } else {
                                paint_pt_seed(
                                    frames,
                                    seedlr,
                                    seed_rect.inflated(1),
                                    ColorRGB::new(255, 0, 0),
                                );
                            }
                        }
                    }
                }
            }

            seedchance -= rng.random(100) as f32 / 2200.0;
            points.push((pnt, used));

            if require_in_bounds {
                queued.push(Queued::Rail { used, quad: qd });
            } else {
                paint_rail(frames, used, qd);
            }
            if lastused != used {
                if require_in_bounds {
                    queued.push(Queued::Rail {
                        used: lastused,
                        quad: qd,
                    });
                } else {
                    paint_rail(frames, lastused, qd);
                }
            }
            lastused = used;

            let tlpos = grid_pos(pnt) + origin;
            if require_in_bounds && !level.within_sky_bounds(tlpos) {
                return Ok(());
            }
            if !level.within_level_bounds(tlpos) {
                break;
            } else {
                let used_lr = 1 + i32::from(used > 9) + i32::from(used > 19);
                if solid_matrix.solid_at(tlpos, (used_lr - 1) as usize) {
                    break;
                }
            }
        }

        if require_in_bounds {
            for item in queued {
                match item {
                    Queued::Rail { used, quad } => paint_rail(frames, used, quad),
                    Queued::Seed {
                        seedlr,
                        rect,
                        second,
                    } => {
                        paint_dot_seed(frames, seedlr, rect.inflated(2));
                        match second {
                            Some(second) => {
                                let dest = rect.inflated(1);
                                paint_pt_seed(frames, second, dest, color);
                                paint_pt_seed_gradient(frames, second, dest);
                            }
                            None => {
                                paint_pt_seed(
                                    frames,
                                    seedlr,
                                    rect.inflated(1),
                                    ColorRGB::new(255, 0, 0),
                                );
                            }
                        }
                    }
                }
            }
        }

        if points.len() > 2 {
            let count = points.len();
            for p in 1..count {
                let center = (points[p - 1].0 + points[p].0) * 0.5;
                let cx = lingo_integer(center.x) as f32;
                let cy = lingo_integer(center.y) as f32;
                let qd = rotate_to_quad(
                    cx - 1.5,
                    cy - 3.5,
                    cx + 1.5,
                    cy + 3.5,
                    look_at_point(points[p - 1].0, points[p].0),
                );
                if gradient_layer < 2 {
                    let blend = ((count as f32 - p as f32 + 1.0) / count as f32).powf(1.5);
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        points[p - 1].1,
                        pxl.as_ref(),
                        qd,
                        pxl.rect(),
                        0.8,
                        blend,
                    );
                }
            }
        }

        Ok(())
    })
}
