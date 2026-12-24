use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    deg_to_vec_fac2, grid_pos, lerp_f32, lerp_vector, lingo_integer, rotate_rect_around_point,
    tile_center, LRect, Vec2,
};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::{
    EffectFrondSize, EffectParams,
};
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_spud_buds(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let (frond_size_opt, frond_color) = match params {
        EffectParams::Frond {
            frond_size,
            frond_color,
        } => (frond_size, frond_color),
        _ => (EffectFrondSize::Large, PlantColor::Color2),
    };
    let frond_size = match frond_size_opt {
        EffectFrondSize::None => 0,
        EffectFrondSize::Small => 1,
        EffectFrondSize::Large => 2,
    };
    let frond_gradient_layer = frond_color.gradient_layer();
    let frond_rgb = frond_color.rgb();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let blob = context
        .load_asset("blob")
        .ok_or_else(|| anyhow::anyhow!("blob asset missing"))?;
    let frond = context
        .load_asset("SpudBudFrondGraf")
        .ok_or_else(|| anyhow::anyhow!("SpudBudFrondGraf asset missing"))?;
    let frond_gradient = if frond_gradient_layer < 2 {
        Some(
            context
                .load_asset("SpudBudFrondGrad")
                .ok_or_else(|| anyhow::anyhow!("SpudBudFrondGrad asset missing"))?,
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
    let soft_brush_rect = LRect {
        l: 0,
        t: 0,
        r: 15,
        b: 16,
    };

    for_each_effect_tile(context, |context, world_tile, strength| {
        let view_tile = context.view_tile(world_tile);
        let origin = context.view_tile_origin;
        let level = context.level_on_render.level;
        let rng = &mut *context.rng;

        // renderEffects.ls dispatch: random(100) < strength and random(3) > 1.
        let passes_strength = (rng.random(100) as f32) < strength;
        let passes_coin = rng.random(3) > 1;
        if !(passes_strength && passes_coin) {
            return Ok(());
        }

        let lr = match layer_mode {
            EffectLayerMode::All => rng.random(3),
            EffectLayerMode::First => 1,
            EffectLayerMode::Second => 2,
            EffectLayerMode::Third => 3,
            EffectLayerMode::FirstAndSecond => rng.random(2),
            EffectLayerMode::SecondAndThird => rng.random(2) + 1,
        };
        let dmax = lr * 10 - 1;
        let dmin = lr * 10 - 9;
        let layer_index = (lr - 1) as usize;
        if level.cell_geo(world_tile, layer_index) != GeoType::Air {
            return Ok(());
        }

        let frames = &mut *context.frames;

        let mut frond_weight = frond_size as f32;
        if frond_size == 1 {
            frond_weight = lerp_f32(frond_weight, 0.0, rng.random(100) as f32 / 100.0) * 45.0;
        } else if frond_size == 2 {
            let random = rng.random(100) as f32 / 100.0;
            frond_weight = lerp_f32(frond_weight, 0.0, random * random) * 45.0;
        }
        let mut plantangle = lerp_f32(
            180.0 - frond_weight,
            180.0 + frond_weight,
            rng.random(100) as f32 / 100.0,
        );
        let frondangle = plantangle;
        let mut rootpoint = Vec2::ZERO;
        let mut rootangle = plantangle;

        let midpoint = tile_center(view_tile)
            + Vec2::new(
                lerp_f32(-10.0, 10.0, rng.random(100) as f32 / 100.0),
                lerp_f32(-10.0, 10.0, rng.random(100) as f32 / 100.0),
            );
        let mut qd = midpoint;
        let mut points = vec![midpoint];
        let mut repeatflag = true;
        let plantoffset = lerp_f32(5.0, 10.0, rng.random(100) as f32 / 100.0);
        let mut plantwigglecounter = 0i32;
        let mut plantwiggler = 0i32;
        let wigglerrandom = rng.random(3) + 2;
        let mut previousplantangle = plantangle;
        let mut wiggledside = 0i32;
        let mut wiggledsidebuffer = 0i32;

        while repeatflag {
            qd += deg_to_vec_fac2(plantangle, plantoffset, plantoffset);
            points.push(qd);

            if plantwigglecounter > 5 && plantwiggler > 0 {
                plantwiggler += 1;
                if plantwiggler > wigglerrandom {
                    plantwiggler = 0;
                    wiggledside = wiggledsidebuffer;
                }
                if wiggledside == 1 {
                    let amount = ((plantwiggler / 10) as f32
                        + rng.random(100) as f32 / 100.0)
                        .clamp(0.0, 1.0);
                    plantangle =
                        (plantangle * 2.0 + lerp_f32(120.0, 90.0, amount)) / 3.0;
                    wiggledsidebuffer = 2;
                } else if wiggledside == 2 {
                    let amount = ((plantwiggler / 10) as f32
                        + rng.random(100) as f32 / 100.0)
                        .clamp(0.0, 1.0);
                    plantangle =
                        (plantangle * 2.0 + lerp_f32(240.0, 270.0, amount)) / 3.0;
                    wiggledsidebuffer = 1;
                } else if previousplantangle > 180.0 {
                    let amount = ((plantwiggler / 10) as f32
                        + rng.random(100) as f32 / 100.0)
                        .clamp(0.0, 1.0);
                    plantangle =
                        (plantangle * 2.0 + lerp_f32(240.0, 270.0, amount)) / 3.0;
                    wiggledsidebuffer = 1;
                } else {
                    let amount = ((plantwiggler / 10) as f32
                        + rng.random(100) as f32 / 100.0)
                        .clamp(0.0, 1.0);
                    plantangle =
                        (plantangle * 2.0 + lerp_f32(120.0, 90.0, amount)) / 3.0;
                    wiggledsidebuffer = 2;
                }
            } else if plantwigglecounter > 5 && plantwiggler == 0 {
                plantwiggler = (rng.random(4) - 3).clamp(0, 1);
                plantangle = (plantangle * 2.0
                    + lerp_f32(160.0, 200.0, rng.random(100) as f32 / 100.0))
                    / 3.0;
                previousplantangle = plantangle;
            } else {
                plantangle = (plantangle * 2.0
                    + lerp_f32(160.0, 200.0, rng.random(100) as f32 / 100.0))
                    / 3.0;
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
                rootpoint = *points.last().unwrap();
            }
            plantwigglecounter += 1;
            rootangle = plantangle;
        }

        let mut layer = lingo_integer(lerp_f32(
            dmin as f32,
            dmax as f32,
            rng.random(100) as f32 / 100.0,
        ));
        if layer == 5 {
            layer += 1;
        }
        if layer < 5 && rng.random(2) == 2 {
            return Ok(());
        }

        let mut totaldist = 0.0f32;
        for index in 1..points.len() {
            let a = points[index];
            let b = points[index - 1];
            totaldist += ((a.y - b.y).powi(2) + (a.x - b.x).powi(2)).sqrt();
        }

        let maxthickness = lerp_f32(
            2.0,
            2.5 + frond_size as f32,
            rng.random(100) as f32 / 100.0,
        );
        if totaldist < 40.0 {
            return Ok(());
        }

        let mut totali = 0.0f32;
        for i in 2..=points.len() {
            let dist = {
                let a = points[i - 1];
                let b = points[i - 2];
                ((a.y - b.y).powi(2) + (a.x - b.x).powi(2)).sqrt()
            };
            let mut i2 = 1i32;
            while i2 as f32 <= dist {
                let percent = i2 as f32 / dist;
                let totalpercent = totali / totaldist;
                let mut thickness = lerp_f32(1.0, maxthickness, totalpercent);
                let qd = lerp_vector(points[i - 2], points[i - 1], percent);
                let qd2 = LRect::from_points(
                    Vec2::new(qd.x - thickness, qd.y - thickness),
                    Vec2::new(qd.x + thickness, qd.y + thickness),
                );

                frames.paint_layer(layer, blob.as_ref(), blob.rect(), qd2, Some(color));
                let budstemintensity =
                    lerp_f32(0.0, 0.25, 1.0 - totalpercent * totalpercent);
                let thickness2 = thickness * 2.0;
                let soft_qd = LRect::from_points(
                    Vec2::new(qd.x - thickness2, qd.y - thickness2),
                    Vec2::new(qd.x + thickness2, qd.y + thickness2),
                );
                if let Some(soft) = soft_brush.as_ref() {
                    frames.paint_effect_color_quad(
                        gradient_layer == 0,
                        layer,
                        soft.as_ref(),
                        soft_qd.quad(),
                        soft_brush_rect,
                        0.5,
                        budstemintensity,
                    );
                }

                if i == 2 && i2 == 2 && frond_size > 0 {
                    let frondrandomamp = if totaldist > 220.0 {
                        2
                    } else if totaldist > 200.0 {
                        1
                    } else if totaldist > 180.0 {
                        0
                    } else if totaldist > 160.0 {
                        -1
                    } else if rng.random(2) == 1 {
                        -2
                    } else {
                        -1
                    };

                    let frond_fifteen = rng.random(15);
                    let frondcount = if frond_size == 2 && frond_fifteen == 15 {
                        (frondrandomamp + frond_size + 4 + rng.random(3)).clamp(0, 14)
                    } else if frond_size == 1 {
                        (frondrandomamp + frond_size + (rng.random(2) - 1)).clamp(0, 7)
                    } else {
                        (frondrandomamp + frond_size + 1).clamp(0, 7)
                    };
                    let _frondarticulation = lerp_f32(
                        (-frond_size * 10) as f32,
                        (frond_size * 10) as f32,
                        rng.random(100) as f32 / 100.0,
                    );
                    let mut frondcountrepetition = frondcount;
                    let mut frondflag = true;
                    let frondspacing = lerp_f32(
                        5.0 + (frondcount * 3).clamp(0, 20) as f32,
                        40.0 - frondcount.clamp(0, 10) as f32,
                        rng.random(100) as f32 / 100.0,
                    );
                    let mut frondclamp = if frondcount > 3 { 4 } else { 0 };

                    while frondflag {
                        if frondcount > 0 {
                            if frondcountrepetition == 1 && frondcount > 3 {
                                frondclamp = 4;
                            }
                            let frondrandom = if frond_size == 1 {
                                rng.random(4) + 2 + frondrandomamp
                            } else {
                                rng.random(4) + 6 + frondrandomamp - frondclamp
                            };
                            let frondqd = LRect {
                                l: (frondrandom - 1) * 15 + 1,
                                t: 0,
                                r: frondrandom * 15 + 1,
                                b: 40,
                            };
                            let qd3 = rotate_rect_around_point(
                                -7.0,
                                -40.0,
                                7.0,
                                0.0,
                                qd,
                                (frondangle
                                    + 180.0
                                    + frondspacing * frondcountrepetition as f32
                                    - frondspacing * (frondcount / 2) as f32)
                                    % 360.0,
                            );
                            frames.paint_layer_quad(
                                layer,
                                frond.as_ref(),
                                qd3,
                                frondqd,
                                Some(frond_rgb),
                            );
                            let gradient_blend = 1.0
                                - lerp_f32(
                                    0.0,
                                    0.2,
                                    rng.random(100) as f32 / 100.0,
                                );
                            if let Some(gradient) = frond_gradient.as_ref() {
                                frames.paint_effect_color_quad(
                                    frond_gradient_layer == 0,
                                    layer,
                                    gradient.as_ref(),
                                    qd3,
                                    frondqd,
                                    0.5,
                                    gradient_blend,
                                );
                            }
                            frondclamp = 0;
                            frondcountrepetition -= 1;
                            if frondcountrepetition < 1 {
                                frondflag = false;
                            }
                        } else {
                            frondflag = false;
                        }
                    }

                    let rootamp = (maxthickness - 4.0).clamp(-4.0, 4.0);
                    let rootoffset = rng.random(7);
                    let qd4 = rotate_rect_around_point(
                        -8.0 - rootamp,
                        -5.0 - rootoffset as f32 - rootamp,
                        8.0 + rootamp,
                        15.0 - rootoffset as f32 + rootamp,
                        rootpoint,
                        rootangle,
                    );
                    frames.paint_layer_quad(layer, blob.as_ref(), qd4, blob.rect(), Some(color));
                    if let Some(soft) = soft_brush.as_ref() {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            layer,
                            soft.as_ref(),
                            qd4,
                            soft_brush_rect,
                            0.5,
                            budstemintensity * 0.5,
                        );
                    }

                    if totaldist > 150.0 {
                        thickness += lerp_f32(
                            1.0,
                            2.0,
                            rng.random(100) as f32 / 100.0,
                        );
                        let qd5 = rotate_rect_around_point(
                            (-8.0 + thickness - rootamp).clamp(-40.0, 0.0),
                            (-5.0 - rootoffset as f32 + thickness - rootamp)
                                .clamp(-40.0, 0.0),
                            (8.0 - thickness + rootamp).clamp(0.0, 40.0),
                            (15.0 - rootoffset as f32 - thickness + rootamp)
                                .clamp(0.0, 40.0),
                            rootpoint,
                            rootangle,
                        );
                        let lower_layer = (layer - 1).clamp(dmin, dmax);
                        frames.paint_layer_quad(
                            lower_layer,
                            blob.as_ref(),
                            qd5,
                            blob.rect(),
                            Some(color),
                        );
                        let thickness2 = thickness / 4.0;
                        let qd5 = rotate_rect_around_point(
                            (-8.0 + thickness2 - rootamp).clamp(-40.0, 0.0),
                            (-5.0 - rootoffset as f32 + thickness2 - rootamp)
                                .clamp(-40.0, 0.0),
                            (8.0 - thickness2 + rootamp).clamp(0.0, 40.0),
                            (15.0 - rootoffset as f32 - thickness2 + rootamp)
                                .clamp(0.0, 40.0),
                            rootpoint,
                            rootangle,
                        );
                        if let Some(soft) = soft_brush.as_ref() {
                            frames.paint_effect_color_quad(
                                gradient_layer == 0,
                                lower_layer,
                                soft.as_ref(),
                                qd5,
                                soft_brush_rect,
                                0.5,
                                budstemintensity * 0.4,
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
