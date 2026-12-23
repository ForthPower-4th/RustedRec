use anyhow::Result;

use crate::database::prop_database::{
    CustomLongInfo, LongKind, PropColorTreatment, PropFlags, PropType,
};
use crate::image_util::{ColorRGB, ImageRGB, LRect};
use crate::render::image::Ink;
use std::f32::consts::PI;

use crate::geometry::{
    Vec2, correct_perp, lerp_f32, lerp_vector, look_at_point, move_to_point, quad_around,
    rotate_to_quad, rotate_to_quad_by_dir, sphere_depth, vec_to_rad,
};
use super::model::{PropCtx, PropDrawItem};
use super::standard::bevel;

#[derive(Clone, Copy)]
struct LongGeometry {
    a: Vec2,
    b: Vec2,
    dir: Vec2,
    perp: Vec2,
    dist: f32,
}

pub(super) fn draw(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    match &item.init.type_ {
        PropType::Long {
            kind: LongKind::Normal,
        } => draw_normal(ctx, item),
        PropType::Long {
            kind: LongKind::Custom(info),
        } => draw_custom(ctx, item, info),
        _ => Ok(()),
    }
}

fn draw_normal(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    let Some(pixel) = ctx.level_on_render.load_asset("pxl") else {
        return Ok(());
    };
    let [q0, q1, q2, q3] = item.quad;
    let geom = LongGeometry {
        a: (q0 + q3) / 2.0,
        b: (q1 + q2) / 2.0,
        dir: Vec2::ZERO,
        perp: Vec2::ZERO,
        dist: 0.0,
    };
    let dir = move_to_point(geom.a, geom.b, 1.0);
    let geom = LongGeometry {
        dir,
        perp: correct_perp(dir),
        dist: geom.a.distance(geom.b),
        ..geom
    };

    match item.init.name.as_str() {
        "Cabinet Clamp" => cabinet_clamp(ctx, item, &pixel, &geom),
        "Stretched Pipe" => stretched_pipe(ctx, item, &geom),
        "Stretched Wire" => stretched_wire(ctx, item, &geom),
        "Long Barbed Wire" => long_barbed_wire(ctx, item, &geom),
        "Twisted Thread" => twisted_thread(ctx, item, &geom),
        "Thick Chain" => thick_chain(ctx, item, &geom),
        "Drill Suspender" => drill_suspender(ctx, item, &pixel, &geom),
        "Drill" => drill(ctx, item, &geom),
        "Piston" => piston(ctx, item, &pixel, &geom),
        "Moss Drop" => moss_drop(ctx, item, &geom, None),
        "Moss Drop A" => moss_drop(ctx, item, &geom, Some(true)),
        "Moss Drop B" => moss_drop(ctx, item, &geom, Some(false)),
        "Moss Hang" => moss_hang(ctx, item, &geom, None),
        "Moss Hang A" => moss_hang(ctx, item, &geom, Some(true)),
        "Moss Hang B" => moss_hang(ctx, item, &geom, Some(false)),
        _ => {}
    }
    Ok(())
}

