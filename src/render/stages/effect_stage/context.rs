use crate::geometry::IVec2;
use crate::level::Effect;
use crate::render::do_render::LevelOnRender;
use crate::render::rng::Rng;
use crate::render::stages::structs::LayerFrames;
use crate::render::stages::structs::SolidMatrix;

pub(super) struct EffectContext<'a> {
    pub frames: &'a mut LayerFrames,
    pub rng: &'a mut Rng,
    pub level_on_render: &'a LevelOnRender<'a>,
    pub solid_matrix: &'a SolidMatrix,
    pub effect: &'a Effect,
    pub view_tile_origin: IVec2,
}

impl EffectContext<'_> {
    pub(super) fn view_tile(&self, world_tile: IVec2) -> IVec2 {
        world_tile - self.view_tile_origin
    }

    pub(super) fn load_asset(
        &self,
        name: &str,
    ) -> Option<std::sync::Arc<crate::image_util::ImageRGB>> {
        self.level_on_render.load_member(name)
    }
}
