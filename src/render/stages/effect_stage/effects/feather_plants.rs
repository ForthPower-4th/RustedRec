use anyhow::Result;

use crate::database::effects_database::PlantColor;
use crate::geometry::{
    flip_quad_h, lingo_integer, quad_center, rotate_to_quad, IVec2, LRect,
};
use crate::image_util::ColorRGB;
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::for_each_standard_plant_point;

pub(in crate::render::stages::effect_stage) fn render_feather_plants(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
        let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
        let color = plant_color.rgb();
        let gradient_layer = plant_color.gradient_layer();
        let effect = context.effect;
        let level_on_render = context.level_on_render;
        let level = context.level_on_render.level;
        let width = level.get_width() as i32;

        for_each_standard_plant_point(
            context,
            world_tile,
            strength,
            4.0,
            |frames, rng, point, depth| {
                let layer = depth / 10;
                if (rng.random(300) as f32) > strength {
                    let mut leandir = 0.0f32;
                    if world_tile.x > 0 {
                        let left = world_tile + IVec2::new(-1, 0);
                        if level.cell_geo(left, layer) == GeoType::Air
                            && level.cell_geo(left + IVec2::new(0, 1), layer)
                                == GeoType::Solid
                        {
                            leandir += effect
                                .matrix
                                .get_value(left.x as usize, left.y as usize);
                        } else if level.cell_geo(left, layer) == GeoType::Solid {
                            leandir -= 90.0;
                        }
                    }
                    if world_tile.x < width - 2 {
                        let right = world_tile + IVec2::new(1, 0);
                        if level.cell_geo(right, layer) == GeoType::Air
                            && level.cell_geo(right + IVec2::new(0, 1), layer)
                                == GeoType::Solid
                        {
                            leandir -= effect
                                .matrix
                                .get_value(right.x as usize, right.y as usize);
                        } else if level.cell_geo(right, layer) == GeoType::Solid {
                            leandir += 90.0;
                        }
                    }

                    let add = (strength - 11.0) + rng.random(21) as f32;
                    let limit = lingo_integer((20.0 * add) * 0.01).clamp(1, 16);
                    let rnd = rng.random(limit);
                    let px = point.x.round() as i32;
                    let py = point.y.round() as i32;
                    let source_rect = LRect {
                        l: (rnd - 1) * 40 + 1,
                        t: 0,
                        r: rnd * 40 + 1,
                        b: 190,
                    };
                    let angle = 65.0
                        * (((leandir - 11.0) + rng.random(21) as f32) / 100.0)
                        + 0.1;
                    let mut quad = rotate_to_quad(
                        (px - 20) as f32,
                        (py - 90) as f32,
                        (px + 20) as f32,
                        (py + 100) as f32,
                        angle,
                    );
                    let center = quad_center(quad);
                    if frames.layers[depth].pixel(center) != ColorRGB::WHITE {
                        if ((leandir - 11.0) + rng.random(21) as f32) > 0.0 {
                            quad = flip_quad_h(quad);
                        }
                        let source = level_on_render
                            .load_member("FeatherPlantGraf")
                            .ok_or_else(|| {
                                anyhow::anyhow!("FeatherPlantGraf asset missing")
                            })?;
                        frames.paint_layer_quad(
                            depth,
                            source.as_ref(),
                            quad,
                            source_rect,
                            Some(color),
                        );
                        if gradient_layer < 2 {
                            let gradient = level_on_render
                                .load_member("FeatherPlantGrad")
                                .ok_or_else(|| {
                                    anyhow::anyhow!("FeatherPlantGrad asset missing")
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
                    }
                }
                Ok(())
            },
        )
    })
}
