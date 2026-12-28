use anyhow::Result;

use crate::database::effects_database::PlantColor;
use crate::geometry::{lingo_integer, rotate_to_quad_fix, LRect, Vec2};
use crate::image_util::ColorRGB;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::for_each_standard_plant_point;

pub(in crate::render::stages::effect_stage) fn render_lollipop_mold(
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
            5.0,
            |frames, rng, point, depth| {
                if (rng.random(300) as f32) > strength {
                    let mut rnd = rng.random(3) - 1;
                    if strength > 60.0 {
                        rnd = rng.random(5) - 1;
                    }
                    let sz = 0.5
                        + rng.random(lingo_integer(strength * 0.5)) as f32 * 0.01;
                    let ang = rng.random(31) as f32 - 16.0;
                    let len = (rng.random(8) as f32 + 12.0) / 2.0;

                    let mut pnt = point - Vec2::new(0.0, len);
                    let px = pnt.x.round() as i32;
                    let py = pnt.y.round() as i32;
                    let stem_quad = rotate_to_quad_fix(
                        px as f32 - 0.75,
                        py as f32 - len,
                        px as f32 + 0.75,
                        py as f32 + len,
                        ang,
                    );
                    let stem = level_on_render
                        .load_member("pxl")
                        .ok_or_else(|| anyhow::anyhow!("pxl asset missing"))?;
                    frames.paint_layer_quad(
                        depth,
                        stem.as_ref(),
                        stem_quad,
                        LRect {
                            l: 0,
                            t: 0,
                            r: 1,
                            b: 1,
                        },
                        Some(ColorRGB::new(150, 0, 0)),
                    );

                    let radians = (ang + 90.0) * std::f32::consts::PI / 180.0;
                    let direction = Vec2::new(radians.cos(), radians.sin());
                    pnt = pnt - direction * ((len + 10.0 * sz) - 2.0);
                    let px = pnt.x.round() as i32;
                    let py = pnt.y.round() as i32;
                    let flower_quad = rotate_to_quad_fix(
                        px as f32 - 10.0 * sz,
                        py as f32 - 10.0 * sz,
                        px as f32 + 10.0 * sz,
                        py as f32 + 10.0 * sz,
                        ang,
                    );
                    let source = level_on_render
                        .load_member("lollipopMoldGraf")
                        .ok_or_else(|| anyhow::anyhow!("lollipopMoldGraf asset missing"))?;
                    let source_rect = LRect {
                        l: 20 * rnd,
                        t: 1,
                        r: 20 * (rnd + 1),
                        b: 20,
                    };
                    frames.paint_layer_quad(
                        depth,
                        source.as_ref(),
                        flower_quad,
                        source_rect,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        let gradient_rect = LRect {
                            l: 20 * rnd,
                            t: 21,
                            r: 20 * (rnd + 1),
                            b: 39,
                        };
                        let blend = (rng.random(20) as f32 + 80.0) / 100.0;
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            depth,
                            source.as_ref(),
                            flower_quad,
                            gradient_rect,
                            0.5,
                            blend,
                        );
                    }
                }
                Ok(())
            },
        )
    })
}
