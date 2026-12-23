use crate::image_util::LRect;
use crate::render::image::Ink;
use crate::geometry::Vec2;

use crate::geometry;
use super::super::model::PropCtx;

/// C# `renderBigChainSegment`: Big Chain / Chunky Chain.
pub(super) fn draw(
    ctx: &mut PropCtx<'_>,
    rope_point_index: usize,
    rope_depth: i32,
    segment_start_pos: Vec2,
    segment_end_pos: Vec2,
) {
    let segment_direction = geometry::move_to_point(segment_end_pos, segment_start_pos, 1.0);
    let segment_perpendicular = Vec2::new(segment_direction.y, -segment_direction.x);
    let is_thick = rope_point_index.is_multiple_of(2);
    let width = if is_thick { 20.0 } else { 7.0 };
    let pnt_a = segment_start_pos + segment_direction * 11.0;
    let pnt_b = segment_end_pos - segment_direction * 11.0;
    let camera = geometry::tile_origin(ctx.camera_tile_pos);
    let draw_box = geometry::shift_quad(
        [
            pnt_a - segment_perpendicular * width,
            pnt_a + segment_perpendicular * width,
            pnt_b + segment_perpendicular * width,
            pnt_b - segment_perpendicular * width,
        ],
        -camera,
    );
    let highlight = geometry::shift_quad(draw_box, Vec2::new(-2.0, -2.0));

    let Some(image) = ctx.level_on_render.load_asset("bigChainGraf") else {
        return;
    };
    let highlight_image = ctx.level_on_render.load_asset("bigChainGrafHighLight");
    let thick_sprite_width = 40;
    let thin_sprite_width = 14;

    for graphic_layer in 0..=5 {
        let depth = (rope_depth + graphic_layer).clamp(0, 29) as usize;
        let source = LRect {
            l: if is_thick { 0 } else { thick_sprite_width },
            t: 1 + graphic_layer * 100,
            r: if is_thick {
                thick_sprite_width
            } else {
                thick_sprite_width + thin_sprite_width
            },
            b: 1 + (graphic_layer + 1) * 100,
        };
        ctx.frames.paint_layer_quad_copy(
            depth,
            image.as_ref(),
            draw_box,
            source,
            Ink::BackgroundTransparent,
            None,
        );
        if let Some(highlight_image) = highlight_image.as_ref() {
            ctx.frames.paint_layer_quad_copy(
                depth,
                highlight_image.as_ref(),
                highlight,
                source,
                Ink::BackgroundTransparent,
                None,
            );
        }

        let reverse_depth = (rope_depth + 4 + graphic_layer).clamp(0, 29) as usize;
        let reverse_layer = 5 - graphic_layer;
        let reverse_source = LRect {
            l: if is_thick { 0 } else { thick_sprite_width },
            t: 1 + reverse_layer * 100,
            r: if is_thick {
                thick_sprite_width
            } else {
                thick_sprite_width + thin_sprite_width
            },
            b: 1 + (reverse_layer + 1) * 100,
        };
        ctx.frames.paint_layer_quad_copy(
            reverse_depth,
            image.as_ref(),
            draw_box,
            reverse_source,
            Ink::BackgroundTransparent,
            None,
        );
        if let Some(highlight_image) = highlight_image.as_ref() {
            ctx.frames.paint_layer_quad_copy(
                reverse_depth,
                highlight_image.as_ref(),
                highlight,
                reverse_source,
                Ink::BackgroundTransparent,
                None,
            );
        }
    }
}
