//! Custom-enabled materials. These are `CustomUnified` materials defined in
//! `data/Materials/Init.txt` and drawn from `Materials/<name>*.png`.

use std::collections::HashSet;

use crate::database;
use crate::database::loader;
use crate::database::material_database::{
    MaterialInfo, MaterialPattern, MaterialTexture, PatternVariant,
};
use crate::database::tile_database::Tile;
use crate::geometry::{IVec2, TILE_SIZE, Vec2, slope_triangle};
use crate::image_util::{ColorRGB, Image8, ImageRGB, LRect};
use crate::level::{CustomValue, GeoType, Level};
use crate::render::rng::Rng;
use crate::render::seed;
use crate::render::stages::structs::{LAYER_COUNT, LayerFrames};

use super::{DrawItem, draw_tile_image};

fn erase_slope(image: &mut ImageRGB, geo: i32, dest: LRect) {
    if let Some((a, b, c)) = slope_triangle(geo, dest) {
        image.fill_triangle(a, b, c, ColorRGB::WHITE);
    }
}

fn fill_triangle_u8(image: &mut Image8, a: Vec2, b: Vec2, c: Vec2, value: u8) {
    let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if area.abs() <= f32::EPSILON {
        return;
    }
    let min_x = a.x.min(b.x).min(c.x).floor() as i32;
    let min_y = a.y.min(b.y).min(c.y).floor() as i32;
    let max_x = a.x.max(b.x).max(c.x).ceil() as i32;
    let max_y = a.y.max(b.y).max(c.y).ceil() as i32;
    for y in min_y.max(0)..max_y.min(image.height as i32) {
        for x in min_x.max(0)..max_x.min(image.width as i32) {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let e0 = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
            let e1 = (c.x - b.x) * (p.y - b.y) - (c.y - b.y) * (p.x - b.x);
            let e2 = (a.x - c.x) * (p.y - c.y) - (a.y - c.y) * (p.x - c.x);
            if (e0 >= 0.0 && e1 >= 0.0 && e2 >= 0.0)
                || (e0 <= 0.0 && e1 <= 0.0 && e2 <= 0.0)
            {
                image.data[y as usize * image.width + x as usize] = value;
            }
        }
    }
}

