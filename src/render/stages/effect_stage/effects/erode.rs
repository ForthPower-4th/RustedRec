use anyhow::Result;

use crate::geometry::Vec2;
use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::for_each_standard_erosion_point;

pub(in crate::render::stages::effect_stage) fn render_erode(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let rust_dot = context
        .load_asset("rustDot")
        .ok_or_else(|| anyhow::anyhow!("rustDot asset missing"))?;

    for_each_effect_tile(context, |context, world_tile, strength| {
        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, _effect, lr, mut point, dmin, dmax| {
                point += Vec2::from_clockwise_degrees(rng.random(360) as f32) * 2.0;
                let pixel_is_white = frames.layers[lr].pixel(point) == ColorRGB::WHITE;
                // C# tests both sides of the `or`, so random(108) is consumed
                // even when the sampled pixel is already white.
                let random_erode = rng.random(108) == 1;
                if !pixel_is_white && !random_erode {
                    return Ok(());
                }

                let nw_lr = if rng.random(6) > 1 {
                    (lr as i32).clamp(dmin, dmax) as usize
                } else {
                    (lr as i32 + 1).clamp(dmin, dmax) as usize
                };
                let dot = rust_dot.as_ref();
                for _ in 0..6 {
                    point += Vec2::new((rng.random(5) - 3) as f32, (rng.random(5) - 3) as f32);
                    let ofst = rng.random(2) - 1;
                    let rect = LRect::from_point_offset(point, -2 + ofst, -2, 2 + ofst, 2);
                    frames.layers[nw_lr].paint(dot, dot.rect(), rect, Some(ColorRGB::WHITE));
                }
                Ok(())
            },
        )
    })
}
