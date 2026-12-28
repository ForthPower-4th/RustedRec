use anyhow::Result;

use crate::database::effects_database::PlantColor;
use crate::geometry::LRect;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::plant_common::{copy_gradient_asset_rect, for_each_standard_plant_point};

pub(in crate::render::stages::effect_stage) fn render_lavenders(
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
                let rnd = rng.random(3);
                let rndsz = rng.random(20);
                let rect =
                    LRect::from_point_offset(point, -4, -103 - 2 * rndsz, 4, 3);
                let flip = rng.random(2) == 2;
                let source_rect = LRect {
                    l: (rnd - 1) * 8,
                    t: 1,
                    r: rnd * 8,
                    b: 107,
                };
                let source = level_on_render
                    .load_member("lavendersGraf")
                    .ok_or_else(|| anyhow::anyhow!("lavendersGraf asset missing"))?;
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
                            .load_member("lavendersGrad")
                            .ok_or_else(|| anyhow::anyhow!("lavendersGrad asset missing"))?;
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
                            .load_member("lavendersGrad")
                            .ok_or_else(|| anyhow::anyhow!("lavendersGrad asset missing"))?;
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

                let flowers = level_on_render
                    .load_member("lavendersFlowers")
                    .ok_or_else(|| anyhow::anyhow!("lavendersFlowers asset missing"))?;
                let px = point.x.round() as i32;
                let py = point.y.round() as i32;
                for cal in 0..=2 {
                    let caler = i32::from(cal == 2);
                    for rep in -1..=1 {
                        let rand = rng.random(5);
                        let get_rect = LRect {
                            l: (rand - 1) * 10,
                            t: 1 + 10 * caler,
                            r: rand * 10,
                            b: 11 + 10 * caler,
                        };
                        let nrect = LRect {
                            l: px - 5,
                            t: py + (-105 + 10 * cal - 2 * rndsz),
                            r: px + 5,
                            b: py + (-95 + 10 * cal - 2 * rndsz),
                        };
                        let new_lr = (depth as i32 + rep).clamp(0, 29) as usize;
                        frames.paint_layer(
                            new_lr,
                            flowers.as_ref(),
                            get_rect,
                            nrect,
                            Some(color),
                        );
                        if gradient_layer < 2 {
                            copy_gradient_asset_rect(
                                frames,
                                gradient_layer,
                                new_lr,
                                flowers.as_ref(),
                                get_rect,
                                nrect,
                                0.0,
                            );
                        }
                    }
                }
                Ok(())
            },
        )
    })
}
