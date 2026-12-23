use crate::image_util::{ImageRGB, LRect};
use crate::render::image::Ink;
use crate::geometry;
use crate::render::stages::prop_stage::model::PropCtx;
use crate::render::stages::prop_stage::standard::bevel;
use crate::geometry::Vec2;

use super::{clamp_layer_index, quad_points, GREEN};

fn paint_chain_pair(
    ctx: &mut PropCtx<'_>,
    depth: i32,
    image: &ImageRGB,
    highlight: Option<&ImageRGB>,
    quad: [Vec2; 4],
    source: LRect,
) {
    ctx.frames
        .paint_layer_quad_copy(depth, image, quad, source, Ink::BackgroundTransparent, None);
    if let Some(highlight) = highlight {
        ctx.frames.paint_layer_quad_copy(
            depth,
            highlight,
            geometry::shift_quad(quad, Vec2::new(-2.0, -2.0)),
            source,
            Ink::BackgroundTransparent,
            None,
        );
    }
}

fn render_beveled_image(
    ctx: &mut PropCtx<'_>,
    image: &ImageRGB,
    depth: i32,
    quad: [Vec2; 4],
    bevel_width: usize,
) {
    if depth < 0 {
        return;
    }
    let margin = 10.0;
    let min_x = quad
        .iter()
        .map(|point| point.x)
        .fold(f32::INFINITY, f32::min)
        - margin;
    let min_y = quad
        .iter()
        .map(|point| point.y)
        .fold(f32::INFINITY, f32::min)
        - margin;
    let max_x = quad
        .iter()
        .map(|point| point.x)
        .fold(f32::NEG_INFINITY, f32::max)
        + margin;
    let max_y = quad
        .iter()
        .map(|point| point.y)
        .fold(f32::NEG_INFINITY, f32::max)
        + margin;
    let width = (max_x - min_x).ceil() as i32;
    let height = (max_y - min_y).ceil() as i32;
    if width <= 0 || height <= 0 {
        return;
    }

    let offset = Vec2::new(min_x, min_y);
    let local_quad = geometry::shift_quad(quad, -offset);
    let source = image.rect();
    let processed = bevel::process(
        image,
        source,
        local_quad,
        width as usize,
        height as usize,
        bevel_width,
    );
    let dest = LRect {
        l: min_x as i32,
        t: min_y as i32,
        r: min_x as i32 + width,
        b: min_y as i32 + height,
    };
    let full = LRect {
        l: 0,
        t: 0,
        r: width,
        b: height,
    };
    ctx.frames.paint_layer_copy(
        depth,
        &processed,
        full,
        dest,
        Ink::BackgroundTransparent,
        None,
    );
}

