//! Dense pipe and random pipe material render types.

use crate::geometry;
use crate::geometry::{IVec2, Vec2};
use crate::image_util::LRect;
use crate::level::{GeoType, Level};
use crate::render::do_render::AssetStore;
use crate::render::rng::Rng;
use crate::render::seed;
use crate::render::stages::structs::LayerFrames;
use crate::render::stages::structs::SolidMatrix;

use super::DrawItem;

const CONNECTION_PATTERNS: [&str; 16] = [
    "0000", "1111", "0101", "1010", "0001", "1000", "0100", "0010", "1001", "1100", "0110", "0011",
    "1011", "1101", "1110", "0111",
];

fn circuit_connection(rng: &mut Rng) -> (i32, i32) {
    if rng.random(2) == 1 {
        (rng.random(2) - 1, rng.random(2) - 1)
    } else if rng.random(2) == 1 {
        (1, 0)
    } else {
        (0, 1)
    }
}

fn distance_to_air_dense(
    level: &Level,
    layer: usize,
    x: usize,
    y: usize,
) -> i32 {
    let previous = layer.saturating_sub(1).min(2);
    for dist in 1..=7 {
        for (dx, dy) in [
            (-1, 0),
            (-1, -1),
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
        ] {
            let nx = x as i32 + dx * dist;
            let ny = y as i32 + dy * dist;
            if level.cell_geo(IVec2::new(nx, ny), layer) != GeoType::Solid
                && level.cell_geo(IVec2::new(nx, ny), previous) != GeoType::Solid
            {
                return dist;
            }
        }
    }
    8
}

fn start_layer(level: &Level, layer: usize, x: usize, y: usize) -> i32 {
    let distance = distance_to_air_dense(level, layer, x, y);
    let mut push_in = 6 - distance - i32::from(layer == 0) - 3 * i32::from(layer == 2);
    let lower = -4 * i32::from(layer > 0) - 5 * i32::from(layer == 2);
    let upper = 9 - 5 * i32::from(layer == 0);
    push_in = push_in.clamp(lower, upper);
    layer as i32 * 10 + push_in
}

fn image_for_dense(mat: &str) -> String {
    match mat {
        "Shallow Circuits" => "circuitsImage".to_owned(),
        "Shallow Dense Pipes" => "dense PipesImage".to_owned(),
        _ => format!("{mat}image"),
    }
}

