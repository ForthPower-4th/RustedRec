use anyhow::{anyhow, Result};

use crate::database::effects_database::{EffectLayerMode, PlantColor};
use crate::geometry::{
    bezier, lerp_f32, lerp_vector, map_range, max_abs, rotate_to_quad, sign, tile_center, LRect,
    Vec2,
};
use crate::image_util::{ColorRGB, ImageRGB};
use crate::render::rng::Rng;
use crate::render::stages::effect_stage::context::EffectContext;
use crate::render::stages::effect_stage::effect_parameter_enum::EffectParams;
use crate::render::stages::effect_stage::tiles::for_each_effect_tile;
use crate::render::stages::structs::LayerFrames;

pub(in crate::render::stages::effect_stage) fn render_fez_tree(
    context: &mut EffectContext<'_>,
    _params: EffectParams,
) -> Result<()> {
    let plant_color = context.effect.plant_color.unwrap_or(PlantColor::Color2);
    let color = plant_color.rgb();
    let gradient_layer = plant_color.gradient_layer();
    let layer_mode = context.effect.layer;
    let leaf = context
        .load_asset("fezTreeGraf")
        .ok_or_else(|| anyhow!("fezTreeGraf asset missing"))?;
    let gradient = if gradient_layer < 2 {
        Some(
            context
                .load_asset("fezTreeGrad")
                .ok_or_else(|| anyhow!("fezTreeGrad asset missing"))?,
        )
    } else {
        None
    };
    let lumpy = context
        .load_asset("lumpyCircle")
        .ok_or_else(|| anyhow!("lumpyCircle asset missing"))?;
    let green = ColorRGB::new(0, 255, 0);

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

    let draw_branch_segment = |frames: &mut LayerFrames,
                               rng: &mut Rng,
                               lumpy: &ImageRGB,
                               resolution: f32,
                               pnt1: Vec2,
                               lyr1: i32,
                               rad1: f32,
                               depth1: f32,
                               v1: Vec2,
                               pnt2: Vec2,
                               lyr2: i32,
                               rad2: f32,
                               depth2: f32,
                               v2: Vec2,
                               lumpiness_min: f32,
                               lumpiness_max: f32,
                               color: ColorRGB,
                               mut curve_points: Option<&mut Vec<(Vec2, i32)>>| {
        let point_dist = (pnt1 - pnt2).length();
        let iterations = point_dist / resolution;
        let max_iteration = iterations.round() as i32;
        for iteration in 0..=max_iteration {
            let factor = iteration as f32 / iterations;
            let point = bezier(pnt1, pnt1 + v1 * 3.0, pnt2, pnt2 - v2 * 3.0, factor);
            let layer = lerp_f32(lyr1 as f32, lyr2 as f32, factor).round() as i32;
            let depth_radius = lerp_f32(depth1, depth2, factor);
            let radius = lerp_f32(rad1, rad2, factor);
            if let Some(points) = curve_points.as_deref_mut() {
                points.push((point, layer));
            }
            let lumpy_radius = radius + random_range(rng, lumpiness_min, lumpiness_max);
            draw_lumpy_at_point(
                frames,
                rng,
                lumpy,
                point,
                layer,
                lumpy_radius,
                depth_radius,
                color,
            );
        }
    };

    let draw_leaf = |frames: &mut LayerFrames,
                     rng: &mut Rng,
                     point: Vec2,
                     layer: i32,
                     rotation: f32,
                     x_rotation: i32| {
        let variant = rng.random(7) - 1;
        let draw_area = rotate_to_quad(
            point.x - 12.0,
            point.y - 24.0,
            point.x + 12.0,
            point.y + 24.0,
            rotation,
        );
        let img_area = LRect {
            l: variant * 24,
            t: 1 + x_rotation * 48,
            r: 24 + variant * 24,
            b: 1 + 48 + x_rotation * 48,
        };
        frames.paint_layer_quad(layer, leaf.as_ref(), draw_area, img_area, Some(color));
        if gradient_layer < 2 {
            if let Some(gradient) = gradient.as_deref() {
                frames.paint_effect_color_quad(
                    gradient_layer == 0,
                    layer,
                    gradient,
                    draw_area,
                    img_area,
                    1.0,
                    1.0,
                );
            }
        }
    };

    for_each_effect_tile(context, |context, world_tile, _strength| {
        let view_tile = context.view_tile(world_tile);
        let frames = &mut *context.frames;
        let rng = &mut *context.rng;

        let tree_layer = match layer_mode {
            Some(EffectLayerMode::Second) | Some(EffectLayerMode::SecondAndThird) => {
                random_range(rng, 13.0, 20.0).round() as i32
            }
            Some(EffectLayerMode::Third) => random_range(rng, 23.0, 29.0).round() as i32,
            Some(EffectLayerMode::All)
            | Some(EffectLayerMode::First)
            | Some(EffectLayerMode::FirstAndSecond) => random_range(rng, 8.0, 10.0).round() as i32,
            None => random_range(rng, 8.0, 13.0).round() as i32,
        };

        let tree_base_pos = tile_center(view_tile) + Vec2::new(0.0, 11.0);
        let tree_leaves_pos = tree_base_pos
            + Vec2::new(
                random_range(rng, -40.0, 40.0),
                -random_range(rng, 100.0, 200.0),
            );
        let tree_leaves_angle = random_range(rng, -40.0, 40.0);
        let leaves_radius_x = random_range(rng, 20.0, 50.0);
        let leaves_radius_y = leaves_radius_x + random_range(rng, -10.0, 10.0);
        let tree_leaves_size = Vec2::new(leaves_radius_x, leaves_radius_y);
        let tree_base_angle = 1.0f32;
        let leaf_density = 1.0f32;

        // inlined `drawFezTreeAtPosition`
        let leaves_radius_x = tree_leaves_size.x;
        let leaves_radius_y = tree_leaves_size.y;
        let leaves_area = (leaves_radius_x * 2.0) * (leaves_radius_y * 2.0);
        let leaves_perimeter = leaves_radius_x * 2.0 + leaves_radius_y * 4.0;
        let depth_oscillations = random_range(rng, 1.0, 3.0);
        let depth_max_offset = random_range(rng, 1.0, 7.0);

        let offset_amount_x = 0.8f32;
        let offset_amount_y = 0.1f32;
        let mut branch_path = vec![tree_base_pos, tree_leaves_pos];
        for iteration in 0..=1 {
            let subdivide_index = rng.random((branch_path.len() - 1) as i32) as usize;
            let mut new_path = Vec::with_capacity(branch_path.len() + 1);
            for ind in 1..=branch_path.len() {
                let current = branch_path[ind - 1];
                new_path.push(current);
                if subdivide_index == ind {
                    let next = branch_path[ind];
                    let middle = lerp_vector(current, next, 0.5);
                    let point_dist = if iteration == 0 {
                        (current - next).length().round()
                    } else {
                        (current - next).length()
                    };
                    let amount_x = point_dist * 0.5 * offset_amount_x;
                    let amount_y = point_dist * 0.5 * offset_amount_y;
                    let offset = Vec2::new(
                        random_range(rng, -amount_x, amount_x),
                        random_range(rng, -amount_y, amount_y),
                    );
                    new_path.push(middle + offset);
                }
            }
            branch_path = new_path;
        }

        let mut branch_directions = vec![
            Vec2::from_clockwise_degrees(
                tree_base_angle + random_range(rng, -10.0, 10.0),
            ) * -25.0,
        ];
        for branch_index in 2..=branch_path.len() - 1 {
            let dir = branch_path[branch_index] - branch_path[branch_index - 2];
            let original_dir_mag = dir.length();
            let scaled = Vec2::new(dir.x * 2.0, dir.y * 1.0);
            let dir = (scaled / scaled.length()) * original_dir_mag;
            branch_directions.push(dir * 0.2);
        }
        branch_directions.push(Vec2::from_clockwise_degrees(tree_leaves_angle) * 30.0);

        let total_distance: f32 = branch_path
            .windows(2)
            .map(|pair| (pair[0] - pair[1]).length())
            .sum();

        let mut current_distance = 0.0f32;
        let mut curve_points: Vec<(Vec2, i32)> = Vec::new();
        for branch_index in 1..=branch_path.len() - 1 {
            let pnt1 = branch_path[branch_index - 1];
            let pnt2 = branch_path[branch_index];
            let v1 = branch_directions[branch_index - 1];
            let v2 = branch_directions[branch_index];
            let factor1 = current_distance / total_distance;
            current_distance += (pnt1 - pnt2).length();
            let factor2 = current_distance / total_distance;
            let layer1 = ((depth_oscillations * 3.1416 * factor1).sin() * depth_max_offset
                + tree_layer as f32)
                .max(1.0)
                .round() as i32;
            let layer2 = ((depth_oscillations * 3.1416 * factor2).sin() * depth_max_offset
                + tree_layer as f32)
                .max(1.0)
                .round() as i32;
            let thickness1 = 6.0 + 12.0 * (1.0 - factor1.sqrt());
            let thickness2 = 6.0 + 12.0 * (1.0 - factor2.sqrt());
            let avg_thick = (thickness1 + thickness2) * 0.5;
            let lumpiness_max = (avg_thick * 0.23).round();
            draw_branch_segment(
                frames,
                rng,
                lumpy.as_ref(),
                2.5,
                pnt1,
                layer1,
                thickness1,
                2.0,
                v1,
                pnt2,
                layer2,
                thickness2,
                2.0,
                v2,
                0.0,
                lumpiness_max,
                green,
                Some(&mut curve_points),
            );
        }

        let wire_count = random_range(rng, 0.0, 8.0).round() as i32;
        for _ in 0..wire_count {
            let wire_radius_min = random_range(rng, 1.0, 2.0);
            let wire_radius_max = wire_radius_min + 2.0;
            let index_limit = (curve_points.len().saturating_sub(6)).max(1) as i32;
            let index1 = rng.random(index_limit);
            let start_point = *curve_points
                .get((index1 - 1).max(0) as usize)
                .unwrap_or(&(tree_base_pos, tree_layer));
            let end_index =
                random_range(rng, index1 as f32 + 5.0, curve_points.len() as f32).round()
                    as i32;
            let end_point = *curve_points
                .get((end_index - 1).max(0) as usize)
                .unwrap_or(&(tree_leaves_pos, tree_layer));
            let mut slack_point = (
                lerp_vector(start_point.0, end_point.0, 0.5),
                lerp_f32(start_point.1 as f32, end_point.1 as f32, 0.5).round() as i32,
            );
            let slack_length = random_range(rng, 40.0, 150.0);
            slack_point.0 += Vec2::new(0.0, slack_length);

            let mut last_pos = start_point.0;
            let mut last_layer = start_point.1;
            let mut last_wire_radius = wire_radius_max;
            for t in 1..=8 {
                let f = t as f32 / 8.0;
                let lerp1p = lerp_vector(start_point.0, slack_point.0, f);
                let lerp2p = lerp_vector(slack_point.0, end_point.0, f);
                let current_pos = lerp_vector(lerp1p, lerp2p, f);
                let current_layer =
                    lerp_f32(start_point.1 as f32, end_point.1 as f32, f).round() as i32;
                let mut wire_radius = (f - 0.5).abs() * 2.0;
                wire_radius = map_range(1.0, 0.3, 1.0, 0.0, wire_radius).clamp(0.0, 1.0);
                wire_radius =
                    lerp_f32(wire_radius_min, wire_radius_max, wire_radius * wire_radius);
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

        let root_count = random_range(rng, 2.0, 12.0).round() as i32;
        for _ in 0..root_count {
            let connection_index = random_range(rng, 1.0, 12.0).round() as i32;
            let start_point = *curve_points
                .get((connection_index - 1).max(0) as usize)
                .unwrap_or(&(tree_base_pos, tree_layer));
            let h_offset = random_range(rng, -30.0, 30.0);
            let h_direction = Vec2::from_clockwise_degrees(tree_base_angle + 90.0);
            let v_direction = -Vec2::from_clockwise_degrees(tree_base_angle);
            let end_pos = tree_base_pos + h_direction * h_offset + v_direction * 20.0;
            let end_layer =
                ((start_point.1 as f32) + random_range(rng, -10.0, 10.0))
                    .clamp(1.0, 29.0)
                    .round() as i32;
            let start_derivative =
                h_direction * sign(h_offset) * 30.0 + v_direction * 10.0;
            let end_derivative = h_direction * sign(h_offset) * 5.0 + v_direction * 20.0;
            draw_branch_segment(
                frames,
                rng,
                lumpy.as_ref(),
                1.5,
                start_point.0,
                start_point.1,
                6.0,
                2.0,
                start_derivative,
                end_pos,
                end_layer,
                2.0,
                2.0,
                end_derivative,
                -1.0,
                2.0,
                green,
                None,
            );
        }

        let bl_leaf_point = tree_leaves_pos
            + Vec2::from_clockwise_degrees(tree_leaves_angle + 90.0) * leaves_radius_x;
        let br_leaf_point = tree_leaves_pos
            + Vec2::from_clockwise_degrees(tree_leaves_angle - 90.0) * leaves_radius_x;
        let tl_leaf_point =
            bl_leaf_point + Vec2::from_clockwise_degrees(tree_leaves_angle) * leaves_radius_y * 2.0;
        let tr_leaf_point =
            br_leaf_point + Vec2::from_clockwise_degrees(tree_leaves_angle) * leaves_radius_y * 2.0;

        let leaf_blob_count = (leaves_area * 0.0075).round() as i32 + 1;
        for _ in 0..leaf_blob_count {
            let blob_size = random_range(rng, 12.0, 25.0);
            let blob_offset_radius = blob_size * 0.8;
            let t_blob_offset =
                Vec2::from_clockwise_degrees(tree_leaves_angle) * -blob_offset_radius;
            let l_blob_offset =
                Vec2::from_clockwise_degrees(tree_leaves_angle + 90.0) * -blob_offset_radius;
            let r_blob_offset = -l_blob_offset;
            let x_lerp = rng.random(10000) as f32 / 10000.0;
            let y_lerp = rng.random(10000) as f32 / 10000.0;
            let blerp = lerp_vector(
                bl_leaf_point + l_blob_offset,
                br_leaf_point + r_blob_offset,
                x_lerp,
            );
            let tlerp = lerp_vector(
                tl_leaf_point + l_blob_offset + t_blob_offset,
                tr_leaf_point + r_blob_offset + t_blob_offset,
                x_lerp,
            );
            let blob_pos = lerp_vector(blerp, tlerp, y_lerp);
            let blob_size_int = blob_size.round() as i32;
            let blob_depth = 3 + ((blob_size_int - 12) * 3) / 13;
            let blob_layer = random_range(
                rng,
                tree_layer as f32 - (10.0 - blob_depth as f32),
                tree_layer as f32,
            )
            .round() as i32;
            draw_lumpy_at_point(
                frames,
                rng,
                lumpy.as_ref(),
                blob_pos,
                blob_layer,
                blob_size,
                blob_depth as f32,
                green,
            );
        }

        let front_leaf_count = (leaves_area * 0.02 * leaf_density).round() as i32;
        for _ in 0..front_leaf_count {
            let x_lerp = rng.random(10000) as f32 / 10000.0;
            let y_lerp = rng.random(10000) as f32 / 10000.0;
            let blerp = lerp_vector(bl_leaf_point, br_leaf_point, x_lerp);
            let tlerp = lerp_vector(tl_leaf_point, tr_leaf_point, x_lerp);
            let offset = Vec2::new(
                random_range(rng, -20.0, 20.0) * (1.0 - y_lerp),
                random_range(rng, -5.0, 5.0),
            );
            let leaf_pos = lerp_vector(blerp, tlerp, y_lerp) + offset;
            let leaf_space = Vec2::new(x_lerp - 0.5, y_lerp);
            let normalized = leaf_space / leaf_space.length();
            let mut leaf_rot = (-normalized.x / normalized.y).atan() * 57.2958;
            leaf_rot += tree_leaves_angle + random_range(rng, -15.0, 15.0);
            let leaf_layer = random_range(
                rng,
                tree_layer as f32 - 12.0,
                tree_layer as f32 - 10.0,
            )
            .round() as i32;
            let weird_dist = (leaf_space.x * 2.0).abs().max(leaf_space.y);
            let leaf_x_rot = map_range(0.0, 1.0, 3.0, 0.0, weird_dist).round() as i32;
            draw_leaf(
                frames,
                rng,
                leaf_pos,
                leaf_layer.clamp(0, 29),
                leaf_rot,
                leaf_x_rot,
            );
        }

        let side_leaf_count = (leaves_perimeter * 0.57 * leaf_density).round() as i32;
        for _ in 0..side_leaf_count {
            let leaf_side = rng.random(3);
            let side_lerp = rng.random(10000) as f32 / 10000.0;
            let mut leaf_pos = tree_leaves_pos;
            let mut horizontal_offset_vector = Vec2::new(0.0, 0.0);
            if leaf_side == 1 {
                leaf_pos = lerp_vector(bl_leaf_point, tl_leaf_point, side_lerp);
                horizontal_offset_vector =
                    Vec2::from_clockwise_degrees(tree_leaves_angle + 90.0);
            } else if leaf_side == 2 {
                leaf_pos = lerp_vector(tl_leaf_point, tr_leaf_point, side_lerp);
            } else if leaf_side == 3 {
                leaf_pos = lerp_vector(br_leaf_point, tr_leaf_point, side_lerp);
                horizontal_offset_vector =
                    Vec2::from_clockwise_degrees(tree_leaves_angle - 90.0);
            }
            let normalized =
                (leaf_pos - tree_leaves_pos) / (leaf_pos - tree_leaves_pos).length();
            let leaf_rot = (-normalized.x / normalized.y).atan() * 57.2958;
            let leaf_layer = random_range(
                rng,
                tree_layer as f32 - 10.0,
                tree_layer as f32 + 3.0,
            )
            .round() as i32;
            let h_offset_amount = (1.0 - side_lerp).powi(3)
                * (rng.random(10000) as f32 / 10000.0).powi(4)
                * 20.0;
            let v_offset_amount = (rng.random(10000) as f32 / 10000.0).powi(5) * 20.0;
            leaf_pos = leaf_pos
                + horizontal_offset_vector * h_offset_amount
                + Vec2::from_clockwise_degrees(tree_leaves_angle)
                    * max_abs(random_range(rng, -5.0, 5.0), v_offset_amount);
            draw_leaf(
                frames,
                rng,
                leaf_pos,
                leaf_layer.clamp(0, 29),
                leaf_rot,
                0,
            );
        }

        let dangle_count = random_range(rng, 2.0, 5.0).round() as i32;
        for _ in 0..=dangle_count {
            let lerp_factor = rng.random(10000) as f32 / 10000.0;
            let dangle_pos = lerp_vector(bl_leaf_point, br_leaf_point, lerp_factor)
                + Vec2::from_clockwise_degrees(tree_leaves_angle)
                    * random_range(rng, 0.0, -5.0);
            let dangle_pos_bottom =
                dangle_pos + Vec2::new(0.0, random_range(rng, 30.0, 80.0));
            let dangle_layer =
                random_range(rng, tree_layer as f32 - 5.0, tree_layer as f32)
                    .round() as i32;
            let derivative = Vec2::new(0.0, 1.0);
            let dangle_radius = random_range(rng, 0.2, 1.0);
            let dangle_end_radius = dangle_radius + 1.0;
            draw_branch_segment(
                frames,
                rng,
                lumpy.as_ref(),
                1.5,
                dangle_pos,
                dangle_layer,
                dangle_radius,
                0.0,
                derivative,
                dangle_pos_bottom,
                dangle_layer,
                dangle_end_radius,
                1.0,
                derivative,
                -1.0,
                2.0,
                green,
                None,
            );
        }

        Ok(())
    })
}
