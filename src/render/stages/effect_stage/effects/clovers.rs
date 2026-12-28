use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{rotate_to_quad, tile_center};
use crate::image_util::{ColorRGB, LRect};
use crate::level::GeoType;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::{for_each_standard_erosion_point, get_3d_lr};

pub(in crate::render::stages::effect_stage) fn render_clovers(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_indices = layer_mode.layer_indices();

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let roots = (1..=6)
            .map(|i| {
                tile_context
                    .level_on_render
                    .load_member(&format!("CloverRoot{i}"))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| anyhow::anyhow!("CloverRoot asset missing"))?;
        let root_grads = (1..=6)
            .map(|i| {
                tile_context
                    .level_on_render
                    .load_member(&format!("CloverRoot{i}G"))
            })
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| anyhow::anyhow!("CloverRoot gradient asset missing"))?;

        {
            let frames = &mut *tile_context.frames;
            let rng = &mut *tile_context.rng;
            let level = tile_context.level_on_render.level;
            let middle = tile_center(view_tile);
            let root_rect = roots[0].rect();

            for &layer_index in layer_indices {
                if level.cell_geo(world_tile, layer_index) == GeoType::Air {
                    continue;
                }
                if (gradient_layer >= 2 && strength < 50.0)
                    || (gradient_layer < 2 && strength < 15.0)
                {
                    continue;
                }
                let rct = LRect::from_point_offset(middle, -10, -10, 10, 10);
                let rct2 = if rng.random(2) == 1 {
                    LRect::from_point_offset(middle, -15, -15, 5, 5)
                } else {
                    LRect::from_point_offset(middle, -5, -5, 15, 15)
                };
                let first = layer_index * 10;
                let second = first + 5;

                if gradient_layer >= 2 {
                    let blue = ColorRGB::new(0, 0, 255);
                    let first_root = (rng.random(6) - 1) as usize;
                    frames.paint_layer(first, roots[first_root].as_ref(), root_rect, rct, Some(blue));
                    let second_root = (rng.random(6) - 1) as usize;
                    frames.paint_layer(
                        first,
                        roots[second_root].as_ref(),
                        root_rect,
                        rct2,
                        Some(blue),
                    );
                    let third_root = (rng.random(6) - 1) as usize;
                    frames.paint_layer(
                        second,
                        roots[third_root].as_ref(),
                        root_rect,
                        rct,
                        Some(blue),
                    );
                    let fourth_root = (rng.random(6) - 1) as usize;
                    frames.paint_layer(
                        second,
                        roots[fourth_root].as_ref(),
                        root_rect,
                        rct2,
                        Some(blue),
                    );
                } else {
                    let first_root = (rng.random(6) - 1) as usize;
                    let second_root = (rng.random(6) - 1) as usize;
                    let third_root = (rng.random(6) - 1) as usize;
                    let fourth_root = (rng.random(6) - 1) as usize;
                    for (depth, index, rect) in [
                        (first, first_root, rct),
                        (first, second_root, rct2),
                        (second, third_root, rct),
                        (second, fourth_root, rct2),
                    ] {
                        frames.paint_layer(
                            depth,
                            roots[index].as_ref(),
                            root_rect,
                            rect,
                            Some(color),
                        );
                        frames.paint_gradient_rect(
                            gradient_layer == 0,
                            depth,
                            root_grads[index].as_ref(),
                            root_rect,
                            rect,
                        );
                    }
                }
            }
        }

        let leaf3 = tile_context
            .level_on_render
            .load_member("3LCloverGraf")
            .ok_or_else(|| anyhow::anyhow!("3LCloverGraf asset missing"))?;
        let leaf3_grad = tile_context
            .level_on_render
            .load_member("3LCloverGrad")
            .ok_or_else(|| anyhow::anyhow!("3LCloverGrad asset missing"))?;
        let leaf4 = tile_context
            .level_on_render
            .load_member("4LCloverGraf")
            .ok_or_else(|| anyhow::anyhow!("4LCloverGraf asset missing"))?;
        let leaf4_grad = tile_context
            .level_on_render
            .load_member("4LCloverGrad")
            .ok_or_else(|| anyhow::anyhow!("4LCloverGrad asset missing"))?;

        for_each_standard_erosion_point(
            tile_context,
            world_tile,
            strength,
            |frames, rng, effect, lr, point, dmin, dmax| {
                if lr < dmin as usize || lr > dmax as usize {
                    return Ok(());
                }
                if frames.layers[lr].pixel(point) == ColorRGB::WHITE {
                    return Ok(());
                }
                let nwlr = if effect.is_3d {
                    get_3d_lr(lr, layer_mode, rng)
                } else {
                    (lr as i32 - 1 + rng.random(2)).clamp(dmin, dmax) as usize
                };
                let nwlr = nwlr.min(29);
                let str = if nwlr <= 9 {
                    1
                } else {
                    rng.random(2)
                };
                if str != 1 {
                    return Ok(());
                }

                let n = [1.0f32, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 1.5][(rng.random(8) - 1) as usize];
                let h1 = -5.0 * n;
                let h2 = 6.0 * n;
                let quad = rotate_to_quad(
                    point.x + h1,
                    point.y + h1,
                    point.x + h2,
                    point.y + h2,
                    rng.random(360) as f32,
                );
                if gradient_layer >= 2 {
                    let four = rng.random(60) == 1;
                    let image = if four { leaf4.as_ref() } else { leaf3.as_ref() };
                    let colors = [
                        ColorRGB::new(255, 0, 0),
                        ColorRGB::new(0, 255, 0),
                        ColorRGB::new(0, 0, 255),
                    ];
                    let clover_color = colors[(rng.random(3) - 1) as usize];
                    frames.paint_layer_quad(nwlr, image, quad, image.rect(), Some(clover_color));
                } else {
                    let four = rng.random(60) == 1;
                    let (image, gradient) = if four {
                        (leaf4.as_ref(), leaf4_grad.as_ref())
                    } else {
                        (leaf3.as_ref(), leaf3_grad.as_ref())
                    };
                    frames.paint_layer_quad(nwlr, image, quad, image.rect(), Some(color));
                    frames.paint_gradient_quad(gradient_layer == 0, nwlr, gradient, quad, gradient.rect());
                }
                Ok(())
            },
        )
    })
}
