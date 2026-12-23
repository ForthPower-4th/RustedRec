use crate::database::loader;
use crate::image_util::{ColorRGB, Image1, Image8, ImageRGB, LRect, blend_channel};
use crate::level::{GeoType, Level, LevelObject};
use crate::render::image::{
    CopyParams, Ink, copy_gradient_masked, copy_image1_to_image32, copy_palette8_to_image32,
    copy_pixels32,
};
use crate::render::stages::colors_stage::ColorsStage;
use crate::geometry;
use crate::render::stages::structs::{
    FinalFrames, LAYER_COUNT, LayerFrames, LightFrames, RENDER_COLS, RENDER_ROWS,
};
use crate::geometry::{FINAL_HEIGHT, FINAL_WIDTH, IVec2, TILE_SIZE, Vec2};

pub struct FinalizeStage {
    pub(crate) layers: LayerFrames,
    pub(crate) light: LightFrames,
    pub(crate) camera_tile_pos: IVec2,
    pub(crate) camera_pixel_pos: IVec2,
}

impl FinalizeStage {
    pub fn finalize(self, level: &Level) -> ColorsStage {
        let cols = RENDER_COLS * TILE_SIZE;
        let rows = RENDER_ROWS * TILE_SIZE;
        let margin = 150i32;
        let full_layer = LRect {
            l: 0,
            t: 0,
            r: cols as i32,
            b: rows as i32,
        };
        let mut dump = ImageRGB::filled(
            cols + margin as usize * 2,
            rows + margin as usize * 2,
            ColorRGB::WHITE,
        );
        let dump_width = dump.width as i32;
        let dump_height = dump.height as i32;
        let camera = IVec2::new(
            self.camera_pixel_pos.x + 15 * TILE_SIZE as i32,
            self.camera_pixel_pos.y + 10 * TILE_SIZE as i32,
        );
        let short_cuts = loader().load_member("shortCutsGraf");
        let camera_tile_pos = self.camera_tile_pos;
        let get_rect = LRect {
            l: margin + camera.x - 50,
            t: margin + camera.y - 50,
            r: margin + camera.x + FINAL_WIDTH as i32 + 50,
            b: margin + camera.y + FINAL_HEIGHT as i32 + 50,
        };

        let mut final_image = ImageRGB::filled(FINAL_WIDTH, FINAL_HEIGHT, ColorRGB::WHITE);
        let mut shadow_image = ImageRGB::filled(FINAL_WIDTH, FINAL_HEIGHT, ColorRGB::WHITE);
        let mut fog_image = ImageRGB::filled(FINAL_WIDTH, FINAL_HEIGHT, ColorRGB::WHITE);

        for q in 1..=30 {
            let layer = 30 - q;
            let dp = 30i32 - q as i32 - 5;
            dump.fill_rect(
                0,
                0,
                dump_width as usize,
                dump_height as usize,
                ColorRGB::WHITE,
            );
            copy_pixels32(
                &mut dump,
                &self.layers.layers[layer],
                LRect {
                    l: margin,
                    t: margin,
                    r: margin + cols as i32,
                    b: margin + rows as i32,
                },
                full_layer,
                &CopyParams::new(Ink::BackgroundTransparent, None),
            );
            let pst = geometry::depth_rect(dp);
            copy_pixels32(
                &mut shadow_image,
                &dump,
                pst,
                get_rect,
                &CopyParams::new(Ink::BackgroundTransparent, Some(ColorRGB::WHITE)),
            );
            copy_palette8_to_image32(
                &mut shadow_image,
                &self.light.layer_shadows[layer],
                pst,
                get_rect,
                &CopyParams::new(Ink::BackgroundTransparent, None),
            );
            copy_pixels32(
                &mut fog_image,
                &dump,
                pst,
                get_rect,
                &CopyParams::new(Ink::BackgroundTransparent, Some(ColorRGB::WHITE)),
            );
            fog_image.blend_rect(
                0,
                0,
                FINAL_WIDTH as i32,
                FINAL_HEIGHT as i32,
                ColorRGB::BLACK,
                0.05,
            );
        }

        let shadow_image = Image1::silhouette32(&shadow_image, true).to_rgb();

        for q2 in 1..=25 {
            let layer = 30 - q2;
            let dp = 30i32 - q2 as i32 - 5;
            dump.fill_rect(
                0,
                0,
                dump_width as usize,
                dump_height as usize,
                ColorRGB::WHITE,
            );
            copy_pixels32(
                &mut dump,
                &self.layers.layers[layer],
                LRect {
                    l: margin,
                    t: margin,
                    r: margin + cols as i32,
                    b: margin + rows as i32,
                },
                full_layer,
                &CopyParams::new(Ink::BackgroundTransparent, None),
            );
            let pst = geometry::depth_rect(dp);
            copy_pixels32(
                &mut final_image,
                &dump,
                pst,
                get_rect,
                &CopyParams::new(Ink::BackgroundTransparent, None),
            );
            if layer == 10 {
                draw_shortcut_holes(
                    level,
                    camera_tile_pos,
                    &short_cuts,
                    &mut final_image,
                    camera,
                    ShortcutHoleBatch::BeforeDepth10,
                );
            } else if layer == 20 {
                draw_shortcut_holes(
                    level,
                    camera_tile_pos,
                    &short_cuts,
                    &mut final_image,
                    camera,
                    ShortcutHoleBatch::BeforeDepth20,
                );
            }
        }

        for q in 25..=30 {
            let layer = 30 - q;
            let dp = 30i32 - q as i32 - 5;
            dump.fill_rect(
                0,
                0,
                dump_width as usize,
                dump_height as usize,
                ColorRGB::WHITE,
            );
            copy_pixels32(
                &mut dump,
                &self.layers.layers[layer],
                LRect {
                    l: margin,
                    t: margin,
                    r: margin + cols as i32,
                    b: margin + rows as i32,
                },
                full_layer,
                &CopyParams::new(Ink::BackgroundTransparent, None),
            );
            let pst = geometry::depth_rect(dp);
            copy_pixels32(
                &mut final_image,
                &dump,
                pst,
                get_rect,
                &CopyParams::new(Ink::BackgroundTransparent, None),
            );
        }

        draw_shortcut_holes(
            level,
            camera_tile_pos,
            &short_cuts,
            &mut final_image,
            camera,
            ShortcutHoleBatch::AfterFinal,
        );

        let mut flattened_gradient_a = Image8::filled(FINAL_WIDTH, FINAL_HEIGHT, 255);
        let mut flattened_gradient_b = Image8::filled(FINAL_WIDTH, FINAL_HEIGHT, 255);
        let mut gradient_dump =
            Image8::filled(cols + margin as usize * 2, rows + margin as usize * 2, 255);
        flatten_gradient(
            &mut flattened_gradient_a,
            &self.layers.gradient_a,
            &self.layers.layers,
            &mut gradient_dump,
            margin,
            cols,
            rows,
            get_rect,
        );
        flatten_gradient(
            &mut flattened_gradient_b,
            &self.layers.gradient_b,
            &self.layers.layers,
            &mut gradient_dump,
            margin,
            cols,
            rows,
            get_rect,
        );

        let mut final_decal_image = ImageRGB::filled(FINAL_WIDTH, FINAL_HEIGHT, ColorRGB::WHITE);
        if self.layers.any_decals {
            flatten_decals(
                &mut final_decal_image,
                &self.layers.decals,
                &self.layers.layers,
                &mut dump,
                margin,
                cols,
                rows,
                get_rect,
            );
        }

        let finals = FinalFrames {
            final_image,
            final_decal_image,
            shadow_image,
            fog_image,
            flattened_gradient_a,
            flattened_gradient_b,
            fog_dpts_l: fog_depth_samples().into_iter().rev().collect(),
            decal_colors: Vec::new(),
            rain_bow_mask: Image1::new(FINAL_WIDTH, FINAL_HEIGHT, true),
            any_decals: self.layers.any_decals,
        };
        ColorsStage { finals }
    }
}

