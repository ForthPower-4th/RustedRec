use crate::geometry::IVec2;

/// Render-configured solidity of a [`Level`](crate::level::Level).
///
/// This is deliberately separate from `Level`: solidity is derived from
/// materials and render settings, not stored in [`LevelCell`](crate::level::LevelCell).
pub(crate) struct SolidMatrix {
    width: usize,
    height: usize,
    cells: Box<[bool]>,
}

impl SolidMatrix {
    pub(crate) fn new(width: usize, height: usize, cells: Box<[bool]>) -> Self {
        debug_assert_eq!(cells.len(), width * height * 3);
        Self {
            width,
            height,
            cells,
        }
    }

    pub(crate) fn solid_at(&self, world_tile: IVec2, layer: usize) -> bool {
        if world_tile.x < 0
            || world_tile.y < 0
            || world_tile.x >= self.width as i32
            || world_tile.y >= self.height as i32
            || layer >= 3
        {
            return true;
        }
        self.cells[layer * self.width * self.height
            + world_tile.x as usize * self.height
            + world_tile.y as usize]
    }
}
