use anyhow::Result;

use crate::database::effects_database::PlantColor;
use crate::image_util::LRect;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::{copy_gradient_asset_rect, for_each_standard_plant_point};

pub(in crate::render::stages::effect_stage) fn render_dandelions(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
        let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
        let color = plant_color.rgb();
        let gradient_layer = plant_color.gradient_layer();
        let amount = context.rng.random(10) as f32;
        let level_on_render = context.level_on_render;

        for_each_standard_plant_point(
            context,
            world_tile,
            strength,
            amount,
            |frames, rng, point, depth| {
                let frame = rng.random(15);
                let rect = LRect::from_point_offset(point, -6, -28, 6, 0);
                let flip = rng.random(2) == 2;
                let source_rect = LRect {
                    l: (frame - 1) * 12 + 1,
                    t: 0,
                    r: frame * 12 + 1,
                    b: 28,
                };
                let quad = flip.then(|| rect.vert_flip_quad());
                let source = level_on_render
                    .load_member("dandelionsGraf")
                    .ok_or_else(|| anyhow::anyhow!("dandelionsGraf asset missing"))?;
                if let Some(quad) = quad {
                    frames.paint_layer_quad(
                        depth,
                        source.as_ref(),
                        quad,
                        source_rect,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        let gradient = level_on_render
                            .load_member("dandelionsGrad")
                            .ok_or_else(|| anyhow::anyhow!("dandelionsGrad asset missing"))?;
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
                    frames.paint_layer(depth, source.as_ref(), source_rect, rect, Some(color));
                    if gradient_layer < 2 {
                        let gradient = level_on_render
                            .load_member("dandelionsGrad")
                            .ok_or_else(|| anyhow::anyhow!("dandelionsGrad asset missing"))?;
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
                Ok(())
            },
        )
    })
}