fn draw_custom(
    ctx: &mut PropCtx<'_>,
    item: &PropDrawItem<'_>,
    info: &CustomLongInfo,
) -> Result<()> {
    let Some(image) = ctx.level_on_render.load_prop_asset(item.init) else {
        return Ok(());
    };
    let [q0, q1, q2, q3] = item.quad;
    let a = (q0 + q3) / 2.0;
    let b = (q1 + q2) / 2.0;
    let dir = move_to_point(a, b, 1.0);
    let dist = a.distance(b);
    let lgt = info.segment_length;
    if lgt <= 0.0 {
        return Ok(());
    }
    let segment = &info.segment;
    let px_w = segment.pixel_size.width as f32;
    let px_h = segment.pixel_size.height as f32;
    let steps = crate::geometry::steps(dist, lgt);
    let diff_seg = ((px_h - lgt) + px_w) * 0.5;
    let colored = segment.colored;
    let effect_a = item.init.prop_flags.contains(PropFlags::EFFECT_COLOR_A);
    let effect_b = item.init.prop_flags.contains(PropFlags::EFFECT_COLOR_B);
    if colored {
        ctx.frames.any_decals = true;
    }
    let mut variation = if segment.random_variation {
        (ctx.rng.random(segment.variation_count.max(1) as i32) - 1) as usize
    } else {
        0
    };
    let prl_ang = vec_to_rad(dir);
    let cos_ang = diff_seg * prl_ang.cos();
    let sin_ang = diff_seg * prl_ang.sin();
    let base_dp = item.depth;

    for n in 1..=steps {
        let mut dp = base_dp;
        let pos_prop = a + dir * lgt * n as f32;
        let rounded = Vec2::new(pos_prop.x.round(), pos_prop.y.round());
        let past_qd = rotate_to_quad_by_dir(
            rounded.x - px_w * 0.5 - cos_ang,
            rounded.y - px_h * 0.5 - sin_ang,
            rounded.x + px_w * 0.5 - cos_ang,
            rounded.y + px_h * 0.5 - sin_ang,
            dir,
        );
        for (ps, &repeat) in segment.repeat_l.iter().enumerate() {
            let source = LRect {
                l: px_w as i32 * variation as i32,
                t: 1 + px_h as i32 * ps as i32,
                r: px_w as i32 * (variation as i32 + 1),
                b: 1 + px_h as i32 * (ps as i32 + 1),
            };
            let mask_source = LRect {
                l: source.l + px_w as i32 * segment.variation_count as i32,
                t: source.t,
                r: source.r + px_w as i32 * segment.variation_count as i32,
                b: source.b,
            };
            for _ in 0..repeat {
                if (0..30).contains(&dp) {
                    match item.init.color_treatment {
                        PropColorTreatment::Standard => {
                            ctx.frames.paint_layer_quad_copy(
                                dp,
                                image.as_ref(),
                                past_qd,
                                source,
                                Ink::BackgroundTransparent,
                                None,
                            );
                            if effect_a {
                                ctx.frames.paint_gradient_quad(
                                    true,
                                    dp,
                                    image.as_ref(),
                                    past_qd,
                                    mask_source,
                                );
                            }
                            if effect_b {
                                ctx.frames.paint_gradient_quad(
                                    false,
                                    dp,
                                    image.as_ref(),
                                    past_qd,
                                    mask_source,
                                );
                            }
                        }
                        PropColorTreatment::Bevel { width } => {
                            let (canvas_width, canvas_height) = {
                                let layer = &ctx.frames.layers[dp as usize];
                                (layer.width, layer.height)
                            };
                            let processed = bevel::process(
                                image.as_ref(),
                                source,
                                past_qd,
                                canvas_width,
                                canvas_height,
                                width.unwrap_or(0),
                            );
                            let full = LRect {
                                l: 0,
                                t: 0,
                                r: processed.width as i32,
                                b: processed.height as i32,
                            };
                            ctx.frames.paint_layer(dp, &processed, full, full, None);
                        }
                        PropColorTreatment::Unspecified => {}
                    }
                    if colored && !effect_a && !effect_b {
                        ctx.frames.paint_decal_quad_copy(
                            dp,
                            image.as_ref(),
                            past_qd,
                            mask_source,
                            Ink::BackgroundTransparent,
                            None,
                        );
                    }
                }
                dp += 1;
                if dp > 29 {
                    break;
                }
            }
            if dp > 29 {
                break;
            }
        }
        if segment.random_variation {
            variation = (ctx.rng.random(segment.variation_count.max(1) as i32) - 1) as usize;
        } else {
            variation += 1;
            if variation >= segment.variation_count.max(1) {
                variation = 0;
            }
        }
    }
    Ok(())
}

fn draw_pixel(
    ctx: &mut PropCtx<'_>,
    pixel: &ImageRGB,
    depth: i32,
    quad: [Vec2; 4],
    color: ColorRGB,
) {
    ctx.frames.paint_layer_quad_copy(
        depth,
        pixel,
        quad,
        LRect {
            l: 0,
            t: 0,
            r: 1,
            b: 1,
        },
        Ink::Copy,
        Some(color),
    );
}

