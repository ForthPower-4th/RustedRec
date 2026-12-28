//! Chaotic Stone 2's random stone placement phase.

use std::collections::HashSet;

use anyhow::Result;

use crate::database;
use crate::level::{GeoType, Level};
use crate::render::rng::Rng;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, UVec2};
use crate::render::do_render::AssetStore;
use super::tiles;

const CHAOTIC_STONE_NAMES: [&str; 6] = [
    "Small Stone",
    "Square Stone",
    "Tall Stone",
    "Wide Stone",
    "Big Stone",
    "Big Stone Marked",
];

fn candidate(tile: &crate::database::tile_database::Tile) -> bool {
    tile.name.eq_ignore_ascii_case("Big Stone Marked")
        || CHAOTIC_STONE_NAMES
            .iter()
            .any(|name| tile.name.eq_ignore_ascii_case(name))
        || tile.tags.iter().any(|tag| {
            tag.eq_ignore_ascii_case("chaoticStone2")
                || tag.eq_ignore_ascii_case("chaoticStone2 : rare")
                || tag.eq_ignore_ascii_case("chaoticStone2 : very rare")
        })
}

pub(super) fn draw(
    frames: &mut LayerFrames,
    level: &Level,
    layer: usize,
    items: &[super::DrawItem],
    camera_tile_pos: IVec2,
    rng: &mut Rng,
    assets: &mut AssetStore,
) -> Result<()> {
    let mut anchors: Vec<UVec2> = Vec::new();
    let mut tls_block: HashSet<UVec2> = HashSet::new();
    for item in items {
        if level.get_level_cell(layer, item.ax, item.ay).geo != GeoType::Solid {
            continue;
        }
        let point = UVec2::new(item.ax, item.ay);
        anchors.push(point);
        tls_block.insert(point);
    }
    if anchors.is_empty() {
        return Ok(());
    }

    let categories = database::tile_database().categories();
    let mut stones: Vec<Vec<Vec<(usize, usize)>>> = vec![vec![Vec::new(); 9]; 9];
    let mut small_stones: Vec<(usize, usize)> = Vec::new();
    for (category_index, category) in categories.iter().enumerate() {
        for (tile_index, tile) in category.tiles().iter().enumerate() {
            if !candidate(tile) {
                continue;
            }
            if tile.width > 1 && tile.height > 1 {
                if tile.width <= 8 && tile.height <= 8 {
                    stones[tile.width][tile.height].push((category_index, tile_index));
                }
            } else {
                small_stones.push((category_index, tile_index));
            }
        }
    }

    let mut deleted: HashSet<UVec2> = HashSet::new();
    let mut remaining = anchors.clone();
    for anchor in anchors {
        if deleted.contains(&anchor) {
            continue;
        }
        let mut order: Vec<(i32, usize, usize)> = Vec::new();
        for width in 1..=8 {
            for height in 1..=8 {
                for &(category_index, tile_index) in &stones[width][height] {
                    order.push((rng.random(500), category_index, tile_index));
                }
            }
        }
        order.sort_by_key(|(key, category_index, tile_index)| (*key, *category_index, *tile_index));
        for (_, category_index, tile_index) in order {
            let tile = &categories[category_index].tiles()[tile_index];
            let mut legal = true;
            let mut required_cells: Vec<UVec2> = Vec::new();
            for a in 0..tile.width {
                for b in 0..tile.height {
                    let test_point = anchor + UVec2::new(a, b);
                    if !tls_block.contains(&test_point) {
                        legal = false;
                        break;
                    }
                    let spec = tile.get_requirement(a, b);
                    if spec > -1 {
                        if deleted.contains(&test_point) {
                            legal = false;
                            break;
                        }
                        let Ok(required_geo) = GeoType::try_from(i32::from(spec)) else {
                            legal = false;
                            break;
                        };
                        if level.cell_geo(
                            IVec2::new(test_point.x as i32, test_point.y as i32),
                            layer,
                        ) != required_geo
                        {
                            legal = false;
                            break;
                        }
                        required_cells.push(test_point);
                    }
                }
                if !legal {
                    break;
                }
            }
            if legal {
                let rare = tile
                    .tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("chaoticStone2 : rare"));
                let very_rare = tile
                    .tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("chaoticStone2 : very rare"));
                if (rare && rng.random(2) != 1)
                    || (very_rare && rng.random(4) != 1)
                    || (tile.name.eq_ignore_ascii_case("Big Stone Marked") && rng.random(2) != 1)
                {
                    legal = false;
                }
            }
            if !legal {
                continue;
            }
            let root = anchor
                + UVec2::new(
                    usize::try_from(tile.center_x).unwrap_or(0),
                    usize::try_from(tile.center_y).unwrap_or(0),
                );
            tiles::draw_tile_at(
                frames,
                level,
                layer,
                camera_tile_pos,
                IVec2::new(root.x as i32, root.y as i32),
                tile,
                rng, assets
            )?;
            for cell in required_cells {
                deleted.insert(cell);
            }
            remaining.retain(|point| !deleted.contains(point));
            break;
        }
    }

    if small_stones.is_empty() {
        return Ok(());
    }
    while !remaining.is_empty() {
        let index = (rng.random(remaining.len() as i32) - 1) as usize;
        let anchor = remaining.swap_remove(index);
        let mut stone_index = (rng.random(small_stones.len() as i32) - 1) as usize;
        let (category_index, tile_index) = small_stones[stone_index];
        let tile = &categories[category_index].tiles()[tile_index];
        let rare = tile
            .tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("chaoticStone2 : rare"));
        let very_rare = tile
            .tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("chaoticStone2 : very rare"));
        if (rare && rng.random(8) != 1) || (very_rare && rng.random(16) != 1) {
            stone_index = (rng.random(small_stones.len() as i32) - 1) as usize;
            let (category_index, tile_index) = small_stones[stone_index];
            let tile = &categories[category_index].tiles()[tile_index];
            tiles::draw_tile_at(
                frames,
                level,
                layer,
                camera_tile_pos,
                IVec2::new(anchor.x as i32, anchor.y as i32),
                tile,
                rng, assets
            )?;
            continue;
        }
        tiles::draw_tile_at(
            frames,
            level,
            layer,
            camera_tile_pos,
            IVec2::new(anchor.x as i32, anchor.y as i32),
            tile,
            rng, assets
        )?;
    }
    Ok(())
}