pub(super) fn draw_dense_pipes(
    frames: &mut LayerFrames,
    level: &Level,
    solid_matrix: &SolidMatrix,
    layer: usize,
    item: DrawItem,
    mat: &str,
    material_fixes: bool,
    rng: &mut Rng,
    assets: &mut AssetStore
) {
    let mut scope = rng.scoped(seed::for_cell(
        level.tile_seed as u32,
        level.get_width(),
        layer,
        item.ax,
        item.ay,
    ));
    let rng = &mut *scope;
    let cell = level.get_level_cell(layer, item.ax, item.ay);
    let pos = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
    let mut start = start_layer(level, layer, item.ax, item.ay);
    if mat == "Shallow Circuits" || mat == "Shallow Dense Pipes" {
        start = layer as i32 * 10;
    }
    let end = layer as i32 * 10 + 9;
    let image_name = image_for_dense(mat);
    let image = assets.load_member(&image_name);
    let dest = LRect {
        l: pos.x as i32 - 20,
        t: pos.y as i32 - 20,
        r: pos.x as i32 + 20,
        b: pos.y as i32 + 20,
    };

    if cell.geo as i32 > 1 {
        let geo = cell.geo as i32;
        let mut var = 16;
        match geo {
            2 => var = 20,
            3 => var = 19,
            4 => var = 17,
            5 => var = 18,
            6 if material_fixes => var = 21,
            9 if material_fixes => var = 22,
            _ => {}
        }
        let src = LRect {
            l: (var - 1) * 40,
            t: 1,
            r: var * 40,
            b: 41,
        };
        for abs in start.max(0)..=end {
            if let Some(target) = layer_by_absolute(frames, abs) {
                target.paint(image.as_ref(), src, dest, None);
            }
        }
        return;
    }

    let (left_geo, right_geo, top_geo, bottom_geo) = (
        level.cell_geo(IVec2::new(item.ax as i32 - 1, item.ay as i32), layer) as i32,
        level.cell_geo(IVec2::new(item.ax as i32 + 1, item.ay as i32), layer) as i32,
        level.cell_geo(IVec2::new(item.ax as i32, item.ay as i32 - 1), layer) as i32,
        level.cell_geo(IVec2::new(item.ax as i32, item.ay as i32 + 1), layer) as i32,
    );
    let left_start = start_layer(level, layer, item.ax.saturating_sub(1), item.ay);
    let right_start = start_layer(level, layer, item.ax + 1, item.ay);
    let top_start = start_layer(level, layer, item.ax, item.ay.saturating_sub(1));
    let bottom_start = start_layer(level, layer, item.ax, item.ay + 1);

    let shallow = mat == "Shallow Circuits" || mat == "Shallow Dense Pipes";
    for abs in start.max(0)..=end {
        let left_conn = circuit_connection(rng);
        let right_conn = circuit_connection(rng);
        let top_conn = circuit_connection(rng);
        let bottom_conn = circuit_connection(rng);
        let use_start = |start: i32| {
            if shallow { 1 } else { i32::from(start <= abs) }
        };
        let mut left = i32::from(solid_matrix.solid_at(
            IVec2::new(item.ax as i32 - 1, item.ay as i32),
            layer,
        )) * left_conn.0
            * use_start(left_start);
        let mut right = i32::from(solid_matrix.solid_at(
            IVec2::new(item.ax as i32 + 1, item.ay as i32),
            layer,
        )) * right_conn.0
            * use_start(right_start);
        let mut top = i32::from(solid_matrix.solid_at(
            IVec2::new(item.ax as i32, item.ay as i32 - 1),
            layer,
        )) * top_conn.1
            * use_start(top_start);
        let mut bottom = i32::from(solid_matrix.solid_at(
            IVec2::new(item.ax as i32, item.ay as i32 + 1),
            layer,
        )) * bottom_conn.1
            * use_start(bottom_start);

        if shallow {
            if left_geo > 1 {
                left = 1;
            }
            if right_geo > 1 {
                right = 1;
            }
            if top_geo > 1 {
                top = 1;
            }
            if bottom_geo > 1 {
                bottom = 1;
            }
        } else {
            if left_geo > 1 && (!material_fixes || left_geo != 9) {
                left = 1;
            }
            if right_geo > 1 && (!material_fixes || right_geo != 9) {
                right = 1;
            }
            if top_geo > 1 && (!material_fixes || top_geo != 9) {
                top = 1;
            }
            if bottom_geo > 1 && (!material_fixes || bottom_geo != 9) {
                bottom = 1;
            }
        }

        let key = format!("{left}{top}{right}{bottom}");
        let var = CONNECTION_PATTERNS
            .iter()
            .position(|pattern| *pattern == key)
            .map_or(1, |index| index as i32 + 1);
        let rand = if mat == "Circuits" || mat == "Shallow Circuits" {
            rng.random(5)
        } else {
            1
        };
        let src = LRect {
            l: (var - 1) * 40,
            t: 1 + (rand - 1) * 40,
            r: var * 40,
            b: 1 + rand * 40,
        };
        if let Some(target) = layer_by_absolute(frames, abs) {
            target.paint(image.as_ref(), src, dest, None);
        }
    }
}

fn layer_by_absolute(
    frames: &mut LayerFrames,
    index: i32,
) -> Option<&mut crate::image_util::ImageRGB> {
    if index < 0 || index >= 30 {
        None
    } else {
        Some(&mut frames.layers[index as usize])
    }
}

