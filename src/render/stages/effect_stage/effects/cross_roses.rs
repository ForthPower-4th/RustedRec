use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    deg_to_vec_fac2, grid_pos, lerp_f32, lerp_vector, lingo_integer, rotate_rect_around_point,
    tile_center, LRect, Vec2,
};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_cross_roses(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let require_in_bounds = context.effect.require_in_bounds.unwrap_or(false);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let blob = context
        .load_asset("blob")
        .ok_or_else(|| anyhow::anyhow!("blob asset missing"))?;
    let cross_thorn = context
        .load_asset("CrossRoseThornGraf")
        .ok_or_else(|| anyhow::anyhow!("CrossRoseThornGraf asset missing"))?;
    let cross_rose = context
        .load_asset("CrossRoseGraf")
        .ok_or_else(|| anyhow::anyhow!("CrossRoseGraf asset missing"))?;
    let cross_rose_gradient = if gradient_layer < 2 {
        Some(
            context
                .load_asset("CrossRoseGrad")
                .ok_or_else(|| anyhow::anyhow!("CrossRoseGrad asset missing"))?,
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

        let midpoint = tile_center(view_tile)
            + Vec2::new(
                lerp_f32(-10.0, 10.0, rng.random(100) as f32 / 100.0),
                lerp_f32(-10.0, 10.0, rng.random(100) as f32 / 100.0),
            );
        let mut qd = midpoint;
        let mut plantangle = lerp_f32(120.0, 240.0, rng.random(100) as f32 / 100.0);
        let mut points = vec![midpoint];
        let mut repeatflag = true;
        let mut plantoffset = lerp_f32(10.0, 20.0, rng.random(100) as f32 / 100.0);
        let mut plantbender = 0i32;
        let plantbias = lerp_f32(155.0, 205.0, rng.random(100) as f32 / 100.0);

        while repeatflag {
            qd += deg_to_vec_fac2(plantangle, plantoffset, plantoffset);
            points.push(qd);

            let bender_roll = rng.random(2);
            if plantbender < 4 && bender_roll == 1 {
                plantangle = (plantangle
                    + lerp_f32(-2.0, 2.0, rng.random(100) as f32 / 100.0))
                    % 360.0;
                plantoffset = lerp_f32(5.0, 10.0, rng.random(100) as f32 / 100.0);
                plantbender += 1;
            } else {
                let choice = rng.random(6);
                if choice == 1 {
                    if plantbias - plantangle > 0.0 {
                        plantangle = (plantangle
                            - lerp_f32(80.0, 110.0, rng.random(100) as f32 / 100.0))
                            % 360.0;
                    } else {
                        plantangle = (plantangle
                            + lerp_f32(80.0, 110.0, rng.random(100) as f32 / 100.0))
                            % 360.0;
                    }
                } else {
                    let direction = rng.random(3);
                    if direction > 1 {
                        if plantangle > plantbias {
                            plantangle = (plantangle
                                - lerp_f32(80.0, 110.0, rng.random(100) as f32 / 100.0))
                                % 360.0;
                        } else {
                            plantangle = (plantangle
                                + lerp_f32(80.0, 110.0, rng.random(100) as f32 / 100.0))
                                % 360.0;
                        }
                    } else {
                        plantangle =
                            lerp_f32(160.0, 200.0, rng.random(100) as f32 / 100.0);
                    }
                }
                plantoffset = lerp_f32(10.0, 20.0, rng.random(100) as f32 / 100.0);
                plantbender = 0;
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

        let mut layer = lingo_integer(lerp_f32(
            dmin as f32,
            dmax as f32,
            rng.random(100) as f32 / 100.0,
        ));
        if layer == 5 {
            layer += 1;
        }
        if layer < 5 && rng.random(3) == 3 {
            return Ok(());
        }

        let mut totaldist = 0.0f32;
        for index in 1..points.len() {
            let a = points[index];
            let b = points[index - 1];
            totaldist += ((a.y - b.y).powi(2) + (a.x - b.x).powi(2)).sqrt();
        }

        let maxthickness = lerp_f32(
            2.0 + strength / 100.0,
            2.0 + strength / 25.0 + (totaldist / 500.0).clamp(1.0, 4.0),
            rng.random(100) as f32 / 100.0,
        );
        if totaldist < 20.0 {
            return Ok(());
        }

        let effectintensity = (strength / 100.0) / 4.0;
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
                let thickness = lerp_f32(
                    1.0 + strength / 100.0,
                    maxthickness,
                    totalpercent * totalpercent,
                );
                let thickness2 = thickness * 2.0;
                let thickness3 = lerp_f32(
                    1.0 + strength / 100.0,
                    maxthickness * 2.0,
                    totalpercent,
                );
                let intensity = lerp_f32(
                    0.0,
                    0.7 - effectintensity,
                    (1.0 - totalpercent) * (1.0 - totalpercent),
                );
                let qd = lerp_vector(points[i - 2], points[i - 1], percent);

                if i2 == 2 {
                    let crossthornrandom = rng.random(4);
                    let thornparentqd = rotate_rect_around_point(
                        -2.5 - thickness3,
                        -2.5 - thickness3,
                        2.5 + thickness3,
                        2.5 + thickness3,
                        Vec2::new(points[i - 1].x, points[i - 1].y),
                        lerp_f32(0.0, 359.0, rng.random(100) as f32 / 100.0),
                    );
                    let thornqd = LRect {
                        l: (crossthornrandom - 1) * 15 + 1,
                        t: 0,
                        r: crossthornrandom * 15 + 1,
                        b: 15,
                    };
                    frames.paint_layer_quad(
                        layer,
                        cross_thorn.as_ref(),
                        thornparentqd,
                        thornqd,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            layer,
                            cross_thorn.as_ref(),
                            thornparentqd,
                            thornqd,
                            0.5,
                            intensity,
                        );
                    }
                }

                let qd2 = LRect::from_points(
                    Vec2::new(qd.x - thickness, qd.y - thickness),
                    Vec2::new(qd.x + thickness, qd.y + thickness),
                );
                frames.paint_layer(layer, blob.as_ref(), blob.rect(), qd2, Some(color));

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
                        intensity,
                    );
                }

                if i == 2 && i2 == 2 {
                    let qd3 = rotate_rect_around_point(
                        -15.5,
                        -15.5,
                        15.5,
                        15.5,
                        qd,
                        lerp_f32(-20.0, 20.0, rng.random(100) as f32 / 100.0),
                    );
                    let crossrosepetalsize =
                        lingo_integer((totaldist / 250.0).clamp(0.0, 6.0));
                    let crossroserandom =
                        (rng.random(3) + crossrosepetalsize).clamp(1, 8);
                    let crossroseqd = LRect {
                        l: (crossroserandom - 1) * 31 + 1,
                        t: 0,
                        r: crossroserandom * 31 + 1,
                        b: 31,
                    };
                    let layerjump = rng.random(2) - 1;
                    let rose_layer = (layer - layerjump).clamp(dmin, dmax);
                    frames.paint_layer_quad(
                        rose_layer,
                        cross_rose.as_ref(),
                        qd3,
                        crossroseqd,
                        Some(color),
                    );
                    if let Some(gradient) = cross_rose_gradient.as_ref() {
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            rose_layer,
                            gradient.as_ref(),
                            qd3,
                            crossroseqd,
                            0.5,
                            1.0 - effectintensity * 2.0,
                        );
                    }
                }

                totali += 1.0;
                i2 += 1;
            }
        }
        Ok(())
    })
}