fn paint_image(
    ctx: &mut PropCtx<'_>,
    depth: i32,
    image: &ImageRGB,
    quad: [Vec2; 4],
    source: LRect,
    color: Option<ColorRGB>,
) {
    ctx.frames
        .paint_layer_quad(depth, image, quad, source, color);
}

#[allow(clippy::too_many_arguments)]
fn paint_image_axis(
    ctx: &mut PropCtx<'_>,
    depth: i32,
    image: &ImageRGB,
    center: Vec2,
    half_width: i32,
    half_height: i32,
    source: LRect,
    color: Option<ColorRGB>,
) {
    ctx.frames.paint_layer(
        depth,
        image,
        source,
        LRect::around(
            center,
            Vec2::new(half_width as f32, half_height as f32),
        ),
        color,
    );
}

fn cabinet_clamp(
    ctx: &mut PropCtx<'_>,
    item: &PropDrawItem<'_>,
    pixel: &ImageRGB,
    geom: &LongGeometry,
) {
    let Some(mem) = ctx.level_on_render.load_asset("clampSegmentGraf") else {
        return;
    };
    let Some(bolt) = ctx.level_on_render.load_asset("clampBoltGraf") else {
        return;
    };
    let width = mem.width as f32;
    let height = mem.height as f32;
    let total_segments = ((geom.dist / height) - 0.5).round() as i32;
    let buffer = geom.dist - total_segments as f32 * height;
    let green = ColorRGB::new(0, 255, 0);
    draw_pixel(
        ctx,
        pixel,
        item.depth,
        [
            geom.a - geom.perp * width * 0.5 + geom.dir * buffer * 0.5,
            geom.a + geom.perp * width * 0.5 + geom.dir * buffer * 0.5,
            geom.a + geom.perp * width * 0.5,
            geom.a - geom.perp * width * 0.5,
        ],
        green,
    );
    draw_pixel(
        ctx,
        pixel,
        item.depth,
        [
            geom.b - geom.perp * width * 0.5 - geom.dir * buffer * 0.5,
            geom.b + geom.perp * width * 0.5 - geom.dir * buffer * 0.5,
            geom.b + geom.perp * width * 0.5,
            geom.b - geom.perp * width * 0.5,
        ],
        green,
    );
    let mut d = buffer * 0.5;
    for _ in 1..=total_segments {
        let point = geom.a + geom.dir * d;
        paint_image(
            ctx,
            item.depth,
            mem.as_ref(),
            [
                point - geom.perp * width * 0.5 + geom.dir * height,
                point + geom.perp * width * 0.5 + geom.dir * height,
                point + geom.perp * width * 0.5,
                point - geom.perp * width * 0.5,
            ],
            mem.rect(),
            Some(green),
        );
        d += height;
    }
    paint_image_axis(
        ctx,
        item.depth,
        bolt.as_ref(),
        geom.a,
        9,
        9,
        bolt.rect(),
        None,
    );
    paint_image_axis(
        ctx,
        item.depth,
        bolt.as_ref(),
        geom.b,
        9,
        9,
        bolt.rect(),
        None,
    );
}

fn stretched_pipe(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>, geom: &LongGeometry) {
    let Some(image) = ctx.level_on_render.load_asset("stretchedPipeGraf") else {
        return;
    };
    let count = crate::geometry::steps(geom.dist, 20.0);
    let degrees = look_at_point(geom.a, geom.b);
    let offset = ctx.rng.random(100) as f32 * 0.01;
    for q in 1..=count {
        let pos = geom.a + geom.dir * 20.0 * (q as f32 - offset);
        let quad = quad_around(pos, Vec2::new(10.0, 11.0), degrees);
        paint_image(
            ctx,
            item.depth,
            image.as_ref(),
            quad,
            LRect {
                l: 0,
                t: 0,
                r: 20,
                b: 22,
            },
            None,
        );
    }
}