fn erase_slope_gray(image: &mut Image8, geo: i32, dest: LRect) {
    if let Some((a, b, c)) = slope_triangle(geo, dest) {
        fill_triangle_u8(image, a, b, c, 255);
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

#[derive(Clone, Copy, Default)]
struct MaterialColorTags {
    colored: bool,
    effect_a: bool,
    effect_b: bool,
}

impl MaterialColorTags {
    fn from_tags(tags: &[String]) -> Self {
        let mut result = Self::default();
        for tag in tags {
            if tag.eq_ignore_ascii_case("colored") {
                result.colored = true;
            } else if tag.eq_ignore_ascii_case("effectColorA") {
                result.effect_a = true;
            } else if tag.eq_ignore_ascii_case("effectColorB") {
                result.effect_b = true;
            }
        }
        result
    }

    fn uses_decal(self) -> bool {
        self.colored && !self.effect_a && !self.effect_b
    }
}

fn clear_decal_region(frames: &mut LayerFrames, depth: usize, geo: i32, dest: LRect) {
    let Some(decal) = frames.decals.get_mut(depth) else {
        return;
    };
    if (2..=5).contains(&geo) {
        erase_slope(decal, geo, dest);
    } else if geo == 6 {
        decal.fill_rect(
            dest.l,
            dest.t,
            TILE_SIZE,
            (TILE_SIZE / 2) as usize,
            ColorRGB::WHITE,
        );
    }
}

fn clear_gradient_region(frames: &mut LayerFrames, a: bool, depth: usize, geo: i32, dest: LRect) {
    let gradient = if a {
        frames.gradient_a.get_mut(depth)
    } else {
        frames.gradient_b.get_mut(depth)
    };
    let Some(gradient) = gradient else {
        return;
    };
    if (2..=5).contains(&geo) {
        erase_slope_gray(gradient, geo, dest);
    } else if geo == 6 {
        gradient.fill_rect(dest.l, dest.t, TILE_SIZE, (TILE_SIZE / 2) as usize, 255);
    }
}

fn write_material_colors(
    frames: &mut LayerFrames,
    depth: usize,
    image: &ImageRGB,
    color_source: LRect,
    dest: LRect,
    tags: MaterialColorTags,
    mask_geo: Option<i32>,
) {
    if tags.colored {
        frames.any_decals = true;
    }
    if tags.uses_decal() {
        frames.paint_decal(depth, image, color_source, dest, None);
        if let Some(geo) = mask_geo {
            clear_decal_region(frames, depth, geo, dest);
        }
    }
    if tags.effect_a {
        frames.paint_gradient_rect(true, depth, image, color_source, dest);
        if let Some(geo) = mask_geo {
            clear_gradient_region(frames, true, depth, geo, dest);
        }
    }
    if tags.effect_b {
        frames.paint_gradient_rect(false, depth, image, color_source, dest);
        if let Some(geo) = mask_geo {
            clear_gradient_region(frames, false, depth, geo, dest);
        }
    }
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
    let color_tags = MaterialColorTags::from_tags(&texture.tags);
    if color_tags.colored {
        frames.any_decals = true;
    }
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
            let color_source = source.shifted_x(size_w * tile_size);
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
                        ColorRGB::WHITE,
                    );
                }
                write_material_colors(
                    frames,
                    depth,
                    image.as_ref(),
                    color_source,
                    dest,
                    color_tags,
                    Some(geo),
                );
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
    let color_tags = MaterialColorTags::from_tags(&block.tags);
    let color_offset = 100 * rnd;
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
                let color_source = source.shifted_x(color_offset);
                for _ in 0..*repeat {
                    if depth >= LAYER_COUNT {
                        break;
                    }
                    frames.paint_layer(depth, image.as_ref(), source, pstrect, None);
                    write_material_colors(
                        frames,
                        depth,
                        image.as_ref(),
                        color_source,
                        pstrect,
                        color_tags,
                        None,
                    );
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
    let color_tags = MaterialColorTags::from_tags(&slope.tags);
    let color_offset = 120 * rnd;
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
                let color_source = source.shifted_x(color_offset);
                for _ in 0..*repeat {
                    if depth >= LAYER_COUNT {
                        break;
                    }
                    frames.paint_layer(depth, image.as_ref(), source, dest, None);
                    write_material_colors(
                        frames,
                        depth,
                        image.as_ref(),
                        color_source,
                        dest,
                        color_tags,
                        None,
                    );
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
    let color_tags = MaterialColorTags::from_tags(&floor.tags);
    let color_offset = bfcal * rnd;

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
            let color_source = source.shifted_x(color_offset);
            for _ in 0..*repeat {
                if depth >= LAYER_COUNT {
                    break;
                }
                frames.paint_layer(depth, image.as_ref(), source, dest, None);
                write_material_colors(
                    frames,
                    depth,
                    image.as_ref(),
                    color_source,
                    dest,
                    color_tags,
                    None,
                );
                depth += 1;
            }
        }
    }
    true
}

