use anyhow::Result;

use crate::database::effects_database::PlantColor;
use crate::geometry::{rotate_to_quad, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::for_each_standard_plant_point;

pub(in crate::render::stages::effect_stage) fn render_orb_plants(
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
                let rnd = rng.random(15);
                let rect = LRect::from_point_offset(point, -20, -57, 20, 3);
                let _flip = rng.random(2);
                let source_rect = LRect {
                    l: (rnd - 1) * 40 + 1,
                    t: 0,
                    r: rnd * 40 + 1,
                    b: 60,
                };
                let angle = rng.random(50) as f32 - 25.0;
                let quad = rotate_to_quad(
                    rect.l as f32,
                    rect.t as f32,
                    rect.r as f32,
                    rect.b as f32,
                    angle,
                );
                let source = level_on_render
                    .load_member("orbPlantGraf")
                    .ok_or_else(|| anyhow::anyhow!("orbPlantGraf asset missing"))?;
                frames.paint_layer_quad(
                    depth,
                    source.as_ref(),
                    quad,
                    source_rect,
                    Some(color),
                );
                if gradient_layer < 2 {
                    let gradient = level_on_render
                        .load_member("orbPlantGrad")
                        .ok_or_else(|| anyhow::anyhow!("orbPlantGrad asset missing"))?;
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
                Ok(())
            },
        )
    })
}
