use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    bezier, lerp_f32, lerp_vector, lingo_integer, rotate_to_quad, tile_center, IVec2, LRect, Vec2,
};
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;

pub(in crate::render::stages::effect_stage) fn render_upside_down_brain_growers(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let upsidedown = true;
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Dead);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer;
    let lumpy = context
        .load_asset("lumpyCircle")
        .ok_or_else(|| anyhow!("lumpyCircle asset missing"))?;
    let brain_graf = context
        .load_asset("BrainGrowerGraf")
        .ok_or_else(|| anyhow!("BrainGrowerGraf asset missing"))?;
    let efct_gradient = if gradient_layer < 2 {
        Some(
            context
                .load_asset("EfctGradient")
                .ok_or_else(|| anyhow!("EfctGradient asset missing"))?,
        )
    } else {
        None
    };
    let brain_gradient = if gradient_layer < 2 {
        Some(
            context
                .load_asset("BrainGrowerGrad")
                .ok_or_else(|| anyhow!("BrainGrowerGrad asset missing"))?,
        )
    } else {
        None
    };

    // `randomRange`: min(min, max) + random(abs(max - min)).
    let random_range = |rng: &mut Rng, minimum: f32, maximum: f32| -> f32 {
        let low = minimum.min(maximum);
        let extent = (maximum - minimum).abs().round() as i32;
        low + rng.random(extent) as f32
    };
    // `vecToDeg`: atan(-x / y) in degrees after normalizing.
    let vec_to_deg = |v: Vec2| -> f32 {
        let normalized = v / v.length();
        (-normalized.x / normalized.y).atan() * 57.2958
    };

    for_each_effect_tile(context, |context, world_tile, strength| {
        let view_tile = context.view_tile(world_tile);
        let frames = &mut *context.frames;
        let rng = &mut *context.rng;
        let solid_matrix = context.solid_matrix;

        let (layer_min, layer_max) = match layer_mode {
            Some(EffectLayerMode::All) | None => (0.0f32, 29.0f32),
            Some(EffectLayerMode::First) => (0.0, 6.0),
            Some(EffectLayerMode::Second) => (10.0, 16.0),
            Some(EffectLayerMode::Third) => (20.0, 29.0),
            Some(EffectLayerMode::FirstAndSecond) => (0.0, 16.0),
            Some(EffectLayerMode::SecondAndThird) => (10.0, 29.0),
        };

        let midpoint = tile_center(view_tile);

        let mut count_in_tile = 0i32;
        for _ in 0..=3 {
            let random_num = random_range(rng, 0.0, 150.0);
            if random_num < strength {
                count_in_tile += 1;
            }
        }
        if count_in_tile <= 1 {
            return Ok(());
        }

        for _ in 0..=count_in_tile {
            // The C# code always consumes the upright position's random X, then
            // recomputes it for the upside-down variant.
            let plant_pos = midpoint + Vec2::new(random_range(rng, -10.0, 10.0), 10.0);
            let plant_pos = if upsidedown {
                midpoint + Vec2::new(random_range(rng, -10.0, 10.0), -10.0)
            } else {
                plant_pos
            };
            let plant_layer = random_range(rng, layer_min, layer_max);
            let plant_geo_layer = if plant_layer < 10.0 {
                1
            } else if plant_layer < 20.0 {
                2
            } else {
                3
            };
            let geo_index = (plant_geo_layer - 1) as usize;

            let mut should_place = !solid_matrix.solid_at(world_tile, geo_index);
            let neighbor = world_tile + IVec2::new(0, if upsidedown { -1 } else { 1 });
            should_place = should_place && solid_matrix.solid_at(neighbor, geo_index);

            if !should_place {
                continue;
            }

            let plant_size_raw =
                (random_range(rng, 0.0, strength) + random_range(rng, 0.0, strength)) / 200.0;
            let plant_size = plant_size_raw * plant_size_raw;
            let plant_radius = lerp_f32(2.0, 4.0, plant_size);

            let mut segment_pos = plant_pos;
            let segment_count = lerp_f32(2.0, 10.0, plant_size);
            let mut segments: Vec<Vec2> = Vec::new();
            let offset_rand = (random_range(rng, 0.0, 10000.0) / 10000.0) * 3.1416 * 2.0;

            for segment in 0..=segment_count.floor() as i32 {
                segments.push(segment_pos);
                let sine = ((segment as f32) * 10.0 + offset_rand).sin();
                let angle = sine * 50.0
                    + lerp_f32(
                        -5.0,
                        5.0,
                        random_range(rng, 0.0, 10000.0) / 10000.0,
                    );
                let step = random_range(rng, 5.0, 60.0);
                let offset = Vec2::from_clockwise_degrees(angle) * step;
                if upsidedown {
                    segment_pos -= offset;
                } else {
                    segment_pos += offset;
                }
            }

            let mut segment_deriv = vec![Vec2::new(0.0, -1.0)];
            let segment_total = segments.len() as i32;
            for segment_index in 2..=segment_total - 1 {
                let dir = segments[segment_index as usize] - segments[(segment_index - 2) as usize];
                segment_deriv.push(dir * 0.2);
            }
            let last_deriv = *segment_deriv.last().unwrap();
            segment_deriv.push(last_deriv);

            let stem_effect_factor = 0.4f32;
            let blossom_effect_factor = 0.9f32;
            let mut curve_points: Vec<(Vec2, f32, f32)> = Vec::new();
            let mut segment_radius = plant_radius * 2.0;
            let mut start_effect_factor = 0.0f32;

            for seg in 2..=segment_total {
                // Lingo integer division: both operands are integer loop/count
                // values in the reference (`seg / segments.count`).
                let factor = 1.0 - (seg / segment_total) as f32;
                let end_radius = lerp_f32(
                    plant_radius,
                    plant_radius * 0.7,
                    1.0 - factor * factor,
                ) + lerp_f32(
                    -0.5,
                    0.5,
                    random_range(rng, 0.0, 10000.0) / 10000.0,
                );
                let end_effect_factor = lerp_f32(stem_effect_factor, 0.0, factor);
                let deriv = Vec2::new(0.0, if upsidedown { 1.0 } else { -1.0 });

                let pnt1 = segments[seg as usize - 2];
                let pnt2 = segments[seg as usize - 1];
                let v1 = deriv * segment_deriv[seg as usize - 2].length() * 0.5;
                let v2 = deriv * segment_deriv[seg as usize - 1].length() * 0.5;
                let e1 = start_effect_factor.sqrt();
                let e2 = end_effect_factor.sqrt();

                // inlined `drawWeirdLittleWiggle`
                let point_dist = (pnt1 - pnt2).length();
                let iterations = point_dist / 0.5;
                let max_iteration = iterations.round() as i32;
                for iteration in 0..=max_iteration {
                    let factor_w = iteration as f32 / iterations;
                    let pnt = bezier(
                        pnt1,
                        pnt1 + v1 * 3.0,
                        pnt2,
                        pnt2 - v2 * 3.0,
                        factor_w,
                    );
                    let layer = plant_layer.round() as i32;
                    let mut radius = lerp_f32(segment_radius, end_radius, factor_w);
                    let offset_sine = (factor_w * 3.1416 * 4.0).sin();
                    let offset_amount = radius * 0.2;
                    radius += lerp_f32(-offset_amount, offset_amount, offset_sine);
                    let random_amount = (rng.random(1000) / 1000) as f32;
                    let efct = lerp_f32(
                        e1,
                        e2,
                        factor_w
                            + lerp_f32(-0.1, 0.1, random_amount)
                            + lerp_f32(-0.05, 0.05, offset_sine),
                    );
                    curve_points.push((pnt, radius, efct));

                    let quad = rotate_to_quad(
                        pnt.x - radius,
                        pnt.y - radius,
                        pnt.x + radius,
                        pnt.y + radius,
                        rng.random(360) as f32,
                    );
                    frames.paint_layer_quad(
                        layer,
                        lumpy.as_ref(),
                        quad,
                        lumpy.rect(),
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        let y = lingo_integer((1.0 - efct) * 100.0);
                        let source_rect = LRect {
                            l: 0,
                            t: y,
                            r: 1,
                            b: y + 1,
                        };
                        if let Some(gradient) = efct_gradient.as_ref() {
                            frames.paint_effect_color_quad(
                                gradient_layer == 0,
                                layer,
                                gradient.as_ref(),
                                quad,
                                source_rect,
                                0.5,
                                1.0,
                            );
                        }
                    }
                }

                segment_radius = end_radius;
                start_effect_factor = end_effect_factor;
            }

            let leaves_pos = *segments.last().unwrap();
            let last_deriv = *segment_deriv.last().unwrap();
            let leaves_pos2 = leaves_pos
                + (last_deriv / last_deriv.length()) * lerp_f32(20.0, 50.0, plant_size);
            let dir = (leaves_pos2 - leaves_pos) / (leaves_pos2 - leaves_pos).length();
            let mut leaf_deg = vec_to_deg(dir);
            let leaf_count = random_range(rng, 2.0, 6.0).round() as i32;
            if upsidedown {
                leaf_deg += 180.0;
            }

            if random_range(rng, 0.0, 3.0).round() as i32 != 1 {
                for leaf_blob in -2..=8 {
                    let factor = leaf_blob as f32 / 9.0;
                    let blob_pos = lerp_vector(leaves_pos, leaves_pos2, factor);
                    let factor2 = 4.0 * (factor - factor * factor);
                    let blob_size = lerp_f32(
                        plant_radius,
                        plant_radius * 1.2,
                        factor2 * factor2,
                    );
                    let mut efct =
                        lerp_f32(stem_effect_factor.sqrt(), blossom_effect_factor, factor2);
                    if factor > 0.5 {
                        efct = lerp_f32(0.0, blossom_effect_factor, factor2);
                    }

                    let quad = rotate_to_quad(
                        blob_pos.x - blob_size,
                        blob_pos.y - blob_size,
                        blob_pos.x + blob_size,
                        blob_pos.y + blob_size,
                        rng.random(360) as f32,
                    );
                    frames.paint_layer_quad(
                        plant_layer.round() as i32,
                        lumpy.as_ref(),
                        quad,
                        lumpy.rect(),
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        let y = lingo_integer((1.0 - efct) * 100.0);
                        let source_rect = LRect {
                            l: 0,
                            t: y,
                            r: 1,
                            b: y + 1,
                        };
                        if let Some(gradient) = efct_gradient.as_ref() {
                            frames.paint_effect_color_quad(
                                gradient_layer == 0,
                                plant_layer.round() as i32,
                                gradient.as_ref(),
                                quad,
                                source_rect,
                                0.5,
                                1.0,
                            );
                        }
                    }
                }

                for leaf in 1..=leaf_count {
                    let factor = leaf as f32 / (leaf_count as f32 + 1.0);
                    let leaf_pos = lerp_vector(
                        leaves_pos,
                        leaves_pos2,
                        (factor + random_range(rng, -100.0, 100.0) / 1000.0).clamp(0.0, 1.0),
                    );
                    let leaf_size = lerp_f32(
                        0.1,
                        0.8,
                        6.75 * (factor * factor - factor * factor * factor),
                    );
                    let quad = rotate_to_quad(
                        leaf_pos.x - 12.0 * leaf_size,
                        leaf_pos.y - 6.0 * leaf_size,
                        leaf_pos.x + 12.0 * leaf_size,
                        leaf_pos.y + 6.0 * leaf_size,
                        leaf_deg + random_range(rng, -5.0, 5.0),
                    );
                    let mut efct = lerp_f32(
                        stem_effect_factor.sqrt(),
                        blossom_effect_factor,
                        4.0 * (factor - factor * factor),
                    );
                    if factor > 0.5 {
                        efct = lerp_f32(
                            0.0,
                            blossom_effect_factor,
                            4.0 * (factor - factor * factor),
                        );
                    }
                    let variant = random_range(rng, 0.0, 2.0).round() as i32;
                    let sprite_rect = LRect {
                        l: 0,
                        t: 1 + variant * 12,
                        r: 24,
                        b: 1 + (variant + 1) * 12,
                    };
                    let layer = plant_layer.round() as i32;
                    frames.paint_layer_quad(
                        layer,
                        brain_graf.as_ref(),
                        quad,
                        sprite_rect,
                        Some(color),
                    );
                    if gradient_layer < 2 {
                        let y = lingo_integer((1.0 - efct) * 100.0);
                        let gradient_rect = LRect {
                            l: 0,
                            t: y,
                            r: 1,
                            b: y + 1,
                        };
                        if let Some(gradient) = efct_gradient.as_ref() {
                            frames.paint_effect_color_quad(
                                gradient_layer == 0,
                                layer,
                                gradient.as_ref(),
                                quad,
                                gradient_rect,
                                0.5,
                                1.0,
                            );
                        }
                        if let Some(gradient) = brain_gradient.as_ref() {
                            frames.paint_effect_color_quad(
                                gradient_layer == 0,
                                layer,
                                gradient.as_ref(),
                                quad,
                                sprite_rect,
                                0.5,
                                1.0,
                            );
                        }
                    }
                }
            }

            // The reference evaluates both sides of `&`.
            let weird_check = random_range(rng, 1.0, 5.0).round() as i32;
            if plant_size > 0.3 && weird_check != 2 {
                let weird_leaf_span_count = random_range(rng, 0.0, 3.0).round() as i32;
                for _ in 0..=weird_leaf_span_count {
                    let span_size = random_range(rng, 10.0, 70.0).round() as i32;
                    let span_start = random_range(
                        rng,
                        2.0,
                        curve_points.len() as f32 - (span_size as f32 + 1.0),
                    )
                    .round() as i32;
                    let fallback = *curve_points.last().unwrap_or(&(leaves_pos, 0.0, 0.0));
                    let mut prev_pnt = curve_points
                        .get((span_start - 1).max(0) as usize)
                        .copied()
                        .unwrap_or(fallback)
                        .0;
                    let mut distance_since_last_leaf = -1.0f32;

                    for leaf in 0..=span_size {
                        let factor = leaf as f32 / span_size as f32;
                        let curve_index = span_start + leaf;
                        let pnt = curve_points
                            .get((curve_index - 1).max(0) as usize)
                            .copied()
                            .unwrap_or(fallback)
                            .0;
                        distance_since_last_leaf += (pnt - prev_pnt).length();

                        if distance_since_last_leaf == -1.0 || distance_since_last_leaf > 8.0 {
                            distance_since_last_leaf = 0.0;
                            let leaf_size = lerp_f32(
                                0.5,
                                1.0,
                                4.0 * (factor - factor * factor),
                            );
                            let prev = curve_points
                                .get((curve_index - 2).max(0) as usize)
                                .copied()
                                .unwrap_or(fallback)
                                .0;
                            let next = curve_points
                                .get(curve_index.max(0) as usize)
                                .copied()
                                .unwrap_or(fallback)
                                .0;
                            let mut leaf_deg = vec_to_deg(prev - next);
                            if upsidedown {
                                leaf_deg += 180.0;
                            }
                            let quad = rotate_to_quad(
                                pnt.x - 12.0 * leaf_size,
                                pnt.y - 6.0 * leaf_size,
                                pnt.x + 12.0 * leaf_size,
                                pnt.y + 6.0 * leaf_size,
                                leaf_deg + random_range(rng, -10.0, 10.0),
                            );
                            let efct = curve_points
                                .get((curve_index - 1).max(0) as usize)
                                .copied()
                                .unwrap_or(fallback)
                                .2;
                            let variant = random_range(rng, 0.0, 2.0).round() as i32;
                            let sprite_rect = LRect {
                                l: 0,
                                t: 1 + variant * 12,
                                r: 24,
                                b: 13 + variant * 12,
                            };
                            let layer = plant_layer.round() as i32;
                            frames.paint_layer_quad(
                                layer,
                                brain_graf.as_ref(),
                                quad,
                                sprite_rect,
                                Some(color),
                            );
                            if gradient_layer < 2 {
                                let y = lingo_integer((1.0 - efct) * 100.0);
                                let gradient_rect = LRect {
                                    l: 0,
                                    t: y,
                                    r: 1,
                                    b: y + 1,
                                };
                                if let Some(gradient) = efct_gradient.as_ref() {
                                    frames.paint_effect_color_quad(
                                        gradient_layer == 0,
                                        layer,
                                        gradient.as_ref(),
                                        quad,
                                        gradient_rect,
                                        0.5,
                                        1.0,
                                    );
                                }
                                if let Some(gradient) = brain_gradient.as_ref() {
                                    frames.paint_effect_color_quad(
                                        gradient_layer == 0,
                                        layer,
                                        gradient.as_ref(),
                                        quad,
                                        sprite_rect,
                                        0.5,
                                        1.0,
                                    );
                                }
                            }
                        }

                        prev_pnt = pnt;
                    }
                }
            }
        }

        Ok(())
    })
}
