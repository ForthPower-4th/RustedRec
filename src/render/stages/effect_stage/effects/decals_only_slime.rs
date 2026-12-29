use anyhow::Result;

use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::{for_each_standard_erosion_point, pixel_gradient};

pub(in crate::render::stages::effect_stage) fn render_decals_only_slime(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    for_each_effect_tile(context, |context, world_tile, strength| {
        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, _effect, lr, point, dmin, dmax| {
                let in_range = (lr as i32) >= dmin && (lr as i32) <= dmax;
                let cl = if in_range {
                    frames.layers[lr].pixel(point)
                } else {
                    ColorRGB::WHITE
                };
                if cl == ColorRGB::WHITE || !in_range {
                    return Ok(());
                }
                let cl_a = pixel_gradient(&frames.gradient_a[lr], point);
                let cl_b = pixel_gradient(&frames.gradient_b[lr], point);
                let cl_dc = frames.decal_pixel(lr, point);
                let ofst = rng.random(2) - 1;
                let r1 = rng.random(6);
                let r2 = rng.random(r1);
                let lgt = 3 + rng.random(r2);
                let first = LRect::from_point_offset(point, ofst, 0, 1 + ofst, lgt);
                if cl_dc != ColorRGB::WHITE {
                    frames.ensure_decals()[lr].fill_lrect(first, cl_dc);
                }
                if let Some(value) = cl_a {
                    frames.gradient_a[lr].fill_lrect(first, value);
                }
                if let Some(value) = cl_b {
                    frames.gradient_b[lr].fill_lrect(first, value);
                }
                let second = if rng.random(2) == 1 {
                    LRect::from_point_offset(point, ofst + 1, 1, 1 + ofst + 1, lgt - 1)
                } else {
                    LRect::from_point_offset(point, ofst - 1, 1, 1 + ofst - 1, lgt - 1)
                };
                if cl_dc != ColorRGB::WHITE {
                    frames.ensure_decals()[lr].fill_lrect(second, cl_dc);
                }
                if let Some(value) = cl_a {
                    frames.gradient_a[lr].fill_lrect(second, value);
                }
                if let Some(value) = cl_b {
                    frames.gradient_b[lr].fill_lrect(second, value);
                }
                Ok(())
            },
        )
    })
}
