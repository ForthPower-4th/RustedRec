use crate::image_util::LRect;
use crate::render::image::Ink;
use crate::geometry;
use crate::render::stages::prop_stage::model::{PropCtx, PropDrawItem};
use crate::geometry::Vec2;

use super::{quad_points, RED};

/// Christmas Wire / Ornate Wire share the same gradient-backed wire shape.
#[allow(clippy::too_many_arguments)]
fn draw_gradient_wire(
    ctx: &mut PropCtx<'_>,
    image_name: &str,
    gradient_name: &str,
    dp: i32,
    pos: Vec2,
    perp: Vec2,
    last_pos: Vec2,
    last_perp: Vec2,
    camera: Vec2,
) -> bool {
    let Some(image) = ctx.level_on_render.load_asset(image_name) else {
        return false;
    };
    let quad = quad_points(
        [
            pos + perp * 8.5,
            pos - perp * 8.5,
            last_pos - last_perp * 8.5,
            last_pos + last_perp * 8.5,
        ],
        camera,
    );
    let source = LRect {
        l: 0,
        t: 1,
        r: 17,
        b: 25,
    };
    ctx.frames.paint_layer_quad_copy(
        dp,
        image.as_ref(),
        quad,
        source,
        Ink::BackgroundTransparent,
        None,
    );
    if let Some(gradient) = ctx.level_on_render.load_asset(gradient_name) {
        ctx.frames
            .paint_gradient_quad(true, dp, gradient.as_ref(), quad, source);
        ctx.frames
            .paint_gradient_quad(false, dp, gradient.as_ref(), quad, source);
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn draw_tube_layers(
    ctx: &mut PropCtx<'_>,
    image_name: &str,
    width: f32,
    source_width: i32,
    slice_height: i32,
    layers: i32,
    dp: i32,
    pos: Vec2,
    perp: Vec2,
    last_pos: Vec2,
    last_perp: Vec2,
    camera: Vec2,
) {
    let Some(image) = ctx.level_on_render.load_asset(image_name) else {
        return;
    };
    let quad = quad_points(
        [
            pos - perp * width,
            pos + perp * width,
            last_pos + last_perp * width,
            last_pos - last_perp * width,
        ],
        camera,
    );
    for a in 1..=layers {
        if dp + a <= 30 {
            ctx.frames.paint_layer_quad_copy(
                dp + a - 1,
                image.as_ref(),
                quad,
                LRect {
                    l: 0,
                    t: (a - 1) * slice_height,
                    r: source_width,
                    b: a * slice_height,
                },
                Ink::BackgroundTransparent,
                None,
            );
        } else {
            break;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_fuel_hose(
    ctx: &mut PropCtx<'_>,
    dp: i32,
    quad: [Vec2; 4],
    colorize: bool,
    joint_size: f32,
    pos: Vec2,
    camera: Vec2,
) {
    if let Some(image) = ctx.level_on_render.load_asset("fuelHoseGraf") {
        let color = colorize
            .then(|| ctx.level_on_render.load_asset("fuelHoseCol"))
            .flatten();
        for a in 1..=5 {
            if dp + a <= 30 {
                let source = LRect {
                    l: 0,
                    t: 1 + (a - 1) * 16,
                    r: 14,
                    b: 1 + a * 16,
                };
                ctx.frames.paint_layer_quad_copy(
                    dp + a - 1,
                    image.as_ref(),
                    quad,
                    source,
                    Ink::BackgroundTransparent,
                    None,
                );
                if let Some(color) = color.as_ref() {
                    ctx.frames.paint_decal_quad_copy(
                        dp + a - 1,
                        color.as_ref(),
                        quad,
                        source,
                        Ink::BackgroundTransparent,
                        None,
                    );
                }
            } else {
                break;
            }
        }
    }
    if let Some(joint) = ctx.level_on_render.load_asset("fuelHoseJoint") {
        let joint_quad = quad_points(
            [
                pos + Vec2::new(-joint_size, -joint_size),
                pos + Vec2::new(joint_size, -joint_size),
                pos + Vec2::new(joint_size, joint_size),
                pos + Vec2::new(-joint_size, joint_size),
            ],
            camera,
        );
        for a in 1..=4 {
            if dp + a <= 29 {
                ctx.frames.paint_layer_quad_copy(
                    dp + a,
                    joint.as_ref(),
                    joint_quad,
                    LRect {
                        l: 0,
                        t: 1 + (a - 1) * 12,
                        r: 12,
                        b: 1 + a * 12,
                    },
                    Ink::BackgroundTransparent,
                    None,
                );
            } else {
                break;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    ctx: &mut PropCtx<'_>,
    name: &str,
    dp: i32,
    thickness: f32,
    item: &PropDrawItem<'_>,
    pos: Vec2,
    perp: Vec2,
    last_pos: Vec2,
    last_perp: Vec2,
    camera: Vec2,
) -> bool {
    match name {
        "wire" | "zero-g wire" => {
            let width = thickness / 2.0;
            if let Some(pixel) = ctx.level_on_render.load_asset("pxl") {
                let quad = quad_points(
                    [
                        pos - perp * width,
                        pos + perp * width,
                        last_pos + last_perp * width,
                        last_pos - last_perp * width,
                    ],
                    camera,
                );
                ctx.frames.paint_layer_quad_copy(
                    dp,
                    pixel.as_ref(),
                    quad,
                    LRect {
                        l: 0,
                        t: 0,
                        r: 1,
                        b: 1,
                    },
                    Ink::Copy,
                    Some(RED),
                );
            }
        }
        "christmas wire" => {
            let image_name = format!("christmasWireGraf{}", ctx.rope_state.alt_gfx);
            if draw_gradient_wire(
                ctx,
                &image_name,
                "christmasWireGrad",
                dp,
                pos,
                perp,
                last_pos,
                last_perp,
                camera,
            ) {
                ctx.rope_state.alt_gfx = if ctx.rope_state.alt_gfx == 1 { 2 } else { 1 };
            }
        }
        "ornate wire" => {
            draw_gradient_wire(
                ctx,
                "tangledWireGraf",
                "tangledWireGrad",
                dp,
                pos,
                perp,
                last_pos,
                last_perp,
                camera,
            );
        }
        "tube" => {
            draw_tube_layers(
                ctx, "tubeGraf", 5.0, 10, 10, 4, dp, pos, perp, last_pos, last_perp, camera,
            );
        }
        "thickwire" => {
            draw_tube_layers(
                ctx,
                "thickWireGraf",
                2.0,
                4,
                4,
                3,
                dp,
                pos,
                perp,
                last_pos,
                last_perp,
                camera,
            );
        }
        "ridgedtube" => {
            draw_tube_layers(
                ctx,
                "ridgedTubeGraf",
                5.0,
                5,
                10,
                4,
                dp,
                pos,
                perp,
                last_pos,
                last_perp,
                camera,
            );
        }
        "fuel hose" | "zero-g tube" => {
            let zero_g = name == "zero-g tube";
            let width = if zero_g { 6.0 } else { 7.0 };
            let joint_size = if zero_g { 4.0 } else { 6.0 };
            let colorize = zero_g && item.apply_color;
            if colorize {
                ctx.frames.any_decals = true;
            }
            let quad = quad_points(
                [
                    pos - last_perp * width,
                    pos + last_perp * width,
                    last_pos + last_perp * width,
                    last_pos - last_perp * width,
                ],
                camera,
            );
            draw_fuel_hose(ctx, dp, quad, colorize, joint_size, pos, camera);
        }
        "broken fuel hose" => {
            if let Some(image) = ctx.level_on_render.load_asset("ridgedTubeGraf") {
                let dr = geometry::move_to_point(pos, last_pos, 1.0);
                let dst = pos.distance(last_pos);
                for b in 0..3 {
                    let pnt_a = pos + dr * (dst / 3.0) * b as f32;
                    let pnt_b = pos + dr * (dst / 3.0) * (b + 1) as f32;
                    let a_prp = geometry::move_to_point(
                        Vec2::ZERO,
                        geometry::lerp_vector(last_perp, perp, b as f32 / 3.0),
                        1.0,
                    );
                    let b_prp = geometry::move_to_point(
                        Vec2::ZERO,
                        geometry::lerp_vector(last_perp, perp, (b + 1) as f32 / 3.0),
                        1.0,
                    );
                    let quad = quad_points(
                        [
                            pnt_a - a_prp * 5.0,
                            pnt_a + a_prp * 5.0,
                            pnt_b + b_prp * 5.0,
                            pnt_b - b_prp * 5.0,
                        ],
                        camera,
                    );
                    for a in 2..=5 {
                        if dp + a <= 29 {
                            ctx.frames.paint_layer_quad_copy(
                                dp + a,
                                image.as_ref(),
                                quad,
                                LRect {
                                    l: 0,
                                    t: (a - 1) * 10,
                                    r: 5,
                                    b: a * 10,
                                },
                                Ink::BackgroundTransparent,
                                None,
                            );
                        } else {
                            break;
                        }
                    }
                }
            }
            if ctx.rng.random(5) < 4 {
                let quad = quad_points(
                    [
                        pos - last_perp * 7.0,
                        pos + last_perp * 7.0,
                        last_pos + last_perp * 7.0,
                        last_pos - last_perp * 7.0,
                    ],
                    camera,
                );
                draw_fuel_hose(ctx, dp, quad, false, 6.0, pos, camera);
            }
        }
        _ => return false,
    }
    true
}