#[derive(Clone, Copy, Debug)]
enum ShortcutHoleBatch {
    BeforeDepth10,
    BeforeDepth20,
    AfterFinal,
}

fn paste_short_cut_hole(
    level: &Level,
    camera_tile_pos: IVec2,
    short_cuts: &ImageRGB,
    final_image: &mut ImageRGB,
    pnt: IVec2,
    dp: i32,
    batch: ShortcutHoleBatch,
    camera_pixel: IVec2,
) {
    let middle = geometry::tile_center(IVec2::new(pnt.x, pnt.y));
    let base = middle
        - geometry::tile_origin(camera_tile_pos)
        - Vec2::new(camera_pixel.x as f32, camera_pixel.y as f32);
    let center_point = geometry::depth_pnt(base, dp);
    let center = LRect::from_points(center_point, center_point);
    let rct = center.inflated(10);
    let mut id_string = String::with_capacity(4);
    let width = level.get_width();
    let height = level.get_height();
    for (dx, dy) in [(-1, 0), (0, -1), (1, 0), (0, 1)] {
        let nq = pnt.x + dx;
        let nc = pnt.y + dy;
        if nq >= 0 && nq < width as i32 && nc >= 0 && nc < height as i32 {
            let cell = level.get_level_cell(0, nq as usize, nc as usize);
            if cell.has(LevelObject::SHORTCUT) || cell.has(LevelObject::SHORTCUT_MARK) {
                id_string.push('1');
            } else {
                id_string.push('0');
            }
        } else {
            id_string.push('0');
        }
    }
    let patterns = [
        "0101", "1010", "1111", "1100", "0110", "0011", "1001", "1110", "0111", "1011", "1101",
        "0000",
    ];
    let Some(ps) = patterns
        .iter()
        .position(|pattern| *pattern == id_string.as_str())
        .map(|index| index as i32 + 1)
    else {
        return;
    };
    let src_rect = LRect {
        l: 20 * (ps - 1),
        t: 1,
        r: 20 * ps,
        b: 21,
    };
    let red = ColorRGB::RED;
    let blue = ColorRGB::new(0, 0, 255);
    for (color, (dx, dy)) in [
        (red, (-1, 0)),
        (red, (0, -1)),
        (red, (-1, -1)),
        (red, (-2, 0)),
        (red, (0, -2)),
        (red, (-2, -2)),
        (blue, (1, 0)),
        (blue, (0, 1)),
        (blue, (1, 1)),
        (blue, (2, 0)),
        (blue, (0, 2)),
        (blue, (2, 2)),
    ] {
        copy_pixels32(
            final_image,
            short_cuts,
            LRect {
                l: rct.l + dx,
                t: rct.t + dy,
                r: rct.r + dx,
                b: rct.b + dy,
            },
            src_rect,
            &CopyParams::new(Ink::BackgroundTransparent, Some(color)),
        );
    }
    let center_color = match batch {
        ShortcutHoleBatch::BeforeDepth10 => ColorRGB::new(51, 10, 0),
        ShortcutHoleBatch::BeforeDepth20 => ColorRGB::new(41, 9, 0),
        ShortcutHoleBatch::AfterFinal => ColorRGB::new(31, 8, 0),
    };
    copy_pixels32(
        final_image,
        short_cuts,
        rct,
        src_rect,
        &CopyParams::new(Ink::BackgroundTransparent, Some(center_color)),
    );
}

