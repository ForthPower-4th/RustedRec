use anyhow::Result;

use crate::geometry::Vec2;
use crate::image_util::{ColorRGB, LRect};
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

use super::erosion_common::for_each_standard_erosion_point;

pub(in crate::render::stages::effect_stage) fn render_ultra_super_erode(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let blob = context
        .load_asset("Blob")
        .ok_or_else(|| anyhow::anyhow!("Blob asset missing"))?;

    for_each_effect_tile(context, |context, world_tile, strength| {
        for_each_standard_erosion_point(
            context,
            world_tile,
            strength,
            |frames, rng, _effect, lr, mut point, dmin, dmax| {
                point += Vec2::from_clockwise_degrees(rng.random(360) as f32) * 2.0;
                // The shared erode/ultra-super-erode sampler consumes
                // random(108) even though this branch does not use its result.
                let _ = rng.random(108);

                let sprinkle = 40 + 4 * (lr as i32) * if lr > 19 { 1 } else { 0 };
                let nw_lr = if rng.random(sprinkle) > 1 {
                    (lr as i32).clamp(dmin, dmax) as usize
                } else {
                    (lr as i32 - 2 + rng.random(3)).clamp(dmin, dmax) as usize
                };
                let blob = blob.as_ref();
                for _ in 0..6 {
                    point += Vec2::new((rng.random(7) - 4) as f32, (rng.random(7) - 4) as f32);
                    let rect = LRect::from_point_offset(point, -8, -8, 8, 8);
                    frames.layers[nw_lr].paint(blob, blob.rect(), rect, Some(ColorRGB::WHITE));
                    frames.layers[nw_lr].paint(blob, blob.rect(), rect, Some(ColorRGB::WHITE));
                }
                Ok(())
            },
        )
    })
}