pub(super) fn draw_unified(
    frames: &mut LayerFrames,
    front: &mut ImageRGB,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    info: &MaterialInfo,
    camera_tile_pos: IVec2,
    rng: &mut Rng,
) -> anyhow::Result<bool> {
    if let Some(pattern) = &info.pattern {
        draw_pattern(
            frames,
            front,
            level,
            layer,
            items,
            &info.name,
            pattern,
            camera_tile_pos,
            rng,
        )?;
        return Ok(true);
    }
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

/// Port of C# `LRenderPatternMaterial` (LMats.ls).
///
/// A pattern material picks weighted tile layouts at `#pattern.#sz` intervals,
/// places the first layout whose solid cells match the level material, then
/// fills leftovers with `#tiles`. Both passes feed their occupied cells to
/// [`draw_pattern_tile`], which applies `Pattern Depth` / `Pattern Chaos`
/// depth offsets like `LDrawADepthTile`.
fn draw_pattern(
    frames: &mut LayerFrames,
    front: &mut ImageRGB,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    material_name: &str,
    pattern: &MaterialPattern,
    camera_tile_pos: IVec2,
    rng: &mut Rng,
) -> anyhow::Result<()> {
    let width = level.get_width();
    let height = level.get_height();
    let db = database::tile_database();

    // `#pattern.#tiles`: 1x1 slope/floor tiles become `geoTiles`, everything
    // else is a fallback for leftover solid cells. `geoTiles` is indexed by
    // the 1..6 geometry spec, matching C# `geoTiles[spec-1]` with 1-based
    // Lingo list indexing.
    let mut geotiles: [Option<&'static Tile>; 7] = [None; 7];
    let mut tile_selection: Vec<Option<&'static Tile>> = Vec::with_capacity(pattern.tiles.len());
    for name in pattern.tiles.iter() {
        let tile = db.get_tile(name);
        if let Some(tile) = tile {
            if tile.width == 1 && tile.height == 1 {
                let spec = tile.get_requirement(0, 0);
                if (2..=6).contains(&spec) {
                    geotiles[spec as usize] = Some(tile);
                    tile_selection.push(None);
                    continue;
                }
            }
        }
        tile_selection.push(tile);
    }

    // C# sets `the_randomSeed = tileSeed + layer` before building tlsOrdered.
    rng.set_seed(seed::for_layer(level.tile_seed as u32, layer));
    let key_range = (width + height) as i32;
    let mut ordered: Vec<(i32, IVec2)> = items
        .iter()
        .map(|item| {
            (
                rng.random(key_range),
                IVec2::new(item.ax as i32, item.ay as i32),
            )
        })
        .collect();
    ordered.sort_by_key(|(key, pos)| (*key, pos.x, pos.y));
    let tile_positions: Vec<IVec2> = ordered.iter().map(|(_, pos)| *pos).collect();

    let repeat_w = pattern.size.x.max(1) as i32;
    let repeat_h = pattern.size.y.max(1) as i32;
    let mut deleted: HashSet<IVec2> = HashSet::new();
    let mut pattern_corners: [Vec<IVec2>; 5] = std::array::from_fn(|_| Vec::new());
    let mut current_region = IVec2::new(i32::MIN, i32::MIN);
    let mut variant_order: Vec<usize> = if pattern.patterns.is_empty() {
        Vec::new()
    } else {
        vec![0]
    };

    for &tl_pos in &tile_positions {
        if deleted.contains(&tl_pos) {
            continue;
        }

        // C# works on 1-based level coordinates; convert the 0-based Rust
        // position back to that numbering for modulo and region selection.
        let q1 = tl_pos.x + 1;
        let c1 = tl_pos.y + 1;
        let mod_pos = IVec2::new(q1.rem_euclid(repeat_w), c1.rem_euclid(repeat_h));
        let region = IVec2::new(q1.div_euclid(repeat_w), c1.div_euclid(repeat_h));

        if pattern.patterns.len() > 1 && region != current_region {
            current_region = region;
            rng.set_seed(pattern_region_seed(
                level.tile_seed as u32,
                width,
                layer,
                region,
            ));
            let mut weighted: Vec<(f64, usize)> = pattern
                .patterns
                .iter()
                .enumerate()
                .map(|(index, variant)| {
                    let random_value = rng.random(65536) as f64 / 65536.0;
                    let value = random_value.powf(variant.weight as f64) * 65536.0;
                    (value, index)
                })
                .collect();
            weighted.sort_by(|(a, _), (b, _)| a.total_cmp(b));
            variant_order = weighted.into_iter().map(|(_, index)| index).collect();
        }

        for &variant_index in &variant_order {
            let variant: &PatternVariant = &pattern.patterns[variant_index];
            for entry in variant.entries.iter() {
                let Some(tile) = db.get_tile(&entry.tile) else {
                    continue;
                };
                let md = IVec2::new(tile.center_x, tile.center_y);
                let tl_offs = mod_pos - entry.offset;
                let anchor = tl_offs + md;
                if anchor.x < 0
                    || anchor.y < 0
                    || anchor.x >= tile.width as i32
                    || anchor.y >= tile.height as i32
                {
                    continue;
                }
                let draw_pos = tl_pos - tl_offs;

                let mut occupy = Vec::new();
                let mut fits = true;
                'cells: for x in 0..tile.width {
                    for y in 0..tile.height {
                        if tile.get_requirement(x, y) != 1 {
                            continue;
                        }
                        let loc = IVec2::new(x as i32, y as i32) - md;
                        let cell_pos = draw_pos + loc;
                        if !solid_same_material(level, layer, cell_pos, material_name)
                            || deleted.contains(&cell_pos)
                        {
                            fits = false;
                            break 'cells;
                        }
                        occupy.push(loc);
                    }
                }
                if !fits {
                    continue;
                }

                draw_pattern_tile(
                    frames,
                    front,
                    level,
                    layer,
                    tile,
                    draw_pos,
                    camera_tile_pos,
                    &occupy,
                    rng,
                )?;

                // Slope corners become a later slope fill, mirroring
                // `patternCorners[geo-1]`.
                for x in 0..tile.width {
                    for y in 0..tile.height {
                        let requirement = tile.get_requirement(x, y);
                        if (2..=5).contains(&requirement) {
                            let loc = IVec2::new(x as i32, y as i32) - md;
                            let corner_pos = draw_pos + loc;
                            if solid_same_material(level, layer, corner_pos, material_name) {
                                pattern_corners[requirement as usize - 1].push(corner_pos);
                            }
                            deleted.insert(corner_pos);
                        }
                    }
                }
                for occ in &occupy {
                    deleted.insert(draw_pos + *occ);
                }
                break;
            }
        }
    }

    // Draw remaining corners. C# pairs NE/SW and NW/SE corners so a cell
    // claimed by both is resolved by the first list.
    let mut corners = pattern_corners;
    let corner_tiles = [0usize, 5, 4, 3, 2];
    for corner_index in 1..=4 {
        let mut corner_positions = std::mem::take(&mut corners[corner_index]);
        let pair_index = match corner_index {
            1 => Some(4),
            2 => Some(3),
            _ => None,
        };
        let reverse = corner_index <= 2;
        if reverse {
            corner_positions.reverse();
        }
        for pos in corner_positions {
            if let Some(pair) = pair_index {
                if let Some(index) = corners[pair].iter().position(|other| *other == pos) {
                    corners[pair].remove(index);
                    continue;
                }
            }
            if let Some(tile) = geotiles[corner_tiles[corner_index]] {
                draw_pattern_tile(
                    frames,
                    front,
                    level,
                    layer,
                    tile,
                    pos,
                    camera_tile_pos,
                    &[],
                    rng,
                )?;
            }
        }
    }

    // Slopes/floors left over from patterns use `geoTiles`; solid cells go to
    // the fallback tile list.
    let mut remaining_solid = Vec::new();
    for &tl_pos in &tile_positions {
        if deleted.contains(&tl_pos) {
            continue;
        }
        let geo = level
            .get_level_cell(layer, tl_pos.x as usize, tl_pos.y as usize)
            .geo as i32;
        if geo == 1 {
            remaining_solid.push(tl_pos);
        } else if (2..=6).contains(&geo) {
            if let Some(tile) = geotiles[geo as usize] {
                draw_pattern_tile(
                    frames,
                    front,
                    level,
                    layer,
                    tile,
                    tl_pos,
                    camera_tile_pos,
                    &[],
                    rng,
                )?;
            }
            deleted.insert(tl_pos);
        }
    }

    for tl_pos in remaining_solid {
        for candidate in &tile_selection {
            let Some(tile) = *candidate else {
                continue;
            };
            let md = IVec2::new(tile.center_x, tile.center_y);
            let mut occupy = Vec::new();
            let mut fits = true;
            'cells: for x in 0..tile.width {
                for y in 0..tile.height {
                    let loc = IVec2::new(x as i32, y as i32) - md;
                    let cell_pos = tl_pos + loc;
                    if !solid_same_material(level, layer, cell_pos, material_name)
                        || deleted.contains(&cell_pos)
                    {
                        fits = false;
                        break 'cells;
                    }
                    occupy.push(loc);
                }
            }
            if !fits {
                continue;
            }
            draw_pattern_tile(
                frames,
                front,
                level,
                layer,
                tile,
                tl_pos,
                camera_tile_pos,
                &occupy,
                rng,
            )?;
            for occ in occupy {
                deleted.insert(tl_pos + occ);
            }
            break;
        }
    }

    Ok(())
}

