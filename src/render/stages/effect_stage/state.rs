use crate::image_util::ImageRGB;
use crate::level::Effect;
use crate::geometry::Vec2;

pub(super) enum EffectInstanceState {
    None,
    BlackGoo(BlackGooState),
    CorruptionHoles(CorruptionHoleState),
    MosaicPlants(MosaicPlantState),
    ShuffledSprites(ShuffledSpritesState),
}

impl EffectInstanceState {
    pub(super) fn for_effect(effect: &Effect) -> Self {
        match effect.init.name.as_str() {
            "BlackGoo" => Self::BlackGoo(BlackGooState::new()),
            "DaddyCorruption" => Self::CorruptionHoles(CorruptionHoleState::default()),
            "Mosaic Plants" => Self::MosaicPlants(MosaicPlantState::default()),
            "Fungi Flowers"
            | "Colored Fungi Flowers"
            | "Lighthouse Flowers"
            | "Colored Lighthouse Flowers"
            | "Foliage"
            | "Assorted Trash"
            | "High Grass"
            | "Small Springs"
            | "High Fern"
            | "Mistletoe"
            | "Fern"
            | "Giant Mushroom" => Self::ShuffledSprites(ShuffledSpritesState::default()),
            _ => Self::None,
        }
    }
}

pub(super) struct BlackGooState {
    pub green_overlay: ImageRGB,
    pub red_overlay: ImageRGB,
}

impl BlackGooState {
    pub(super) fn new() -> Self {
        // C# creates two 100x60-tile masks, i.e. 2000x1200 pixels.
        Self {
            green_overlay: ImageRGB::filled(2000, 1200, crate::image_util::ColorRGB::BLACK),
            red_overlay: ImageRGB::filled(2000, 1200, crate::image_util::ColorRGB::BLACK),
        }
    }
}

#[derive(Default)]
pub(super) struct CorruptionHoleState {
    pub holes: Vec<CorruptionHole>,
}

pub(super) struct CorruptionHole {
    pub view_pixel_position: Vec2,
    pub radius: f32,
    pub angle_degrees: f32,
    pub layer_index: usize,
    pub strength: f32,
}

#[derive(Default)]
pub(super) struct MosaicPlantState {
    pub plant_starts: Vec<Vec2>,
}

#[derive(Default)]
pub(super) struct ShuffledSpritesState {
    /// Full set of candidate 1-based frame numbers.
    pub frame_pool: Vec<u8>,
    /// Current shuffled order.
    pub frame_order: Vec<u8>,
    /// Next `frame_order` index to consume (0-based).
    pub next_index: usize,
}
