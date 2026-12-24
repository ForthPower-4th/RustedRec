use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::Vec2;
use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::{for_each_standard_erosion_point, get_3d_lr};

pub(in crate::render::stages::effect_stage) fn render_colored_barnacles(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let plant_color = match params {
        EffectParams::EffectColor(color) => color,
        _ => PlantColor::Color2,
    };
    let color_layer = plant_color.gradient_layer();
    let color_ind = plant_color.rgb();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let rust_dot = context
        .load_asset("rustDot")
        .ok_or_else(|| anyhow::anyhow!("rustDot asset missing"))?;
    let barnacle1 = context
        .load_asset("barnacle1")
        .ok_or_else(|| anyhow::anyhow!("barnacle1 asset missing"))?;
    let barnacle2 = context
        .load_asset("barnacle2")
        .ok_or_else(|| anyhow::anyhow!("barnacle2 asset missing"))?;

    for_each_effect_tile(context, |context, world_tile, strength| {
        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, effect, lr, mut point, dmin, dmax| {
                point += Vec2::from_clockwise_degrees(rng.random(360) as f32) * 4.0;
                if (lr as i32) < dmin || (lr as i32) > dmax {
                    return Ok(());
                }
                let cl = frames.layers[lr].pixel(point);
                if cl == ColorRGB::WHITE {
                    return Ok(());
                }
                let nw_lr = if effect.is_3d {
                    get_3d_lr(lr, layer_mode, rng)
                } else {
                    (lr as i32 - 1 + rng.random(2)).clamp(dmin, dmax) as usize
                };

                if color_layer == 2 {
                    if rng.random(2) == 2 {
                        let b1 = barnacle1.as_ref();
                        let b2 = barnacle2.as_ref();
                        let rect1 = LRect::from_point_offset(point, -3, -3, 4, 4);
                        frames.layers[nw_lr].paint(b1, b1.rect(), rect1, Some(cl));
                        let rect2 = LRect::from_point_offset(point, -2, -2, 3, 3);
                        frames.layers[nw_lr].paint(
                            b2,
                            b2.rect(),
                            rect2,
                            Some(ColorRGB::new(255, 0, 0)),
                        );
                    } else {
                        let ofst = rng.random(2) - 1;
                        let dot = rust_dot.as_ref();
                        let rect = LRect::from_point_offset(point, -2 + ofst, -2, 2 + ofst, 2);
                        let color = if rng.random(2) == 1 {
                            ColorRGB::new(255, 0, 0)
                        } else {
                            cl
                        };
                        frames.layers[nw_lr].paint(dot, dot.rect(), rect, Some(color));
                    }
                } else if rng.random(2) == 2 {
                    let b1 = barnacle1.as_ref();
                    let b2 = barnacle2.as_ref();
                    let rect1 = LRect::from_point_offset(point, -3, -3, 4, 4);
                    frames.layers[nw_lr].paint(b1, b1.rect(), rect1, Some(cl));
                    let rect2 = LRect::from_point_offset(point, -2, -2, 3, 3);
                    frames.layers[nw_lr].paint(b2, b2.rect(), rect2, Some(color_ind));
                    if color_layer == 0 {
                        frames.gradient_a[nw_lr].paint_gradient_rect(rect2, b2, b2.rect());
                    } else {
                        frames.gradient_b[nw_lr].paint_gradient_rect(rect2, b2, b2.rect());
                    }
                } else {
                    let ofst = rng.random(2) - 1;
                    let dot = rust_dot.as_ref();
                    let rect = LRect::from_point_offset(point, -2 + ofst, -2, 2 + ofst, 2);
                    frames.layers[nw_lr].paint(dot, dot.rect(), rect, Some(color_ind));
                    if color_layer == 0 {
                        frames.gradient_a[nw_lr].paint_gradient_rect(rect, dot, dot.rect());
                    } else {
                        frames.gradient_b[nw_lr].paint_gradient_rect(rect, dot, dot.rect());
                    }
                }
                Ok(())
            },
        )
    })
}
