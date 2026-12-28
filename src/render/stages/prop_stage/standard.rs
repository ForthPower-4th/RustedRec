use anyhow::Result;

use crate::database::prop_database::{PropColorTreatment, PropFlags, PropType};
use crate::image_util::LRect;

use super::structs::{PropCtx, PropDrawItem};

pub(super) mod bevel;

/// Draw the image-driven Standard/VariedStandard prop families.
///
/// The base image is copied into the standard color-treatment path, including
/// the per-slice repeats, rock-type variation selection, colored decal mask
/// and effect-color gradient masks. Bevel props go through the `bevel`
/// subpackage before the base image is composited.
pub(super) fn draw(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    let (colored, rock_type, varied) = match &item.init.type_ {
        PropType::Standard { colored, rock_type } => (*colored, *rock_type, false),
        PropType::VariedStandard { colored, rock_type } => (*colored, *rock_type, true),
        _ => return Ok(()),
    };
    let Some(pixel_size) = item.init.pixel_size else {
        return Ok(());
    };
    let Some(image) = ctx.level_on_render.load_prop_asset(item.init) else {
        return Ok(());
    };

    if colored {
        ctx.frames.any_decals = true;
    }
    let bevel_width = match item.init.color_treatment {
        PropColorTreatment::Standard => None,
        PropColorTreatment::Bevel { width } => Some(width.unwrap_or(0)),
        _ => return Ok(()),
    };

    let width = i32::try_from(pixel_size.width).unwrap_or(i32::MAX);
    let height = i32::try_from(pixel_size.height).unwrap_or(i32::MAX);
    let variation_count = item.init.variation_count.max(1);
    let mut var = if varied {
        item.variation.max(0) as usize
    } else {
        0
    };
    let has_effect_color_a = item.init.prop_flags.contains(PropFlags::EFFECT_COLOR_A);
    let has_effect_color_b = item.init.prop_flags.contains(PropFlags::EFFECT_COLOR_B);

    let mut dp = item.depth;
    for (slice_index, &layer_depth) in item.init.layer_depths.iter().enumerate() {
        let next_depth = item
            .init
            .layer_depths
            .get(slice_index + 1)
            .copied()
            .unwrap_or(item.init.depth);
        let repeat = next_depth.saturating_sub(layer_depth);
        let source_top = 1 + usize_i32(slice_index) * height;
        let source_bottom = source_top + height;

        for repeat_index in 0..repeat {
            if rock_type && varied && matches!(repeat_index + 1, 4 | 8 | 12) {
                var = ctx.rng.random(variation_count as i32) as usize;
            }
            if dp >= 0 && (dp as usize) < ctx.frames.layers.len() {
                let var_i32 = i32::try_from(var).unwrap_or(i32::MAX);
                let source = LRect {
                    l: var_i32 * width,
                    t: source_top,
                    r: (var_i32 + 1) * width,
                    b: source_bottom,
                };
                let depth = dp as usize;
                let mask_var = variation_count + var;
                let mask_var_i32 = i32::try_from(mask_var).unwrap_or(i32::MAX);
                let mask_source = LRect {
                    l: mask_var_i32 * width,
                    t: source_top,
                    r: (mask_var_i32 + 1) * width,
                    b: source_bottom,
                };
                if let Some(bevel_width) = bevel_width {
                    let (canvas_width, canvas_height) = {
                        let layer = &ctx.frames.layers[depth];
                        (layer.width, layer.height)
                    };
                    let processed = bevel::process(
                        image.as_ref(),
                        source,
                        item.quad,
                        canvas_width,
                        canvas_height,
                        bevel_width,
                    );
                    let full = LRect {
                        l: 0,
                        t: 0,
                        r: canvas_width as i32,
                        b: canvas_height as i32,
                    };
                    ctx.frames.paint_layer(depth, &processed, full, full, None);
                } else {
                    ctx.frames
                        .paint_layer_quad(depth, image.as_ref(), item.quad, source, None);
                    if has_effect_color_a {
                        ctx.frames.paint_gradient_quad(
                            true,
                            depth,
                            image.as_ref(),
                            item.quad,
                            mask_source,
                        );
                    }
                    if has_effect_color_b {
                        ctx.frames.paint_gradient_quad(
                            false,
                            depth,
                            image.as_ref(),
                            item.quad,
                            mask_source,
                        );
                    }
                }
                if colored && !has_effect_color_a && !has_effect_color_b {
                    ctx.frames.paint_decal_quad(
                        depth,
                        image.as_ref(),
                        item.quad,
                        mask_source,
                        None,
                    );
                }
            }
            dp = dp.saturating_add(1);
            if dp > 29 {
                break;
            }
        }
        if dp > 29 {
            break;
        }
    }

    Ok(())
}

fn usize_i32(value: usize) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}
