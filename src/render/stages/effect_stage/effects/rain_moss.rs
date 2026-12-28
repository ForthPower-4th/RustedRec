use anyhow::Result;

use crate::database::effects_database::PlantColor;
use crate::geometry::{depth_pnt, rotate_to_quad, LRect, Vec2};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::{copy_gradient_asset_rect, for_each_standard_plant_point};

pub(in crate::render::stages::effect_stage) fn render_rain_moss(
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
            9.0,
            |frames, rng, point, depth| {
                let direction = Vec2::from_clockwise_degrees(rng.random(360) as f32);
                let inner = rng.random(100);
                let distance = rng.random(inner) as f32;
                let pnt = point + direction * distance * 0.04;

                let rotation = (rng.random(4) - 1) as f32 * 90.0 + 1.0;
                let rect = LRect::from_point_offset(pnt, -12, -12, 13, 13);
                let quad = rotate_to_quad(
                    rect.l as f32,
                    rect.t as f32,
                    rect.r as f32,
                    rect.b as f32,
                    rotation,
                );
                let frame = rng.random(4);
                let source_rect = LRect {
                    l: (frame - 1) * 25,
                    t: 0,
                    r: frame * 25,
                    b: 25,
                };
                let source = level_on_render
                    .load_member("rainMossGraf")
                    .ok_or_else(|| anyhow::anyhow!("rainMossGraf asset missing"))?;
                frames.paint_layer_quad(
                    depth,
                    source.as_ref(),
                    quad,
                    source_rect,
                    Some(color),
                );

                if gradient_layer < 2 {
                    let gradient = level_on_render
                        .load_member("softBrush1")
                        .ok_or_else(|| anyhow::anyhow!("softBrush1 asset missing"))?;
                    let second_direction =
                        Vec2::from_clockwise_degrees(rng.random(360) as f32);
                    let offset = second_direction * rng.random(6) as f32;
                    let center = depth_pnt(pnt, depth as i32 - 5) + offset;
                    let tx = center.x.round() as i32;
                    let ty = center.y.round() as i32;
                    let rect = LRect {
                        l: tx - 20,
                        t: ty - 20,
                        r: tx + 5,
                        b: ty + 5,
                    };
                    copy_gradient_asset_rect(
                        frames,
                        gradient_layer,
                        depth,
                        gradient.as_ref(),
                        gradient.rect(),
                        rect,
                        0.5,
                    );
                }
                Ok(())
            },
        )
    })
}
