use anyhow::Result;

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    lingo_integer, rotate_to_quad, rotate_to_quad_fix, tile_center, IVec2, Vec2,
};
use crate::image_util::ColorRGB;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::{
    EffectFingerLength, EffectFingerThickness, EffectParams,
};
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_fingers(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let (finger_thickness, finger_length) = match params {
        EffectParams::Fingers {
            finger_thickness,
            finger_length,
        } => (finger_thickness, finger_length),
        _ => (EffectFingerThickness::Medium, EffectFingerLength::Medium),
    };
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer.unwrap_or(EffectLayerMode::All);
    let blob = context
        .load_asset("blob")
        .ok_or_else(|| anyhow::anyhow!("blob asset missing"))?;
    let soft_brush = if plant_color != PlantColor::Dead {
        Some(
            context
                .load_asset("softBrush1")
                .ok_or_else(|| anyhow::anyhow!("softBrush1 asset missing"))?,
        )
    } else {
        None
    };

    for_each_effect_tile(context, |tile_context, world_tile, strength| {
        let view_tile = tile_context.view_tile(world_tile);
        let frames = &mut *tile_context.frames;
        let rng = &mut *tile_context.rng;
        let solid_matrix = tile_context.solid_matrix;

        // `fingerSz` is chosen per tile; the Random option maps to the Lingo
        // default branch (the `?` entry in the reference's option table).
        let amount = match finger_thickness {
            EffectFingerThickness::Small => 12,
            EffectFingerThickness::Medium => 10,
            EffectFingerThickness::Fat => 7,
            EffectFingerThickness::Random => rng.random(2) + 7,
        };

        for layer_index in layer_mode.layer_indices().iter().copied() {
            let ddn = !solid_matrix.solid_at(world_tile, layer_index)
                && solid_matrix.solid_at(world_tile + IVec2::new(0, 1), layer_index);
            let dlf = !solid_matrix.solid_at(world_tile, layer_index)
                && solid_matrix.solid_at(world_tile + IVec2::new(-1, 0), layer_index);
            let drg = !solid_matrix.solid_at(world_tile, layer_index)
                && solid_matrix.solid_at(world_tile + IVec2::new(1, 0), layer_index);
            if !ddn && !dlf && !drg {
                continue;
            }

            let midpoint = tile_center(view_tile);
            let count = (strength * 0.01 * amount as f32).floor() as i32;
            for _ in 0..count {
                let mut potential: Vec<(Vec2, f32)> = Vec::new();
                if ddn {
                    let mut angle = rng.random(11) as f32 - 6.0;
                    if ddn && dlf && drg {
                        angle = rng.random(81) as f32 - 41.0;
                    } else if dlf {
                        angle = rng.random(40) as f32;
                    } else if drg {
                        angle = rng.random(40) as f32 - 41.0;
                    }
                    let point = midpoint
                        + Vec2::new((rng.random(21) - 11) as f32, 10.0);
                    potential.push((point, angle));
                }
                if dlf {
                    let point = midpoint
                        + Vec2::new(-10.0, (rng.random(21) - 11) as f32);
                    let angle = rng.random(30) as f32 + 20.0;
                    potential.push((point, angle));
                }
                if drg {
                    let point = midpoint
                        + Vec2::new(10.0, (rng.random(21) - 11) as f32);
                    let angle = rng.random(30) as f32 - 51.0;
                    potential.push((point, angle));
                }

                let (mut pnt, ang) =
                    potential[(rng.random(potential.len() as i32) - 1) as usize];
                let layer = rng.random(9) as usize + layer_index * 10;
                let size = match finger_thickness {
                    EffectFingerThickness::Small => rng.random(2) + 2,
                    EffectFingerThickness::Medium => rng.random(3) + 3,
                    EffectFingerThickness::Fat => rng.random(4) + 5,
                    EffectFingerThickness::Random => rng.random(7) + 2,
                };
                let mut length = match finger_length {
                    EffectFingerLength::Short => rng.random(4) + 2,
                    EffectFingerLength::Medium => rng.random(4) + 4,
                    EffectFingerLength::Tall => rng.random(6) + 8,
                    EffectFingerLength::Random => rng.random(12) + 2,
                };
                if size < 5 {
                    length = lingo_integer((length as f32 - 2.0) * 0.65) + 2;
                }
                let half = length as f32 / 2.0;
                let length = lingo_integer(half + half * strength * 0.01);
                let width = size as f32;
                let height = size as f32 * 1.5;
                let tip_grad = (rng.random(20) + 40) as f32 / 100.0;
                let mut last_ring = false;

                for segment in 1..=length {
                    let quad = rotate_to_quad_fix(
                        pnt.x - width / 2.0,
                        pnt.y - height / 2.0,
                        pnt.x + width / 2.0,
                        pnt.y + height / 2.0,
                        ang,
                    );
                    let mut this_color = color;
                    // Lingo's boolean `and` does not short-circuit, so the
                    // random(3) is consumed on every segment.
                    let ring_roll = rng.random(3);
                    if segment > 1
                        && segment < length
                        && !last_ring
                        && ring_roll == 1
                    {
                        this_color = if rng.random(2) == 1 {
                            ColorRGB::new(0, 0, 255)
                        } else {
                            ColorRGB::new(255, 0, 0)
                        };
                        last_ring = true;
                    } else if last_ring {
                        last_ring = false;
                    }

                    frames.paint_layer_quad(
                        layer,
                        blob.as_ref(),
                        quad,
                        blob.rect(),
                        Some(this_color),
                    );

                    if let Some(soft_brush) = soft_brush.as_ref() {
                        let segment_gradient =
                            tip_grad * (0.333 + (segment as f32 * 0.667) / length as f32);
                        let gradient_quad = rotate_to_quad(
                            pnt.x - width,
                            pnt.y - height / 1.5,
                            pnt.x + width,
                            pnt.y + height / 1.5,
                            ang,
                        );
                        frames.paint_effect_color_quad(
                            gradient_layer == 0,
                            layer,
                            soft_brush.as_ref(),
                            gradient_quad,
                            soft_brush.rect(),
                            0.5,
                            segment_gradient,
                        );
                    }

                    pnt += Vec2::from_clockwise_degrees(ang) * 3.0;
                }
            }
        }

        Ok(())
    })
}
