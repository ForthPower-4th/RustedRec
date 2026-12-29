use anyhow::Result;

use crate::render::do_render::AssetStore;
use crate::render::rng::Rng;
use crate::render::stages::light_stage::LightStage;
use crate::render::stages::prop_stage::PropStage;
use crate::render::stages::structs::{BlackGooMask, LayerFrames};
use crate::geometry::{IVec2, UVec2};
use crate::level::Level;

pub struct PropsPostStage {
    pub(in crate::render::stages) layers: LayerFrames,
    pub(in crate::render::stages) camera_tile_pos: IVec2,
    pub(in crate::render::stages) camera_pixel_pos: UVec2,
    pub(in crate::render::stages) camera_index: usize,
    pub(in crate::render::stages) blackgoo_mask: Option<BlackGooMask>
}

impl PropsPostStage {
    pub fn render_post_prop(
        self,
        level: &Level,
        rng: &mut Rng,
        assets: &AssetStore
    ) -> Result<LightStage> {
        let PropsPostStage {
            mut layers,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index, 
            blackgoo_mask
        } = self;
        PropStage::new(&mut layers, level, camera_tile_pos, rng).post(assets)?;
        Ok(LightStage {
            layerframes: layers,
            blackgoo_mask,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
        })
    }

}