pub(super) fn draw_random_pipes(
    frames: &mut LayerFrames,
    level: &Level,
    solid_matrix: &SolidMatrix,
    layer: usize,
    item: DrawItem,
    mat: &str,
    rng: &mut Rng,
    assets: &mut AssetStore
) {
    let mut scope = rng.scoped(seed::for_cell(
        level.tile_seed as u32,
        level.get_width(),
        layer,
        item.ax,
        item.ay,
    ));
    let rng = &mut *scope;
    let cell = level.get_level_cell(layer, item.ax, item.ay);
    let pos = geometry::tile_center(Vec2::new(item.q as f32, item.c as f32));
    let image = assets.load_member(&format!("{mat}Image2"));
    let dest = LRect {
        l: pos.x as i32 - 10,
        t: pos.y as i32 - 10,
        r: pos.x as i32 + 10,
        b: pos.y as i32 + 10,
    };

    let geo = cell.geo as i32;
    if geo > 1 {
        let mut var = 16;
        match geo {
            2 => var = 20,
            3 => var = 19,
            4 => var = 17,
            5 => var = 18,
            6 => var = if rng.random(2) == 1 { 21 } else { 25 },
            9 => var = 22,
            _ => {}
        }
        if geo == 6 {
            for ld in 0..=9 {
                let src = LRect {
                    l: (var - 1) * 20,
                    t: 20 * ld,
                    r: var * 20,
                    b: 20 * (ld + 1),
                };
                frames
                    .layer_mut(layer, ld as usize)
                    .paint(image.as_ref(), src, dest, None);
            }
        } else {
            for ld in 0..=2 {
                let src = LRect {
                    l: (var - 1) * 20,
                    t: 20 * ld,
                    r: var * 20,
                    b: 20 * (ld + 1),
                };
                frames
                    .layer_mut(layer, ld as usize)
                    .paint(image.as_ref(), src, dest, None);
            }
            let src = LRect {
                l: (var - 1) * 20,
                t: 60,
                r: var * 20,
                b: 80,
            };
            for depth in 3..=6 {
                frames
                    .layer_mut(layer, depth)
                    .paint(image.as_ref(), src, dest, None);
            }
            for ld in 4..=6 {
                let src = LRect {
                    l: (var - 1) * 20,
                    t: 20 * ld,
                    r: var * 20,
                    b: 20 * (ld + 1),
                };
                frames
                    .layer_mut(layer, (ld + 3) as usize)
                    .paint(image.as_ref(), src, dest, None);
            }
        }
        return;
    }

    let (left_geo, right_geo, top_geo, bottom_geo) = (
        level.cell_geo(IVec2::new(item.ax as i32 - 1, item.ay as i32), layer) as i32,
        level.cell_geo(IVec2::new(item.ax as i32 + 1, item.ay as i32), layer) as i32,
        level.cell_geo(IVec2::new(item.ax as i32, item.ay as i32 - 1), layer) as i32,
        level.cell_geo(IVec2::new(item.ax as i32, item.ay as i32 + 1), layer) as i32,
    );
    let left_conn = circuit_connection(rng);
    let right_conn = circuit_connection(rng);
    let top_conn = circuit_connection(rng);
    let bottom_conn = circuit_connection(rng);
    let mut left = i32::from(solid_matrix.solid_at(
        IVec2::new(item.ax as i32 - 1, item.ay as i32),
        layer,
    )) * left_conn.0;
    let mut right = i32::from(solid_matrix.solid_at(
        IVec2::new(item.ax as i32 + 1, item.ay as i32),
        layer,
    )) * right_conn.0;
    let mut top = i32::from(solid_matrix.solid_at(
        IVec2::new(item.ax as i32, item.ay as i32 - 1),
        layer,
    )) * top_conn.1;
    let mut bottom = i32::from(solid_matrix.solid_at(
        IVec2::new(item.ax as i32, item.ay as i32 + 1),
        layer,
    )) * bottom_conn.1;
    if left_geo > 1 && left_geo != 9 {
        left = 1;
    }
    if right_geo > 1 && right_geo != 9 {
        right = 1;
    }
    if top_geo > 1 && top_geo != 9 {
        top = 1;
    }
    if bottom_geo > 1 && bottom_geo != 9 {
        bottom = 1;
    }
    let key = format!("{left}{top}{right}{bottom}");
    let mut var = CONNECTION_PATTERNS
        .iter()
        .position(|pattern| *pattern == key)
        .map_or(1, |index| index as i32 + 1);
    if var == 3 {
        var = if rng.random(2) == 1 { 3 } else { 23 };
    } else if var == 4 {
        var = if rng.random(2) == 1 { 4 } else { 24 };
    } else if var == 1 {
        var = [1, 26, 27][(rng.random(3) - 1) as usize];
    }
    for ld in 0..=2 {
        let src = LRect {
            l: (var - 1) * 20,
            t: 20 * ld,
            r: var * 20,
            b: 20 * (ld + 1),
        };
        frames
            .layer_mut(layer, ld as usize)
            .paint(image.as_ref(), src, dest, None);
    }
    let src = LRect {
        l: (var - 1) * 20,
        t: 60,
        r: var * 20,
        b: 80,
    };
    for depth in 3..=6 {
        frames
            .layer_mut(layer, depth)
            .paint(image.as_ref(), src, dest, None);
    }
    for ld in 4..=6 {
        let src = LRect {
            l: (var - 1) * 20,
            t: 20 * ld,
            r: var * 20,
            b: 20 * (ld + 1),
        };
        frames
            .layer_mut(layer, (ld + 3) as usize)
            .paint(image.as_ref(), src, dest, None);
    }
}
