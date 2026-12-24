use std::array::from_fn;

use crate::database::loader;
use crate::image_util::{ColorRGB, Image1, Image8, ImageRGB, LRect};
use crate::level::{GeoType, Level, LevelObject};
use crate::render::image::{
    CopyParams, Ink, copy_gradient_quad, copy_image1_to_image1, copy_image1_to_image8,
    copy_pixels32, copy_pixels32_quad,
};
use crate::render::rng::Rng;
use crate::render::stages::finalize_stage::FinalizeStage;
use crate::render::stages::structs::{
    LAYER_COUNT, LOGICAL_LAYER_COUNT, LayerFrames, LightFrames, RENDER_COLS, RENDER_ROWS,
};
use crate::geometry::{IVec2, TILE_SIZE, Vec2, tile_center};

pub struct LightStage {
    pub(crate) layers: LayerFrames,
    pub(crate) camera_tile_pos: IVec2,
    pub(crate) camera_pixel_pos: IVec2,
    pub(crate) camera_index: usize,
    pub(crate) light_pos: Vec2,
}

impl LightStage {
    pub fn render_light(self, level: &Level) -> FinalizeStage {
        let mut rng = Rng::new();
        rng.set_seed(level.tile_seed as u32);
        let mut layers = self.layers;
        // C# `renderLightStart` copies the still-live `blackOutImg2` into
        // `layer0dc` before quadifying the decal layers.
        if let Some(overlay) = layers.black_goo_overlay.as_ref() {
            copy_pixels32(
                &mut layers.decals[0],
                overlay,
                LRect::from_size(overlay.width, overlay.height),
                LRect::from_size(overlay.width, overlay.height),
                &CopyParams::new(Ink::BackgroundTransparent, Some(ColorRGB::WHITE)),
            );
        }
        draw_hive_grass(level, self.camera_tile_pos, &mut rng, &mut layers);
        quadify_members(level, self.camera_index, &mut layers);
        let light = if level.has_sunlight {
            render_light_frames(
                level,
                self.camera_tile_pos,
                &layers,
                self.light_pos,
                layers.black_goo_overlay.as_ref(),
            )
        } else {
            disabled_light_frames()
        };
        FinalizeStage {
            layers,
            light,
            camera_tile_pos: self.camera_tile_pos,
            camera_pixel_pos: self.camera_pixel_pos,
        }
    }
}

fn draw_hive_grass(
    level: &Level,
    camera_tile_pos: IVec2,
    rng: &mut Rng,
    layers: &mut LayerFrames,
) {
    let width = level.get_width();
    let height = level.get_height();
    for layer in 0..LOGICAL_LAYER_COUNT {
        for x in 0..width {
            for y in 0..height {
                let cell = level.get_level_cell(layer, x, y);
                if !cell.level_object.contains(LevelObject::HIVE) || cell.geo != GeoType::Air {
                    continue;
                }
                if level.cell_geo(IVec2::new(x as i32, y as i32 + 1), layer) != GeoType::Solid {
                    continue;
                }
                let render_q = x as i32 - camera_tile_pos.x;
                let render_c = y as i32 - camera_tile_pos.y;
                let middle = tile_center(IVec2::new(render_q, render_c));
                for tp in 1..=2 {
                    for _ in 0..6 {
                        let lr = layer * 10 + rng.random(9) as usize;
                        let pos_x = middle.x - 10.0 + rng.random(20) as f32;
                        let pos_y = middle.y;
                        let rnd5 = rng.random(5);
                        let rnd10 = rng.random(10);
                        let rnd14 = rng.random(14);
                        let nested = rng.random(rnd14);
                        let y_off = rnd5 - rnd10 - nested;
                        let (member, color) = if tp == 2 && layer == 0 {
                            ("hiveGrassGraf", None)
                        } else {
                            ("hiveGrassGraf2", Some(ColorRGB::RED))
                        };
                        let image = loader().load_member(member);
                        let dest = LRect {
                            l: pos_x as i32 - 2,
                            t: pos_y as i32 + y_off,
                            r: pos_x as i32 + 3,
                            b: pos_y as i32 + 10,
                        };
                        copy_pixels32(
                            &mut layers.layers[lr],
                            image.as_ref(),
                            dest,
                            LRect {
                                l: 0,
                                t: 0,
                                r: 5,
                                b: 29,
                            },
                            &CopyParams {
                                ink: Ink::BackgroundTransparent,
                                blend: 1.0,
                                color,
                                mask: None,
                            },
                        );
                    }
                }
            }
        }
    }
}