fn draw_shortcut_holes(
    level: &Level,
    camera_tile_pos: IVec2,
    short_cuts: &ImageRGB,
    final_image: &mut ImageRGB,
    camera_pixel: IVec2,
    batch: ShortcutHoleBatch,
) {
    let full = LRect::from_size(FINAL_WIDTH, FINAL_HEIGHT);
    let inverse = Image1::silhouette32(final_image, true);
    let width = level.get_width();
    let height = level.get_height();
    for q in 0..width as i32 {
        for c in 0..height as i32 {
            let bottom = level.get_level_cell(0, q as usize, c as usize);
            if !bottom.has(LevelObject::SHORTCUT) {
                continue;
            }
            let middle = level.get_level_cell(1, q as usize, c as usize);
            let top = level.get_level_cell(2, q as usize, c as usize);
            let matches = match batch {
                ShortcutHoleBatch::BeforeDepth10 => {
                    bottom.geo == GeoType::Air && middle.geo == GeoType::Solid
                }
                ShortcutHoleBatch::BeforeDepth20 => {
                    bottom.geo == GeoType::Air
                        && middle.geo == GeoType::Air
                        && top.geo == GeoType::Solid
                }
                ShortcutHoleBatch::AfterFinal => bottom.geo == GeoType::Solid,
            };
            if !matches {
                continue;
            }
            let dp = match batch {
                ShortcutHoleBatch::BeforeDepth10 => 5,
                ShortcutHoleBatch::BeforeDepth20 => 15,
                ShortcutHoleBatch::AfterFinal => -5,
            };
            paste_short_cut_hole(
                level,
                camera_tile_pos,
                short_cuts,
                final_image,
                IVec2::new(q, c),
                dp,
                batch,
                camera_pixel,
            );
        }
    }
    copy_image1_to_image32(
        final_image,
        &inverse,
        full,
        full,
        &CopyParams::new(Ink::BackgroundTransparent, Some(ColorRGB::WHITE)),
    );
}

