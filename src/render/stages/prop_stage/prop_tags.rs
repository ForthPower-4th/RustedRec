use crate::image_util::{ColorRGB, ImageRGB, LRect};
use crate::geometry::Vec2;
use crate::geometry::quad_center;
use super::structs::{PropCtx, PropDrawItem};

#[derive(Clone, Copy, PartialEq, Eq)]
enum CircularSignKind {
    A,
    B,
    Off,
}

pub(super) fn draw(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) {
    for tag in item.init.tags.iter() {
        match tag.as_str() {
            "Circular Sign" => circular_sign(ctx, item, CircularSignKind::A),
            "Circular Sign B" => circular_sign(ctx, item, CircularSignKind::B),
            "Circular Sign Off" => circular_sign(ctx, item, CircularSignKind::Off),
            "Larger Sign" => larger_sign(ctx, item, false),
            "Larger Sign B" => larger_sign(ctx, item, true),
            _ => {}
        }
    }
}

fn circular_sign(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>, kind: CircularSignKind) {
    let Some(signs) = ctx.level_on_render.load_member("circularSigns") else {
        return;
    };
    let rnd = ctx.rng.random(14);
    let (mask_source, base_source) = (
        LRect {
            l: (rnd - 1) * 120,
            t: 1 + 240,
            r: rnd * 120,
            b: 1 + 240 + 120,
        },
        LRect {
            l: (rnd - 1) * 120,
            t: 1 + 120,
            r: rnd * 120,
            b: 1 + 240,
        },
    );
    let full = LRect {
        l: 0,
        t: 0,
        r: 120,
        b: 120,
    };
    let mut mask = ImageRGB::filled(120, 120, ColorRGB::WHITE);
    mask.paint(signs.as_ref(), mask_source, full, Some(ColorRGB::BLACK));

    let center = quad_center(item.quad);
    let destination = |offset: Vec2| LRect {
        l: center.x.round() as i32 - 60 + offset.x as i32,
        t: center.y.round() as i32 - 60 + offset.y as i32,
        r: center.x.round() as i32 + 60 + offset.x as i32,
        b: center.y.round() as i32 + 60 + offset.y as i32,
    };
    let outline = [
        (Vec2::new(-1.0, -1.0), ColorRGB::new(0, 0, 255)),
        (Vec2::new(0.0, -1.0), ColorRGB::new(0, 0, 255)),
        (Vec2::new(-1.0, 0.0), ColorRGB::new(0, 0, 255)),
        (Vec2::new(-2.0, -2.0), ColorRGB::new(0, 0, 255)),
        (Vec2::new(1.0, 1.0), ColorRGB::RED),
        (Vec2::new(0.0, 1.0), ColorRGB::RED),
        (Vec2::new(1.0, 0.0), ColorRGB::RED),
        (Vec2::new(2.0, 2.0), ColorRGB::RED),
        (Vec2::ZERO, ColorRGB::new(0, 255, 0)),
    ];
    for (offset, color) in outline {
        ctx.frames
            .paint_layer(item.depth, &mask, full, destination(offset), Some(color));
    }

    ctx.frames.paint_layer(
        item.depth,
        signs.as_ref(),
        base_source,
        destination(Vec2::ZERO),
        Some(ColorRGB::new(0, 255, 0)),
    );
    let second = match kind {
        CircularSignKind::A => ColorRGB::new(255, 0, 255),
        CircularSignKind::B => ColorRGB::new(0, 255, 255),
        CircularSignKind::Off => ColorRGB::RED,
    };
    ctx.frames.paint_layer(
        item.depth,
        signs.as_ref(),
        LRect {
            l: (rnd - 1) * 120,
            t: 1,
            r: rnd * 120,
            b: 1 + 120,
        },
        destination(Vec2::ZERO),
        Some(second),
    );

    let Some(gradient) = ctx.level_on_render.load_member("circleSignGrad") else {
        return;
    };
    let gradient_source = LRect {
        l: 0,
        t: 1,
        r: 120,
        b: 1 + 120,
    };
    let gradient_quad = destination(Vec2::ZERO).quad();
    match kind {
        CircularSignKind::A => ctx.frames.paint_effect_color_quad(
            true,
            item.depth,
            gradient.as_ref(),
            gradient_quad,
            gradient_source,
            0.5,
            1.0,
        ),
        CircularSignKind::B => ctx.frames.paint_effect_color_quad(
            false,
            item.depth,
            gradient.as_ref(),
            gradient_quad,
            gradient_source,
            0.5,
            1.0,
        ),
        CircularSignKind::Off => {}
    }
}

