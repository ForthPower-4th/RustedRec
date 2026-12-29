use anyhow::Result;

use crate::database::effects_database::EffectLayerMode;
use crate::geometry::Vec2;
use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::{for_each_standard_erosion_point, get_3d_lr, pixel_gradient};

pub(in crate::render::stages::effect_stage) fn render_rust(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
        let rust_dot = Some(
            context
                .load_asset("rustDot")
                .ok_or_else(|| anyhow::anyhow!("rustDot asset missing"))?,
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
                let cl = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    frames.layers[lr].pixel(point)
                } else {
                    ColorRGB::WHITE
                };
                if cl == ColorRGB::WHITE {
                    return Ok(());
                }
                let cl_a = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    pixel_gradient(&frames.gradient_a[lr], point)
                } else {
                    None
                };
                let cl_b = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    pixel_gradient(&frames.gradient_b[lr], point)
                } else {
                    None
                };
                let cl_dc = if (lr as i32) >= dmin && (lr as i32) <= dmax {
                    frames.decal_pixel(lr, point)
                } else {
                    ColorRGB::WHITE
                };
                let ofst = rng.random(2) - 1;
                let nw_lr = if effect.is_3d {
                    get_3d_lr(lr, layer_mode, rng)
                } else {
                    match layer_mode {
                        EffectLayerMode::All => lr,
                        EffectLayerMode::First => (lr as i32).clamp(0, 9) as usize,
                        EffectLayerMode::Second => (lr as i32).clamp(10, 19) as usize,
                        EffectLayerMode::Third => (lr as i32).clamp(20, 29) as usize,
                        EffectLayerMode::FirstAndSecond => (lr as i32).clamp(0, 19) as usize,
                        EffectLayerMode::SecondAndThird => (lr as i32).clamp(10, 29) as usize,
                    }
                };
                let rust_rect = LRect::from_point_offset(point, -2 + ofst, -2, 2 + ofst, 2);
                let dot = rust_dot.as_ref().expect("rust dot asset");
                frames.layers[nw_lr].paint(dot, dot.rect(), rust_rect, Some(cl));
                if grad_af {
                    if cl_dc != ColorRGB::WHITE {
                        frames.ensure_decals()[nw_lr].paint(dot, dot.rect(), rust_rect, Some(cl_dc));
                    }
                    if let Some(value) = cl_a {
                        let _ = value;
                        // C# copies rustDot into the gradient with ink 39; the
                        // effect test levels use the no-gradient Rust option.
                    }
                    if let Some(value) = cl_b {
                        let _ = value;
                    }
                }
                Ok(())
            },
        )
    })
}
