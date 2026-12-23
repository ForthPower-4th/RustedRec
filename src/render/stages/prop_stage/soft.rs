use anyhow::Result;

use crate::database::prop_database::{PropFlags, PropType, SoftInfo};
use crate::image_util::{ColorRGB, Image8, ImageRGB, LRect, quantize_555_trunc};
use crate::render::image::{CopyParams, Ink, copy_pixels32_quad};
use crate::geometry::{Vec2, lerp_f64};

use super::model::{PropCtx, PropDrawItem};

#[derive(Clone, Copy, PartialEq, Eq)]
enum SoftMode {
    Soft,
    VariedSoft,
    Antimatter,
    ColoredSoft,
    SoftEffect,
}

struct SoftArt {
    left: f32,
    top: f32,
    width: usize,
    height: usize,
    loop_width: usize,
    loop_height: usize,
    render: ImageRGB,
    color_mask: Option<ImageRGB>,
    gradient_mask: Option<ImageRGB>,
}

struct SoftJob<'a> {
    item: &'a PropDrawItem<'a>,
    info: &'a SoftInfo,
    mode: SoftMode,
    art: SoftArt,
    effect_color_a: bool,
    effect_color_b: bool,
}

pub(super) fn soft(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    draw_impl(ctx, item, SoftMode::Soft)
}

pub(super) fn varied_soft(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    draw_impl(ctx, item, SoftMode::VariedSoft)
}

pub(super) fn antimatter(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    draw_impl(ctx, item, SoftMode::Antimatter)
}

pub(super) fn colored_soft(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    draw_impl(ctx, item, SoftMode::ColoredSoft)
}

pub(super) fn soft_effect(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    draw_impl(ctx, item, SoftMode::SoftEffect)
}

fn draw_impl(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>, mode: SoftMode) -> Result<()> {
    let Some(info) = soft_info(item, mode) else {
        return Ok(());
    };
    let Some(image) = ctx.level_on_render.load_prop_asset(item.init) else {
        return Ok(());
    };
    let Some(source_rect) = source_rect(item, mode, image.as_ref()) else {
        return Ok(());
    };
    let Some(art) = prepare_art(item, info, mode, image.as_ref(), source_rect) else {
        return Ok(());
    };
    if item.color.is_some() || art.color_mask.is_some() {
        ctx.frames.any_decals = true;
    }

    let job = SoftJob {
        item,
        info,
        mode,
        art,
        effect_color_a: item.init.prop_flags.contains(PropFlags::EFFECT_COLOR_A),
        effect_color_b: item.init.prop_flags.contains(PropFlags::EFFECT_COLOR_B),
    };
    render_rows(ctx, &job)
}

fn soft_info<'a>(item: &'a PropDrawItem<'_>, mode: SoftMode) -> Option<&'a SoftInfo> {
    match (&item.init.type_, mode) {
        (PropType::Soft { info }, SoftMode::Soft)
        | (PropType::VariedSoft { info }, SoftMode::VariedSoft)
        | (PropType::Antimatter { info }, SoftMode::Antimatter)
        | (PropType::ColoredSoft { info }, SoftMode::ColoredSoft)
        | (PropType::SoftEffect { info }, SoftMode::SoftEffect) => Some(info),
        _ => None,
    }
}

fn source_rect(item: &PropDrawItem<'_>, mode: SoftMode, image: &ImageRGB) -> Option<LRect> {
    match (&item.init.type_, mode) {
        (PropType::Soft { .. }, SoftMode::Soft)
        | (PropType::Antimatter { .. }, SoftMode::Antimatter)
        | (PropType::SoftEffect { .. }, SoftMode::SoftEffect) => Some(LRect {
            l: 0,
            t: 0,
            r: i32::try_from(image.width).ok()?,
            b: i32::try_from(image.height).ok()?,
        }),
        (PropType::VariedSoft { .. }, SoftMode::VariedSoft) => {
            let pixel_size = item.init.pixel_size?;
            let width = i32::try_from(pixel_size.width).ok()?;
            let height = i32::try_from(pixel_size.height).ok()?;
            let variation = item.variation.max(0);
            Some(LRect {
                l: variation.checked_mul(width)?,
                t: 1,
                r: variation.checked_add(1)?.checked_mul(width)?,
                b: height.checked_add(1)?,
            })
        }
        (PropType::ColoredSoft { .. }, SoftMode::ColoredSoft) => {
            let pixel_size = item.init.pixel_size?;
            let width = i32::try_from(pixel_size.width).ok()?;
            let height = i32::try_from(pixel_size.height).ok()?;
            Some(LRect {
                l: 0,
                t: 1,
                r: width,
                b: height.checked_add(1)?,
            })
        }
        _ => None,
    }
}