fn quadify_members(level: &Level, camera_index: usize, layers: &mut LayerFrames) {
    let camera = &level.get_cameras()[camera_index];
    if layers.any_decals {
        for (layer_index, layer) in layers.decals.iter_mut().enumerate() {
            let fac = (layer_index as f64 - 5.0) * 1.5;
            quadify_image(layer, camera, fac);
        }
    }
    for layer_index in 0..LAYER_COUNT {
        let fac = (layer_index as f64 - 5.0) * 1.5;
        quadify_image(&mut layers.layers[layer_index], camera, fac);
        quadify_gradient(&mut layers.gradient_a[layer_index], camera, fac);
        quadify_gradient(&mut layers.gradient_b[layer_index], camera, fac);
    }
}

fn quadify_image(image: &mut ImageRGB, camera: &crate::level::Camera, fac: f64) {
    let Some(quad) = camera.deformed_quad(image.width, image.height, fac) else {
        return;
    };
    let source = image.clone();
    copy_pixels32_quad(
        image,
        &source,
        quad,
        source.rect(),
        &CopyParams {
            ink: Ink::Copy,
            blend: 1.0,
            color: None,
            mask: None,
        },
    );
}

fn quadify_gradient(image: &mut Image8, camera: &crate::level::Camera, fac: f64) {
    let Some(quad) = camera.deformed_quad(image.width, image.height, fac) else {
        return;
    };
    let source = image.clone();
    copy_gradient_quad(
        image,
        &source,
        quad,
        source.rect(),
    );
}

