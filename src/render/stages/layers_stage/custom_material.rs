//! Custom-enabled materials. These are `CustomUnified` materials defined in
//! `data/Materials/Init.txt` and drawn from `Materials/<name>*.png`.

use crate::database::loader;
use crate::database::material_database::{MaterialInfo, MaterialTexture};
use crate::level::Level;
use crate::render::rng::Rng;
use crate::geometry::{TILE_SIZE, Vec2};
use crate::render::stages::structs::{LAYER_COUNT, LayerFrames};

use super::DrawItem;

fn erase_slope(image: &mut crate::image_util::ImageRGB, geo: i32, dest: crate::image_util::LRect) {
    let left = dest.l as f32;
    let top = dest.t as f32;
    let right = dest.r as f32;
    let bottom = dest.b as f32;
    let triangle = match geo {
        2 => Some((
            Vec2::new(right, bottom),
            Vec2::new(left, top),
            Vec2::new(right, top),
        )),
        3 => Some((
            Vec2::new(left, bottom),
            Vec2::new(right, top),
            Vec2::new(left, top),
        )),
        4 => Some((
            Vec2::new(right, top),
            Vec2::new(left, bottom),
            Vec2::new(right, bottom),
        )),
        5 => Some((
            Vec2::new(left, top),
            Vec2::new(right, bottom),
            Vec2::new(left, bottom),
        )),
        _ => None,
    };
    if let Some((a, b, c)) = triangle {
        image.fill_triangle(a, b, c, crate::image_util::ColorRGB::WHITE);
    }
}

fn same_material_open(level: &Level, layer: usize, x: i32, y: i32, name: &str) -> bool {
    if x < 0 || y < 0 || x >= level.get_width() as i32 || y >= level.get_height() as i32 {
        return false;
    }
    let cell = level.get_level_cell(layer, x as usize, y as usize);
    if !(1..=5).contains(&(cell.geo as i32)) {
        return false;
    }
    let material = level.material_id(cell);
    crate::database::material_database()
        .get(material)
        .is_some_and(|info| info.name.eq_ignore_ascii_case(name))
}

fn draw_texture(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    info: &MaterialInfo,
) -> bool {
    let Some(texture) = &info.texture else {
        return false;
    };
    let texture_name = format!("{}Texture", info.name);
    if !loader().has_member(&texture_name) {
        return false;
    }
    let image = loader().load_member(&texture_name);
    let size_w = texture.sz.x as i32;
    let size_h = texture.sz.y as i32;
    if size_w <= 0 || size_h <= 0 {
        return false;
    }
    let repeat_l: &[usize] = if texture.repeat_l.is_empty() {
        &[1]
    } else {
        &texture.repeat_l
    };
    let texture_on_floor = texture
        .tags
        .iter()
        .any(|tag| tag.eq_ignore_ascii_case("textureOnFloor"));
    let tile_size = TILE_SIZE as i32;

    for item in items {
        let geo = level.get_level_cell(layer, item.ax, item.ay).geo as i32;
        if !(1..=6).contains(&geo) {
            continue;
        }
        if geo == 6 && !texture_on_floor {
            continue;
        }
        let dest = crate::image_util::LRect {
            l: item.q as i32 * tile_size,
            t: item.c as i32 * tile_size,
            r: (item.q as i32 + 1) * tile_size,
            b: (item.c as i32 + 1) * tile_size,
        };
        let world_x = item.ax as i32 + 1;
        let world_y = item.ay as i32 + 1;
        let source_x = (world_x % size_w) * tile_size;
        let source_y = (world_y % size_h) * tile_size + 1;
        let mut depth = layer * 10;
        for (slice, repeat) in repeat_l.iter().enumerate() {
            let source = crate::image_util::LRect {
                l: source_x,
                t: source_y + slice as i32 * size_h * tile_size,
                r: source_x + tile_size,
                b: source_y + slice as i32 * size_h * tile_size + tile_size,
            };
            for _ in 0..*repeat {
                if depth >= LAYER_COUNT {
                    break;
                }
                frames.paint_layer(depth, image.as_ref(), source, dest, None);
                if matches!(geo, 2..=5) {
                    erase_slope(&mut frames.layers[depth], geo, dest);
                }
                if geo == 6 {
                    frames.layers[depth].fill_rect(
                        dest.l,
                        dest.t,
                        tile_size as usize,
                        (tile_size / 2) as usize,
                        crate::image_util::ColorRGB::WHITE,
                    );
                }
                depth += 1;
            }
        }
    }
    true
}

