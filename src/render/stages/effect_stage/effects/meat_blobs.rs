use anyhow::{anyhow, Result};

use crate::database::effects_database::EffectLayerMode;
use crate::geometry::{
    grid_pos, lerp_f32, lerp_vector, lingo_integer, map_range, rotate_to_quad, tile_center, Vec2,
};
use crate::image_util::{ColorRGB, ImageRGB};
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::{EffectBlobSize, EffectParams};
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;
use crate::render::stages::structs::LayerFrames;

pub(in crate::render::stages::effect_stage) fn render_meat_blobs(
    context: &mut EffectContext<'_>,
    params: EffectParams,
) -> Result<()> {
    let EffectParams::MeatBlobs {
        blob_size,
        grow_on_walls,
        needs_attach,
    } = params
    else {
        return Ok(());
    };

    let (blob_min_size, blob_max_size, blob_cutoff_size, initial_size) = match blob_size {
        EffectBlobSize::Big => (10.0f32, 12.5f32, 6.0f32, 1.8f32),
        EffectBlobSize::Medium => (10.0, 12.5, 4.0, 1.0),
        EffectBlobSize::Small => (5.0, 6.25, 3.0, 1.2),
    };
    let layer_mode = context.effect.layer;
    let green = ColorRGB::new(0, 255, 0);
    let lumpy = context
        .load_asset("lumpyCircle")
        .ok_or_else(|| anyhow!("lumpyCircle asset missing"))?;

    let random_range = |rng: &mut Rng, minimum: f32, maximum: f32| -> f32 {
        let low = minimum.min(maximum);
        let extent = (maximum - minimum).abs().round() as i32;
        low + rng.random(extent) as f32
    };

    let draw_lumpy_at_point = |frames: &mut LayerFrames,
                               rng: &mut Rng,
                               lumpy: &ImageRGB,
                               point: Vec2,
                               layer: i32,
                               radius: f32,
                               depth_radius: f32,
                               color: ColorRGB| {
        let lyr = layer.clamp(0, 29);
        if depth_radius == 0.0 {
            let quad = rotate_to_quad(
                point.x - radius,
                point.y - radius,
                point.x + radius,
                point.y + radius,
                rng.random(360) as f32,
            );
            frames.paint_layer_quad(lyr, lumpy, quad, lumpy.rect(), Some(color));
            return;
        }
        for layer_offset in 0..=depth_radius.floor() as i32 {
            let factor = layer_offset as f32 / (depth_radius + 1.0);
            let current_radius = radius * (1.0 - factor.powf(1.5));
            let quad = rotate_to_quad(
                point.x - current_radius,
                point.y - current_radius,
                point.x + current_radius,
                point.y + current_radius,
                rng.random(360) as f32,
            );
            let current_layer = (lyr - layer_offset).clamp(0, 29);
            frames.paint_layer_quad(current_layer, lumpy, quad, lumpy.rect(), Some(color));
        }
    };

    let draw_lumpy_line = |frames: &mut LayerFrames,
                           rng: &mut Rng,
                           lumpy: &ImageRGB,
                           resolution: f32,
                           pnt1: Vec2,
                           lyr1: i32,
                           rad1: f32,
                           depth1: f32,
                           pnt2: Vec2,
                           lyr2: i32,
                           rad2: f32,
                           depth2: f32,
                           color: ColorRGB| {
        let point_dist = (pnt1 - pnt2).length();
        let iterations = point_dist / resolution;
        let max_iteration = iterations.round() as i32;
        for iteration in 0..=max_iteration {
            let factor = iteration as f32 / iterations;
            let point = lerp_vector(pnt1, pnt2, factor);
            let layer = lerp_f32(lyr1 as f32, lyr2 as f32, factor).round() as i32;
            let depth_radius = lerp_f32(depth1, depth2, factor);
            let radius = lerp_f32(rad1, rad2, factor);
            draw_lumpy_at_point(
                frames,
                rng,
                lumpy,
                point,
                layer,
                radius,
                depth_radius,
                color,
            );
        }
    };

    for_each_effect_tile(context, |context, world_tile, strength| {
        let view_tile = context.view_tile(world_tile);
        let view_origin = context.view_tile_origin;
        let frames = &mut *context.frames;
        let rng = &mut *context.rng;
        let solid_matrix = context.solid_matrix;
        let midpoint = tile_center(view_tile);

        let (layer_min, layer_max) = match layer_mode {
            Some(EffectLayerMode::All) | None => (0.0f32, 29.0f32),
            Some(EffectLayerMode::First) => (0.0, 6.0),
            Some(EffectLayerMode::Second) => (10.0, 16.0),
            Some(EffectLayerMode::Third) => (20.0, 29.0),
            Some(EffectLayerMode::FirstAndSecond) => (0.0, 16.0),
            Some(EffectLayerMode::SecondAndThird) => (10.0, 29.0),
        };

        let solid_at_point = |point: Vec2, geo_layer: i32| -> bool {
            solid_matrix.solid_at(
                grid_pos(point) + view_origin,
                (geo_layer - 1).max(0) as usize,
            )
        };

        let count_in_tile = {
            let count = strength / 100.0;
            count * count * 50.0
        };
        let blob_count = count_in_tile.floor() as i32;

        let directions = [
            Vec2::new(0.0, -1.0),
            Vec2::new(-1.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, 1.0),
        ];

        for _ in 1..=blob_count {
            let mut blob_radius = random_range(rng, blob_min_size, blob_max_size);
            let blob_depth =
                lingo_integer(map_range(blob_min_size, blob_max_size, 3.0, 6.0, blob_radius));
            let blob_layer = random_range(
                rng,
                layer_min + lingo_integer(blob_depth as f32 * 0.5) as f32,
                layer_max - blob_depth as f32,
            )
            .round() as i32;
            let blob_pos = midpoint
                + Vec2::new(
                    random_range(rng, -10.0, 10.0),
                    random_range(rng, -10.0, 10.0),
                );

            let blob_geo_layer = if blob_layer as f32 - blob_depth as f32 * 0.6 < 10.0 {
                1
            } else if blob_layer as f32 - blob_depth as f32 * 0.6 < 20.0 {
                2
            } else {
                3
            };

            let mut solid = false;
            let mut grow_dangly_bits = false;
            let mut size_multiplier = initial_size;

            for &dir in &directions {
                if solid_at_point(blob_pos + dir * blob_radius, blob_geo_layer) {
                    if dir == Vec2::new(0.0, -1.0) {
                        size_multiplier *= 2.0;
                        grow_dangly_bits = true;
                    } else if dir == Vec2::new(-1.0, 1.0) || dir == Vec2::new(1.0, 1.0) {
                        size_multiplier *= 1.33;
                    }
                    solid = true;
                    break;
                }
            }

            if grow_on_walls && !solid {
                if solid_at_point(blob_pos, (blob_geo_layer + 1).min(3)) {
                    solid = true;
                    grow_dangly_bits = true;
                    size_multiplier *= 1.1;
                }
            }

            if !solid
                && solid_at_point(blob_pos, (blob_geo_layer + 1).min(3))
                && blob_layer > 5
                && !needs_attach
            {
                let base_layer = (blob_geo_layer - 1) * 10;
                let distance_from_base_layer = (base_layer - blob_layer).abs() as f32 / 10.0;
                let test_offset = random_range(
                    rng,
                    blob_radius,
                    (distance_from_base_layer * 60.0).max(blob_radius),
                );
                size_multiplier =
                    lerp_f32(initial_size, initial_size * 0.7, distance_from_base_layer);
                for &dir in &directions {
                    if solid_at_point(blob_pos + dir * test_offset, blob_geo_layer) {
                        if dir == Vec2::new(0.0, -1.0) {
                            size_multiplier *= 2.0;
                        } else if dir == Vec2::new(-1.0, 1.0) || dir == Vec2::new(1.0, 1.0) {
                            size_multiplier *= 1.33;
                        }
                        solid = true;
                        break;
                    }
                }
                grow_dangly_bits = false;
            }

            if !needs_attach {
                solid = true;
            }

            if solid_at_point(blob_pos, blob_geo_layer) {
                solid = false;
            }

            if rng.random(100) == 2 {
                blob_radius += lerp_f32(
                    2.0,
                    5.0,
                    random_range(rng, 0.0, 10000.0) / 10000.0,
                );
            }

            if solid && blob_radius * size_multiplier > blob_cutoff_size {
                draw_lumpy_at_point(
                    frames,
                    rng,
                    lumpy.as_ref(),
                    blob_pos,
                    blob_layer,
                    blob_radius * size_multiplier,
                    blob_depth as f32 * size_multiplier.min(1.0),
                    green,
                );
            }

            if grow_dangly_bits && solid {
                let should_draw = random_range(rng, 0.0, 3.0).round() as i32;
                if should_draw == 1 {
                    let _lerp_factor =
                        random_range(rng, 0.0, 10000.0) / 10000.0;
                    let dangle_pos = blob_pos;
                    let dangle_pos_bottom = dangle_pos
                        + Vec2::new(0.0, random_range(rng, 20.0, 100.0));
                    let dangle_layer = random_range(
                        rng,
                        blob_layer as f32,
                        (blob_layer - blob_depth) as f32,
                    )
                    .round() as i32;
                    let dangle_radius = random_range(rng, 0.2, 1.0);
                    let dangle_end_radius =
                        dangle_radius + random_range(rng, 1.2, 4.0);
                    draw_lumpy_line(
                        frames,
                        rng,
                        lumpy.as_ref(),
                        1.0,
                        dangle_pos,
                        dangle_layer,
                        dangle_radius,
                        0.0,
                        dangle_pos_bottom,
                        dangle_layer,
                        dangle_end_radius,
                        2.0,
                        green,
                    );
                }
            }
        }

        if strength > 25.0 {
            let mut attached = false;
            let mut attachment_direction = Vec2::new(0.0, 0.0);
            let rope_layer =
                random_range(rng, layer_min, layer_max).round() as i32;
            let mut rope_pos = midpoint;
            let rope_geo_layer = if rope_layer < 10 {
                1
            } else if rope_layer < 20 {
                2
            } else {
                3
            };

            for &dir in &[Vec2::new(0.0, -1.0)] {
                if solid_at_point(rope_pos + dir * 20.0, rope_geo_layer) {
                    attached = true;
                    attachment_direction = dir;
                    break;
                }
            }

            if solid_at_point(rope_pos, rope_geo_layer) {
                attached = false;
            }

            let mut found_end = false;
            let mut rope_end_layer = 0i32;
            let mut rope_end_pos = Vec2::new(0.0, 0.0);

            if attached {
                let max_attempts = 100i32;
                for _ in 1..=max_attempts {
                    rope_end_pos = rope_pos
                        + Vec2::new(
                            random_range(rng, -10.0, 10.0),
                            random_range(rng, -3.0, 3.0),
                        ) * 20.0;
                    rope_end_layer = random_range(
                        rng,
                        ((rope_geo_layer - 1) * 10) as f32,
                        (rope_geo_layer * 10) as f32,
                    )
                    .round() as i32;
                    let rope_end_geo_layer = rope_geo_layer;

                    if !solid_at_point(rope_end_pos, rope_end_geo_layer) {
                        for &dir in &[Vec2::new(0.0, -1.0)] {
                            if solid_at_point(
                                rope_end_pos + dir * 20.0,
                                rope_end_geo_layer,
                            ) {
                                found_end = true;
                                rope_end_pos += dir * 10.0;
                                break;
                            }
                        }
                    }

                    if found_end {
                        break;
                    }
                }
            }

            if found_end {
                rope_pos += attachment_direction * 10.0;
                let slack_pos = lerp_vector(rope_pos, rope_end_pos, 0.5)
                    + Vec2::new(0.0, random_range(rng, 120.0, 200.0));
                let wire_radius_min = random_range(rng, 1.0, 2.0);
                let wire_radius_max = wire_radius_min + 5.0;
                let mut last_pos = rope_pos;
                let mut last_layer = rope_layer;
                let mut last_wire_radius = wire_radius_max;

                for t in 1..=8 {
                    let f = t as f32 / 8.0;
                    let lerp1p = lerp_vector(rope_pos, slack_pos, f);
                    let lerp2p = lerp_vector(slack_pos, rope_end_pos, f);
                    let current_pos = lerp_vector(lerp1p, lerp2p, f);
                    let current_layer =
                        lerp_f32(rope_layer as f32, rope_end_layer as f32, f).round()
                            as i32;
                    let mut wire_radius = (f - 0.5).abs() * 2.0;
                    wire_radius =
                        map_range(1.0, 0.3, 1.0, 0.0, wire_radius).clamp(0.0, 1.0);
                    wire_radius = lerp_f32(
                        wire_radius_min,
                        wire_radius_max,
                        wire_radius * wire_radius,
                    );
                    wire_radius += random_range(rng, -1.0, 0.0);
                    draw_lumpy_line(
                        frames,
                        rng,
                        lumpy.as_ref(),
                        1.0,
                        last_pos,
                        last_layer,
                        last_wire_radius,
                        0.0,
                        current_pos,
                        current_layer,
                        wire_radius,
                        0.0,
                        green,
                    );
                    last_pos = current_pos;
                    last_layer = current_layer;
                    last_wire_radius = wire_radius;
                }
            }
        }

        Ok(())
    })
}