fn render_light_frames(
    level: &Level,
    camera_tile_pos: IVec2,
    layers: &LayerFrames,
    mut light_pos: Vec2,
    black_goo_overlay: Option<&ImageRGB>,
) -> LightFrames {
    let cols = RENDER_COLS * TILE_SIZE;
    let rows = RENDER_ROWS * TILE_SIZE;
    let margin = 150i32;
    let margin_rect = LRect::from_size(cols + margin as usize * 2, rows + margin as usize * 2);
    let full_rect = LRect::from_size(cols, rows);
    let shadow_rect = full_rect.translated(Vec2::new(margin as f32, margin as f32));
    let width = margin_rect.r as usize;
    let height = margin_rect.b as usize;

    let mut active_light = Image1::new(width, height, true);
    active_light.set(0, 0, false);
    active_light.set(width as i32 - 1, height as i32 - 1, false);

    let lightmap = &level.lightmap;
    let lm_width = lightmap.width();
    let lm_height = lightmap.height();
    let mut inverse_light = Image1::new(lm_width, lm_height, false);
    for (index, &value) in lightmap.pixels().iter().enumerate() {
        if value != 255 {
            inverse_light.set((index % lm_width) as i32, (index / lm_width) as i32, true);
        }
    }
    copy_image1_to_image1(
        &mut active_light,
        &inverse_light,
        margin_rect,
        LRect {
            l: camera_tile_pos.x * TILE_SIZE as i32 + margin,
            t: camera_tile_pos.y * TILE_SIZE as i32 + margin,
            r: camera_tile_pos.x * TILE_SIZE as i32 + margin + margin_rect.r,
            b: camera_tile_pos.y * TILE_SIZE as i32 + margin + margin_rect.b,
        },
        &CopyParams {
            ink: Ink::Copy,
            blend: 1.0,
            color: None,
            mask: None,
        },
    );
    // C# `renderLightStart` copies the persisted `blackOutImg2` into
    // `DRActiveLight` with background transparency and white foreground. The
    // goo therefore blocks sunlight, which is what makes it darker in lit
    // areas. Without this copy the lit goo/blobs stay one palette row too
    // bright.
    if let Some(overlay) = black_goo_overlay {
        let mask = Image1::silhouette32(overlay, false);
        copy_image1_to_image1(
            &mut active_light,
            &mask,
            LRect {
                l: margin,
                t: margin,
                r: margin + overlay.width as i32,
                b: margin + overlay.height as i32,
            },
            LRect::from_size(overlay.width, overlay.height),
            &CopyParams {
                ink: Ink::BackgroundTransparent,
                blend: 1.0,
                color: Some(ColorRGB::WHITE),
                mask: None,
            },
        );
    }

    let flatness = level.light_distance as i32;
    let step = Vec2::from_clockwise_degrees(level.light_angle.to_degrees());
    let red = ColorRGB::RED;
    let mut layer_shadows: [Image8; LAYER_COUNT] = from_fn(|_| Image8::filled(width, height, 0));
    for layer in 0..LAYER_COUNT {
        let start_pos = light_pos;
        let silhouette = Image1::silhouette1(&active_light, true);
        let mut inv = Image1::new(width, height, true);
        let mut pos = light_pos;
        for _ in 0..flatness {
            copy_image1_to_image1(
                &mut inv,
                &silhouette,
                margin_rect.translated(pos),
                margin_rect,
                &CopyParams {
                    ink: Ink::BackgroundTransparent,
                    blend: 1.0,
                    color: Some(red),
                    mask: None,
                },
            );
            pos += step;
        }
        light_pos = pos;
        let inverted = Image1::silhouette1(&inv, true);
        let layer_shadow = &mut layer_shadows[layer];
        for direction in [
            IVec2::new(0, 0),
            IVec2::new(-1, 0),
            IVec2::new(0, -1),
            IVec2::new(1, 0),
            IVec2::new(0, 1),
        ] {
            copy_image1_to_image8(
                layer_shadow,
                &inverted,
                margin_rect.translated(Vec2::new(direction.x as f32, direction.y as f32)),
                margin_rect,
                &CopyParams {
                    ink: Ink::BackgroundTransparent,
                    blend: 1.0,
                    color: Some(red),
                    mask: None,
                },
            );
        }
        let layer_silhouette = Image1::silhouette32(&layers.layers[layer], true);
        copy_image1_to_image8(
            layer_shadow,
            &layer_silhouette,
            shadow_rect,
            full_rect,
            &CopyParams {
                ink: Ink::BackgroundTransparent,
                blend: 1.0,
                color: Some(ColorRGB::WHITE),
                mask: None,
            },
        );
        let layer_inverse = Image1::silhouette32(&layers.layers[layer], false);
        let mut sv_pos = start_pos;
        for _ in 0..flatness {
            copy_image1_to_image1(
                &mut active_light,
                &layer_inverse,
                shadow_rect.translated(-sv_pos),
                full_rect,
                &CopyParams {
                    ink: Ink::BackgroundTransparent,
                    blend: 1.0,
                    color: Some(ColorRGB::WHITE),
                    mask: None,
                },
            );
            sv_pos += step;
        }
    }
    LightFrames { layer_shadows }
}

fn disabled_light_frames() -> LightFrames {
    // C# `renderLightStart` still initializes the shadow images, then skips
    // the renderLight loop when `gLOprops.light == 0`.
    let width = RENDER_COLS * TILE_SIZE + 300;
    let height = RENDER_ROWS * TILE_SIZE + 300;
    LightFrames {
        layer_shadows: from_fn(|_| Image8::filled(width, height, 0)),
    }
}


