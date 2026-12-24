use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    deg_to_vec_fac2, grid_pos, lerp_f32, lerp_vector, lingo_integer, rotate_pnt_from_origo,
    rotate_rect_around_point, tile_center, LRect, Vec2,
};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_smoke_weeds(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let stem = context
        .load_asset("smokeWeedStem")
        .ok_or_else(|| anyhow::anyhow!("smokeWeedStem asset missing"))?;
    let dangle = context
        .load_asset("SmokeWeedDangle")
        .ok_or_else(|| anyhow::anyhow!("SmokeWeedDangle asset missing"))?;
    let flower = context
        .load_asset("SmokeWeedFlowerGraf")
        .ok_or_else(|| anyhow::anyhow!("SmokeWeedFlowerGraf asset missing"))?;

    for_each_effect_tile(context, |context, world_tile, _strength| {
        let view_tile = context.view_tile(world_tile);
        let origin = context.view_tile_origin;
        let level = context.level_on_render.level;
        let rng = &mut *context.rng;

        let lr = match layer_mode {
            EffectLayerMode::All => rng.random(3),
            EffectLayerMode::First => 1,
            EffectLayerMode::Second => 2,
            EffectLayerMode::Third => 3,
            EffectLayerMode::FirstAndSecond => rng.random(2),
            EffectLayerMode::SecondAndThird => rng.random(2) + 1,
        };
        let dmax = lr * 10 - 1;
        let (dmin, dmin2) = if lr == 1 {
            (lr * 10 - 4, lr * 10 - 9)
        } else {
            (lr * 10 - 9, lr * 10 - 9)
        };
        let layer_index = (lr - 1) as usize;
        if level.cell_geo(world_tile, layer_index) != GeoType::Air {
            return Ok(());
        }

        let frames = &mut *context.frames;

        let midpoint = tile_center(view_tile)
            + Vec2::new(
                lerp_f32(-5.0, 5.0, rng.random(100) as f32 / 100.0),
                lerp_f32(-10.0, 10.0, rng.random(100) as f32 / 100.0),
            );
        let mut qd = midpoint;
        let mut plantangle = lerp_f32(120.0, 240.0, rng.random(100) as f32 / 100.0);
        let initialplantangle = plantangle;
        let mut points = vec![midpoint];
        let mut repeatflag = true;
        let mut plantoffset = lerp_f32(5.0, 10.0, rng.random(100) as f32 / 100.0);
        let mut behaviourtimer = rng.random(5) + 2;
        let mut behaviourwaitflag = true;
        let mut behaviourchooser = 0i32;
        let mut needschoice = false;
        let mut behaviourpermittedlifetime = 0i32;
        let mut plantbias = 0.0f32;
        let mut curlbias = 0i32;
        let mut curltightness = 0.0f32;

        while repeatflag {
            if behaviourtimer < 1 && behaviourwaitflag {
                behaviourchooser = (rng.random(4) - 1).clamp(1, 4);
                behaviourwaitflag = false;
            }

            if behaviourwaitflag {
                qd += deg_to_vec_fac2(plantangle, plantoffset, plantoffset);
                points.push(qd);
                plantangle = (plantangle
                    + lerp_f32(155.0, 205.0, rng.random(100) as f32 / 100.0))
                    / 2.0;
                plantoffset = lerp_f32(5.0, 10.0, rng.random(100) as f32 / 100.0);
                behaviourtimer -= 1;
                needschoice = true;
            } else {
                if behaviourchooser == 3 {
                    if needschoice {
                        behaviourpermittedlifetime = 3 + rng.random(6);
                        if plantangle > 180.0 {
                            plantbias = plantangle
                                + (lerp_f32(95.0, 140.0, rng.random(100) as f32 / 100.0)
                                    % 360.0);
                        } else {
                            plantbias = plantangle
                                - (lerp_f32(95.0, 140.0, rng.random(100) as f32 / 100.0)
                                    % 360.0);
                        }
                    }
                    if behaviourpermittedlifetime < 3 + behaviourtimer {
                        plantangle = (plantangle
                            * ((1 + behaviourpermittedlifetime) - behaviourtimer) as f32
                            + lerp_f32(155.0, 205.0, rng.random(100) as f32 / 100.0))
                            / ((2 + behaviourpermittedlifetime) - behaviourtimer) as f32;
                    } else {
                        plantangle = (plantangle * 3.0 + plantbias) / 4.0
                            + (lerp_f32(-10.0, 10.0, rng.random(100) as f32 / 100.0)
                                % 360.0);
                    }
                    plantoffset = lerp_f32(5.0, 8.0, rng.random(100) as f32 / 100.0);
                    qd += deg_to_vec_fac2(plantangle, plantoffset, plantoffset);
                    points.push(qd);
                    behaviourtimer += 1;
                } else if behaviourchooser == 2 {
                    if needschoice {
                        behaviourpermittedlifetime = 10 + rng.random(4);
                        plantbias = plantangle;
                        curlbias = rng.random(2);
                        curltightness = (16 + rng.random(16)) as f32;
                    }
                    if curlbias == 1 {
                        plantangle -= lerp_f32(
                            curltightness - 6.0,
                            curltightness + 6.0,
                            rng.random(100) as f32 / 100.0,
                        );
                    } else {
                        plantangle += lerp_f32(
                            curltightness - 6.0,
                            curltightness + 6.0,
                            rng.random(100) as f32 / 100.0,
                        );
                    }
                    plantoffset = lerp_f32(3.0, 10.0, rng.random(100) as f32 / 100.0);
                    qd += deg_to_vec_fac2(plantangle, plantoffset, plantoffset);
                    points.push(qd);
                    if plantangle > 340.0 || plantangle < 20.0 {
                        if rng.random(2) == 1 {
                            behaviourtimer += 4;
                        }
                    }
                    behaviourtimer += 1;
                } else {
                    if needschoice {
                        behaviourpermittedlifetime = 4 + rng.random(5);
                    }
                    plantangle = lerp_f32(0.0, 360.0, rng.random(100) as f32 / 100.0);
                    plantoffset = lerp_f32(0.0, 0.5, rng.random(100) as f32 / 100.0);
                    qd += deg_to_vec_fac2(plantangle, plantoffset, plantoffset);
                    points.push(qd);
                    behaviourtimer += 1;
                }
                needschoice = false;
                if behaviourtimer > behaviourpermittedlifetime {
                    if behaviourchooser == 3 {
                        behaviourtimer = behaviourtimer.clamp(0, 7);
                    } else if behaviourchooser == 2 {
                        behaviourtimer = behaviourtimer.clamp(0, 10);
                    } else {
                        behaviourtimer = behaviourtimer.clamp(0, 5);
                    }
                    behaviourchooser = 0;
                    behaviourwaitflag = true;
                }
            }

            let grid = grid_pos(qd) + origin;
            if !level.within_sky_bounds(grid) {
                if require_in_bounds {
                    return Ok(());
                }
                repeatflag = false;
            }
            if level.cell_geo(grid, layer_index) == GeoType::Solid {
                repeatflag = false;
            }
        }

        let layer = lingo_integer(lerp_f32(
            dmin as f32,
            dmax as f32,
            rng.random(100) as f32 / 100.0,
        ));

        let mut totaldist = 0.0f32;
        for index in 1..points.len() {
            let a = points[index];
            let b = points[index - 1];
            totaldist += ((a.y - b.y).powi(2) + (a.x - b.x).powi(2)).sqrt();
        }

        let maxthickness = lerp_f32(15.0, 25.0, rng.random(100) as f32 / 100.0);
        let mut bumpflag = 0i32;
        let mut bumpiness = 0i32;
        let lumprandomness = lerp_f32(5.0, 20.0, rng.random(100) as f32 / 100.0);
        let lumprandomness2 = lerp_f32(10.0, 20.0, rng.random(100) as f32 / 100.0);
        if totaldist < 10.0 {
            return Ok(());
        }

        let mut bumpamplitude = 0i32;
        let mut totali = 0.0f32;
        for i in 2..=points.len() {
            let dist = {
                let a = points[i - 1];
                let b = points[i - 2];
                ((a.y - b.y).powi(2) + (a.x - b.x).powi(2)).sqrt()
            };
            let mut i2 = 1i32;
            while i2 as f32 <= dist {
                if i2 > 5 {
                    if rng.random(20) == 1 && bumpflag == 0 {
                        bumpamplitude = rng.random(6) * 2 + 7;
                        bumpflag = 1;
                    }
                    if bumpflag > 0 {
                        if bumpamplitude > (bumpamplitude - 1) / 2 {
                            bumpiness = (bumpiness + 1).clamp(0, 100);
                            bumpamplitude -= 1;
                        } else {
                            bumpiness = (bumpiness - 1).clamp(0, 100);
                            bumpamplitude -= 1;
                            if bumpiness == 0 {
                                bumpflag = 0;
                            }
                        }
                    }
                } else {
                    bumpiness = 0;
                }

                let percent = i2 as f32 / dist;
                let totalpercent = totali / totaldist;
                let four_t = 4.0 * totalpercent * (1.0 - totalpercent);
                let bend = 1.0 - four_t;
                let sine_sum = ((1.0 - four_t * four_t)
                    * (totaldist / 65.0).clamp(0.0, 50.0))
                    .sin()
                    * 5.0
                    + (totalpercent * lumprandomness).sin() * 5.0
                    - (totalpercent * lumprandomness2).sin() * 10.0;
                let thickness = lerp_f32(
                    7.0,
                    maxthickness + bumpiness as f32,
                    (bend * bend + totalpercent * totalpercent) / 2.0,
                ) * 0.75
                    + sine_sum.clamp(0.0, 1000.0) * 0.6;

                let point = lerp_vector(points[i - 2], points[i - 1], percent);
                let qd2 = LRect::from_points(
                    Vec2::new(point.x - thickness, point.y - thickness),
                    Vec2::new(point.x + thickness, point.y + thickness),
                );
                let plantlayer = lingo_integer(
                    (layer as f32
                        + (totalpercent * (totaldist / 50.0).clamp(0.0, 20.0)).sin()
                            * 3.0)
                        .clamp(dmin2 as f32, dmax as f32),
                );

                frames.paint_layer(
                    plantlayer,
                    stem.as_ref(),
                    stem.rect(),
                    qd2,
                    Some(color),
                );

                let mut danglecontroller = 1i32;
                if thickness > 3.0 {
                    let inset_qd2 = LRect::from_points(
                        Vec2::new(point.x - thickness + 1.0, point.y - thickness + 1.0),
                        Vec2::new(point.x + thickness - 1.0, point.y + thickness - 1.0),
                    );
                    frames.paint_layer(
                        (plantlayer - 1).clamp(dmin2, dmax),
                        stem.as_ref(),
                        stem.rect(),
                        inset_qd2,
                        Some(color),
                    );
                    danglecontroller = 2;
                    if thickness > 7.0 {
                        let inset_qd2 = LRect::from_points(
                            Vec2::new(
                                point.x - thickness + 5.0,
                                point.y - thickness + 5.0,
                            ),
                            Vec2::new(
                                point.x + thickness - 5.0,
                                point.y + thickness - 5.0,
                            ),
                        );
                        frames.paint_layer(
                            (plantlayer - 2).clamp(dmin2, dmax),
                            stem.as_ref(),
                            stem.rect(),
                            inset_qd2,
                            Some(color),
                        );
                        danglecontroller = 3;
                        if thickness > 12.0 {
                            let inset_qd2 = LRect::from_points(
                                Vec2::new(
                                    point.x - thickness + 10.0,
                                    point.y - thickness + 10.0,
                                ),
                                Vec2::new(
                                    point.x + thickness - 10.0,
                                    point.y + thickness - 10.0,
                                ),
                            );
                            frames.paint_layer(
                                (plantlayer - 3).clamp(dmin2, dmax),
                                stem.as_ref(),
                                stem.rect(),
                                inset_qd2,
                                Some(color),
                            );
                            danglecontroller = 4;
                        }
                    }
                }

                if i2 == 2 {
                    if i == 2 {
                        let mut rimdanglers = rng.random(4);
                        while rimdanglers > 0 {
                            let dangleheight = rng.random(2);
                            let danglepntoffset =
                                lerp_f32(10.0, -10.0, rng.random(100) as f32 / 100.0);
                            let dangletilt = (initialplantangle
                                + danglepntoffset * (3.0 % 360.0)
                                + lerp_f32(175.0, 185.0, rng.random(100) as f32 / 100.0))
                                / 2.0;
                            let exhaustparentingangle =
                                -initialplantangle + (180.0 % 360.0);
                            let fixeddanglepnt = rotate_pnt_from_origo(
                                Vec2::new(
                                    points[i - 1].x,
                                    points[i - 1].y + 10.0,
                                ),
                                points[i - 1],
                                exhaustparentingangle,
                            );
                            let dangleinversefixervalue =
                                if danglepntoffset < 0.0 { 180.0 } else { 0.0 };
                            let danglelayermodification = rng.random(2) - 1;
                            for dangleheightiterations in 0..=dangleheight {
                                let dangleoffset = lingo_integer(lerp_f32(
                                    12.0,
                                    23.0,
                                    rng.random(100) as f32 / 100.0,
                                ));
                                let dangleparentqd = rotate_rect_around_point(
                                    -6.0,
                                    -23.0
                                        - dangleheightiterations as f32 * dangleoffset as f32,
                                    6.0,
                                    1.0
                                        - dangleheightiterations as f32 * dangleoffset as f32,
                                    rotate_pnt_from_origo(
                                        Vec2::new(
                                            fixeddanglepnt.x,
                                            fixeddanglepnt.y + danglepntoffset,
                                        ),
                                        fixeddanglepnt,
                                        exhaustparentingangle
                                            + 90.0
                                            + dangleinversefixervalue % 360.0,
                                    ),
                                    dangletilt,
                                );
                                let danglerandom =
                                    rng.random(4) + dangleheightiterations * 2;
                                let dangleqd = LRect {
                                    l: 12 * danglerandom - 11,
                                    t: 0,
                                    r: 12 * danglerandom + 1,
                                    b: 24,
                                };
                                let depth = (plantlayer
                                    - rng.random(danglecontroller)
                                    + 1
                                    + danglelayermodification)
                                    .clamp(dmin2, dmax);
                                frames.paint_layer_quad(
                                    depth,
                                    dangle.as_ref(),
                                    dangleparentqd,
                                    dangleqd,
                                    Some(color),
                                );
                            }
                            rimdanglers -= 1;
                        }
                    } else if rng.random(3) == 1 {
                        let dangleheight = rng.random(2) - 1;
                        let dangletilt =
                            lerp_f32(178.0, 182.0, rng.random(100) as f32 / 100.0);
                        for dangleheightiterations in 0..=dangleheight {
                            let dangleoffset = lingo_integer(lerp_f32(
                                12.0,
                                23.0,
                                rng.random(100) as f32 / 100.0,
                            ));
                            let dangleparentqd = rotate_rect_around_point(
                                -6.0,
                                -23.0
                                    - dangleheightiterations as f32 * dangleoffset as f32,
                                6.0,
                                1.0
                                    - dangleheightiterations as f32 * dangleoffset as f32,
                                Vec2::new(points[i - 1].x, points[i - 1].y),
                                dangletilt,
                            );
                            let danglerandom =
                                rng.random(4) + dangleheightiterations * 4;
                            let dangleqd = LRect {
                                l: 12 * danglerandom - 11,
                                t: 0,
                                r: 12 * danglerandom + 1,
                                b: 24,
                            };
                            let depth = (plantlayer
                                - rng.random(danglecontroller)
                                + 1)
                                .clamp(dmin2, dmax);
                            frames.paint_layer_quad(
                                depth,
                                dangle.as_ref(),
                                dangleparentqd,
                                dangleqd,
                                Some(color),
                            );
                        }
                    }
                }

                if i == 2 && i2 == 2 {
                    let exhaustheight = 1 + rng.random(3);
                    let exhausttilt = initialplantangle + (180.0 % 360.0);
                    for exhaustheightiterations in 0..=exhaustheight {
                        let exhaustterminator = if exhaustheightiterations == 0 {
                            2
                        } else if exhaustheightiterations == exhaustheight {
                            1
                        } else {
                            0
                        };
                        for exhaustlayering in -2..=3 {
                            let qd3 = rotate_rect_around_point(
                                -20.0,
                                -21.0 - exhaustheightiterations as f32 * 20.0,
                                20.0,
                                -exhaustheightiterations as f32 * 20.0,
                                point,
                                exhausttilt,
                            );
                            let layering = exhaustlayering.clamp(0, 3);
                            let exhaustqd = LRect {
                                l: 40 * exhaustterminator + 1,
                                t: 60 - 20 * layering,
                                r: 40 + 40 * exhaustterminator + 1,
                                b: 81 - 20 * layering,
                            };
                            let depth = (layer - exhaustlayering - 1).clamp(1, dmax);
                            frames.paint_layer_quad(
                                depth,
                                flower.as_ref(),
                                qd3,
                                exhaustqd,
                                None,
                            );
                        }
                    }
                }

                totali += 1.0;
                i2 += 1;
            }
        }
        Ok(())
    })
}
