use anyhow::Result;

use crate::database::prop_database::{CustomRopeInfo, PropColorTreatment, PropFlags, PropInit};
use crate::image_util::LRect;
use crate::render::image::Ink;
use crate::geometry::Vec2;

use crate::geometry;
use super::super::model::{PropCtx, PropDrawItem};
use super::super::standard::bevel;

/// C# `renderRope`'s customRope branch and `renderCustomRopeSegment`.
pub(super) fn draw(
    ctx: &mut PropCtx<'_>,
    init: &PropInit,
    info: &CustomRopeInfo,
    item: &PropDrawItem<'_>,
    points: &[Vec2],
) -> Result<()> {
    let Some(image) = ctx.level_on_render.load_prop_asset(init) else {
        return Ok(());
    };
    let camera = geometry::tile_origin(ctx.camera_tile_pos);
    let mut variation = if info.random_variation {
        let count = info.variation_count.max(1);
        ctx.rng.random(count as i32) as usize
    } else {
        0
    };
    let segment_length = match &init.type_ {
        crate::database::prop_database::PropType::Rope { init, .. } => init.segment_length(),
        _ => 0.0,
    };
    let diff_seg = (info.pixel_size.height as f32 - segment_length) * 0.5;

    let mut last_pos = points[0];
    let mut last_dir = geometry::move_to_point(last_pos, points[1], 1.0);
    let mut last_perp = geometry::correct_perp(last_dir);

    for (index, &pos) in points.iter().enumerate() {
        let dir = if index + 1 < points.len() {
            geometry::move_to_point(pos, points[index + 1], 1.0)
        } else {
            last_dir
        };
        let perp = geometry::correct_perp(dir);
        render_segment(
            ctx,
            init,
            info,
            item,
            image.as_ref(),
            camera,
            index + 1,
            pos,
            dir,
            last_pos,
            last_dir,
            last_perp,
            diff_seg,
            &mut variation,
        )?;
        last_pos = pos;
        last_dir = dir;
        last_perp = perp;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn render_segment(
    ctx: &mut PropCtx<'_>,
    init: &PropInit,
    info: &CustomRopeInfo,
    item: &PropDrawItem<'_>,
    image: &crate::image_util::ImageRGB,
    camera: Vec2,
    num: usize,
    pos: Vec2,
    dir: Vec2,
    last_pos: Vec2,
    last_dir: Vec2,
    last_perp: Vec2,
    diff_seg: f32,
    variation: &mut usize,
) -> Result<()> {
    let dr = geometry::move_to_point(pos, last_pos, diff_seg);
    let width = info.pixel_size.width as f32 * 0.5;
    let perp = geometry::correct_perp(dir);
    let (pnt_a, pnt_b) = if num == 1 {
        (
            last_pos + (dr + last_dir * width) * 0.5,
            pos - dr * 1.5 - last_dir * width,
        )
    } else {
        (last_pos + dr, pos - dr)
    };
    let mut quad = [
        pnt_a - last_perp * width,
        pnt_a + last_perp * width,
        pnt_b + last_perp * width,
        pnt_b - last_perp * width,
    ];
    quad = geometry::shift_quad(quad, -camera);

    let colored = info.colored;
    let effect_a = init.prop_flags.contains(PropFlags::EFFECT_COLOR_A);
    let effect_b = init.prop_flags.contains(PropFlags::EFFECT_COLOR_B);
    if colored {
        ctx.frames.any_decals = true;
    }

    let px_w = info.pixel_size.width as i32;
    let px_h = info.pixel_size.height as i32;
    let var = *variation as i32;
    let mask_offset = px_w * info.variation_count as i32;
    let mut dp = item.depth;
    for (slice, &repeat) in info.repeat_l.iter().enumerate() {
        let source = LRect {
            l: px_w * var,
            t: 1 + px_h * slice as i32,
            r: px_w * (var + 1),
            b: 1 + px_h * (slice + 1) as i32,
        };
        for _ in 0..repeat {
            if dp < 0 || dp as usize >= ctx.frames.layers.len() {
                break;
            }
            let depth = dp as usize;
            match init.color_treatment {
                PropColorTreatment::Standard => {
                    ctx.frames.paint_layer_quad_copy(
                        depth,
                        image,
                        quad,
                        source,
                        Ink::BackgroundTransparent,
                        None,
                    );
                    if effect_a || effect_b {
                        let mask_source = LRect {
                            l: source.l + mask_offset,
                            t: source.t,
                            r: source.r + mask_offset,
                            b: source.b,
                        };
                        if effect_a {
                            ctx.frames
                                .paint_gradient_quad(true, depth, image, quad, mask_source);
                        }
                        if effect_b {
                            ctx.frames
                                .paint_gradient_quad(false, depth, image, quad, mask_source);
                        }
                    }
                }
                PropColorTreatment::Bevel { width } => {
                    let (canvas_width, canvas_height) = {
                        let layer = &ctx.frames.layers[depth];
                        (layer.width, layer.height)
                    };
                    let processed = bevel::process(
                        image,
                        source,
                        quad,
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
                    ctx.frames.paint_layer(depth, &processed, full, full, None);
                }
                PropColorTreatment::Unspecified => {}
            }
            if colored && !effect_a && !effect_b {
                let mask_source = LRect {
                    l: source.l + mask_offset,
                    t: source.t,
                    r: source.r + mask_offset,
                    b: source.b,
                };
                ctx.frames.paint_decal_quad_copy(
                    depth,
                    image,
                    quad,
                    mask_source,
                    Ink::BackgroundTransparent,
                    None,
                );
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

    if info.random_variation {
        let count = info.variation_count.max(1);
        *variation = ctx.rng.random(count as i32) as usize;
    } else {
        *variation += 1;
        if *variation >= info.variation_count.max(1) {
            *variation = 0;
        }
    }
    let _ = perp;
    Ok(())
}
