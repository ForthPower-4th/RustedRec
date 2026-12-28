use anyhow::Result;

use crate::render::do_render::LevelOnRender;
use crate::render::rng::Rng;
use crate::render::stages::light_stage::LightStage;
use crate::render::stages::prop_stage::PropStage;
use crate::render::stages::structs::LayerFrames;
use crate::geometry::{IVec2, UVec2};
use crate::image_util::ImageRGB;

pub struct PropsPostStage {
    pub(in crate::render::stages) layers: LayerFrames,
    pub(in crate::render::stages) camera_tile_pos: IVec2,
    pub(in crate::render::stages) camera_pixel_pos: UVec2,
    pub(in crate::render::stages) camera_index: usize,
    pub(in crate::render::stages) blackgoo_overlay: Option<ImageRGB>
}

impl PropsPostStage {
    pub fn post(self, level_on_render: &LevelOnRender<'_>, rng: &mut Rng) -> Result<LightStage> {
        let PropsPostStage {
            mut layers,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index, 
            blackgoo_overlay
        } = self;
        PropStage::new(&mut layers, level_on_render, camera_tile_pos, rng).post()?;
        Ok(LightStage {
            layerframes: layers,
            blackgoo_overlay,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
        })
    }

    pub fn skip_props(self) -> LightStage {
        LightStage {
            layerframes: self.layers,
            blackgoo_overlay: None,
            camera_tile_pos: self.camera_tile_pos,
            camera_pixel_pos: self.camera_pixel_pos,
            camera_index: self.camera_index,
        }
    }
}
