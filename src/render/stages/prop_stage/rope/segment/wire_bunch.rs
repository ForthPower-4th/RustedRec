use crate::image_util::LRect;
use crate::render::image::Ink;
use crate::geometry;
use crate::render::stages::prop_stage::model::{PropCtx, WireBunchSav};
use crate::geometry::Vec2;

use super::{clamp_layer_index, quad_points};

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    ctx: &mut PropCtx<'_>,
    name: &str,
    dp: i32,
    num: usize,
    count: usize,
    pos: Vec2,
    dir: Vec2,
    perp: Vec2,
    last_pos: Vec2,
    last_dir: Vec2,
    last_perp: Vec2,
    camera: Vec2,
) -> bool {
    if !matches!(name, "wire bunch" | "wire bunch 2") {
        return false;
    }
    draw_wire_bunch(
        ctx, name, dp, num, count, pos, dir, perp, last_pos, last_dir, last_perp, camera,
    );
    true
}

fn make_possible_positions() -> Vec<Vec2> {
    (1..=10)
        .map(|i| Vec2::from_clockwise_degrees(i as f32 / 10.0 * 360.0))
        .chain((1..=6).map(|i| Vec2::from_clockwise_degrees(i as f32 / 6.0 * 360.0) * 0.75))
        .chain((1..=3).map(|i| Vec2::from_clockwise_degrees(i as f32 / 3.0 * 360.0) * 0.5))
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn draw_wire_bunch(
    ctx: &mut PropCtx<'_>,
    name: &str,
    dp: i32,
    num: usize,
    count: usize,
    pos: Vec2,
    dir: Vec2,
    perp: Vec2,
    last_pos: Vec2,
    last_dir: Vec2,
    last_perp: Vec2,
    camera: Vec2,
) {
    if !(num.is_multiple_of(2) || num == count) {
        return;
    }
    let mut state = ctx.rope_state.wire_bunch_sav.take().unwrap_or_else(|| {
        let mut directions = Vec::with_capacity(19);
        for _ in 0..19 {
            directions.push(Vec2::from_clockwise_degrees(ctx.rng.random(360) as f32));
        }
        WireBunchSav {
            last_pos,
            last_dir,
            directions,
        }
    });
    let mut possible = make_possible_positions();
    let use_last_pos = state.last_pos;
    let use_last_dir = state.last_dir;
    let use_last_perp = geometry::give_dir_for_90_degr_to_line(-use_last_dir, use_last_dir);
    for i in 0..19 {
        let a_point = state.directions[i];
        let index = (ctx.rng.random(possible.len() as i32) - 1) as usize;
        let b_point = possible.remove(index);
        let a_pos = use_last_pos + use_last_perp * a_point.x * 18.0;
        let a_dp = (dp as f32 + 2.5 + a_point.y * 2.5).round() as i32 + 1;
        let b_pos = pos + perp * b_point.x * 18.0;
        let b_dp = (dp as f32 + 2.5 + b_point.y * 2.5).round() as i32 + 1;
        let a_handle = a_pos
            + use_last_dir
                * geometry::lerp_f32(
                    a_pos.distance(b_pos) / 2.0,
                    (40 + ctx.rng.random(40)) as f32,
                    0.5,
                );
        let b_handle = b_pos
            - dir
                * geometry::lerp_f32(
                    a_pos.distance(b_pos) / 2.0,
                    (40 + ctx.rng.random(40)) as f32,
                    0.5,
                );
        let c2 = geometry::lerp_vector(a_point, b_point, 0.5);
        let c_pos = last_pos + last_perp * c2.x * 18.0;
        let a_handle = geometry::lerp_vector(a_handle, c_pos, 0.5);
        let b_handle = geometry::lerp_vector(b_handle, c_pos, 0.5);
        let mut b_pos = b_pos;
        let mut a_pos = a_pos;
        let mut a_handle = a_handle;
        let mut b_handle = b_handle;
        if ctx.rng.random(35) == 1 {
            b_pos = a_pos
                + use_last_dir * 60.0
                + Vec2::from_clockwise_degrees(ctx.rng.random(360) as f32)
                    * ctx.rng.random(60) as f32;
            b_handle = geometry::lerp_vector(
                b_handle,
                b_pos
                    + Vec2::from_clockwise_degrees(ctx.rng.random(360) as f32)
                        * ctx.rng.random(30) as f32,
                0.5,
            );
        } else if ctx.rng.random(35) == 1 {
            a_pos = b_pos - dir * 60.0
                + Vec2::from_clockwise_degrees(ctx.rng.random(360) as f32)
                    * ctx.rng.random(60) as f32;
            a_handle = geometry::lerp_vector(
                a_handle,
                a_pos
                    + Vec2::from_clockwise_degrees(ctx.rng.random(360) as f32)
                        * ctx.rng.random(30) as f32,
                0.5,
            );
        }
        draw_bezier_wire(
            ctx, last_dir, a_pos, a_handle, b_pos, b_handle, a_dp, b_dp, camera,
        );
        state.directions[i] = b_point;
    }
    state.last_pos = pos;
    state.last_dir = dir;

    if let Some(image) = ctx.level_on_render.load_asset(if name == "wire bunch" {
        "wireBunchGraf"
    } else {
        "wireBunchGraf2"
    }) {
        let quad = quad_points(
            [
                pos - dir * 3.5 - perp * 20.0,
                pos - dir * 3.5 + perp * 20.0,
                pos + dir * 3.5 + perp * 20.0,
                pos + dir * 3.5 - perp * 20.0,
            ],
            camera,
        );
        let min_clamp = if dp >= 6 { 6 } else { 0 };
        for a2 in 0..=10 {
            let a = 10 - a2;
            let depth = clamp_layer_index(dp + a - 1, 29).max(min_clamp);
            let source = if name == "wire bunch" {
                LRect {
                    l: 0,
                    t: 1 + a * 7,
                    r: 42,
                    b: 1 + (a + 1) * 7,
                }
            } else {
                LRect {
                    l: 0,
                    t: a * 7,
                    r: 42,
                    b: (a + 1) * 7,
                }
            };
            ctx.frames.paint_layer_quad_copy(
                depth,
                image.as_ref(),
                quad,
                source,
                Ink::BackgroundTransparent,
                None,
            );
        }
    }
    if num != count {
        ctx.rope_state.wire_bunch_sav = Some(state);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_bezier_wire(
    ctx: &mut PropCtx<'_>,
    start_dir: Vec2,
    a: Vec2,
    a_handle: Vec2,
    b: Vec2,
    b_handle: Vec2,
    a_dp: i32,
    b_dp: i32,
    camera: Vec2,
) {
    let repeats = (a.distance(b) / 5.0).round() as i32;
    if repeats <= 0 {
        return;
    }
    let mut last_dir = start_dir;
    let mut last_pos = a - start_dir;
    let mut last_perp = geometry::give_dir_for_90_degr_to_line(last_pos, a);
    let Some(image) = ctx.level_on_render.load_asset("thickWireGraf") else {
        return;
    };
    for i in 1..=repeats {
        let f = i as f32 / repeats as f32;
        let pos = geometry::bezier(a, a_handle, b, b_handle, f);
        let dir = geometry::move_to_point(last_pos, pos, 1.0);
        let perp = geometry::give_dir_for_90_degr_to_line(last_pos, pos);
        let quad = quad_points(
            [
                pos - perp * 2.0 + dir,
                pos + perp * 2.0 + dir,
                last_pos + last_perp * 2.0 - last_dir,
                last_pos - last_perp * 2.0 - last_dir,
            ],
            camera,
        );
        let my_dp = geometry::lerp_f32(a_dp as f32, b_dp as f32, f).round() as i32;
        for i2 in 1..=3 {
            if my_dp + i2 <= 30 {
                ctx.frames.paint_layer_quad_copy(
                    my_dp + i2 - 1,
                    image.as_ref(),
                    quad,
                    LRect {
                        l: 0,
                        t: (i2 - 1) * 4,
                        r: 4,
                        b: i2 * 4,
                    },
                    Ink::BackgroundTransparent,
                    None,
                );
            } else {
                break;
            }
        }
        last_pos = pos;
        last_dir = dir;
        last_perp = perp;
    }
}