fn stretched_wire(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>, geom: &LongGeometry) {
    let Some(image) = ctx.level_on_render.load_asset("stretchedWireGraf") else {
        return;
    };
    let count = crate::geometry::steps(geom.dist, 2.0);
    let degrees = look_at_point(geom.a, geom.b);
    let offset = ctx.rng.random(100) as f32 * 0.01;
    for q in 1..=count {
        let pos = geom.a + geom.dir * 2.0 * (q as f32 - offset);
        let quad = quad_around(pos, Vec2::new(1.0, 2.0), degrees);
        paint_image(
            ctx,
            item.depth,
            image.as_ref(),
            quad,
            LRect {
                l: 0,
                t: 0,
                r: 2,
                b: 4,
            },
            None,
        );
    }
}

fn long_barbed_wire(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>, geom: &LongGeometry) {
    let Some(image) = ctx.level_on_render.load_asset("barbedWireGraf") else {
        return;
    };
    let count = crate::geometry::steps(geom.dist, 20.0);
    let degrees = look_at_point(geom.a, geom.b);
    let offset = ctx.rng.random(100) as f32 * 0.01;
    for q in 1..=count {
        let pos = geom.a + geom.dir * 20.0 * (q as f32 - offset);
        let quad = quad_around(pos, Vec2::new(2.5, 10.0), degrees);
        paint_image(
            ctx,
            item.depth,
            image.as_ref(),
            quad,
            LRect {
                l: 0,
                t: 0,
                r: 5,
                b: 20,
            },
            None,
        );
    }
}

fn twisted_thread(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>, geom: &LongGeometry) {
    let Some(image) = ctx.level_on_render.load_asset("twistedThreadGraf") else {
        return;
    };
    let count = crate::geometry::steps(geom.dist, 8.0);
    let degrees = look_at_point(geom.a, geom.b);
    let offset = ctx.rng.random(100) as f32 * 0.01;
    for q in 1..=count {
        let pos = geom.a + geom.dir * 8.0 * (q as f32 - offset);
        let quad = quad_around(pos, Vec2::new(4.0, 4.0), degrees);
        paint_image(
            ctx,
            item.depth,
            image.as_ref(),
            quad,
            LRect {
                l: 0,
                t: 0,
                r: 8,
                b: 8,
            },
            None,
        );
    }
}

fn thick_chain(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>, geom: &LongGeometry) {
    let Some(image) = ctx.level_on_render.load_asset("bigChainSegment") else {
        return;
    };
    let count = crate::geometry::steps(geom.dist, 12.0);
    let mut orientation = ctx.rng.random(2) - 1;
    let degrees = look_at_point(geom.a, geom.b);
    let offset = ctx.rng.random(100) as f32 * 0.01;
    for q in 1..=count {
        let pos = geom.a + geom.dir * 12.0 * (q as f32 - offset);
        let (half_width, source) = if orientation != 0 {
            orientation = 0;
            (
                6.0,
                LRect {
                    l: 0,
                    t: 0,
                    r: 12,
                    b: 20,
                },
            )
        } else {
            orientation = 1;
            (
                2.0,
                LRect {
                    l: 13,
                    t: 0,
                    r: 16,
                    b: 20,
                },
            )
        };
        let quad = quad_around(pos, Vec2::new(half_width, 10.0), degrees);
        paint_image(
            ctx,
            item.depth,
            image.as_ref(),
            quad,
            source,
            Some(ColorRGB::new(255, 0, 5)),
        );
    }
}

