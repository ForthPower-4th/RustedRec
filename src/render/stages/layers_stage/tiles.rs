//! Material render types that draw the level's tile-database records.

use std::collections::HashSet;

use anyhow::Result;

use crate::database;
use crate::database::tile_database::{Tile, TileCategory};
use crate::image_util::ImageRGB;
use crate::level::Level;
use crate::render::rng::Rng;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::IVec2;
use crate::render::do_render::AssetStore;
use super::{DrawItem, draw_tile_image};

pub(super) fn category(name: &str) -> Option<&'static TileCategory> {
    database::tile_database()
        .categories()
        .iter()
        .find(|category| category.name.eq_ignore_ascii_case(name))
}

pub(super) fn draw_tile_at(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    camera_tile_pos: IVec2,
    pos: IVec2,
    tile: &'static Tile,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    draw_tile_at_inner(frames, None, level, layer, camera_tile_pos, pos, tile, rng, assets)
}

pub(super) fn draw_tile_at_front(
    frames: &mut LayerFrames,
    front: &mut ImageRGB,
    level: &Level,
    layer: usize,
    camera_tile_pos: IVec2,
    pos: IVec2,
    tile: &'static Tile,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    draw_tile_at_inner(
        frames,
        Some(front),
        level,
        layer,
        camera_tile_pos,
        pos,
        tile,
        rng, assets
    )
}

fn draw_tile_at_inner(
    frames: &mut LayerFrames,
    front: Option<&mut ImageRGB>,
    level: &Level,
    layer: usize,
    camera_tile_pos: IVec2,
    pos: IVec2,
    tile: &'static Tile,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let q = pos.x - camera_tile_pos.x;
    let c = pos.y - camera_tile_pos.y;
    if q < 0 || c < 0 {
        return Ok(());
    }
    let item = DrawItem {
        layer,
        q: q as usize,
        c: c as usize,
        ax: pos.x as usize,
        ay: pos.y as usize,
        tile: Some(tile),
    };
    let image = assets.load_member(tile.name.as_str());
    draw_tile_image(
        frames,
        front,
        level,
        image.as_ref(),
        item,
        layer,
        camera_tile_pos,
        rng, assets,
        0
    )
}

