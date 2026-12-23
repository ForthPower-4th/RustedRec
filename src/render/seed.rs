//! Seed formulas matching the translated Drizzle renderer.
//!
//! C# uses `seedfortile(tile, effectSeed) = effectSeed + tile.x + tile.y *
//! levelWidth` with 1-based tile coordinates. The Rust level stores 0-based
//! cells and 0-based layers; the helpers below convert to the C# numbering.

/// C# `the_randomSeed = gLOprops.tileseed + layer`.
pub(crate) fn for_layer(tile_seed: u32, layer: usize) -> u32 {
    tile_seed.wrapping_add(layer as u32 + 1)
}

/// C# `seedfortile(tile, seed)` for a 0-based tile coordinate.
pub(crate) fn for_tile(seed: u32, width: usize, x: i32, y: i32) -> u32 {
    seed.wrapping_add((x as u32).wrapping_add(1))
        .wrapping_add((y as u32).wrapping_add(1).wrapping_mul(width as u32))
}

/// C# `seedfortile(tile, gLOprops.tileseed + layer)` for a 0-based cell.
pub(crate) fn for_cell(tile_seed: u32, width: usize, layer: usize, x: usize, y: usize) -> u32 {
    for_tile(
        for_layer(tile_seed, layer),
        width,
        x as i32,
        y as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::{for_cell, for_layer, for_tile};

    #[test]
    fn layer_seed_matches_csharp() {
        assert_eq!(for_layer(7, 0), 8);
        assert_eq!(for_layer(7, 2), 10);
    }

    #[test]
    fn cell_seed_matches_csharp() {
        assert_eq!(for_cell(7, 100, 0, 0, 0), 7 + 1 + 1 + 1 * 100);
        assert_eq!(for_cell(7, 100, 1, 2, 3), 7 + 2 + 3 + 4 * 100);
    }

    #[test]
    fn tile_seed_matches_csharp() {
        assert_eq!(for_tile(7, 100, 0, 0), 7 + 1 + 1 * 100);
        assert_eq!(for_tile(7, 100, 2, 3), 7 + 3 + 4 * 100);
        assert_eq!(for_tile(7, 100, -1, 0), 7 + 0 + 1 * 100);
    }
}