fn drill_suspender(
    ctx: &mut PropCtx<'_>,
    item: &PropDrawItem<'_>,
    pixel: &ImageRGB,
    geom: &LongGeometry,
) {
    let Some(clamp) = ctx.level_on_render.load_asset("DrillSuspenderClamp") else {
        return;
    };
    let Some(bolt) = ctx.level_on_render.load_asset("DrillSuspenderBolt") else {
        return;
    };
    let green = ColorRGB::new(0, 255, 0);
    let third = geom.dist / 4.0;
    for q in 1..=2 {
        let (ps, dr) = if q == 1 {
            (geom.a, geom.dir)
        } else {
            (geom.b, -geom.dir)
        };
        draw_pixel(
            ctx,
            pixel,
            item.depth + 3,
            [
                ps - geom.perp,
                ps + geom.perp,
                ps + dr * third + geom.perp,
                ps + dr * third - geom.perp,
            ],
            green,
        );
        draw_pixel(
            ctx,
            pixel,
            item.depth + 3,
            [
                ps - geom.perp * 2.0,
                ps + geom.perp * 2.0,
                ps + dr * 10.0 + geom.perp * 2.0,
                ps + dr * 10.0 - geom.perp * 2.0,
            ],
            green,
        );
        let rod_width = 18.0;
        draw_pixel(
            ctx,
            pixel,
            item.depth + 3,
            [
                ps + dr * third - geom.perp * rod_width,
                ps + dr * third + geom.perp * rod_width,
                ps + dr * (third - 2.5) + geom.perp * rod_width,
                ps + dr * (third - 2.5) - geom.perp * rod_width,
            ],
            green,
        );
        let clamp_quad = [
            ps + dr * third - geom.perp * 3.0,
            ps + dr * third + geom.perp * 3.0,
            ps + dr * third - geom.perp * 3.0 - dr * 28.0,
            ps + dr * third + geom.perp * 3.0 - dr * 28.0,
        ]
        .map(|p| p + dr * 2.0);
        for e in 0..=2 {
            let source = LRect {
                l: 0,
                t: if e == 0 { 0 } else { 28 },
                r: 6,
                b: if e == 0 { 28 } else { 56 },
            };
            paint_image(
                ctx,
                item.depth + 2 + e,
                clamp.as_ref(),
                clamp_quad,
                source,
                None,
            );
        }
        paint_image_axis(
            ctx,
            item.depth + 2,
            bolt.as_ref(),
            ps,
            3,
            3,
            LRect {
                l: 0,
                t: 0,
                r: 6,
                b: 6,
            },
            None,
        );
        for e in 3..=4 {
            paint_image_axis(
                ctx,
                item.depth + e,
                bolt.as_ref(),
                ps,
                4,
                4,
                LRect {
                    l: 0,
                    t: 6,
                    r: 8,
                    b: 14,
                },
                None,
            );
        }
    }
    for q in 1..=2 {
        let perp_offset = if q == 2 { 10.0 } else { -10.0 };
        let rod_width = 0.65;
        draw_pixel(
            ctx,
            pixel,
            item.depth + 3,
            [
                geom.a + geom.dir * third - geom.perp * (-rod_width + perp_offset),
                geom.a + geom.dir * third - geom.perp * (rod_width + perp_offset),
                geom.b - geom.dir * third - geom.perp * (rod_width + perp_offset),
                geom.b - geom.dir * third - geom.perp * (-rod_width + perp_offset),
            ],
            green,
        );
        for e in 1..=2 {
            let pos = if e == 2 {
                geom.b - geom.dir * third - geom.perp * perp_offset
            } else {
                geom.a + geom.dir * third - geom.perp * perp_offset
            };
            for d in 0..=5 {
                let size = 3.0 + 7.0 * (d as f32 / 5.0 * PI).sin();
                draw_pixel(
                    ctx,
                    pixel,
                    item.depth + d,
                    [
                        pos + geom.dir * size - geom.perp,
                        pos + geom.dir * size + geom.perp,
                        pos - geom.dir * size + geom.perp,
                        pos - geom.dir * size - geom.perp,
                    ],
                    green,
                );
            }
        }
    }
}

fn drill(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>, geom: &LongGeometry) {
    let Some(image) = ctx.level_on_render.load_asset("DrillGraf") else {
        return;
    };
    let count = crate::geometry::steps(geom.dist, 20.0);
    let degrees = look_at_point(geom.a, geom.b);
    let offset = ctx.rng.random(100) as f32 * 0.01;
    for q in 1..=count {
        let pos = geom.a + geom.dir * 20.0 * (q as f32 - offset);
        let quad = quad_around(pos, Vec2::new(10.0, 10.0), degrees);
        for e in 0..=9 {
            paint_image(
                ctx,
                item.depth + e,
                image.as_ref(),
                quad,
                LRect {
                    l: 0,
                    t: e * 20,
                    r: 20,
                    b: (e + 1) * 20,
                },
                None,
            );
        }
    }
}

