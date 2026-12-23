use crate::lingo::LingoNode;

/// C# `PropEffectColor` (`Prop.cs`): used by fez trees and mosaic plants.
/// Note the order differs from the effects database's plant colors:
/// `Dead = 0, Color1 = 1, Color2 = 2`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PropEffectColor {
    #[default]
    Dead = 0,
    Color1 = 1,
    Color2 = 2,
}

/// C# `MosaicPlantColorIntensity` (`Prop.cs`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum MosaicPlantColorIntensity {
    None,
    Low,
    #[default]
    Medium,
    High,
    Random,
}

/// C# `RopeReleaseMode` (`RopeModel.cs`). Note that level files store
/// `0 = None, -1 = Left, 1 = Right`, which is mapped during loading.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RopeReleaseMode {
    #[default]
    None = 0,
    Left = 1,
    Right = 2,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct LingoRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl LingoRect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

pub(crate) trait DictExt {
    fn take(&mut self, key: &str) -> Option<LingoNode>;
}

impl DictExt for Vec<(String, LingoNode)> {
    fn take(&mut self, key: &str) -> Option<LingoNode> {
        // C# `PropertyList` uses a case-insensitive dictionary (`Defs.cs` L81), and
        // level files are not consistent about key case (e.g. `#Data` vs `#data`).
        let index = self.iter().position(|(k, _)| k.eq_ignore_ascii_case(key))?;
        Some(self.swap_remove(index).1)
    }
}