/// Like C# `checkIfATileIsSolidAndSameMaterial`: out-of-bounds cells clamp to
/// the level edge, and a tile-occupied cell never counts as material.
fn solid_same_material(level: &Level, layer: usize, pos: IVec2, name: &str) -> bool {
    let width = level.get_width() as i32;
    let height = level.get_height() as i32;
    if width <= 0 || height <= 0 {
        return false;
    }
    let x = pos.x.clamp(0, width - 1);
    let y = pos.y.clamp(0, height - 1);
    let cell = level.get_level_cell(layer, x as usize, y as usize);
    if cell.geo != GeoType::Solid || cell.tile_head.is_some() || cell.tile.is_some() {
        return false;
    }
    database::material_database()
        .name_eq_ignore_ascii_case(level.material_id(cell), name)
        .unwrap_or(false)
}

/// C# `LDrawADepthTile` ends with
/// `dp = restrict(dp + offsL.integer, 0, 29)`. `offsL.integer` rounds
/// half-away-from-zero in Lingo.
fn draw_pattern_tile(
    frames: &mut LayerFrames,
    front: &mut ImageRGB,
    level: &Level,
    layer: usize,
    tile: &'static Tile,
    tile_pos: IVec2,
    camera_tile_pos: IVec2,
    occupy: &[IVec2],
    rng: &mut Rng,
) -> anyhow::Result<()> {
    let depth = pattern_depth_offset(level, layer, tile_pos, occupy)
        + pattern_chaos_offset(level, layer, tile_pos, rng);
    let depth_offset = depth.round() as i32;

    // The C# renderer draws every world cell and relies on image clipping;
    // keep the Rust renderer's unsigned camera-space coordinates in range.
    if tile_pos.x < camera_tile_pos.x || tile_pos.y < camera_tile_pos.y {
        return Ok(());
    }
    let item = DrawItem {
        layer,
        q: (tile_pos.x - camera_tile_pos.x) as usize,
        c: (tile_pos.y - camera_tile_pos.y) as usize,
        ax: tile_pos.x as usize,
        ay: tile_pos.y as usize,
        tile: Some(tile),
    };
    let image = loader().load_tile_asset(tile);
    draw_tile_image(
        frames,
        Some(front),
        level,
        image.as_ref(),
        item,
        layer,
        camera_tile_pos,
        rng,
        depth_offset,
    )
}