fn larger_sign(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>, is_b: bool) {
    let Some(signs) = ctx.level_on_render.load_member("largerSigns") else {
        return;
    };
    let rnd = ctx.rng.random(14);
    let mut mask = ImageRGB::filled(86, 106, ColorRGB::WHITE);
    mask.paint(
        signs.as_ref(),
        LRect {
            l: (rnd - 1) * 80,
            t: 0,
            r: rnd * 80,
            b: 100,
        },
        LRect {
            l: 3,
            t: 3,
            r: 83,
            b: 103,
        },
        Some(ColorRGB::BLACK),
    );

    let center = quad_center(item.quad);
    let destination = |offset: Vec2| LRect {
        l: center.x.round() as i32 - 43 + offset.x as i32,
        t: center.y.round() as i32 - 53 + offset.y as i32,
        r: center.x.round() as i32 + 43 + offset.x as i32,
        b: center.y.round() as i32 + 53 + offset.y as i32,
    };
    let outline = [
        (Vec2::new(-4.0, -4.0), ColorRGB::new(0, 0, 255)),
        (Vec2::new(-3.0, -3.0), ColorRGB::new(0, 0, 255)),
        (Vec2::new(3.0, 3.0), ColorRGB::RED),
        (Vec2::new(4.0, 4.0), ColorRGB::RED),
        (Vec2::new(-2.0, -2.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(-1.0, -1.0), ColorRGB::new(0, 255, 0)),
        (Vec2::ZERO, ColorRGB::new(0, 255, 0)),
        (Vec2::new(1.0, 1.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(2.0, 2.0), ColorRGB::new(0, 255, 0)),
        (Vec2::new(2.0, 2.0), ColorRGB::new(0, 255, 0)),
    ];
    let full = LRect {
        l: 0,
        t: 0,
        r: 86,
        b: 106,
    };
    for (offset, color) in outline {
        for delta in 0..=1 {
            ctx.frames.paint_layer(
                item.depth + delta,
                &mask,
                full,
                destination(offset),
                Some(color),
            );
        }
    }

    ctx.frames.paint_layer(
        item.depth,
        &mask,
        full,
        destination(Vec2::ZERO),
        Some(ColorRGB::WHITE),
    );
    ctx.frames.paint_layer(
        item.depth + 1,
        &mask,
        full,
        destination(Vec2::ZERO),
        Some(if is_b {
            ColorRGB::new(0, 255, 255)
        } else {
            ColorRGB::new(255, 0, 255)
        }),
    );

    let Some(base_gradient) = ctx.level_on_render.load_member("largeSignGrad") else {
        return;
    };
    let mut gradient = base_gradient.as_ref().clone();
    for a in 0..=6 {
        for b in 0..=13 {
            let cell = LRect {
                l: a * 16 - 6,
                t: b * 8 - 1,
                r: (a + 1) * 16 - 6,
                b: (b + 1) * 8 - 1,
            };
            if ctx.rng.random(7) == 1 {
                let limit = ctx.rng.random(100);
                let blend = ctx.rng.random(limit) as f32 / 2.0 / 100.0;
                gradient.blend_rect(
                    cell.l,
                    cell.t,
                    (cell.r - cell.l) + 1,
                    (cell.b - cell.t) + 1,
                    ColorRGB::WHITE,
                    blend,
                );
                gradient.blend_rect(
                    cell.l + 1,
                    cell.t + 1,
                    (cell.r - cell.l) - 1,
                    (cell.b - cell.t) - 1,
                    ColorRGB::WHITE,
                    blend,
                );
            } else if ctx.rng.random(7) == 1 {
                let limit = ctx.rng.random(60);
                let blend = ctx.rng.random(limit) as f32 / 100.0;
                gradient.blend_rect(
                    cell.l + 1,
                    cell.t + 1,
                    (cell.r - cell.l) - 1,
                    (cell.b - cell.t) - 1,
                    ColorRGB::BLACK,
                    blend,
                );
            }
            gradient.blend_rect(cell.l, cell.t, cell.r - cell.l, 1, ColorRGB::WHITE, 0.2);
            gradient.blend_rect(
                cell.l,
                cell.t + 1,
                1,
                cell.b - cell.t - 1,
                ColorRGB::WHITE,
                0.2,
            );
        }
    }

    let destination = destination(Vec2::ZERO);
    let gradient_source = LRect {
        l: 0,
        t: 0,
        r: 86,
        b: 106,
    };
    ctx.frames.paint_effect_color_quad(
        !is_b,
        item.depth + 1,
        &gradient,
        destination.quad(),
        gradient_source,
        1.0,
        1.0,
    );
}