fn draw_block(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    info: &MaterialInfo,
    block: &MaterialTexture,
    rng: &mut Rng,
) -> bool {
    if !loader().has_member(&info.name) {
        return false;
    }
    let image = loader().load_member(&info.name);
    let repeat_l: &[usize] = if block.repeat_l.is_empty() {
        &[1]
    } else {
        &block.repeat_l
    };
    let rnd = block.rnd.max(1) as i32;
    let tile_size = TILE_SIZE as i32;

    for item in items {
        if level.get_level_cell(layer, item.ax, item.ay).geo as i32 != 1 {
            continue;
        }
        let left = item.q as i32 * tile_size;
        let top = item.c as i32 * tile_size;
        let right = (item.q as i32 + 1) * tile_size;
        let bottom = (item.c as i32 + 1) * tile_size;
        let rct2 = crate::image_util::LRect {
            l: left - 5,
            t: top - 5,
            r: right + 5,
            b: bottom + 5,
        };
        let variant = rng.random(rnd) - 1;
        for pass in 0..4 {
            let (pstrect, prof, mut gtatv) = match pass {
                0 => (
                    crate::image_util::LRect {
                        l: rct2.l,
                        t: rct2.t,
                        r: rct2.r - 10,
                        b: rct2.b - 10,
                    },
                    [(-1i32, 0i32), (0, -1)],
                    2,
                ),
                1 => (
                    crate::image_util::LRect {
                        l: rct2.l + 10,
                        t: rct2.t,
                        r: rct2.r,
                        b: rct2.b - 10,
                    },
                    [(1, 0), (0, -1)],
                    4,
                ),
                2 => (
                    crate::image_util::LRect {
                        l: rct2.l + 10,
                        t: rct2.t + 10,
                        r: rct2.r,
                        b: rct2.b,
                    },
                    [(1, 0), (0, 1)],
                    6,
                ),
                _ => (
                    crate::image_util::LRect {
                        l: rct2.l,
                        t: rct2.t + 10,
                        r: rct2.r - 10,
                        b: rct2.b,
                    },
                    [(-1, 0), (0, 1)],
                    8,
                ),
            };
            let id0 = same_material_open(
                level,
                layer,
                item.ax as i32 + prof[0].0,
                item.ay as i32 + prof[0].1,
                &info.name,
            );
            let id1 = same_material_open(
                level,
                layer,
                item.ax as i32 + prof[1].0,
                item.ay as i32 + prof[1].1,
                &info.name,
            );
            let gtath = if id0 && id1 {
                let diagonal = same_material_open(
                    level,
                    layer,
                    item.ax as i32 + prof[0].0 + prof[1].0,
                    item.ay as i32 + prof[0].1 + prof[1].1,
                    &info.name,
                );
                if diagonal {
                    gtatv = 2;
                    10
                } else {
                    8
                }
            } else if id0 && !id1 {
                6
            } else if !id0 && id1 {
                4
            } else {
                2
            };
            if gtath == 4 {
                if gtatv == 6 {
                    gtatv = 4;
                } else if gtatv == 8 {
                    gtatv = 2;
                }
            } else if gtath == 6 && (gtatv == 4 || gtatv == 8) {
                gtatv -= 2;
            }
            let source_base = crate::image_util::LRect {
                l: (gtath - 1) * 10 - 5 + 100 * variant,
                t: (gtatv - 1) * 10 - 5,
                r: gtath * 10 + 5 + 100 * variant,
                b: gtatv * 10 + 5,
            };
            let mut depth = layer * 10;
            for (slice, repeat) in repeat_l.iter().enumerate() {
                let source = crate::image_util::LRect {
                    l: source_base.l,
                    t: source_base.t + 80 * slice as i32,
                    r: source_base.r,
                    b: source_base.b + 80 * slice as i32,
                };
                for _ in 0..*repeat {
                    if depth >= LAYER_COUNT {
                        break;
                    }
                    frames.paint_layer(depth, image.as_ref(), source, pstrect, None);
                    depth += 1;
                }
            }
        }
    }
    true
}