fn prepare_art(
    item: &PropDrawItem<'_>,
    info: &SoftInfo,
    mode: SoftMode,
    image: &ImageRGB,
    source_rect: LRect,
) -> Option<SoftArt> {
    let (left, top, width, height, loop_width, loop_height) = soft_bounds(item.quad)?;
    let quad = item
        .quad
        .map(|point| Vec2::new(point.x - left, point.y - top));
    let copy = CopyParams::new(Ink::Copy, None);

    let mut render = ImageRGB::filled(width, height, ColorRGB::WHITE);
    copy_pixels32_quad(&mut render, image, quad, source_rect, &copy);

    let mask_rect = source_rect.translated(Vec2::new(0.0, (source_rect.b - source_rect.t) as f32));
    let color_mask = if matches!(mode, SoftMode::VariedSoft | SoftMode::ColoredSoft)
        && info.colorize
        && item.apply_color
    {
        let mut mask = ImageRGB::filled(width, height, ColorRGB::WHITE);
        copy_pixels32_quad(&mut mask, image, quad, mask_rect, &copy);
        Some(mask)
    } else {
        None
    };
    let gradient_mask = if item
        .init
        .prop_flags
        .intersects(PropFlags::EFFECT_COLOR_A | PropFlags::EFFECT_COLOR_B)
    {
        let mut mask = ImageRGB::filled(width, height, ColorRGB::WHITE);
        copy_pixels32_quad(&mut mask, image, quad, mask_rect, &copy);
        Some(mask)
    } else {
        None
    };

    Some(SoftArt {
        left,
        top,
        width,
        height,
        loop_width,
        loop_height,
        render,
        color_mask,
        gradient_mask,
    })
}

fn soft_bounds(quad: [Vec2; 4]) -> Option<(f32, f32, usize, usize, usize, usize)> {
    let mut left = quad[0].x;
    let mut top = quad[0].y;
    let mut right = quad[0].x;
    let mut bottom = quad[0].y;
    for point in quad[1..].iter() {
        left = left.min(point.x);
        top = top.min(point.y);
        right = right.max(point.x);
        bottom = bottom.max(point.y);
    }
    let raw_width = right - left;
    let raw_height = bottom - top;
    // LingoNumber IntValue rounds half away from zero when constructing the
    // image, but the Soft row/column loops use the unrounded rectangle.
    let width = raw_width.round() as i32;
    let height = raw_height.round() as i32;
    let loop_width = raw_width.floor() as i32;
    let loop_height = raw_height.ceil() as i32;
    if width <= 0 || height <= 0 {
        return None;
    }
    Some((
        left,
        top,
        width as usize,
        height as usize,
        loop_width.max(0) as usize,
        loop_height.max(0) as usize,
    ))
}

fn render_rows(ctx: &mut PropCtx<'_>, job: &SoftJob<'_>) -> Result<()> {
    for row in 0..job.art.loop_height {
        if row >= job.art.height {
            // C# reads out-of-bounds rows from softPropRender as white.
            continue;
        }
        render_row(ctx, job, row);
    }
    Ok(())
}

fn render_row(ctx: &mut PropCtx<'_>, job: &SoftJob<'_>, row: usize) {
    for x in 0..job.art.loop_width {
        let color = job.art.render.data[row * job.art.width + x];
        if color == ColorRGB::WHITE {
            continue;
        }
        match job.mode {
            SoftMode::Antimatter => render_antimatter_pixel(ctx, job, row, x, color),
            SoftMode::SoftEffect => render_effect_pixel(ctx, job, row, x, color),
            _ => {
                if color.g == 0 {
                    continue;
                }
                render_normal_pixel(ctx, job, row, x, color);
            }
        }
    }
}

fn render_normal_pixel(
    ctx: &mut PropCtx<'_>,
    job: &SoftJob<'_>,
    row: usize,
    x: usize,
    color: ColorRGB,
) {
    let depth = color.g as f64 / 255.0;
    let pal = soft_palette(job, x, row, color, depth);
    let (from, to) = soft_depth_range(job, color, depth);
    let (target_x, target_y) = target_xy(&job.art, x, row);

    for depth in from..=to {
        let layer = depth as usize;
        ctx.frames.layers[layer].set_pixel(target_x, target_y, pal);
    }

    let decal_color = if let Some(color) = job.item.color {
        color
    } else if job.mode == SoftMode::VariedSoft && job.info.colorize && job.item.apply_color {
        job.art
            .color_mask
            .as_ref()
            .map_or(ColorRGB::WHITE, |mask| mask.data[row * mask.width + x])
    } else {
        ColorRGB::WHITE
    };
    if decal_color != ColorRGB::WHITE {
        for depth in from..=to {
            let layer = depth as usize;
            ctx.frames.decals[layer].set_pixel(target_x, target_y, decal_color);
        }
    }

    if let Some(mask) = job.art.gradient_mask.as_ref() {
        let grad = mask.data[row * mask.width + x];
        if grad != ColorRGB::WHITE {
            let value = quantize_555_trunc(grad.r);
            if job.effect_color_a {
                for depth in from..=to {
                    let layer = depth as usize;
                    set_gradient(&mut ctx.frames.gradient_a[layer], target_x, target_y, value);
                }
            } else if job.effect_color_b {
                for depth in from..=to {
                    let layer = depth as usize;
                    set_gradient(&mut ctx.frames.gradient_b[layer], target_x, target_y, value);
                }
            }
        }
    }
}

