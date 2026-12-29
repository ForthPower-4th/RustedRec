use anyhow::Result;

use crate::database::prop_database::PropType;
use crate::image_util::LRect;
use crate::render::rng::Rng;
use crate::geometry::Vec2;

use super::structs::{PropCtx, PropDrawItem};

/// Draw the image-driven SimpleDecal/VariedDecal prop families.
pub(super) fn draw(ctx: &mut PropCtx<'_>, item: &PropDrawItem<'_>) -> Result<()> {
    let varied = match &item.init.type_ {
        PropType::SimpleDecal => false,
        PropType::VariedDecal => true,
        _ => return Ok(()),
    };
    let Some(pixel_size) = item.init.pixel_size else {
        return Ok(());
    };
    let Some(image) = ctx.level_on_render.load_prop_asset(item.init) else {
        return Ok(());
    };

    ctx.frames.ensure_decals();

    let width = i32::try_from(pixel_size.width).unwrap_or(i32::MAX);
    let height = i32::try_from(pixel_size.height).unwrap_or(i32::MAX);
    let source = if varied {
        let var = item.variation.max(0);
        LRect {
            l: var * width,
            t: 1,
            r: (var + 1) * width,
            b: height + 1,
        }
    } else {
        LRect {
            l: 0,
            t: 0,
            r: width,
            b: height,
        }
    };

    let depth_zero = [0, 10, 20]
        .into_iter()
        .find(|&test_depth| {
            item.depth <= test_depth
                && item.depth + i32::try_from(item.init.depth).unwrap_or(i32::MAX) > test_depth
        })
        .unwrap_or(item.depth);
    let actual_depth = if item.depth + i32::try_from(item.init.depth).unwrap_or(i32::MAX) > 29 {
        29 - item.depth
    } else {
        i32::try_from(item.init.depth).unwrap_or(i32::MAX)
    };

    let edge_sum = item.quad[0].distance(item.quad[1])
        + item.quad[1].distance(item.quad[2])
        + item.quad[2].distance(item.quad[3])
        + item.quad[3].distance(item.quad[0]);
    let average_size = edge_sum / 4.0;
    let average_size = (average_size + 80.0) / 2.0;
    let average_size = average_size / 12.0;
    let average_size = average_size / ((4.0 + actual_depth as f32) / 5.0);

    let directions = directions_quad(ctx.rng);
    let directions: Vec<Vec2> = directions
        .into_iter()
        .map(|direction| direction * average_size)
        .collect();

    let mut depth = item.depth;
    for _ in 0..item.custom_depth {
        if depth < 0
            || depth
                >= ctx
                    .frames
                    .decals
                    .as_ref()
                    .map_or(0, |decals| decals.len()) as i32
        {
            break;
        }
        let offset = (depth - depth_zero) as f32;
        let quad = std::array::from_fn(|index| item.quad[index] + directions[index] * offset);
        ctx.frames
            .paint_decal_quad(depth, image.as_ref(), quad, source, item.color);
        depth += 1;
        if depth > 29 {
            break;
        }
    }

    Ok(())
}

fn directions_quad(rng: &mut Rng) -> Vec<Vec2> {
    let first = Vec2::from_clockwise_degrees(rng.random(360) as f32);
    let mut directions = Vec::with_capacity(4);
    let key = rng.random(100);
    directions.push((key, first));
    let key = rng.random(100);
    directions.push((key, -first));
    let key = rng.random(100);
    let angle = rng.random(360) as f32;
    directions.push((key, Vec2::from_clockwise_degrees(angle)));
    let key = rng.random(100);
    let angle = rng.random(360) as f32;
    directions.push((key, Vec2::from_clockwise_degrees(angle)));
    directions.sort_by_key(|(key, _)| *key);
    directions
        .into_iter()
        .map(|(_, direction)| direction)
        .collect()
}
