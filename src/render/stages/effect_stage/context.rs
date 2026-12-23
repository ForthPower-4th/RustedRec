use crate::level::{Effect, Level};
use crate::render::do_render::LevelOnRender;
use crate::render::rng::Rng;
use crate::render::solid_matrix::SolidMatrix;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::IVec2;

use super::state::EffectInstanceState;

#[derive(Clone, Copy, Debug)]
pub(super) struct EffectTile {
    pub world_tile: IVec2,
    pub strength: f32,
}

pub(super) struct EffectRenderConfig {
    pub slime_always_affects_editor_decals: bool,
    pub dark_slime_fix: bool,
}

impl EffectRenderConfig {
    pub(super) fn from_level_on_render(level: &LevelOnRender<'_>) -> Self {
        Self {
            slime_always_affects_editor_decals: level
                .config_bool("Slime always affects editor decals"),
            dark_slime_fix: level.config_bool("Dark Slime fix"),
        }
    }
}

pub(super) struct EffectContext<'a> {
    pub frames: &'a mut LayerFrames,
    pub rng: &'a mut Rng,
    pub level_on_render: &'a LevelOnRender<'a>,
    pub level: &'a Level,
    pub solid_matrix: &'a SolidMatrix,
    pub effect: &'a Effect,
    pub render_config: &'a EffectRenderConfig,
    pub view_tile_origin: IVec2,
    pub instance_state: &'a mut EffectInstanceState,
}

impl EffectContext<'_> {
    pub(super) fn view_tile(&self, tile: EffectTile) -> IVec2 {
        tile.world_tile - self.view_tile_origin
    }

    pub(super) fn load_asset(
        &self,
        name: &str,
    ) -> Option<std::sync::Arc<crate::image_util::ImageRGB>> {
        self.level_on_render.load_asset(name)
    }
}
