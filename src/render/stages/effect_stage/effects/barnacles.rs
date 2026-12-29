use anyhow::{Context, Result};

use crate::database::effects_database::EffectLayerMode;
use crate::geometry::Vec2;
use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::{for_each_standard_erosion_point, get_3d_lr, pixel_gradient};

pub(in crate::render::stages::effect_stage) fn render_barnacles(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
        let rust_dot = Some(
            context
                .load_asset("rustDot")
                .context("rustDot asset missing")?,
        );
        let barnacle1 = Some(
            context
                .load_asset("barnacle1")
                .context("barnacle1 asset missing")?,
        );
        let barnacle2 = Some(
            context
                .load_asset("barnacle2")
                .context("barnacle2 asset missing")?,
        );
        let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
        let grad_af = context.effect.affect_gradient_and_decals.unwrap_or(false);

        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, effect, lr, mut point, dmin, dmax| {
                let direction = Vec2::from_clockwise_degrees(rng.random(360) as f32) * 4.0;
                point += direction;
                let in_range = (lr as i32) >= dmin && (lr as i32) <= dmax;
                let cl = if in_range {
                    frames.layers[lr].pixel(point)
                } else {
                    ColorRGB::WHITE
                };
                if cl == ColorRGB::WHITE {
                    return Ok(());
                }
                let cl_a = if in_range {
                    pixel_gradient(&frames.gradient_a[lr], point)
                } else {
                    None
                };
                let cl_b = if in_range {
                    pixel_gradient(&frames.gradient_b[lr], point)
                } else {
                    None
                };
                let cl_dc = if in_range {
                    frames.decal_pixel(lr, point)
                } else {
                    ColorRGB::WHITE
                };
                let nw_lr = if effect.is_3d {
                    get_3d_lr(lr, layer_mode, rng)
                } else {
                    (lr as i32 - 1 + rng.random(2)).clamp(dmin, dmax) as usize
                };
                if rng.random(2) == 2 {
                    let b1 = barnacle1.as_deref().expect("barnacle1 asset");
                    let b2 = barnacle2.as_deref().expect("barnacle2 asset");
                    let rect1 = LRect::from_point_offset(point, -3, -3, 4, 4);
                    frames.layers[nw_lr].paint(b1, b1.rect(), rect1, Some(cl));
                    if grad_af {
                        if cl_dc != ColorRGB::WHITE {
                            frames.ensure_decals()[nw_lr].paint(b1, b1.rect(), rect1, Some(cl_dc));
                        }
                        if cl_a.is_some() {
                            frames.gradient_a[nw_lr].paint_gradient_rect(rect1, b1, b1.rect());
                        }
                        if cl_b.is_some() {
                            frames.gradient_b[nw_lr].paint_gradient_rect(rect1, b1, b1.rect());
                        }
                    }
                    let rect2 = LRect::from_point_offset(point, -2, -2, 3, 3);
                    frames.layers[nw_lr].paint(
                        b2,
                        b2.rect(),
                        rect2,
                        Some(ColorRGB::new(255, 0, 0)),
                    );
                } else {
                    let ofst = rng.random(2) - 1;
                    let dot = rust_dot.as_deref().expect("rust dot asset");
                    let rect = LRect::from_point_offset(point, -2 + ofst, -2, 2 + ofst, 2);
                    let color = if rng.random(2) == 1 {
                        ColorRGB::new(255, 0, 0)
                    } else {
                        cl
                    };
                    frames.layers[nw_lr].paint(dot, dot.rect(), rect, Some(color));
                    if grad_af {
                        if cl_dc != ColorRGB::WHITE {
                            frames.ensure_decals()[nw_lr].paint(dot, dot.rect(), rect, Some(cl_dc));
                        }
                        if cl_a.is_some() {
                            frames.gradient_a[nw_lr].paint_gradient_rect(rect, dot, dot.rect());
                        }
                        if cl_b.is_some() {
                            frames.gradient_b[nw_lr].paint_gradient_rect(rect, dot, dot.rect());
                        }
                    }
                }
                Ok(())
            },
        )
    })
}
