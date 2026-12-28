use anyhow::Result;

use crate::geometry::{IVec2, UVec2};
use crate::render::do_render::LevelOnRender;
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
    pub fn pre(self, level_on_render: &LevelOnRender<'_>, rng: &mut Rng) -> Result<EffectsStage> {
        let PropsPreStage {
            mut layers,
            generated_props,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
            solid_matrix,
        } = self;
        PropStage::new(&mut layers, level_on_render, camera_tile_pos, rng).pre(&generated_props)?;
        Ok(EffectsStage {
            layers,
            camera_tile_pos,
            camera_pixel_pos,
            camera_index,
            solid_matrix,
        })
    }

    pub fn skip_props(self) -> EffectsStage {
        EffectsStage {
            layers: self.layers,
            camera_tile_pos: self.camera_tile_pos,
            camera_pixel_pos: self.camera_pixel_pos,
            camera_index: self.camera_index,
            solid_matrix: self.solid_matrix,
        }
    }
}