fn missing_stone(slot: usize, category: Option<&'static TileCategory>) -> Option<&'static Tile> {
    let category = category?;
    let index = match slot {
        2 => 0,
        3 => 1,
        4 => 3,
        5 => 2,
        6 => 4,
        _ => return None,
    };
    category.tiles().get(index)
}

fn is_solid_same_material(level: &Level, layer: usize, pos: IVec2, material: &str) -> bool {
    let x = pos.x.clamp(0, level.get_width() as i32 - 1);
    let y = pos.y.clamp(0, level.get_height() as i32 - 1);
    let cell = level.get_level_cell(layer, x as usize, y as usize);
    if cell.geo != crate::level::GeoType::Solid {
        return false;
    }
    database::material_database()
        .name_eq_ignore_ascii_case(level.material_id(cell), material)
        .unwrap_or(false)
}

fn remove_position(positions: &mut Vec<IVec2>, pos: IVec2) {
    if let Some(index) = positions.iter().position(|value| *value == pos) {
        positions.remove(index);
    }
}

fn corner_contains(corners: &[Vec<IVec2>; 4], pos: IVec2) -> bool {
    corners.iter().any(|corner| corner.contains(&pos))
}

fn attempt_draw_temple_stone(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    camera_tile_pos: IVec2,
    tiles: &'static [Tile],
    pos: IVec2,
    positions: &mut Vec<IVec2>,
    corners: &mut [Vec<IVec2>; 4],
    rng: &mut Rng,
    assets : &mut AssetStore
) -> Result<()> {
    const OCCUPY: [(i32, i32); 8] = [
        (-1, 0),
        (0, -1),
        (0, 0),
        (0, 1),
        (1, -1),
        (1, 0),
        (1, 1),
        (2, 0),
    ];
    if !OCCUPY.iter().all(|(dx, dy)| {
        is_solid_same_material(level, layer, pos + IVec2::new(*dx, *dy), "Temple Stone")
    }) {
        return Ok(());
    }
    draw_tile_at(frames, level, layer, camera_tile_pos, pos, &tiles[1], rng, assets)?;
    corners[0].push(pos + IVec2::new(-1, -1));
    corners[1].push(pos + IVec2::new(2, -1));
    corners[2].push(pos + IVec2::new(2, 1));
    corners[3].push(pos + IVec2::new(-1, 1));
    for (dx, dy) in OCCUPY {
        remove_position(positions, pos + IVec2::new(dx, dy));
    }
    Ok(())
}

fn stone_pass(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    mut items: Vec<DrawItem>,
    material: &str,
    camera_tile_pos: IVec2,
    material_fixes: bool,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let missing = category("LB Missing Stone");
    if material_fixes {
        for index in (0..items.len()).rev() {
            let item = items[index];
            let geo = level.get_level_cell(layer, item.ax, item.ay).geo as i32;
            if (2..=6).contains(&geo) {
                if let Some(tile) = missing_stone(geo as usize, missing) {
                    draw_tile_at(
                        frames,
                        level,
                        layer,
                        camera_tile_pos,
                        IVec2::new(item.ax as i32, item.ay as i32),
                        tile,
                        rng, assets
                    )?;
                    items.remove(index);
                }
            } else if matches!(geo, 0 | 7 | 8 | 9) {
                items.remove(index);
            }
        }
    }
    if items.is_empty() {
        return Ok(());
    }

    let Some(stone) = category("Stone") else {
        return Ok(());
    };
    let tiles = stone.tiles();
    if tiles.len() < 2 {
        return Ok(());
    }

    let mut positions: Vec<IVec2> = items
        .iter()
        .map(|item| IVec2::new(item.ax as i32, item.ay as i32))
        .collect();
    let mut positions_set: HashSet<IVec2> = positions.iter().copied().collect();
    let mut deleted: HashSet<IVec2> = HashSet::new();

    if material.eq_ignore_ascii_case("Chaotic Stone") {
        for pos in positions.clone() {
            if deleted.contains(&pos) {
                continue;
            }
            let mut neighbours = 0;
            for dir in [IVec2::new(1, 0), IVec2::new(0, 1), IVec2::new(1, 1)] {
                let p = pos + dir;
                if positions_set.contains(&p) && !deleted.contains(&p) {
                    neighbours += 1;
                }
            }
            if neighbours == 3 {
                draw_tile_at(frames, level, layer, camera_tile_pos, pos, &tiles[1], rng, assets)?;
                for dir in [IVec2::new(1, 0), IVec2::new(0, 1), IVec2::new(1, 1)] {
                    deleted.insert(pos + dir);
                }
                deleted.insert(pos);
            }
        }
    } else if material.eq_ignore_ascii_case("Tiled Stone") {
        for pos in positions.clone() {
            if deleted.contains(&pos) {
                continue;
            }
            if pos.y % 2 != 0 {
                continue;
            }
            let extra = if pos.y % 4 == 1 { 1 } else { 0 };
            if (pos.x + extra) % 2 != 0 {
                continue;
            }
            let mut neighbours = 0;
            for dir in [IVec2::new(1, 0), IVec2::new(0, 1), IVec2::new(1, 1)] {
                let p = pos + dir;
                if positions_set.contains(&p) && !deleted.contains(&p) {
                    neighbours += 1;
                }
            }
            if neighbours == 3 {
                draw_tile_at(frames, level, layer, camera_tile_pos, pos, &tiles[1], rng, assets)?;
                for dir in [IVec2::new(1, 0), IVec2::new(0, 1), IVec2::new(1, 1)] {
                    deleted.insert(pos + dir);
                }
                deleted.insert(pos);
            }
        }
    }

    if !deleted.is_empty() {
        positions.retain(|position| !deleted.contains(position));
        positions_set.retain(|position| !deleted.contains(position));
    }

    while !positions.is_empty() {
        let index = (rng.random(positions.len() as i32) - 1) as usize;
        let pos = positions.remove(index);
        positions_set.remove(&pos);
        draw_tile_at(frames, level, layer, camera_tile_pos, pos, &tiles[0], rng, assets)?;
    }
    Ok(())
}

fn temple_stone(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    camera_tile_pos: IVec2,
    material_fixes: bool,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let Some(tile_category) = category("Temple Stone") else {
        return Ok(());
    };
    let tiles = tile_category.tiles();
    if tiles.len() < 9 {
        return Ok(());
    }
    let positions: Vec<IVec2> = items
        .iter()
        .map(|item| IVec2::new(item.ax as i32, item.ay as i32))
        .collect();
    let mut tls = positions.clone();
    let tls2 = positions;

    for pos in tls.clone().iter().rev() {
        let geo = level
            .get_level_cell(layer, pos.x as usize, pos.y as usize)
            .geo as i32;
        let tile_index = match geo {
            2 => Some(5),
            3 => Some(4),
            4 => Some(6),
            5 => Some(7),
            _ => None,
        };
        if let Some(tile_index) = tile_index {
            draw_tile_at(
                frames,
                level,
                layer,
                camera_tile_pos,
                *pos,
                &tiles[tile_index],
                rng, assets
            )?;
            remove_position(&mut tls, *pos);
        } else if matches!(geo, 0 | 7 | 8) || (geo == 9 && material_fixes) {
            remove_position(&mut tls, *pos);
        }
    }

    let mut corners: [Vec<IVec2>; 4] = std::array::from_fn(|_| Vec::new());
    for pos in tls2 {
        if (pos.y % 4 == 0 && pos.x % 6 == 0) || (pos.y % 4 == 2 && pos.x % 6 == 3) {
            attempt_draw_temple_stone(
                frames,
                level,
                layer,
                camera_tile_pos,
                tiles,
                pos,
                &mut tls,
                &mut corners,
                rng, assets
            )?;
        }
    }
    let remove_first: Vec<IVec2> = corners[0]
        .iter()
        .copied()
        .filter(|pos| corners[2].contains(pos))
        .collect();
    for pos in remove_first {
        remove_position(&mut tls, pos);
    }
    let remove_second: Vec<IVec2> = corners[1]
        .iter()
        .copied()
        .filter(|pos| corners[3].contains(pos))
        .collect();
    for pos in remove_second {
        remove_position(&mut tls, pos);
    }

    const OCCUPY: [(i32, i32); 6] = [(-1, 0), (-1, 1), (0, 0), (0, 1), (1, 0), (1, 1)];
    while !tls.is_empty() {
        let index = (rng.random(tls.len() as i32) - 1) as usize;
        let pos = tls[index];
        let mut drawn = false;
        let mut tile_index = None;
        if corners[0].contains(&pos) {
            tile_index = Some(6);
        } else if corners[1].contains(&pos) {
            tile_index = Some(7);
        } else if corners[2].contains(&pos) {
            tile_index = Some(4);
        } else if corners[3].contains(&pos) {
            tile_index = Some(5);
        }
        if let Some(tile_index) = tile_index {
            draw_tile_at(
                frames,
                level,
                layer,
                camera_tile_pos,
                pos,
                &tiles[tile_index],
                rng, assets
            )?;
            drawn = true;
        }
        if !drawn {
            let mut legal = true;
            for (dx, dy) in OCCUPY {
                let occupied = pos + IVec2::new(dx, dy);
                if !is_solid_same_material(level, layer, occupied, "Temple Stone")
                    || !tls.contains(&occupied)
                    || corner_contains(&corners, occupied)
                {
                    legal = false;
                    break;
                }
            }
            if legal {
                draw_tile_at(frames, level, layer, camera_tile_pos, pos, &tiles[8], rng, assets)?;
                for (dx, dy) in OCCUPY {
                    remove_position(&mut tls, pos + IVec2::new(dx, dy));
                }
                drawn = true;
            }
        }
        if !drawn {
            let left = pos + IVec2::new(-1, 0);
            let right = pos + IVec2::new(1, 0);
            if is_solid_same_material(level, layer, left, "Temple Stone")
                && tls.contains(&left)
                && !corner_contains(&corners, left)
            {
                draw_tile_at(frames, level, layer, camera_tile_pos, left, &tiles[2], rng, assets)?;
                remove_position(&mut tls, left);
            } else if is_solid_same_material(level, layer, right, "Temple Stone")
                && tls.contains(&right)
                && !corner_contains(&corners, right)
            {
                draw_tile_at(frames, level, layer, camera_tile_pos, pos, &tiles[2], rng, assets)?;
                remove_position(&mut tls, right);
            } else {
                draw_tile_at(frames, level, layer, camera_tile_pos, pos, &tiles[3], rng, assets)?;
            }
        }
        remove_position(&mut tls, pos);
    }
    Ok(())
}

fn geometry_tiles(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    camera_tile_pos: IVec2,
    category_name: &str,
    require_material_fixes: bool,
    material_fixes: bool,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let Some(tile_category) = category(category_name) else {
        return Ok(());
    };
    let tiles = tile_category.tiles();
    if tiles.is_empty() {
        return Ok(());
    }
    for item in items.iter().rev() {
        let pos = IVec2::new(item.ax as i32, item.ay as i32);
        let geo = level.get_level_cell(layer, item.ax, item.ay).geo as i32;
        if geo == 1 {
            draw_tile_at(frames, level, layer, camera_tile_pos, pos, &tiles[0], rng, assets)?;
        } else if (2..=6).contains(&geo) && (!require_material_fixes || material_fixes) {
            let tile_index = match geo {
                2 => Some(1),
                3 => Some(2),
                4 => Some(4),
                5 => Some(3),
                6 => Some(5),
                _ => None,
            };
            if let Some(tile_index) = tile_index.and_then(|index| tiles.get(index)) {
                draw_tile_at(frames, level, layer, camera_tile_pos, pos, tile_index, rng, assets)?;
            }
        }
    }
    Ok(())
}

fn missing_geometry_tiles(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    camera_tile_pos: IVec2,
    category_name: &str,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let Some(tile_category) = category(category_name) else {
        return Ok(());
    };
    let tiles = tile_category.tiles();
    for item in items.iter().rev() {
        let pos = IVec2::new(item.ax as i32, item.ay as i32);
        let geo = level.get_level_cell(layer, item.ax, item.ay).geo as i32;
        let tile_index = match geo {
            2 => Some(1),
            3 => Some(2),
            4 => Some(4),
            5 => Some(3),
            6 => Some(5),
            _ => None,
        };
        if let Some(tile_index) = tile_index.and_then(|index| tiles.get(index)) {
            draw_tile_at(frames, level, layer, camera_tile_pos, pos, tile_index, rng, assets )?;
        }
    }
    Ok(())
}

fn bricks_3d(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    camera_tile_pos: IVec2,
    material_fixes: bool,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    geometry_tiles(
        frames,
        level,
        layer,
        items,
        camera_tile_pos,
        "LB Missing 3DBricks",
        true,
        material_fixes,
        rng, assets
    )
}

fn mosaic_4(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    camera_tile_pos: IVec2,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    geometry_tiles(
        frames,
        level,
        layer,
        items,
        camera_tile_pos,
        "LB 4Mosaic",
        false,
        true,
        rng, assets
    )
}

fn dune_sand(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    camera_tile_pos: IVec2,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    let mut tiles: Vec<&'static Tile> = Vec::new();
    for tile_category in database::tile_database().categories() {
        for tile in tile_category.tiles() {
            if tile.type_ == crate::database::tile_database::TileType::VoxelStructSandType
                && tile.width == 1
                && tile.height == 1
            {
                tiles.push(tile);
            }
        }
    }
    if tiles.is_empty() {
        return Ok(());
    }
    for item in items.iter().rev() {
        if level.get_level_cell(layer, item.ax, item.ay).geo != crate::level::GeoType::Solid {
            continue;
        }
        let pos = IVec2::new(item.ax as i32, item.ay as i32);
        let index = (rng.random(tiles.len() as i32) - 1) as usize;
        draw_tile_at(
            frames,
            level,
            layer,
            camera_tile_pos,
            pos,
            tiles[index],
            rng, assets
        )?;
    }
    Ok(())
}

pub(super) fn draw(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[DrawItem],
    material: &str,
    camera_tile_pos: IVec2,
    material_fixes: bool,
    rng: &mut Rng,
    assets: &mut AssetStore
) -> Result<()> {
    if material.eq_ignore_ascii_case("Tiled Stone")
        || material.eq_ignore_ascii_case("Chaotic Stone")
    {
        return stone_pass(
            frames,
            level,
            layer,
            items.to_vec(),
            material,
            camera_tile_pos,
            material_fixes,
            rng, assets
        );
    }
    if material.eq_ignore_ascii_case("Temple Stone") {
        return temple_stone(
            frames,
            level,
            layer,
            items,
            camera_tile_pos,
            material_fixes,
            rng, assets
        );
    }
    if material.eq_ignore_ascii_case("3DBricks") {
        return bricks_3d(
            frames,
            level,
            layer,
            items,
            camera_tile_pos,
            material_fixes,
            rng, assets
        );
    }
    if material.eq_ignore_ascii_case("4Mosaic") {
        return mosaic_4(frames, level, layer, items, camera_tile_pos, rng, assets);
    }
    if material.eq_ignore_ascii_case("Dune Sand") {
        return dune_sand(frames, level, layer, items, camera_tile_pos, rng, assets);
    }
    if material.eq_ignore_ascii_case("Random Machines 2")
        || material.eq_ignore_ascii_case("Small Machines")
    {
        return missing_geometry_tiles(
            frames,
            level,
            layer,
            items,
            camera_tile_pos,
            "LB Missing Machine",
            rng, assets
        );
    }
    if material.eq_ignore_ascii_case("Random Metal")
        || material.eq_ignore_ascii_case("Random Metals")
    {
        missing_geometry_tiles(
            frames,
            level,
            layer,
            items,
            camera_tile_pos,
            "LB Missing Metal",
            rng, assets
        )?;
        return super::random_metal::draw(
            frames,
            level,
            layer,
            items,
            camera_tile_pos,
            material,
            rng, assets
        );
    }
    if material.eq_ignore_ascii_case("Chaotic Stone 2") {
        missing_geometry_tiles(
            frames,
            level,
            layer,
            items,
            camera_tile_pos,
            "LB Missing Stone",
            rng, assets
        )?;
        return super::chaotic_stone::draw(
            frames,
            level,
            layer,
            items,
            camera_tile_pos,
            rng, assets
        );
    }
    if material.eq_ignore_ascii_case("Chaotic Greeble") {
        return super::chaotic_greeble::draw(
            frames,
            level,
            layer,
            items,
            camera_tile_pos,
            rng, assets
        );
    }
    Ok(())
}