fn render_antimatter_pixel(
    ctx: &mut PropCtx<'_>,
    job: &SoftJob<'_>,
    row: usize,
    x: usize,
    color: ColorRGB,
) {
    let depth = color.g as f64 / 255.0;
    let render_from = job.item.depth;
    let render_to =
        clamp_rounded(render_from as f64 + job.item.custom_depth as f64 * (1.0 - depth));
    let (target_x, target_y) = target_xy(&job.art, x, row);
    let mut painted = false;

    for d in render_from..=render_to {
        let layer = (render_to - d + render_from).clamp(0, 29) as usize;
        if ctx.frames.layers[layer].get_or_white(target_x, target_y) == ColorRGB::WHITE {
            continue;
        }
        ctx.frames.layers[layer].set_pixel(target_x, target_y, ColorRGB::WHITE);

        if !painted {
            for (edge_color, direction) in [(ColorRGB::RED, -1), (ColorRGB::new(0, 0, 255), 1)] {
                for (dx, dy) in [(1, 0), (1, -1), (0, 1), (2, 0), (2, -2), (0, 2)] {
                    let px = target_x + dx * direction;
                    let py = target_y + dy * direction;
                    if ctx.frames.layers[layer].get_or_white(px, py) == ColorRGB::WHITE {
                        continue;
                    }
                    ctx.frames.layers[layer].set_pixel(px, py, edge_color);
                }
            }
            painted = true;
        }
    }
}

fn render_effect_pixel(
    ctx: &mut PropCtx<'_>,
    job: &SoftJob<'_>,
    row: usize,
    x: usize,
    color: ColorRGB,
) {
    let depth = effect_depth(color);
    let pal = soft_effect_palette(job, x, row, depth);
    let (from, to) = soft_depth_range(job, color, depth);
    let (target_x, target_y) = target_xy(&job.art, x, row);
    for depth in from..=to {
        ctx.frames.layers[depth as usize].set_pixel(target_x, target_y, pal);
    }

    let decal_color = if let Some(color) = job.item.color {
        color
    } else if matches!(job.mode, SoftMode::VariedSoft | SoftMode::ColoredSoft)
        && job.info.colorize
        && job.item.apply_color
    {
        job.art
            .color_mask
            .as_ref()
            .map_or(ColorRGB::WHITE, |mask| mask.data[row * mask.width + x])
    } else {
        ColorRGB::WHITE
    };
    if decal_color != ColorRGB::WHITE {
        let mut decal_color = decal_color;
        if color.b > 0 {
            decal_color.g = 1;
        } else if color.r > 0 {
            decal_color.g = 2;
        }
        for depth in from..=to {
            ctx.frames.decals[depth as usize].set_pixel(target_x, target_y, decal_color);
        }
    }
}

fn effect_depth(color: ColorRGB) -> f64 {
    if color.g > 0 {
        color.g as f64 / 255.0
    } else if color.b > 0 {
        color.b as f64 / 255.0
    } else {
        color.r as f64 / 255.0
    }
}

fn soft_effect_palette(job: &SoftJob<'_>, x: usize, row: usize, depth: f64) -> ColorRGB {
    let mut pal = ColorRGB::new(0, 255, 0);
    let mut angle = 0.0f64;
    for a in 1..=job.info.smooth_shading {
        for (dx, dy) in [(1i32, 0i32), (1, 1), (0, 1)] {
            angle += depth
                - effect_depth_at(
                    &job.art,
                    x as i32 - dx * a as i32,
                    row as i32 - dy * a as i32,
                );
            angle += effect_depth_at(
                &job.art,
                x as i32 + dx * a as i32,
                row as i32 + dy * a as i32,
            ) - depth;
        }
    }
    if job.info.smooth_shading > 0 {
        angle /= (job.info.smooth_shading as f64) * 3.0;
    }
    angle *= 1.0 / 255.0;
    if angle * 10.0 * depth.powf(job.info.depth_affect_highlights) > job.info.highlight_border {
        pal = ColorRGB::new(0, 0, 255);
    } else if -angle * 10.0 > job.info.shadow_border {
        pal = ColorRGB::new(255, 0, 0);
    }
    pal
}

