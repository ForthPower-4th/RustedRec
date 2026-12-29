use crate::database::drizzle_configs_loader::DRIZZLE_CONFIG;
use crate::geometry::IVec2;
use crate::level::{Effect, Level};
use crate::render::do_render::AssetStore;
use crate::render::rng::Rng;
use crate::render::stages::structs::LayerFrames;
use crate::render::stages::structs::SolidMatrix;

pub(super) struct EffectContext<'a> {
    pub frames: &'a mut LayerFrames,
    pub rng: &'a mut Rng,
    pub level: &'a Level,
    pub solid_matrix: &'a SolidMatrix,
    pub effect: &'a Effect,
    pub view_tile_origin: IVec2,
    pub assets: &'a AssetStore
}

impl EffectContext<'_> {
    pub(super) fn view_tile(&self, world_tile: IVec2) -> IVec2 {
        world_tile - self.view_tile_origin
    }

    pub(super) fn config_bool(&self, key: &str) -> bool {
        DRIZZLE_CONFIG.bool_value(key).unwrap_or(false)
    }
}