/// `Pattern Depth`: sum `matrix / 10` over the tile's occupied cells, with
/// `Decrease` subtracting and `Increase` adding, then average.
fn pattern_depth_offset(level: &Level, layer: usize, pos: IVec2, occupy: &[IVec2]) -> f32 {
    let default_occupy = [IVec2::new(0, 0)];
    let occupied: &[IVec2] = if occupy.len() <= 1 {
        &default_occupy
    } else {
        occupy
    };
    let width = level.get_width() as i32;
    let height = level.get_height() as i32;
    let mut offs = 0.0f32;
    for effect in &level.effects {
        if !effect
            .init
            .name
            .eq_ignore_ascii_case("Pattern Depth")
        {
            continue;
        }
        let selected_layer = match effect.custom_values.first() {
            Some(CustomValue::Choice(choice)) => *choice as usize + 1,
            _ => 2,
        };
        if selected_layer != layer + 1 {
            continue;
        }
        let decrease = matches!(
            effect.custom_values.get(1),
            Some(CustomValue::Choice(1))
        );
        for occ in occupied {
            let cell = pos + *occ;
            let x = cell.x.clamp(0, width - 1) as usize;
            let y = cell.y.clamp(0, height - 1) as usize;
            let value = effect.matrix.get_value(x, y) / 10.0;
            if decrease {
                offs -= value;
            } else {
                offs += value;
            }
        }
    }
    offs / occupied.len() as f32
}