fn effect_depth_at(art: &SoftArt, x: i32, y: i32) -> f64 {
    if x < 0 || y < 0 || x >= art.width as i32 || y >= art.height as i32 {
        return 0.0;
    }
    let color = art.render.data[y as usize * art.width + x as usize];
    if color == ColorRGB::WHITE || color == ColorRGB::BLACK {
        0.0
    } else {
        effect_depth(color)
    }
}

fn soft_palette(job: &SoftJob<'_>, x: usize, row: usize, color: ColorRGB, depth: f64) -> ColorRGB {
    let base = if job.effect_color_a {
        ColorRGB::new(255, 0, 255)
    } else if job.effect_color_b {
        ColorRGB::new(0, 255, 255)
    } else {
        ColorRGB::new(0, 255, 0)
    };
    if !job.info.self_shade {
        return if color.b > 170 {
            highlight_color(job.effect_color_a, job.effect_color_b)
        } else if color.b < 85 {
            shadow_color(job.effect_color_a, job.effect_color_b)
        } else {
            base
        };
    }

    let smooth = job.info.smooth_shading;
    if smooth == 0 {
        return base;
    }
    let mut angle = 0.0f64;
    for a in 1..=smooth {
        for (dx, dy) in [(1i32, 0i32), (1, 1), (0, 1)] {
            angle += depth
                - depth_at(
                    &job.art,
                    x as i32 - dx * a as i32,
                    row as i32 - dy * a as i32,
                );
            angle += depth_at(
                &job.art,
                x as i32 + dx * a as i32,
                row as i32 + dy * a as i32,
            ) - depth;
        }
    }
    angle /= (smooth as f64) * 3.0;
    angle *= 1.0 - color.r as f64 / 255.0;
    if angle * 10.0 * depth.powf(job.info.depth_affect_highlights) > job.info.highlight_border {
        highlight_color(job.effect_color_a, job.effect_color_b)
    } else if -angle * 10.0 > job.info.shadow_border {
        shadow_color(job.effect_color_a, job.effect_color_b)
    } else {
        base
    }
}

fn highlight_color(effect_a: bool, effect_b: bool) -> ColorRGB {
    if effect_a {
        ColorRGB::new(255, 150, 255)
    } else if effect_b {
        ColorRGB::new(150, 255, 255)
    } else {
        ColorRGB::new(0, 0, 255)
    }
}

fn shadow_color(effect_a: bool, effect_b: bool) -> ColorRGB {
    if effect_a {
        ColorRGB::new(150, 0, 150)
    } else if effect_b {
        ColorRGB::new(0, 150, 150)
    } else {
        ColorRGB::new(255, 0, 0)
    }
}

fn depth_at(art: &SoftArt, x: i32, y: i32) -> f64 {
    if x < 0 || y < 0 || x >= art.width as i32 || y >= art.height as i32 {
        return 0.0;
    }
    let color = art.render.data[y as usize * art.width + x as usize];
    if color == ColorRGB::WHITE || color == ColorRGB::BLACK {
        0.0
    } else {
        color.g as f64 / 255.0
    }
}

fn soft_depth_range(job: &SoftJob<'_>, color: ColorRGB, depth: f64) -> (i32, i32) {
    let mut contour = (1.0 - depth).powf(job.info.contour_exponent);
    contour *= job.item.custom_depth as f64;
    let dp = job.item.depth as f64;
    let target = dp + contour;
    let (from, to) = if job.info.round {
        (
            dp + contour / 2.0,
            dp + job.item.custom_depth as f64 - contour / 2.0,
        )
    } else {
        (target, dp + job.item.custom_depth as f64)
    };
    let blend = color.r as f64 / 255.0;
    (
        clamp_rounded(lerp_f64(from, target, blend)),
        clamp_rounded(lerp_f64(to, target, blend)),
    )
}

fn clamp_rounded(value: f64) -> i32 {
    (value.round() as i32).clamp(0, 29)
}

fn target_xy(art: &SoftArt, x: usize, row: usize) -> (i32, i32) {
    (
        (art.left + x as f32).round() as i32,
        (art.top + row as f32).round() as i32,
    )
}



fn set_gradient(image: &mut Image8, x: i32, y: i32, value: u8) {
    if x < 0 || y < 0 || x >= image.width as i32 || y >= image.height as i32 {
        return;
    }
    image.data[y as usize * image.width + x as usize] = value;
}
