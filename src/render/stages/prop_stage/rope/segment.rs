use anyhow::Result;

use crate::database::prop_database::PropInit;
use crate::image_util::ColorRGB;
use crate::geometry;
use crate::render::stages::prop_stage::structs::{PropCtx, PropDrawItem};
use crate::geometry::Vec2;

mod chains;
mod pipes;
mod wire_bunch;
mod wires;

const RED: ColorRGB = ColorRGB::new(255, 0, 0);
const GREEN: ColorRGB = ColorRGB::new(0, 255, 0);

fn quad_points(quad: [Vec2; 4], camera: Vec2) -> [Vec2; 4] {
    geometry::shift_quad(quad, -camera)
}

fn clamp_layer_index(value: i32, max: i32) -> i32 {
    value.clamp(0, max)
}

/// C# `renderRopeSegment`.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    ctx: &mut PropCtx<'_>,
    init: &PropInit,
    item: &PropDrawItem<'_>,
    num: usize,
    count: usize,
    pos: Vec2,
    dir: Vec2,
    perp: Vec2,
    last_pos: Vec2,
    last_dir: Vec2,
    last_perp: Vec2,
) -> Result<()> {
    let name = init.name.to_ascii_lowercase();
    let camera = geometry::tile_origin(ctx.camera_tile_pos);
    let dp = item.depth;
    let thickness = item.rope.as_ref().map(|rope| rope.thickness).unwrap_or(2.0);

    if wires::draw(
        ctx,
        &name,
        dp,
        thickness,
        item,
        pos,
        perp,
        last_pos,
        last_perp,
        camera,
    ) {
        return Ok(());
    }
    if chains::draw(
        ctx, &name, dp, num, pos, perp, last_pos, last_dir, last_perp, camera,
    ) {
        return Ok(());
    }
    if pipes::draw(ctx, &name, dp, pos, dir, perp, last_pos, last_perp, camera) {
        return Ok(());
    }
    if wire_bunch::draw(
        ctx, &name, dp, num, count, pos, dir, perp, last_pos, last_dir, last_perp, camera,
    ) {
        return Ok(());
    }
    Ok(())
}
