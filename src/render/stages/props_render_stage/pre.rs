use anyhow::Result;

use crate::geometry::{IVec2, UVec2};
use crate::level::Level;
use crate::render::do_render::AssetStore;
use crate::render::rng::Rng;
use crate::render::stages::prop_stage::{GeneratedProp, PropStage};
use crate::render::stages::structs::LayerFrames;
use crate::render::stages::structs::SolidMatrix;

use super::super::effect_stage::EffectsStage;

pub struct PropsPreStage {
    pub(in crate::render::stages) layers: LayerFrames,
    pub(in crate::render::stages) generated_props: Vec<GeneratedProp>,
    pub(in crate::render::stages) camera_tile_pos: IVec2,
    pub(in crate::render::stages) camera_pixel_pos: UVec2,
    pub(in crate::render::stages) camera_index: usize,
    pub(in crate::render::stages) solid_matrix: SolidMatrix,
}

impl PropsPreStage {
    pub fn render_pre_props(
        self,
        level_on_render: &Level,
        rng: &mut Rng,
        assets: &AssetStore
    ) -> Result<EffectsStage> {
        let PropsPreStage {
            mut layers,
            generated_props,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
            solid_matrix,
        } = self;
        PropStage::new(&mut layers, level_on_render, camera_tile_pos, rng).pre(&generated_props, assets)?;
        Ok(EffectsStage {
            layers,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
            solid_matrix,
        })
    }
}
