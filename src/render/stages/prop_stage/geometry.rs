use crate::database::prop::{Prop, PropTransform};
use crate::geometry::{LRect, TILE_SIZE, Vec2, grid_pos, quad_center};

/// C# `Prop.QuadPoint` / affine transform conversion into tile units.
pub(super) fn prop_quad(prop: &Prop) -> [Vec2; 4] {
    match &prop.transform {
        PropTransform::Quad(corners) => *corners,
        PropTransform::RotatedRect {
            center,
            size,
            rotation,
        } => {
            let half = *size / 2.0;
            let (sin, cos) = rotation.sin_cos();
            let local = [
                Vec2::new(-half.x, -half.y),
                Vec2::new(half.x, -half.y),
                Vec2::new(half.x, half.y),
                Vec2::new(-half.x, half.y),
            ];
            local.map(|p| {
                Vec2::new(
                    center.x + p.x * cos as f32 - p.y * sin as f32,
                    center.y + p.x * sin as f32 + p.y * cos as f32,
                )
            })
        }
    }
}

/// The level stores prop corners in 16-per-tile units; prop rendering happens
/// in the 20-pixel tile space.
pub(super) fn prop_world_quad(prop: &Prop) -> [Vec2; 4] {
    prop_quad(prop).map(|point| point * TILE_SIZE as f32)
}

/// C# `seedfortile(givegridpos(mdpoint), settings.seed)`.
pub(super) fn seed_for_prop(midpoint: Vec2, seed: usize, width: usize) -> u32 {
    let pos = grid_pos(midpoint);
    crate::render::seed::for_tile(seed as u32, width, pos.x, pos.y)
}

/// C# `shouldthisproprender`: keep a prop if its corner radius from the
/// quad midpoint reaches the camera's visibility rectangle.
pub(super) fn should_render(quad: [Vec2; 4]) -> bool {
    let midpoint = quad_center(quad);
    let mut dig = 0.0f32;
    for point in quad {
        let distance = point.distance(midpoint);
        if distance >= dig {
            dig = distance;
        }
    }

    let closest = LRect {
        l: -50,
        t: -100,
        r: 2050,
        b: 1100,
    }
    .closest_point(midpoint);
    midpoint.distance(closest) <= dig
}
