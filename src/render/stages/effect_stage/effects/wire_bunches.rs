use anyhow::{anyhow, Result};

use crate::database::effects_database::EffectLayerMode;
use crate::geometry::{bezier, lingo_integer, tile_center, IVec2, Vec2, LRect};
use crate::image_util::ColorRGB;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_wire_bunches(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let blob = context
        .load_asset("blob")
        .ok_or_else(|| anyhow!("blob asset missing"))?;

    let restrict_i = |value: i32, low: i32, high: i32| {
        if value < low {
            low
        } else if value > high {
            high
        } else {
            value
        }
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let solid_matrix = tile_context.solid_matrix;
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let lsl = layer_mode.layer_indices();

        let collision_layer =
            lsl[(rng.random(lsl.len() as i32) - 1) as usize] as usize;
        let dup = !solid_matrix.solid_at(world_tile, collision_layer)
            && solid_matrix.solid_at(world_tile + IVec2::new(0, -1), collision_layer);
        let ddn = !solid_matrix.solid_at(world_tile, collision_layer)
            && solid_matrix.solid_at(world_tile + IVec2::new(0, 1), collision_layer);
        let dlf = !solid_matrix.solid_at(world_tile, collision_layer)
            && solid_matrix.solid_at(world_tile + IVec2::new(-1, 0), collision_layer);
        let drg = !solid_matrix.solid_at(world_tile, collision_layer)
            && solid_matrix.solid_at(world_tile + IVec2::new(1, 0), collision_layer);

        // The C# code picks an unused depth here; keep the random calls in order.
        let _ = (lsl[(rng.random(lsl.len() as i32) - 1) as usize] as i32) * 10
            + rng.random(9)
            - 1;

        if !(dup || ddn || dlf || drg) {
            return Ok(());
        }

        let mdpnt = tile_center(view_tile);
        let mut lengtha =
            strength * 2.0 + rng.random(lingo_integer(strength * 3.0)) as f32;
        let mut lengthb =
            strength * 2.0 + rng.random(lingo_integer(strength * 3.0)) as f32;

        for wirenum in 1..=3 {
            let colr = match rng.random(3) {
                1 => ColorRGB::new(0, 255, 0),
                2 => ColorRGB::new(0, 0, 255),
                3 => ColorRGB::new(255, 0, 0),
                _ => ColorRGB::new(0, 255, 0),
            };
            let layer = (lsl[(rng.random(lsl.len() as i32) - 1) as usize] as i32) * 10
                + rng.random(9)
                - 1;
            lengtha /= 2.0;
            lengthb /= 2.0;

            let mut headpos = Vec2::ZERO;
            let mut angl = 0.0f32;
            if dup {
                headpos = mdpnt
                    + Vec2::new(rng.random(21) as f32 - 11.0, -12.0);
                angl = 180.0 + rng.random(90) as f32 - 45.0;
            }
            if ddn {
                headpos = mdpnt
                    + Vec2::new(rng.random(21) as f32 - 11.0, 12.0);
                angl = 0.0 + rng.random(90) as f32 - 45.0;
            }
            if dlf {
                headpos = mdpnt
                    + Vec2::new(-12.0, rng.random(21) as f32 - 11.0);
                angl = 90.0 + rng.random(90) as f32 - 45.0;
            }
            if drg {
                headpos = mdpnt
                    + Vec2::new(12.0, rng.random(21) as f32 - 11.0);
                angl = 270.0 + rng.random(90) as f32 - 45.0;
            }

            let ctrlpnta = (angl - 45.0) - rng.random(15) as f32;
            let ctrlpntb = (angl + 45.0) + rng.random(15) as f32;
            let ctrlpnta =
                Vec2::from_clockwise_degrees(ctrlpnta) * lengtha + headpos;
            let ctrlpntb =
                Vec2::from_clockwise_degrees(ctrlpntb) * lengthb + headpos;
            let thickness = restrict_i(rng.random(3) - wirenum, 1, 4);
            let v = lengtha + lengthb / 2.0;
            let vmax = v.floor() as i32;
            for t in 1..=vmax {
                let timepercent = t as f32 / v;
                let qd = bezier(headpos, ctrlpnta, headpos, ctrlpntb, timepercent);
                let qd = LRect::from_point_offset(
                    qd,
                    -thickness,
                    -thickness,
                    thickness,
                    thickness,
                );
                frames.paint_layer(
                    layer as usize,
                    blob.as_ref(),
                    blob.rect(),
                    qd,
                    Some(colr),
                );
            }
        }
        Ok(())
    })
}
