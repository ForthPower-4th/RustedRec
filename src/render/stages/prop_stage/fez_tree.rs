use anyhow::Result;

use crate::database::prop::PropTypeInfo;
use crate::image_util::{ColorRGB, ImageRGB, LRect};
use crate::util::PropEffectColor;
use crate::geometry::{
    Vec2, bezier, distance_f64, lerp_f32, lerp_vector, map_range, max_abs, rotate_to_quad, sign,
    tile_origin,
};

use super::structs::{PropCtx, PropDrawItem};

struct FezArt {
    leaf: Option<std::sync::Arc<ImageRGB>>,
    gradient: Option<std::sync::Arc<ImageRGB>>,
    lumpy: Option<std::sync::Arc<ImageRGB>>,
}

pub(super) fn draw(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    let Some(PropTypeInfo::PropFezTree {
        trunk_position,
        trunk_angle,
        leaf_position,
        leaf_size,
        leaf_angle,
        leaf_density,
        effect_color,
    }) = item.prop_type
    else {
        return Ok(());
    };
    let camera = tile_origin(ctx.camera_tile_pos);
    let tree_base_position = tile_origin(*trunk_position) - camera;
    let leaves_position = tile_origin(*leaf_position) - camera;
    let tree_layer = (item.depth + 8).clamp(3, 25);
    let effect_layer = match effect_color {
        PropEffectColor::Color1 => Some(true),
        PropEffectColor::Color2 => Some(false),
        PropEffectColor::Dead => None,
    };
    let art = FezArt {
        leaf: ctx.level_on_render.load_member("fezTreeGraf"),
        gradient: ctx.level_on_render.load_member("fezTreeGrad"),
        lumpy: ctx.level_on_render.load_member("lumpyCircle"),
    };
    draw_fez_tree_at_position(
        ctx,
        &art,
        tree_base_position,
        trunk_angle.to_degrees(),
        leaves_position,
        *leaf_size,
        leaf_angle.to_degrees(),
        tree_layer,
        effect_layer,
        *leaf_density,
    );
    Ok(())
}

fn random_range(ctx: &mut PropCtx<'_>, min: f32, max: f32) -> f32 {
    let low = min.min(max);
    let extent = (max - min).abs().round() as i32;
    low + ctx.rng.random(extent) as f32
}

fn random_range_f64(ctx: &mut PropCtx<'_>, min: f64, max: f64) -> f64 {
    let low = min.min(max);
    let extent = (max - min).abs().round() as i32;
    low + ctx.rng.random(extent) as f64
}

fn hermite_interpolation(p1: Vec2, v1: Vec2, p2: Vec2, v2: Vec2, t: f32) -> Vec2 {
    bezier(p1, p1 + v1 * 3.0, p2, p2 - v2 * 3.0, t)
}

fn draw_leaf(
    ctx: &mut PropCtx<'_>,
    art: &FezArt,
    point: Vec2,
    layer: i32,
    rotation: f32,
    x_rotation: i32,
    effect_layer: Option<bool>,
) {
    let Some(leaf) = art.leaf.as_ref() else {
        return;
    };
    let variant = ctx.rng.random(7) - 1;
    let draw_area = rotate_to_quad(
        point.x - 12.0,
        point.y - 24.0,
        point.x + 12.0,
        point.y + 24.0,
        rotation,
    );
    let color = match effect_layer {
        Some(true) => ColorRGB::new(255, 0, 255),
        Some(false) => ColorRGB::new(0, 255, 255),
        None => ColorRGB::new(0, 255, 0),
    };
    let img_area = LRect {
        l: variant * 24,
        t: 1 + x_rotation * 48,
        r: 24 + variant * 24,
        b: 1 + 48 + x_rotation * 48,
    };
    ctx.frames
        .paint_layer_quad(layer, leaf.as_ref(), draw_area, img_area, Some(color));
    if let (Some(gradient), Some(effect_a)) = (art.gradient.as_ref(), effect_layer) {
        ctx.frames.paint_effect_color_quad(
            effect_a,
            layer,
            gradient.as_ref(),
            draw_area,
            img_area,
            1.0,
            1.0,
        );
    }
}