/// `Pattern Chaos`: octave noise seeded per tile, scaled by the effect matrix.
fn pattern_chaos_offset(level: &Level, layer: usize, pos: IVec2, rng: &mut Rng) -> f32 {
    let width = level.get_width() as i32;
    let height = level.get_height() as i32;
    let matrix_x = pos.x.clamp(0, width - 1) as usize;
    let matrix_y = pos.y.clamp(0, height - 1) as usize;
    let mut offs = 0.0f32;

    for effect in &level.effects {
        if !effect
            .init
            .name
            .eq_ignore_ascii_case("Pattern Chaos")
        {
            continue;
        }
        if let Some(mode) = effect.layer {
            if !mode.layer_indices().contains(&layer) {
                continue;
            }
        }
        let octaves = match effect.custom_values.first() {
            Some(CustomValue::Choice(choice)) => *choice as i32 + 1,
            _ => 1,
        };
        let effect_seed = effect.seed as i64;

        // C# loc coordinates are 1-based; noise seeding uses them directly.
        let mut seed_loc = Vec2::new((pos.x + 1) as f32, (pos.y + 1) as f32);
        let mut noise = 0.0f32;
        {
            // LDrawADepthTile saves the RNG once per chaos matrix.
            let mut scope = rng.scoped(0);
            for q in 1..=octaves {
                let rand_value = if q == 1 {
                    let seed = chaos_seed(
                        effect_seed + q as i64,
                        level.get_width(),
                        seed_loc.x as i64,
                        seed_loc.y as i64,
                    );
                    scope.set_seed(seed);
                    (scope.random(10) - 5) as f32
                } else {
                    let min_x = seed_loc.x.floor();
                    let min_y = seed_loc.y.floor();
                    let max_x = min_x + 1.0;
                    let max_y = min_y + 1.0;
                    let uv_x = seed_loc.x - min_x;
                    let uv_y = seed_loc.y - min_y;
                    let qf = q as i64;
                    let min_xi = min_x as i64;
                    let min_yi = min_y as i64;
                    let max_xi = max_x as i64;
                    let max_yi = max_y as i64;

                    scope.set_seed(chaos_seed(
                        effect_seed + qf,
                        level.get_width(),
                        min_xi * qf,
                        min_yi * qf,
                    ));
                    let x0y0 = (scope.random(10) - 5) as f32;

                    scope.set_seed(chaos_seed(
                        effect_seed + qf,
                        level.get_width(),
                        max_xi * qf,
                        min_yi * qf,
                    ));
                    let x1y0 = (scope.random(10) - 5) as f32;

                    scope.set_seed(chaos_seed(
                        effect_seed + qf,
                        level.get_width(),
                        max_xi * qf,
                        max_yi * qf,
                    ));
                    let x1y1 = (scope.random(10) - 5) as f32;

                    // C# `point(minPnt.locH, maxPnt.locV * q)` multiplies only
                    // the vertical coordinate for the fourth sample.
                    scope.set_seed(chaos_seed(
                        effect_seed + qf,
                        level.get_width(),
                        min_xi,
                        max_yi * qf,
                    ));
                    let x0y1 = (scope.random(10) - 5) as f32;

                    let y0 = x0y0 + (x1y0 - x0y0) * uv_x;
                    let y1 = x0y1 + (x1y1 - x0y1) * uv_x;
                    y0 + (y1 - y0) * uv_y
                };
                noise = noise * 0.5 + rand_value / 10.0;
                seed_loc = Vec2::new(seed_loc.x * 0.5, seed_loc.y * 0.5);
            }
        }
        offs += noise * effect.matrix.get_value(matrix_x, matrix_y) / 10.0;
    }
    offs
}

/// C# `seedForTile(tile, effectSeed) = effectSeed + tile.x + tile.y * width`.
fn chaos_seed(seed: i64, width: usize, x: i64, y: i64) -> u32 {
    (seed
        .wrapping_add(x)
        .wrapping_add(y.wrapping_mul(width as i64))) as u32
}

/// C# `seedForTile(indPos, tileSeed + layer)` for pattern-region selection.
fn pattern_region_seed(tile_seed: u32, width: usize, layer: usize, region: IVec2) -> u32 {
    let seed = seed::for_layer(tile_seed, layer);
    seed.wrapping_add(region.x as u32)
        .wrapping_add((region.y as u32).wrapping_mul(width as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_pixel_black() -> ImageRGB {
        ImageRGB::filled(1, 1, ColorRGB::BLACK)
    }

    fn one_pixel_rect() -> LRect {
        LRect {
            l: 0,
            t: 0,
            r: 1,
            b: 1,
        }
    }

    #[test]
    fn colored_material_tag_writes_decal_and_enables_any_decals() {
        let image = one_pixel_black();
        let mut frames = LayerFrames::new(1, 1);
        let tags = MaterialColorTags {
            colored: true,
            effect_a: false,
            effect_b: false,
        };

        write_material_colors(
            &mut frames,
            0,
            &image,
            one_pixel_rect(),
            one_pixel_rect(),
            tags,
            None,
        );

        assert!(frames.any_decals);
        assert_eq!(frames.decals[0].data[0], ColorRGB::BLACK);
        assert_eq!(frames.gradient_a[0].data[0], 255);
        assert_eq!(frames.gradient_b[0].data[0], 255);
    }

    #[test]
    fn effect_color_tags_write_gradients_not_decal() {
        let image = one_pixel_black();
        let mut frames = LayerFrames::new(1, 1);
        let tags = MaterialColorTags {
            colored: true,
            effect_a: true,
            effect_b: true,
        };

        write_material_colors(
            &mut frames,
            0,
            &image,
            one_pixel_rect(),
            one_pixel_rect(),
            tags,
            None,
        );

        // `colored` still sets the global decal flag in C#, even when an
        // effect-color tag selects the gradient path instead of the decal path.
        assert!(frames.any_decals);
        assert_eq!(frames.decals[0].data[0], ColorRGB::WHITE);
        assert_eq!(frames.gradient_a[0].data[0], 0);
        assert_eq!(frames.gradient_b[0].data[0], 0);
    }
}