fn draw_large_chain(
    ctx: &mut PropCtx<'_>,
    name: &str,
    num: usize,
    dp: i32,
    pos: Vec2,
    last_pos: Vec2,
    last_perp: Vec2,
    camera: Vec2,
) {
    let width = if num.is_multiple_of(2) { 10.0 } else { 3.5 };
    let dr = geometry::move_to_point(pos, last_pos, 1.0);
    let pnt_a = last_pos + dr * 11.0;
    let pnt_b = pos - dr * 11.0;
    let quad = quad_points(
        [
            pnt_a - last_perp * width,
            pnt_a + last_perp * width,
            pnt_b + last_perp * width,
            pnt_b - last_perp * width,
        ],
        camera,
    );
    let (image_name, highlight_name) = if name == "large chain" {
        ("largeChainGraf", "largeChainGrafHighLight")
    } else {
        ("largeChainGraf2", "largeChainGraf2HighLight")
    };
    let image = ctx.level_on_render.load_asset(image_name);
    let highlight = ctx.level_on_render.load_asset(highlight_name);
    if let Some(image) = image {
        for a in 0..=5 {
            let source = LRect {
                l: if !num.is_multiple_of(2) { 20 } else { 0 },
                t: 1 + a * 50,
                r: if !num.is_multiple_of(2) { 27 } else { 20 },
                b: 1 + (a + 1) * 50,
            };
            let depth = clamp_layer_index(dp + a, 29);
            paint_chain_pair(
                ctx,
                depth,
                image.as_ref(),
                highlight.as_deref(),
                quad,
                source,
            );
            let depth = clamp_layer_index(dp + 4 + a, 29);
            let back_source = LRect {
                l: if !num.is_multiple_of(2) { 20 } else { 0 },
                t: 1 + (5 - a) * 50,
                r: if !num.is_multiple_of(2) { 27 } else { 20 },
                b: 1 + (6 - a) * 50,
            };
            paint_chain_pair(
                ctx,
                depth,
                image.as_ref(),
                highlight.as_deref(),
                quad,
                back_source,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_bike_chain(
    ctx: &mut PropCtx<'_>,
    prefix: &str,
    width: f32,
    bolt_half: f32,
    depth_max: i32,
    skip_first_segment: bool,
    dp: i32,
    pos: Vec2,
    last_pos: Vec2,
    last_dir: Vec2,
    last_perp: Vec2,
    num: usize,
    _perp: Vec2,
    camera: Vec2,
) {
    let bolt_name = format!("{}Bolt", prefix);
    let segment_name = format!("{}Segment", prefix);
    let bolt = ctx.level_on_render.load_asset(&bolt_name);
    let segment = ctx.level_on_render.load_asset(&segment_name);
    let dr = geometry::move_to_point(pos, last_pos, 1.0);
    let pnt_a = last_pos + dr * width;
    let pnt_b = pos - dr * width;
    let past_qd = quad_points(
        [
            pnt_a - last_perp * width,
            pnt_a + last_perp * width,
            pnt_b + last_perp * width,
            pnt_b - last_perp * width,
        ],
        camera,
    );

    if let (Some(bolt), Some(_segment)) = (bolt.as_ref(), segment.as_ref()) {
        let bolt_quad = quad_points(
            [
                last_pos + Vec2::new(-bolt_half, -bolt_half),
                last_pos + Vec2::new(bolt_half, -bolt_half),
                last_pos + Vec2::new(bolt_half, bolt_half),
                last_pos + Vec2::new(-bolt_half, bolt_half),
            ],
            camera,
        );
        render_beveled_image(ctx, bolt, dp, bolt_quad, 2);
        if skip_first_segment && num == 1 {
            return;
        }
        let bolt_source = LRect {
            l: 0,
            t: 0,
            r: bolt.width as i32,
            b: bolt.height as i32,
        };
        for a in 1..=9 {
            let pst_dp = clamp_layer_index(dp + a, depth_max).min(29);
            let quad = quad_points(
                [
                    last_pos + Vec2::new(-bolt_half, -bolt_half),
                    last_pos + Vec2::new(bolt_half, -bolt_half),
                    last_pos + Vec2::new(bolt_half, bolt_half),
                    last_pos + Vec2::new(-bolt_half, bolt_half),
                ],
                camera,
            );
            ctx.frames.paint_layer_quad_copy(
                pst_dp,
                bolt,
                quad,
                bolt_source,
                Ink::BackgroundTransparent,
                Some(GREEN),
            );
        }
    } else {
        return;
    }

    let Some(segment) = segment else { return };
    let source = LRect {
        l: 0,
        t: 0,
        r: segment.width as i32,
        b: segment.height as i32,
    };
    let depth_for = |offset: i32| clamp_layer_index(dp + offset, depth_max).min(29);
    let bevel_depths = if num.is_multiple_of(2) {
        [1, 8]
    } else {
        [3, 6]
    };
    for bevel_depth in bevel_depths {
        render_beveled_image(ctx, segment.as_ref(), depth_for(bevel_depth), past_qd, 1);
        ctx.frames.paint_layer_quad_copy(
            depth_for(bevel_depth + 1),
            segment.as_ref(),
            past_qd,
            source,
            Ink::BackgroundTransparent,
            Some(GREEN),
        );
    }
    let _ = last_dir;
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    ctx: &mut PropCtx<'_>,
    name: &str,
    dp: i32,
    num: usize,
    pos: Vec2,
    perp: Vec2,
    last_pos: Vec2,
    last_dir: Vec2,
    last_perp: Vec2,
    camera: Vec2,
) -> bool {
    match name {
        "large chain" | "large chain 2" => {
            draw_large_chain(ctx, name, num, dp, pos, last_pos, last_perp, camera);
        }
        "big chain" | "chunky chain" => {
            super::super::big_chain::draw(ctx, num, dp, last_pos, pos);
        }
        "bike chain" => {
            draw_bike_chain(
                ctx,
                "BikeChain",
                17.0,
                8.0,
                29,
                false,
                dp,
                pos,
                last_pos,
                last_dir,
                last_perp,
                num,
                perp,
                camera,
            );
        }
        "big bike chain" => {
            draw_bike_chain(
                ctx,
                "BigBikeChain",
                34.0,
                16.0,
                58,
                true,
                dp,
                pos,
                last_pos,
                last_dir,
                last_perp,
                num,
                perp,
                camera,
            );
        }
        "huge bike chain" => {
            draw_bike_chain(
                ctx,
                "HugeBikeChain",
                68.0,
                32.0,
                116,
                true,
                dp,
                pos,
                last_pos,
                last_dir,
                last_perp,
                num,
                perp,
                camera,
            );
        }
        _ => return false,
    }
    true
}
