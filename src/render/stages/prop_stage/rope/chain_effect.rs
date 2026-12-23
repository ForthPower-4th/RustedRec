use anyhow::Result;

use crate::database::prop_database::PropInit;
use crate::image_util::{ColorRGB, LRect};
use crate::render::image::Ink;
use crate::geometry::Vec2;

use crate::geometry;
use super::super::model::{PropCtx, PropDrawItem};

/// C# `renderChainEffectProp`: Small Chain / Fat Chain are drawn as regularly
/// spaced copies of a chain segment instead of the normal rope segment code.
pub(super) fn draw(
    ctx: &mut PropCtx<'_>,
    init: &PropInit,
    item: &PropDrawItem<'_>,
    points: &[Vec2],
) -> Result<()> {
    let fat = init.name.eq_ignore_ascii_case("Fat Chain");
    let (spacing, graphic) = if fat {
        (16.0, "bigChainSegment")
    } else {
        (8.0, "chainSegment")
    };

    let mut length = 0.0;
    for pair in points.windows(2) {
        length += pair[0].distance(pair[1]);
    }
    let mut num_segments = (length / spacing + 0.4999).round() as i32;
    if num_segments < 2 {
        num_segments = 2;
    }

    let Some(image) = ctx.level_on_render.load_asset(graphic) else {
        return Ok(());
    };
    let camera = geometry::tile_origin(ctx.camera_tile_pos);

    for q in 1..=num_segments {
        let (grab, place) = if q % 2 == 1 {
            if fat {
                (
                    LRect {
                        l: 0,
                        t: 0,
                        r: 12,
                        b: 20,
                    },
                    LRect {
                        l: -6,
                        t: -10,
                        r: 6,
                        b: 10,
                    },
                )
            } else {
                (
                    LRect {
                        l: 0,
                        t: 0,
                        r: 6,
                        b: 10,
                    },
                    LRect {
                        l: -3,
                        t: -5,
                        r: 3,
                        b: 5,
                    },
                )
            }
        } else if fat {
            (
                LRect {
                    l: 13,
                    t: 0,
                    r: 16,
                    b: 20,
                },
                LRect {
                    l: -2,
                    t: -10,
                    r: 2,
                    b: 10,
                },
            )
        } else {
            (
                LRect {
                    l: 7,
                    t: 0,
                    r: 8,
                    b: 10,
                },
                LRect {
                    l: -1,
                    t: -5,
                    r: 1,
                    b: 5,
                },
            )
        };

        let mut p = 1.0f32;
        let mut dst = q as f32 * spacing;
        for i in 0..points.len().saturating_sub(1) {
            let segment = points[i].distance(points[i + 1]);
            dst -= segment;
            if dst <= 0.0 {
                p = (i + 1) as f32 + 1.0 + dst / segment;
                break;
            }
        }

        let pl = (p - 0.4999).round() as i32;
        let pn = (p + 0.4999).round() as i32;
        if pl == pn || pl < 1 || pn < 1 {
            continue;
        }
        let pl = pl as usize - 1;
        let pn = pn as usize - 1;
        if pl >= points.len() || pn >= points.len() {
            continue;
        }
        let interpolation = p - pl as f32 - 1.0;
        let last_pos = points[pl];
        let next_pos = points[pn];
        let point = geometry::lerp_vector(last_pos, next_pos, interpolation) - camera;
        let dir = geometry::look_at_point(last_pos, next_pos);
        let (l, t, r, b) = (
            point.x + place.l as f32,
            point.y + place.t as f32,
            point.x + place.r as f32,
            point.y + place.b as f32,
        );
        let quad = geometry::rotate_to_quad_fix(l, t, r, b, dir);
        let depth = item.depth;
        if depth < 0 || depth as usize >= ctx.frames.layers.len() {
            continue;
        }
        ctx.frames.paint_layer_quad_copy(
            depth,
            image.as_ref(),
            quad,
            grab,
            Ink::Copy,
            Some(ColorRGB::RED),
        );
    }

    Ok(())
}
