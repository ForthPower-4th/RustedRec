use anyhow::Result;

use crate::database::effects_database::PlantColor;
use crate::geometry::LRect;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::{copy_gradient_asset_rect, for_each_standard_plant_point};

pub(in crate::render::stages::effect_stage) fn render_reeds(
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
                let rnd = rng.random(4);
                let rndsz = rng.random(30);
                let rect = LRect::from_point_offset(point, -60, -190 - 2 * rndsz, 60, 10);
                let flip = rng.random(2) == 2;
                let source_rect = LRect {
                    l: (rnd - 1) * 120,
                    t: 1,
                    r: rnd * 120,
                    b: 201,
                };
                let source = level_on_render
                    .load_member("reedsGraf2")
                    .ok_or_else(|| anyhow::anyhow!("reedsGraf2 asset missing"))?;

                if flip {
                    let quad = rect.vert_flip_quad();
                    frames.paint_layer_quad(
                        depth,
                        source.as_ref(),
                        quad,
                        source_rect,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        let gradient = level_on_render
                            .load_member("reedsGrad2")
                            .ok_or_else(|| anyhow::anyhow!("reedsGrad2 asset missing"))?;
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            depth,
                            gradient.as_ref(),
                            quad,
                            source_rect,
                            0.0,
                            1.0,
                        );
                    }
                } else {
                    frames.paint_layer(depth, source.as_ref(), source_rect, rect, Some(color));
                    if gradient_layer < 2 {
                        let gradient = level_on_render
                            .load_member("reedsGrad2")
                            .ok_or_else(|| anyhow::anyhow!("reedsGrad2 asset missing"))?;
                        copy_gradient_asset_rect(
                            frames,
                            gradient_layer,
                            depth,
                            gradient.as_ref(),
                            source_rect,
                            rect,
                            0.0,
                        );
                    }
                }
                Ok(())
            },
        )
    })
}
