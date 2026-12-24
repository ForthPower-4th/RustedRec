use anyhow::Result;

use crate::database::effects_database::EffectLayerMode;
use crate::image_util::{ColorRGB, ImageRGB, LRect};
use crate::render::image::{CopyParams, Ink, copy_pixels32};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::{for_each_standard_erosion_point, get_3d_lr};

pub(in crate::render::stages::effect_stage) fn render_super_melt(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let grad_af = context.effect.affect_gradient_and_decals.unwrap_or(false);
    let mask_asset = context
        .load_asset("destructiveMeltMask")
        .ok_or_else(|| anyhow::anyhow!("destructiveMeltMask asset missing"))?;

    for_each_effect_tile(context, |context, world_tile, strength| {
        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, effect, lr, point, dmin, dmax| {
                if (lr as i32) < dmin || (lr as i32) > dmax {
                    return Ok(());
                }
                if frames.layers[lr].pixel(point) == ColorRGB::WHITE {
                    return Ok(());
                }

                let maskimg = mask_asset.as_ref();
                let mask_rect = maskimg.rect();
                let width = maskimg.width as i32;
                let height = maskimg.height as i32;
                let half_w = width as f32 / 2.0;
                let half_h = height as f32 / 2.0;
                let rct = LRect {
                    l: (point.x - half_w).round() as i32,
                    t: (point.y - half_h).round() as i32,
                    r: (point.x + half_w).round() as i32,
                    b: (point.y + half_h).round() as i32,
                };

                // Snapshot the layer around the point, then paint the mask's
                // non-white pixels over it in white.
                let cp_rect = LRect::from_size(maskimg.width, maskimg.height);
                let mut cpimg = ImageRGB::filled(maskimg.width, maskimg.height, ColorRGB::WHITE);
                copy_pixels32(
                    &mut cpimg,
                    &frames.layers[lr],
                    cp_rect,
                    rct,
                    &CopyParams::new(Ink::Copy, None),
                );
                copy_pixels32(
                    &mut cpimg,
                    maskimg,
                    cp_rect,
                    mask_rect,
                    &CopyParams::new(Ink::BackgroundTransparent, Some(ColorRGB::WHITE)),
                );

                let mvdown = rng.random(7) as f32 * strength / 100.0;

                let mut cpaimg = ImageRGB::filled(maskimg.width, maskimg.height, ColorRGB::WHITE);
                let mut cpbimg = ImageRGB::filled(maskimg.width, maskimg.height, ColorRGB::WHITE);
                let mut cpdcimg = ImageRGB::filled(maskimg.width, maskimg.height, ColorRGB::WHITE);
                if grad_af {
                    for y in 0..height {
                        for x in 0..width {
                            let index = (y * width + x) as usize;
                            let sx = rct.l + x;
                            let sy = rct.t + y;
                            if let Some(value) = frames.gradient_a[lr].get_pixel(sx, sy) {
                                cpaimg.data[index] = ColorRGB::new(value, value, value);
                            }
                            if let Some(value) = frames.gradient_b[lr].get_pixel(sx, sy) {
                                cpbimg.data[index] = ColorRGB::new(value, value, value);
                            }
                            cpdcimg.data[index] = frames.decals[lr].get_or_white(sx, sy);
                        }
                    }
                    for y in 0..height {
                        for x in 0..width {
                            if maskimg.get_or_white(x, y) != ColorRGB::WHITE {
                                let index = (y * width + x) as usize;
                                cpaimg.data[index] = ColorRGB::WHITE;
                                cpbimg.data[index] = ColorRGB::WHITE;
                                cpdcimg.data[index] = ColorRGB::WHITE;
                            }
                        }
                    }
                }

                let mut nw_lr = if effect.is_3d {
                    get_3d_lr(lr, layer_mode, rng)
                } else {
                    (lr as i32 - 1 + rng.random(2)).clamp(dmin, dmax) as usize
                };
                if (lr > 6 && nw_lr <= 6) || (nw_lr > 6 && lr <= 6) {
                    nw_lr = (lr as i32).clamp(dmin, dmax) as usize;
                }

                let nwrect = LRect {
                    l: rct.l,
                    t: rct.t,
                    r: rct.r,
                    b: (rct.b as f32 + mvdown).round() as i32,
                };
                frames.layers[nw_lr].paint(&cpimg, cp_rect, nwrect, None);
                if grad_af {
                    frames.gradient_a[nw_lr].paint_gradient_rect(nwrect, &cpaimg, cp_rect);
                    frames.gradient_b[nw_lr].paint_gradient_rect(nwrect, &cpbimg, cp_rect);
                    frames.decals[nw_lr].paint(&cpdcimg, cp_rect, nwrect, None);
                }
                Ok(())
            },
        )
    })
}