fn piston(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>, pixel: &ImageRGB, geom: &LongGeometry) {
    let Some(head) = ctx.level_on_render.load_asset("pistonHead") else {
        return;
    };
    let green = ColorRGB::new(0, 255, 0);
    let blue = ColorRGB::new(0, 0, 255);
    for d in 0..=2 {
        let width = 3.0 + d as f32;
        draw_pixel(
            ctx,
            pixel,
            item.depth + d + 1,
            [
                geom.a - geom.perp * width,
                geom.a + geom.perp * width,
                geom.b + geom.perp * width,
                geom.b - geom.perp * width,
            ],
            green,
        );
        paint_image_axis(
            ctx,
            item.depth + d + 1,
            head.as_ref(),
            geom.a,
            5,
            5,
            head.rect(),
            None,
        );
    }
    draw_pixel(
        ctx,
        pixel,
        item.depth + 1,
        [
            geom.a + geom.dir - geom.perp,
            geom.a + geom.dir + geom.perp,
            geom.b - geom.dir + geom.perp,
            geom.b - geom.dir - geom.perp,
        ]
        .map(|p| p - Vec2::new(1.0, 1.0)),
        blue,
    );
    let a2 = if geom.dist > 200.0 {
        geom.b + move_to_point(geom.b, geom.a, 200.0)
    } else {
        geom.a
    };
    for d in 0..=4 {
        let mut width = 5.0 + d as f32 + if d > 0 { 1.0 } else { 0.0 };
        draw_pixel(
            ctx,
            pixel,
            item.depth + d,
            [
                a2 - geom.perp * width,
                a2 + geom.perp * width,
                geom.b + geom.perp * width,
                geom.b - geom.perp * width,
            ],
            green,
        );
        if d == 0 {
            width = 3.0;
            draw_pixel(
                ctx,
                pixel,
                item.depth,
                [
                    a2 + geom.dir * 2.0 - geom.perp * width,
                    a2 + geom.dir * 2.0 + geom.perp * width,
                    geom.b - geom.dir * 2.0 + geom.perp * width,
                    geom.b - geom.dir * 2.0 - geom.perp * width,
                ]
                .map(|p| p - Vec2::new(2.0, 2.0)),
                blue,
            );
        }
        draw_pixel(
            ctx,
            pixel,
            item.depth + d,
            [
                a2 - geom.perp * width,
                a2 + geom.perp * width,
                a2 + geom.dir * 2.0 + geom.perp * width,
                a2 + geom.dir * 2.0 - geom.perp * width,
            ],
            ColorRGB::RED,
        );
    }
}

fn layer_is_filled(ctx: &PropCtx<'_>, depth: i32, point: Vec2) -> bool {
    let Some(layer) = ctx.frames.layers.get(depth.clamp(0, 29) as usize) else {
        return false;
    };
    let x = point.x.round() as i32;
    let y = point.y.round() as i32;
    if x < 0 || y < 0 || x >= layer.width as i32 || y >= layer.height as i32 {
        return false;
    }
    layer.data[y as usize * layer.width + x as usize] != ColorRGB::WHITE
}

#[allow(clippy::too_many_arguments)]
fn paint_moss(
    ctx: &mut PropCtx<'_>,
    image: &ImageRGB,
    gradient: Option<&ImageRGB>,
    effect: Option<bool>,
    depth: i32,
    quad: [Vec2; 4],
    source: LRect,
    color: ColorRGB,
    intensity: f32,
) {
    paint_image(ctx, depth, image, quad, source, Some(color));
    if let (Some(is_a), Some(gradient)) = (effect, gradient) {
        ctx.frames
            .paint_effect_color_quad(is_a, depth, gradient, quad, source, 0.5, intensity);
    }
}