fn padded_background_mask(layer: &ImageRGB, margin: i32) -> Image1 {
    let width = layer.width + margin as usize * 2;
    let height = layer.height + margin as usize * 2;
    let mut mask = Image1::new(width, height, true);
    for y in 0..layer.height {
        for x in 0..layer.width {
            if layer.data[y * layer.width + x] != ColorRGB::WHITE {
                mask.set(x as i32 + margin, y as i32 + margin, false);
            }
        }
    }
    mask
}

fn flatten_gradient(
    output: &mut Image8,
    gradients: &[Image8; LAYER_COUNT],
    layers: &[ImageRGB; LAYER_COUNT],
    dump: &mut Image8,
    margin: i32,
    cols: usize,
    rows: usize,
    get_rect: LRect,
) {
    let dump_width = dump.width;
    for lr in (0..LAYER_COUNT).rev() {
        let dp = lr as i32 - 5;
        let pst = geometry::depth_rect(dp);
        dump.data.fill(255);
        for y in 0..rows {
            let dst_start = (y + margin as usize) * dump_width + margin as usize;
            let src_start = y * cols;
            dump.data[dst_start..dst_start + cols]
                .copy_from_slice(&gradients[lr].data[src_start..src_start + cols]);
        }
        let mask = padded_background_mask(&layers[lr], margin);
        copy_gradient_masked(output, dump, pst, get_rect, &mask);
        output.data[0] = 0;
        output.data[FINAL_WIDTH * FINAL_HEIGHT - 1] = 0;
    }
}

fn flatten_decals(
    output: &mut ImageRGB,
    decals: &[ImageRGB; LAYER_COUNT],
    layers: &[ImageRGB; LAYER_COUNT],
    dump: &mut ImageRGB,
    margin: i32,
    cols: usize,
    rows: usize,
    get_rect: LRect,
) {
    let dump_width = dump.width;
    for lr in (0..LAYER_COUNT).rev() {
        let dp = lr as i32 - 5;
        let pst = geometry::depth_rect(dp);
        dump.data.fill(ColorRGB::WHITE);
        for y in 0..rows {
            let dst_start = (y + margin as usize) * dump_width + margin as usize;
            let src_start = y * cols;
            dump.data[dst_start..dst_start + cols]
                .copy_from_slice(&decals[lr].data[src_start..src_start + cols]);
        }
        let mask = padded_background_mask(&layers[lr], margin);
        copy_pixels32(
            output,
            dump,
            pst,
            get_rect,
            &CopyParams::new(Ink::Copy, None).with_mask(&mask),
        );
        output.data[0] = ColorRGB::BLACK;
        output.data[FINAL_WIDTH * FINAL_HEIGHT - 1] = ColorRGB::BLACK;
    }
}

fn fog_depth_samples() -> [ColorRGB; 30] {
    let mut values = [ColorRGB::WHITE; 30];
    for k in 0..30 {
        values[k] = ColorRGB::WHITE;
        for value in &mut values {
            *value = ColorRGB::new(
                blend_channel(0, value.r as i32, 0.05) as u8,
                blend_channel(0, value.g as i32, 0.05) as u8,
                blend_channel(0, value.b as i32, 0.05) as u8,
            );
        }
    }
    values
}