fn draw_lumpy_sphere_at_point(
    ctx: &mut PropCtx<'_>,
    art: &FezArt,
    point: Vec2,
    layer: i32,
    radius: f32,
    depth_radius: f32,
    color: ColorRGB,
) {
    let Some(lumpy) = art.lumpy.as_ref() else {
        return;
    };
    let layer = layer.clamp(0, 29);
    if depth_radius == 0.0 {
        let quad = rotate_to_quad(
            point.x - radius,
            point.y - radius,
            point.x + radius,
            point.y + radius,
            ctx.rng.random(360) as f32,
        );
        ctx.frames.paint_layer_quad(
            layer,
            lumpy.as_ref(),
            quad,
            LRect {
                l: 0,
                t: 0,
                r: lumpy.width as i32,
                b: lumpy.height as i32,
            },
            Some(color),
        );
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
            ctx.rng.random(360) as f32,
        );
        let current_layer = (layer - layer_offset).clamp(0, 29);
        ctx.frames.paint_layer_quad(
            current_layer,
            lumpy.as_ref(),
            quad,
            LRect {
                l: 0,
                t: 0,
                r: lumpy.width as i32,
                b: lumpy.height as i32,
            },
            Some(color),
        );
    }
}

/// `mag` uses `LingoNumber.sqrt`, which rounds when the squared distance is an
/// integer Lingo value. The initial Fez tree path is built from integer points;
/// later subdivision points are decimals, so only that first distance rounds.
fn branch_path_distance(a: Vec2, b: Vec2) -> f64 {
    let distance = distance_f64(a, b);
    let integer_points =
        a.x.fract() == 0.0 && a.y.fract() == 0.0 && b.x.fract() == 0.0 && b.y.fract() == 0.0;
    if integer_points {
        distance.round()
    } else {
        distance
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_lumpy_sphere_line(
    ctx: &mut PropCtx<'_>,
    art: &FezArt,
    resolution: f32,
    pnt1: Vec2,
    lyr1: i32,
    rad1: f32,
    dpth_rad1: f32,
    pnt2: Vec2,
    lyr2: i32,
    rad2: f32,
    dpth_rad2: f32,
    color: ColorRGB,
) {
    let iterations = distance_f64(pnt1, pnt2) / resolution as f64;
    let max_iteration = iterations.round() as i32;
    for iteration in 0..=max_iteration {
        let factor = if iterations == 0.0 {
            0.0
        } else {
            iteration as f64 / iterations
        } as f32;
        let point = lerp_vector(pnt1, pnt2, factor);
        let layer = lerp_f32(lyr1 as f32, lyr2 as f32, factor).round() as i32;
        let depth_radius = lerp_f32(dpth_rad1, dpth_rad2, factor);
        let radius = lerp_f32(rad1, rad2, factor);
        draw_lumpy_sphere_at_point(ctx, art, point, layer, radius, depth_radius, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_branch_segment(
    ctx: &mut PropCtx<'_>,
    art: &FezArt,
    resolution: f32,
    pnt1: Vec2,
    lyr1: i32,
    rad1: f32,
    dpth_rad1: f32,
    v1: Vec2,
    pnt2: Vec2,
    lyr2: i32,
    rad2: f32,
    dpth_rad2: f32,
    v2: Vec2,
    lumpiness_min: f32,
    lumpiness_max: f32,
    color: ColorRGB,
    mut curve_points: Option<&mut Vec<(Vec2, i32)>>,
) {
    let iterations = distance_f64(pnt1, pnt2) / resolution as f64;
    let max_iteration = iterations.round() as i32;
    for iteration in 0..=max_iteration {
        let factor = if iterations == 0.0 {
            0.0
        } else {
            iteration as f64 / iterations
        } as f32;
        let point = hermite_interpolation(pnt1, v1, pnt2, v2, factor);
        let layer = lerp_f32(lyr1 as f32, lyr2 as f32, factor).round() as i32;
        let depth_radius = lerp_f32(dpth_rad1, dpth_rad2, factor);
        let radius = lerp_f32(rad1, rad2, factor);
        if let Some(points) = curve_points.as_deref_mut() {
            points.push((point, layer));
        }
        let radius = radius + random_range(ctx, lumpiness_min, lumpiness_max);
        draw_lumpy_sphere_at_point(ctx, art, point, layer, radius, depth_radius, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_fez_tree_at_position(
    ctx: &mut PropCtx<'_>,
    art: &FezArt,
    tree_base_pos: Vec2,
    tree_base_angle: f32,
    tree_leaves_pos: Vec2,
    tree_leaves_size: Vec2,
    tree_leaves_angle: f32,
    tree_layer: i32,
    effect_layer: Option<bool>,
    leaf_density: f32,
) {
    let green = ColorRGB::new(0, 255, 0);
    let leaves_radius_x = tree_leaves_size.x;
    let leaves_radius_y = tree_leaves_size.y;
    let leaves_area = (leaves_radius_x * 2.0) * (leaves_radius_y * 2.0);
    let leaves_perimeter = leaves_radius_x * 2.0 + leaves_radius_y * 4.0;
    let depth_oscillations = random_range(ctx, 1.0, 3.0);
    let depth_max_offset = random_range(ctx, 1.0, 7.0);

    let mut branch_path = vec![tree_base_pos, tree_leaves_pos];
    for _ in 0..=1 {
        let subdivide_index = ctx.rng.random((branch_path.len() - 1) as i32) as usize;
        let mut new_path = Vec::with_capacity(branch_path.len() + 1);
        for ind in 1..=branch_path.len() {
            let current = branch_path[ind - 1];
            new_path.push(current);
            if subdivide_index == ind {
                let next = branch_path[ind];
                let point_dist = branch_path_distance(current, next);
                let amount_x = point_dist * 0.5 * 0.8;
                let amount_y = point_dist * 0.5 * 0.1;
                let middle = Vec2::new(
                    ((current.x as f64 + next.x as f64) / 2.0
                        + random_range_f64(ctx, -amount_x, amount_x)) as f32,
                    ((current.y as f64 + next.y as f64) / 2.0
                        + random_range_f64(ctx, -amount_y, amount_y)) as f32,
                );
                new_path.push(middle);
            }
        }
        branch_path = new_path;
    }

    let mut branch_directions = vec![
        Vec2::from_clockwise_degrees(tree_base_angle + random_range(ctx, -10.0, 10.0)) * -25.0,
    ];
    for index in 1..branch_path.len() - 1 {
        let dir = branch_path[index + 1] - branch_path[index - 1];
        let original_mag = dir.length();
        let scaled = Vec2::new(dir.x * 2.0, dir.y * 1.0);
        let normalized = scaled / scaled.length() * original_mag;
        branch_directions.push(normalized * 0.2);
    }
    branch_directions.push(Vec2::from_clockwise_degrees(tree_leaves_angle) * 30.0);

    let total_distance: f32 = branch_path
        .windows(2)
        .map(|pair| pair[0].distance(pair[1]))
        .sum();
    let mut current_distance = 0.0;
    let mut curve_points = Vec::new();
    for index in 1..branch_path.len() {
        let pnt1 = branch_path[index - 1];
        let pnt2 = branch_path[index];
        let v1 = branch_directions[index - 1];
        let v2 = branch_directions[index];
        let factor1 = current_distance / total_distance;
        current_distance += pnt1.distance(pnt2);
        let factor2 = current_distance / total_distance;
        let layer1 = ((depth_oscillations * std::f32::consts::PI * factor1).sin()
            * depth_max_offset
            + tree_layer as f32)
            .round()
            .max(1.0) as i32;
        let layer2 = ((depth_oscillations * std::f32::consts::PI * factor2).sin()
            * depth_max_offset
            + tree_layer as f32)
            .round()
            .max(1.0) as i32;
        let thickness1 = 6.0 + 12.0 * (1.0 - factor1.sqrt());
        let thickness2 = 6.0 + 12.0 * (1.0 - factor2.sqrt());
        let avg_thick = (thickness1 + thickness2) * 0.5;
        let lump_min = 0.0;
        let lump_max = (avg_thick * 0.23).round();
        draw_branch_segment(
            ctx,
            art,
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
            lump_min,
            lump_max,
            green,
            Some(&mut curve_points),
        );
    }

    let wire_count = random_range(ctx, 0.0, 8.0) as i32;
    for _ in 0..wire_count {
        let wire_radius_min = random_range(ctx, 1.0, 2.0);
        let wire_radius_max = wire_radius_min + 2.0;
        let index_limit = (curve_points.len().saturating_sub(6)).max(1) as i32;
        let index1 = ctx.rng.random(index_limit) as usize;
        let start_point = *curve_points
            .get(index1.saturating_sub(1))
            .unwrap_or(&(tree_base_pos, tree_layer));
        let end_index = random_range(ctx, index1 as f32 + 5.0, curve_points.len() as f32) as usize;
        let end_point = *curve_points
            .get(end_index.saturating_sub(1))
            .unwrap_or(&(tree_leaves_pos, tree_layer));
        let mut slack_point = (
            lerp_vector(start_point.0, end_point.0, 0.5),
            lerp_f32(start_point.1 as f32, end_point.1 as f32, 0.5).round() as i32,
        );
        slack_point.0 += Vec2::new(0.0, random_range(ctx, 40.0, 150.0));
        let mut last_pos = start_point.0;
        let mut last_layer = start_point.1;
        let mut last_radius = wire_radius_max;
        for t in 1..=8 {
            let f = t as f32 / 8.0;
            let lerp1 = lerp_vector(start_point.0, slack_point.0, f);
            let lerp2 = lerp_vector(slack_point.0, end_point.0, f);
            let current_pos = lerp_vector(lerp1, lerp2, f);
            let current_layer = lerp_f32(start_point.1 as f32, end_point.1 as f32, f).round() as i32;
            let mapped = map_range(1.0, 0.3, 1.0, 0.0, (f - 0.5).abs() * 2.0).clamp(0.0, 1.0);
            let mut wire_radius = lerp_f32(wire_radius_min, wire_radius_max, mapped * mapped);
            wire_radius += random_range(ctx, -1.0, 0.0);
            draw_lumpy_sphere_line(
                ctx,
                art,
                1.0,
                last_pos,
                last_layer,
                last_radius,
                0.0,
                current_pos,
                current_layer,
                wire_radius,
                0.0,
                green,
            );
            last_pos = current_pos;
            last_layer = current_layer;
            last_radius = wire_radius;
        }
    }

    let root_count = random_range(ctx, 2.0, 12.0) as i32;
    for _ in 0..root_count {
        let connection_index = random_range(ctx, 1.0, 12.0) as usize;
        let (start_pos, start_layer) = curve_points
            .get(connection_index.saturating_sub(1))
            .copied()
            .unwrap_or((tree_base_pos, tree_layer));
        let h_offset = random_range(ctx, -30.0, 30.0);
        let h_direction = Vec2::from_clockwise_degrees(tree_base_angle + 90.0);
        let v_direction = -Vec2::from_clockwise_degrees(tree_base_angle);
        let end_pos = tree_base_pos + h_direction * h_offset + v_direction * 20.0;
        let end_layer =
            (start_layer as f32 + random_range(ctx, -10.0, 10.0)).clamp(1.0, 29.0) as i32;
        let start_derivative = h_direction * sign(h_offset) * 30.0 + v_direction * 10.0;
        let end_derivative = h_direction * sign(h_offset) * 5.0 + v_direction * 20.0;
        draw_branch_segment(
            ctx,
            art,
            1.5,
            start_pos,
            start_layer,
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

    let bl_leaf =
        tree_leaves_pos + Vec2::from_clockwise_degrees(tree_leaves_angle + 90.0) * leaves_radius_x;
    let br_leaf =
        tree_leaves_pos + Vec2::from_clockwise_degrees(tree_leaves_angle - 90.0) * leaves_radius_x;
    let tl_leaf = bl_leaf + Vec2::from_clockwise_degrees(tree_leaves_angle) * leaves_radius_y * 2.0;
    let tr_leaf = br_leaf + Vec2::from_clockwise_degrees(tree_leaves_angle) * leaves_radius_y * 2.0;

    let leaf_blob_count = (leaves_area * 0.0075).round() as i32 + 1;
    for _ in 0..leaf_blob_count {
        let blob_size = random_range(ctx, 12.0, 25.0);
        let blob_offset_radius = blob_size * 0.8;
        let t_blob_offset = Vec2::from_clockwise_degrees(tree_leaves_angle) * -blob_offset_radius;
        let l_blob_offset =
            Vec2::from_clockwise_degrees(tree_leaves_angle + 90.0) * -blob_offset_radius;
        let r_blob_offset = -l_blob_offset;
        let x_lerp = ctx.rng.random(10000) as f32 / 10000.0;
        let y_lerp = ctx.rng.random(10000) as f32 / 10000.0;
        let blerp = lerp_vector(bl_leaf + l_blob_offset, br_leaf + r_blob_offset, x_lerp);
        let tlerp = lerp_vector(
            tl_leaf + l_blob_offset + t_blob_offset,
            tr_leaf + r_blob_offset + t_blob_offset,
            x_lerp,
        );
        let blob_pos = lerp_vector(blerp, tlerp, y_lerp);
        let blob_depth = map_range(12.0, 25.0, 3.0, 6.0, blob_size).round();
        let blob_layer = random_range(
            ctx,
            tree_layer as f32 - (10.0 - blob_depth),
            tree_layer as f32,
        ) as i32;
        draw_lumpy_sphere_at_point(ctx, art, blob_pos, blob_layer, blob_size, blob_depth, green);
    }

    let front_leaf_count = (leaves_area * 0.02 * leaf_density).round() as i32;
    for _ in 0..front_leaf_count {
        let x_lerp = ctx.rng.random(10000) as f32 / 10000.0;
        let y_lerp = ctx.rng.random(10000) as f32 / 10000.0;
        let blerp = lerp_vector(bl_leaf, br_leaf, x_lerp);
        let tlerp = lerp_vector(tl_leaf, tr_leaf, x_lerp);
        let leaf_pos = lerp_vector(blerp, tlerp, y_lerp)
            + Vec2::new(
                random_range(ctx, -20.0, 20.0) * (1.0 - y_lerp),
                random_range(ctx, -5.0, 5.0),
            );
        let leaf_space = Vec2::new(x_lerp - 0.5, y_lerp);
        let normalized = leaf_space / leaf_space.length();
        let mut leaf_rot = (-normalized.x / normalized.y).atan() * 57.2958;
        leaf_rot += tree_leaves_angle + random_range(ctx, -15.0, 15.0);
        let leaf_layer =
            random_range(ctx, tree_layer as f32 - 12.0, tree_layer as f32 - 10.0) as i32;
        let weird_dist = (leaf_space.x * 2.0).abs().max(leaf_space.y);
        let leaf_x_rot = map_range(0.0, 1.0, 3.0, 0.0, weird_dist).round() as i32;
        draw_leaf(
            ctx,
            art,
            leaf_pos,
            leaf_layer.clamp(0, 29),
            leaf_rot,
            leaf_x_rot,
            effect_layer,
        );
    }

    let side_leaf_count = (leaves_perimeter * 0.57 * leaf_density).round() as i32;
    for _ in 0..side_leaf_count {
        let leaf_side = ctx.rng.random(3);
        let side_lerp = ctx.rng.random(10000) as f32 / 10000.0;
        let (leaf_pos, horizontal_offset) = match leaf_side {
            1 => (
                lerp_vector(bl_leaf, tl_leaf, side_lerp),
                Vec2::from_clockwise_degrees(tree_leaves_angle + 90.0),
            ),
            2 => (lerp_vector(tl_leaf, tr_leaf, side_lerp), Vec2::ZERO),
            _ => (
                lerp_vector(br_leaf, tr_leaf, side_lerp),
                Vec2::from_clockwise_degrees(tree_leaves_angle - 90.0),
            ),
        };
        let normalized = (leaf_pos - tree_leaves_pos) / (leaf_pos - tree_leaves_pos).length();
        let leaf_rot = (-normalized.x / normalized.y).atan() * 57.2958;
        let leaf_layer =
            random_range(ctx, tree_layer as f32 - 10.0, tree_layer as f32 + 3.0) as i32;
        let h_offset =
            (1.0 - side_lerp).powi(3) * (ctx.rng.random(10000) as f32 / 10000.0).powi(4) * 20.0;
        let v_offset = (ctx.rng.random(10000) as f32 / 10000.0).powi(5) * 20.0;
        let leaf_pos = leaf_pos
            + horizontal_offset * h_offset
            + Vec2::from_clockwise_degrees(tree_leaves_angle)
                * max_abs(random_range(ctx, -5.0, 5.0), v_offset);
        draw_leaf(
            ctx,
            art,
            leaf_pos,
            leaf_layer.clamp(0, 29),
            leaf_rot,
            0,
            effect_layer,
        );
    }

    let dangle_count = random_range(ctx, 2.0, 5.0) as i32;
    for _ in 0..=dangle_count {
        let lerp_factor = ctx.rng.random(10000) as f32 / 10000.0;
        let dangle_pos = lerp_vector(bl_leaf, br_leaf, lerp_factor)
            + Vec2::from_clockwise_degrees(tree_leaves_angle) * random_range(ctx, 0.0, -5.0);
        let dangle_bottom = dangle_pos + Vec2::new(0.0, random_range(ctx, 30.0, 80.0));
        let dangle_layer = random_range(ctx, tree_layer as f32 - 5.0, tree_layer as f32) as i32;
        let derivative = Vec2::new(0.0, 1.0);
        let radius = random_range(ctx, 0.2, 1.0);
        let end_radius = radius + 1.0;
        draw_branch_segment(
            ctx,
            art,
            1.5,
            dangle_pos,
            dangle_layer,
            radius,
            0.0,
            derivative,
            dangle_bottom,
            dangle_layer,
            end_radius,
            1.0,
            derivative,
            -1.0,
            2.0,
            green,
            None,
        );
    }
}