fn moss_drop(
    ctx: &mut PropCtx<'_>,
    item: &PropDrawItem<'_>,
    geom: &LongGeometry,
    effect: Option<bool>,
) {
    let Some(image) = ctx.level_on_render.load_asset("MossDropGraf") else {
        return;
    };
    let gradient = ctx.level_on_render.load_asset("MossDropGrad");
    let dist = geom.dist / 8.0;
    let moss_width = dist.clamp(20.0, 30.0);
    let mut depth_offset = 0i32;
    let mut points: Vec<(Vec2, i32)> = Vec::new();
    for t in 1..=dist.round() as i32 {
        let percent = t as f32 / dist;
        let qd = lerp_vector(geom.b, geom.a, percent);
        let depth_range = item.depth.clamp(0, 29);
        points.push((qd, (depth_range - depth_offset).clamp(0, 29)));
        loop {
            if (depth_range - depth_offset).clamp(0, 29) == 0 {
                break;
            }
            if layer_is_filled(ctx, depth_range - (depth_offset + 1), qd) {
                points.push((qd, depth_range - depth_offset));
                depth_offset += 1;
            } else {
                break;
            }
        }
    }
    let count = points.len();
    for (t_index, (point, depth)) in points.iter().enumerate() {
        let t = t_index + 1;
        for i in 0..=2 {
            let percent = t as f32 / count as f32;
            let intensity = match i {
                0 => lerp_f32(1.0, 0.1, percent),
                1 => lerp_f32(0.8, 0.1, percent),
                _ => lerp_f32(0.6, 0.1, percent),
            };
            let width_lerp = Vec2::new(
                sphere_depth(lerp_f32(moss_width, 30.0, percent), i as f32 + 10.0),
                sphere_depth(lerp_f32(moss_width, 30.0, percent), i as f32 + 10.0),
            );
            let moss_size = if percent < 0.1 && i == 2 {
                2.0
            } else if percent > 0.9 {
                4.0
            } else {
                (lerp_f32(1.0, 3.0, percent) + i as f32).clamp(1.0, 3.0)
            };
            let sprite_height = moss_size.round() as i32 * 50;
            let moss_var = ctx.rng.random(6) * 30;
            let source = LRect {
                l: moss_var - 30,
                t: sprite_height - 50,
                r: moss_var,
                b: sprite_height,
            };
            let qd2 = rotate_to_quad(
                point.x - width_lerp.x,
                point.y - width_lerp.y,
                point.x + width_lerp.x,
                point.y + width_lerp.y,
                ctx.rng.random(360) as f32,
            );
            let can_render = !((percent > 0.75 && i == 2) || (percent > 0.9 && i != 0));
            if can_render {
                let depth = (*depth - i).clamp(0, 29);
                let color = match effect {
                    Some(true) => ColorRGB::new(255, 0, 255),
                    Some(false) => ColorRGB::new(0, 255, 255),
                    None => ColorRGB::new(0, 255, 0),
                };
                paint_moss(
                    ctx,
                    image.as_ref(),
                    gradient.as_deref(),
                    effect,
                    depth,
                    qd2,
                    source,
                    color,
                    intensity,
                );
            }
        }
    }
}

