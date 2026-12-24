use anyhow::Result;

use crate::database::effects_database::EffectLayerMode;
use crate::geometry::Vec2;
use crate::image_util::{ColorRGB, Image1, Image8, ImageRGB, LRect};
use crate::render::image::{CopyParams, Ink, copy_pixels32};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::{for_each_standard_erosion_point, get_3d_lr, pixel_gradient};

pub(in crate::render::stages::effect_stage) fn render_destructive_melt(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let grad_af = context.effect.affect_gradient_and_decals.unwrap_or(false);
    let mask_asset = context
        .load_asset("destructiveMeltMask")
        .ok_or_else(|| anyhow::anyhow!("destructiveMeltMask asset missing"))?;
    let destroy_asset = context
        .load_asset("destructiveMeltDestroy")
        .ok_or_else(|| anyhow::anyhow!("destructiveMeltDestroy asset missing"))?;
    let destroy_mask = Image1::silhouette32(destroy_asset.as_ref(), false);
    let white_destroy = Image8::filled(destroy_asset.width, destroy_asset.height, 255);

    // C# copies RGB (or 8-bit gradient) sources into the L8 gradient images.
    // This closure mirrors `copyPixels` scaling, optional masking and ink 39.
    let copy_gradient = |dst: &mut Image8,
                         src: &Image8,
                         dst_rect: LRect,
                         src_rect: LRect,
                         mask: Option<&Image1>,
                         darkest: bool| {
        if dst_rect.l > dst.width as i32
            || dst_rect.t > dst.height as i32
            || dst_rect.r < 0
            || dst_rect.b < 0
        {
            return;
        }
        let src_l = src_rect.l as f32 / src.width as f32;
        let src_t = src_rect.t as f32 / src.height as f32;
        let src_r = src_rect.r as f32 / src.width as f32;
        let src_b = src_rect.b as f32 / src.height as f32;
        let src_w = src_r - src_l;
        let src_h = src_b - src_t;
        let dst_w = (dst_rect.r - dst_rect.l) as f32;
        let dst_h = (dst_rect.b - dst_rect.t) as f32;
        if src_w <= 0.0 || src_h <= 0.0 || dst_w <= 0.0 || dst_h <= 0.0 {
            return;
        }
        let mut s = src_w / (dst_w * 2.0) + src_l;
        let mut t = src_h / (dst_h * 2.0) + src_t;
        let inc_s = src_w / dst_w;
        let inc_t = src_h / dst_h;
        let (mut dl, mut dr) = (dst_rect.l, dst_rect.r);
        let (mut dt, mut db) = (dst_rect.t, dst_rect.b);
        if dl < 0 {
            s += -dl as f32 * inc_s;
            dl = 0;
        }
        dr = dr.min(dst.width as i32);
        if dt < 0 {
            t += -dt as f32 * inc_t;
            dt = 0;
        }
        db = db.min(dst.height as i32);
        let mut y = dt;
        while y < db {
            let img_row = (t * src.height as f32) as i32 * src.width as i32;
            let mut x = dl;
            let mut s_now = s;
            while x < dr {
                let mut skip = false;
                if let Some(mask) = mask {
                    let mask_x = (s_now * src.width as f32) as i32;
                    let mask_y = (t * src.height as f32) as i32;
                    if mask_x < 0
                        || mask_y < 0
                        || mask_x >= mask.width as i32
                        || mask_y >= mask.height as i32
                        || mask.get(mask_x, mask_y)
                    {
                        skip = true;
                    }
                }
                if !skip {
                    let value = if s_now < 0.0 || s_now >= 1.0 || t < 0.0 || t >= 1.0 {
                        255
                    } else {
                        src.data[(img_row + (s_now * src.width as f32) as i32) as usize]
                    };
                    let index = (dst.width as i32 * y + x) as usize;
                    if darkest {
                        dst.data[index] = dst.data[index].min(value);
                    } else {
                        dst.data[index] = value;
                    }
                }
                x += 1;
                s_now += inc_s;
            }
            y += 1;
            t += inc_t;
        }
    };

    for_each_effect_tile(context, |context, world_tile, strength| {
        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, effect, lr, point, dmin, dmax| {
                if (lr as i32) < dmin || (lr as i32) > dmax {
                    return Ok(());
                }

                let cl_is_w = frames.layers[lr].pixel(point) == ColorRGB::WHITE;
                let cla_is_w = pixel_gradient(&frames.gradient_a[lr], point).is_none();
                let clb_is_w = pixel_gradient(&frames.gradient_b[lr], point).is_none();
                let cldc_is_w = frames.decals[lr].pixel(point) == ColorRGB::WHITE;

                let maskimg = mask_asset.as_ref();
                let mask_rect = maskimg.rect();
                let width = maskimg.width as i32;
                let height = maskimg.height as i32;
                let half_w = width as f32 / 2.0;
                let half_h = height as f32 / 2.0;
                let mut rct = LRect {
                    l: (point.x - half_w).round() as i32,
                    t: (point.y - half_h).round() as i32,
                    r: (point.x + half_w).round() as i32,
                    b: (point.y + half_h).round() as i32,
                };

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

                let mut cpaimg = Image8::filled(maskimg.width, maskimg.height, 255);
                let mut cpbimg = Image8::filled(maskimg.width, maskimg.height, 255);
                let mut cpdcimg = ImageRGB::filled(maskimg.width, maskimg.height, ColorRGB::WHITE);
                if grad_af {
                    for y in 0..height {
                        for x in 0..width {
                            let index = (y * width + x) as usize;
                            let sx = rct.l + x;
                            let sy = rct.t + y;
                            if let Some(value) = frames.gradient_a[lr].get_pixel(sx, sy) {
                                cpaimg.data[index] = value;
                            }
                            if let Some(value) = frames.gradient_b[lr].get_pixel(sx, sy) {
                                cpbimg.data[index] = value;
                            }
                            cpdcimg.data[index] = frames.decals[lr].get_or_white(sx, sy);
                        }
                    }
                    for y in 0..height {
                        for x in 0..width {
                            if maskimg.get_or_white(x, y) != ColorRGB::WHITE {
                                let index = (y * width + x) as usize;
                                cpaimg.data[index] = 255;
                                cpbimg.data[index] = 255;
                                cpdcimg.data[index] = ColorRGB::WHITE;
                            }
                        }
                    }
                }

                let jitter = Vec2::new((rng.random(3) - 2) as f32, (rng.random(3) - 2) as f32);
                rct = rct.translated(jitter);
                let mvdown = rng.random(7) as f32 * strength / 100.0;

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
                let nwrect_half = LRect {
                    l: rct.l,
                    t: rct.t,
                    r: rct.r,
                    b: (rct.b as f32 + mvdown * 0.5).round() as i32,
                };

                copy_pixels32(
                    &mut frames.layers[lr],
                    &cpimg,
                    nwrect,
                    cp_rect,
                    &CopyParams::new(Ink::Copy, None).with_mask(&destroy_mask),
                );
                copy_pixels32(
                    &mut frames.layers[nw_lr],
                    &cpimg,
                    nwrect_half,
                    cp_rect,
                    &CopyParams::new(Ink::BackgroundTransparent, None).with_mask(&destroy_mask),
                );
                if cl_is_w {
                    copy_pixels32(
                        &mut frames.layers[lr],
                        destroy_asset.as_ref(),
                        nwrect,
                        destroy_asset.rect(),
                        &CopyParams::new(Ink::BackgroundTransparent, Some(ColorRGB::WHITE)),
                    );
                }

                if grad_af {
                    copy_gradient(
                        &mut frames.gradient_a[lr],
                        &cpaimg,
                        nwrect,
                        cp_rect,
                        Some(&destroy_mask),
                        false,
                    );
                    copy_gradient(
                        &mut frames.gradient_a[nw_lr],
                        &cpaimg,
                        nwrect_half,
                        cp_rect,
                        Some(&destroy_mask),
                        true,
                    );
                    if cla_is_w {
                        copy_gradient(
                            &mut frames.gradient_a[lr],
                            &white_destroy,
                            nwrect,
                            white_destroy.rect(),
                            Some(&destroy_mask),
                            false,
                        );
                    }
                    copy_gradient(
                        &mut frames.gradient_b[lr],
                        &cpbimg,
                        nwrect,
                        cp_rect,
                        Some(&destroy_mask),
                        false,
                    );
                    copy_gradient(
                        &mut frames.gradient_b[nw_lr],
                        &cpbimg,
                        nwrect_half,
                        cp_rect,
                        Some(&destroy_mask),
                        true,
                    );
                    if clb_is_w {
                        copy_gradient(
                            &mut frames.gradient_b[lr],
                            &white_destroy,
                            nwrect,
                            white_destroy.rect(),
                            Some(&destroy_mask),
                            false,
                        );
                    }
                    copy_pixels32(
                        &mut frames.decals[lr],
                        &cpdcimg,
                        nwrect,
                        cp_rect,
                        &CopyParams::new(Ink::Copy, None).with_mask(&destroy_mask),
                    );
                    copy_pixels32(
                        &mut frames.decals[nw_lr],
                        &cpdcimg,
                        nwrect_half,
                        cp_rect,
                        &CopyParams::new(Ink::BackgroundTransparent, None).with_mask(&destroy_mask),
                    );
                    if cldc_is_w {
                        copy_pixels32(
                            &mut frames.decals[lr],
                            destroy_asset.as_ref(),
                            nwrect,
                            destroy_asset.rect(),
                            &CopyParams::new(Ink::BackgroundTransparent, Some(ColorRGB::WHITE)),
                        );
                    }
                }
                Ok(())
            },
        )
    })
}
