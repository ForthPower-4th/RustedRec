use anyhow::Result;

use crate::database::effects_database::EffectLayerMode;
use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::{for_each_standard_erosion_point, get_3d_lr, pixel_gradient};

pub(in crate::render::stages::effect_stage) fn render_slime(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
        let slime_always_affects_editor_decals = context
            .level_on_render
            .config_bool("Slime always affects editor decals");
        let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
        let grad_af = context.effect.affect_gradient_and_decals.unwrap_or(false);

        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, effect, lr, point, dmin, dmax| {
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
                let r1 = rng.random(6);
                let r2 = rng.random(r1);
                let lgt = 3 + rng.random(r2);
                let nw_lr = if effect.is_3d {
                    get_3d_lr(lr, layer_mode, rng)
                } else {
                    (lr as i32 - 1 + rng.random(2)).clamp(dmin, dmax) as usize
                };
                let rect = LRect::from_point_offset(point, ofst, 0, 1 + ofst, lgt);

                if grad_af {
                    let on_dc = cl_dc != ColorRGB::WHITE;
                    frames.layers[nw_lr].fill_lrect(rect, cl);
                    if on_dc {
                        frames.ensure_decals()[nw_lr].fill_lrect(rect, cl_dc);
                    }
                    if let Some(value) = cl_a {
                        frames.gradient_a[nw_lr].fill_lrect(rect, value);
                    }
                    if let Some(value) = cl_b {
                        frames.gradient_b[nw_lr].fill_lrect(rect, value);
                    }
                    let second = if rng.random(2) == 1 {
                        LRect::from_point_offset(point, ofst + 1, 1, 1 + ofst + 1, lgt - 1)
                    } else {
                        LRect::from_point_offset(point, ofst - 1, 1, 1 + ofst - 1, lgt - 1)
                    };
                    frames.layers[nw_lr].fill_lrect(second, cl);
                    if on_dc {
                        frames.ensure_decals()[nw_lr].fill_lrect(second, cl_dc);
                    }
                    if let Some(value) = cl_a {
                        frames.gradient_a[nw_lr].fill_lrect(second, value);
                    }
                    if let Some(value) = cl_b {
                        frames.gradient_b[nw_lr].fill_lrect(second, value);
                    }
                } else if slime_always_affects_editor_decals {
                    let on_dc = cl_dc != ColorRGB::WHITE;
                    frames.layers[nw_lr].fill_lrect(rect, cl);
                    if on_dc {
                        frames.ensure_decals()[nw_lr].fill_lrect(rect, cl_dc);
                    }
                    let second = if rng.random(2) == 1 {
                        LRect::from_point_offset(point, ofst + 1, 1, 1 + ofst + 1, lgt - 1)
                    } else {
                        LRect::from_point_offset(point, ofst - 1, 1, 1 + ofst - 1, lgt - 1)
                    };
                    frames.layers[nw_lr].fill_lrect(second, cl);
                    if on_dc {
                        frames.ensure_decals()[nw_lr].fill_lrect(second, cl_dc);
                    }
                } else {
                    frames.layers[nw_lr].fill_lrect(rect, cl);
                    let second = if rng.random(2) == 1 {
                        LRect::from_point_offset(point, ofst + 1, 1, 1 + ofst + 1, lgt - 1)
                    } else {
                        LRect::from_point_offset(point, ofst - 1, 1, 1 + ofst - 1, lgt - 1)
                    };
                    frames.layers[nw_lr].fill_lrect(second, cl);
                }
                Ok(())
            },
        )
    })
}