fn moss_hang(
    ctx: &mut PropCtx<'_>,
    item: &PropDrawItem<'_>,
    geom: &LongGeometry,
    effect: Option<bool>,
) {
    let Some(image) = ctx.level_on_render.load_asset("MossDropGraf") else {
        return;
    };
    let gradient = ctx.level_on_render.load_asset("MossDropGrad");
    let dist = geom.dist / 20.0;
    let mut depth_offset = 0i32;
    let mut moss_length = lerp_f32(60.0, 120.0, ctx.rng.random(100) as f32 / 100.0);
    let mut points: Vec<Vec<(Vec2, i32)>> = Vec::new();
    for t in 1..=dist.round() as i32 {
        let percent = t as f32 / dist;
        let qd = lerp_vector(geom.b, geom.a, percent);
        moss_length += lerp_f32(-dist, dist, ctx.rng.random(100) as f32 / 100.0);
        moss_length = moss_length.clamp(10.0, dist * 5.0);
        let mut points2 = Vec::new();
        let depth_range = item.depth.clamp(0, 29);
        for t2 in 1..=(moss_length.round() as i32 / 2) {
            let percent2 = t2 as f32 / (moss_length / 2.0);
            let qd2 = lerp_vector(qd, Vec2::new(qd.x, qd.y + moss_length), percent2);
            points2.push((qd2, depth_range - depth_offset));
            loop {
                if (depth_range - depth_offset).clamp(0, 29) == 0 {
                    if !layer_is_filled(ctx, depth_range - depth_offset, qd2) {
                        depth_offset -= 3;
                    }
                    break;
                }
                if layer_is_filled(ctx, depth_range - (depth_offset + 1), qd2) {
                    points2.push((qd2, depth_range - depth_offset));
                    depth_offset += 1;
                } else {
                    break;
                }
            }
        }
        points.push(points2);
    }
    let total_points = points.len();
    let total_line = lerp_f32(0.3, 0.7, ctx.rng.random(100) as f32 / 100.0);
    let (effect_letter, color) = match effect {
        Some(true) => (Some(true), ColorRGB::new(255, 0, 255)),
        Some(false) => (Some(false), ColorRGB::new(0, 255, 255)),
        None => (None, ColorRGB::new(0, 255, 0)),
    };
    let mut total_t = 1;
    for points2 in &points {
        for (t2_index, (point, depth)) in points2.iter().enumerate() {
            let t2 = t2_index + 1;
            if t2 % 2 != 0 {
                continue;
            }
            let percent = t2 as f32 / points2.len() as f32;
            let total_percent = total_t as f32 / total_points as f32;
            let total_lerp = if total_percent < total_line {
                lerp_f32(0.0, 1.0, total_percent / total_line)
            } else {
                lerp_f32(1.0, 0.0, (total_percent - total_line) / total_line)
            };
            let intensity = lerp_f32(total_lerp.clamp(0.0, 1.0), 0.2, percent);
            let first_size = (lerp_f32(1.0, 2.0, total_lerp).round() as i32) * 50;
            let moss_var = ctx.rng.random(6) * 30;
            let source = LRect {
                l: moss_var - 30,
                t: first_size - 50,
                r: moss_var,
                b: first_size,
            };
            let qd_offset = lerp_f32(-30.0, 30.0, ctx.rng.random(100) as f32 / 100.0);
            let quad = rotate_to_quad(
                point.x - 15.0,
                point.y - 30.0,
                point.x + 15.0,
                point.y + 30.0,
                ctx.rng.random(360) as f32,
            );
            let target_depth = (*depth).clamp(0, 29);
            paint_moss(
                ctx,
                image.as_ref(),
                gradient.as_deref(),
                effect_letter,
                target_depth,
                quad,
                source,
                color,
                intensity,
            );
            if percent < 0.75 {
                let size = (lerp_f32(2.0, 3.0, total_lerp).round() as i32) * 50;
                let moss_var = ctx.rng.random(6) * 30;
                let source = LRect {
                    l: moss_var - 30,
                    t: size - 50,
                    r: moss_var,
                    b: size,
                };
                paint_moss(
                    ctx,
                    image.as_ref(),
                    gradient.as_deref(),
                    effect_letter,
                    (target_depth - 1).clamp(0, 29),
                    quad,
                    source,
                    color,
                    intensity,
                );
            }
            if percent < 0.6 {
                let size = (lerp_f32(2.0, 4.0, total_lerp).round() as i32) * 50;
                let moss_var = ctx.rng.random(6) * 30;
                let source = LRect {
                    l: moss_var - 30,
                    t: size - 50,
                    r: moss_var,
                    b: size,
                };
                let quad = quad.map(|p| Vec2::new(p.x + qd_offset, p.y));
                paint_moss(
                    ctx,
                    image.as_ref(),
                    gradient.as_deref(),
                    effect_letter,
                    (target_depth - 2).clamp(0, 29),
                    quad,
                    source,
                    color,
                    intensity,
                );
            }
        }
        total_t += 1;
    }
}