fn draw_slopes(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    info: &MaterialInfo,
    slope: &MaterialTexture,
    rng: &mut Rng,
) -> bool {
    let name = format!("{}Slopes", info.name);
    if !loader().has_member(&name) {
        return false;
    }
    let image = loader().load_member(&name);
    let repeat_l: &[usize] = if slope.repeat_l.is_empty() {
        &[1]
    } else {
        &slope.repeat_l
    };
    let rnd = slope.rnd.max(1) as i32;
    let tile_size = TILE_SIZE as i32;

    for item in items {
        let geo = level.get_level_cell(layer, item.ax, item.ay).geo as i32;
        if !(2..=5).contains(&geo) {
            continue;
        }
        let dirs = match geo {
            2 => [(-1i32, 0i32), (0, 1)],
            3 => [(0, 1), (1, 0)],
            4 => [(-1, 0), (0, -1)],
            _ => [(0, -1), (1, 0)],
        };
        let left = item.q as i32 * tile_size - 5;
        let top = item.c as i32 * tile_size - 5;
        let dest = crate::image_util::LRect {
            l: left,
            t: top,
            r: (item.q as i32 + 1) * tile_size + 5,
            b: (item.c as i32 + 1) * tile_size + 5,
        };
        let variant = rng.random(rnd) - 1;
        for (ad, (dx, dy)) in dirs.iter().enumerate() {
            let mut source_x = 5 + 60 * ad as i32 + 120 * variant;
            let source_y = 5 + 30 * (geo - 2);
            if same_material_open(
                level,
                layer,
                item.ax as i32 + dx,
                item.ay as i32 + dy,
                &info.name,
            ) {
                source_x += 30;
            }
            let source_base = crate::image_util::LRect {
                l: source_x,
                t: source_y,
                r: source_x + 30,
                b: source_y + 30,
            };
            let mut depth = layer * 10;
            for (slice, repeat) in repeat_l.iter().enumerate() {
                let source = crate::image_util::LRect {
                    l: source_base.l,
                    t: source_base.t + 130 * slice as i32,
                    r: source_base.r,
                    b: source_base.b + 130 * slice as i32,
                };
                for _ in 0..*repeat {
                    if depth >= LAYER_COUNT {
                        break;
                    }
                    frames.paint_layer(depth, image.as_ref(), source, dest, None);
                    depth += 1;
                }
            }
        }
    }
    true
}

fn draw_floor(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    info: &MaterialInfo,
    floor: &MaterialTexture,
    rng: &mut Rng,
) -> bool {
    let name = format!("{}Floor", info.name);
    if !loader().has_member(&name) {
        return false;
    }
    let image = loader().load_member(&name);
    let repeat_l: &[usize] = if floor.repeat_l.is_empty() {
        &[1]
    } else {
        &floor.repeat_l
    };
    let rnd = floor.rnd.max(1) as i32;
    let tile_size = TILE_SIZE as i32;
    let vbf = tile_size * floor.bf_tiles as i32;
    let bfcal = tile_size + 40 * floor.bf_tiles as i32;

    for item in items {
        if level.get_level_cell(layer, item.ax, item.ay).geo as i32 != 6 {
            continue;
        }
        let dest = crate::image_util::LRect {
            l: item.q as i32 * tile_size - vbf,
            t: item.c as i32 * tile_size - vbf,
            r: (item.q as i32 + 1) * tile_size + vbf,
            b: (item.c as i32 + 1) * tile_size + vbf,
        };
        let variant = rng.random(rnd) - 1;
        let source_x = bfcal * variant;
        let mut depth = layer * 10;
        for (slice, repeat) in repeat_l.iter().enumerate() {
            let source = crate::image_util::LRect {
                l: source_x,
                t: 1 + bfcal * slice as i32,
                r: source_x + bfcal,
                b: 1 + bfcal * (slice as i32 + 1),
            };
            for _ in 0..*repeat {
                if depth >= LAYER_COUNT {
                    break;
                }
                frames.paint_layer(depth, image.as_ref(), source, dest, None);
                depth += 1;
            }
        }
    }
    true
}

pub(super) fn draw_unified(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    info: &MaterialInfo,
    rng: &mut Rng,
) -> anyhow::Result<bool> {
    let drew_texture = draw_texture(frames, level, layer, items, info);
    let drew_block = match &info.block {
        Some(block) => draw_block(frames, level, layer, items, info, block, rng),
        None => false,
    };
    let drew_slope = match &info.slope {
        Some(slope) => draw_slopes(frames, level, layer, items, info, slope, rng),
        None => false,
    };
    let drew_floor = match &info.floor {
        Some(floor) => draw_floor(frames, level, layer, items, info, floor, rng),
        None => false,
    };
    Ok(drew_texture || drew_block || drew_slope || drew_floor)
}
