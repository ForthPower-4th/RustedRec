use anyhow::Result;

use crate::database::effects_database::PlantColor;
use crate::geometry::{lingo_integer, LRect, Vec2};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::{copy_gradient_asset_rect, for_each_standard_plant_point};

pub(in crate::render::stages::effect_stage) fn render_circuit_plants(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
        let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
        let color = plant_color.rgb();
        let gradient_layer = plant_color.gradient_layer();
        let level_on_render = context.level_on_render;

        for_each_standard_plant_point(
            context,
            world_tile,
            strength,
            2.0,
            |frames, rng, point, depth| {
                if (rng.random(300) as f32) > strength {
                    let add = (strength - 11.0) + rng.random(21) as f32;
                    let limit = lingo_integer((20.0 * add) * 0.01).clamp(1, 16);
                    let rnd = rng.random(limit);
                    let sz = 0.15 + 0.85 * (strength * 0.01).powf(0.85);

                    let px = point.x.round() as i32;
                    let py = point.y.round() as i32;
                    let left = px as f32 - 20.0 * sz;
                    let top = py as f32 - 95.0 * sz;
                    let right = px as f32 + 20.0 * sz;
                    let bottom = py as f32 + 5.0;
                    let flip = rng.random(2) == 2;
                    let source_rect = LRect {
                        l: (rnd - 1) * 40 + 1,
                        t: 0,
                        r: rnd * 40 + 1,
                        b: 100,
                    };
                    let source = level_on_render
                        .load_member("CircuitPlantGraf")
                        .ok_or_else(|| anyhow::anyhow!("CircuitPlantGraf asset missing"))?;

                    if flip {
                        let quad = [
                            Vec2::new(right, top),
                            Vec2::new(left, top),
                            Vec2::new(left, bottom),
                            Vec2::new(right, bottom),
                        ];
                        frames.paint_layer_quad(
                            depth,
                            source.as_ref(),
                            quad,
                            source_rect,
                            Some(color),
                        );
                        if sz < 0.75 {
                            let first = [
                                quad[0] + Vec2::new(1.0, 1.0),
                                quad[1],
                                quad[2] + Vec2::new(1.0, 1.0),
                                quad[3],
                            ];
                            let second = [
                                quad[0],
                                quad[1] + Vec2::new(1.0, 1.0),
                                quad[2],
                                quad[3] + Vec2::new(1.0, 1.0),
                            ];
                            frames.paint_layer_quad(
                                depth,
                                source.as_ref(),
                                first,
                                source_rect,
                                Some(color),
                            );
                            frames.paint_layer_quad(
                                depth,
                                source.as_ref(),
                                second,
                                source_rect,
                                Some(color),
                            );
                        }
                        if gradient_layer < 2 {
                            let gradient = level_on_render
                                .load_member("CircuitPlantGrad")
                                .ok_or_else(|| {
                                    anyhow::anyhow!("CircuitPlantGrad asset missing")
                                })?;
                            frames.paint_effect_color_quad(
                                gradient_layer == 0,
                                depth,
                                gradient.as_ref(),
                                quad,
                                source_rect,
                                0.5,
                                1.0,
                            );
                        }
                    } else {
                        let rect = LRect {
                            l: left.round() as i32,
                            t: top.round() as i32,
                            r: right.round() as i32,
                            b: bottom.round() as i32,
                        };
                        frames.paint_layer(
                            depth,
                            source.as_ref(),
                            source_rect,
                            rect,
                            Some(color),
                        );
                        if sz < 0.75 {
                            frames.paint_layer(
                                depth,
                                source.as_ref(),
                                source_rect,
                                LRect {
                                    l: rect.l + 1,
                                    t: rect.t,
                                    r: rect.r + 1,
                                    b: rect.b,
                                },
                                Some(color),
                            );
                            frames.paint_layer(
                                depth,
                                source.as_ref(),
                                source_rect,
                                LRect {
                                    l: rect.l,
                                    t: rect.t + 1,
                                    r: rect.r,
                                    b: rect.b + 1,
                                },
                                Some(color),
                            );
                        }
                        if gradient_layer < 2 {
                            let gradient = level_on_render
                                .load_member("CircuitPlantGrad")
                                .ok_or_else(|| {
                                    anyhow::anyhow!("CircuitPlantGrad asset missing")
                                })?;
                            copy_gradient_asset_rect(
                                frames,
                                gradient_layer,
                                depth,
                                gradient.as_ref(),
                                source_rect,
                                rect,
                                0.5,
                            );
                        }
                    }
                }
                Ok(())
            },
        )
    })
}
