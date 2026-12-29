use anyhow::Result;

use crate::database::effects_database::EffectLayerMode;
use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::{for_each_standard_erosion_point, get_3d_lr, pixel_gradient};

pub(in crate::render::stages::effect_stage) fn render_fat_slime(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let grad_af = context.effect.affect_gradient_and_decals.unwrap_or(false);
    let red = ColorRGB::new(255, 0, 0);
    let green = ColorRGB::new(0, 255, 0);
    let blue = ColorRGB::new(0, 0, 255);

    for_each_effect_tile(context, |context, world_tile, strength| {
        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, effect, lr, point, dmin, dmax| {
                if (lr as i32) < dmin || (lr as i32) > dmax {
                    return Ok(());
                }
                let cl = frames.layers[lr].pixel(point);
                if cl == ColorRGB::WHITE {
                    return Ok(());
                }
                let cl_a = pixel_gradient(&frames.gradient_a[lr], point);
                let cl_b = pixel_gradient(&frames.gradient_b[lr], point);
                let cl_dc = frames.decal_pixel(lr, point);

                let ofst = rng.random(2) - 1;
                let r1 = rng.random(6);
                let r2 = rng.random(r1);
                let lgt = 3 + rng.random(r2);
                let big = rng.random(3);
                let fat = rng.random(2);
                let nw_lr = if effect.is_3d {
                    get_3d_lr(lr, layer_mode, rng)
                } else {
                    (lr as i32 - 1 + rng.random(2)).clamp(dmin, dmax) as usize
                };

                let pick_color = |rng: &mut crate::render::rng::Rng| -> ColorRGB {
                    match rng.random(10) {
                        1..=7 => cl,
                        8 => red,
                        9 => green,
                        _ => blue,
                    }
                };
                let first = LRect::from_point_offset(point, ofst, 0, big + ofst, fat + lgt);
                let color = pick_color(rng);
                frames.layers[nw_lr].fill_lrect(first, color);
                let on_dc = cl_dc != ColorRGB::WHITE;
                if grad_af {
                    if on_dc {
                        frames.ensure_decals()[nw_lr].fill_lrect(first, cl_dc);
                    }
                    if let Some(value) = cl_a {
                        frames.gradient_a[nw_lr].fill_lrect(first, value);
                    }
                    if let Some(value) = cl_b {
                        frames.gradient_b[nw_lr].fill_lrect(first, value);
                    }
                }

                let second = if rng.random(2) == 1 {
                    LRect::from_point_offset(point, ofst + 1, 1, big + ofst + 1, fat + lgt - 1)
                } else {
                    LRect::from_point_offset(point, ofst - 1, 1, big + ofst - 1, fat + lgt - 1)
                };
                let color = pick_color(rng);
                frames.layers[nw_lr].fill_lrect(second, color);
                if grad_af {
                    if on_dc {
                        frames.ensure_decals()[nw_lr].fill_lrect(second, cl_dc);
                    }
                    if let Some(value) = cl_a {
                        frames.gradient_a[nw_lr].fill_lrect(second, value);
                    }
                    if let Some(value) = cl_b {
                        frames.gradient_b[nw_lr].fill_lrect(second, value);
                    }
                }
                Ok(())
            },
        )
    })
}
