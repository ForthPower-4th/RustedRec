//! Production finalizer for the ray-march light path.
//!
//! It consumes the final-resolution data produced by `LightStage`:
//! visible markers, visible layer indices and the final-resolution shadow mask.
//! It does not compose thirty layer images or thirty per-layer shadow images.
//! The output type remains `ColorsStage`, so the final color pass is unchanged.
//!
//! Shortcut-hole stamping and gradient/decal flattening are preserved here.
//! Shortcut holes are applied as post-passes gated by the visible base layer,
//! matching the old layer order (20-depth batch, then 10-depth batch, then
//! after-final).

use crate::geometry::{
    depth_pnt, depth_rect, tile_center, tile_origin, FINAL_HEIGHT, FINAL_WIDTH, IVec2, TILE_SIZE,
    UVec2, Vec2,
};
use crate::image_util::{
    blend_channel, ColorRGB, Image, Image1, Image8, ImageRGB, LRect,
};
use crate::level::{GeoType, Level, LevelObject};
use crate::render::do_render::AssetStore;
use crate::render::image::{
    copy_gradient_masked, copy_pixels32_masked, copy_pixels32_transparent,
};
use crate::render::stages::colors_stage::ColorsStage;
use crate::render::stages::structs::{
     LAYER_COUNT, LayerFrames, RENDER_COLS, RENDER_ROWS,
};

/// Stage data for the ray-march path.
pub(crate) struct FinalizeStage {
    pub(crate) layers: LayerFrames,
    /// Visible marker colors at the 1400x800 final resolution.
    pub(crate) ray_image: ImageRGB,
    /// Visible layer per final pixel. `None` is background.
    pub(crate) hit_layers: Image<Option<u8>>,
    /// Final shadow mask after the fixed 5-tap. The finalizer inverts this to
    /// the lit mask that the existing `ColorsStage` expects.
    pub(crate) shadowed: Image1,
    pub(crate) camera_tile_pos: IVec2,
    pub(crate) camera_pixel_pos: UVec2,
}

impl FinalizeStage {
    /// Build the same final frames, then hand them to the existing color stage.
    pub(crate) fn finalize(self, level: &Level, assets: &mut AssetStore) -> ColorsStage {
        let cols = RENDER_COLS * TILE_SIZE;
        let rows = RENDER_ROWS * TILE_SIZE;
        let margin = 150i32;
        let camera = IVec2::new(
            self.camera_pixel_pos.x as i32 + 15 * TILE_SIZE as i32,
            self.camera_pixel_pos.y as i32 + 10 * TILE_SIZE as i32,
        );
        let get_rect = LRect {
            l: margin + camera.x - 50,
            t: margin + camera.y - 50,
            r: margin + camera.x + FINAL_WIDTH as i32 + 50,
            b: margin + camera.y + FINAL_HEIGHT as i32 + 50,
        };

        let short_cuts = assets.load_member("shortCutsGraf");
        let camera_tile_pos = self.camera_tile_pos;

        // Start with the visible layer markers from the ray. The old finalizer
        // would build this by copying layers from 29 down to 0 with camera
        // projection; the ray already resolved the same nearest non-white
        // layer. Shortcut overlays are applied below.
        let mut final_image = self.ray_image;

        // Old order: the depth-20 batch runs first, then the depth-10 batch,
        // then the after-final batch. A shortcut at one of those batches is
        // only visible at the end if no closer layer overwrites it, so the
        // base hit layer must be at least that batch depth. The old inverse
        // masks are replaced by exactly that depth test.
        for (batch, minimum_layer) in [
            (ShortcutHoleBatch::BeforeDepth20, 20u8),
            (ShortcutHoleBatch::BeforeDepth10, 10u8),
            (ShortcutHoleBatch::AfterFinal, 0u8),
        ] {
            let before = final_image.clone();
            draw_shortcut_holes_batch(
                level,
                camera_tile_pos,
                &short_cuts,
                &mut final_image,
                camera,
                batch,
            );
            restore_ineligible(&mut final_image, &before, &self.hit_layers, minimum_layer);
        }

        let mut shadow_image = ImageRGB::filled(FINAL_WIDTH, FINAL_HEIGHT, ColorRGB::BLACK);
        for y in 0..FINAL_HEIGHT {
            for x in 0..FINAL_WIDTH {
                let hit = self.hit_layers.pixels()[y * FINAL_WIDTH + x];
                // `ColorsStage` adds the +90 palette offset whenever this
                // image is non-black. Comparing against the Rained reference
                // shows that +90 is the lit/sun palette selector, so the mask
                // must be white for lit visible pixels, not for shadowed ones.
                if hit.is_some() && !self.shadowed.get(x as i32, y as i32) {
                    shadow_image.set_pixel(x as i32, y as i32, ColorRGB::WHITE);
                }
            }
        }

        // The old finalizer resets the fog image to white at each visible
        // layer, then darkens it once per layer. For a hit in layer h this is
        // the h+1-times-darkened sample. `fog_depth_samples()` at index k is
        // darkened (30-k) times, so the matching index is 29-h.
        let fog_samples = fog_depth_samples();
        // The old pass lets background pixels run through all thirty 5%
        // darkenings without a layer write. Match that in the dump even though
        // ColorsStage skips background pixels in the final image.
        let mut fog_image =
            ImageRGB::filled(FINAL_WIDTH, FINAL_HEIGHT, fog_samples[0]);
        for y in 0..FINAL_HEIGHT {
            for x in 0..FINAL_WIDTH {
                if let Some(layer) = self.hit_layers.pixels()[y * FINAL_WIDTH + x] {
                    let sample_index = LAYER_COUNT - 1 - layer as usize;
                    fog_image.set_pixel(x as i32, y as i32, fog_samples[sample_index]);
                }
            }
        }

        let mut flattened_gradient_a = Image8::filled(FINAL_WIDTH, FINAL_HEIGHT, 255);
        let mut flattened_gradient_b = Image8::filled(FINAL_WIDTH, FINAL_HEIGHT, 255);
        let mut gradient_dump =
            Image8::filled(cols + margin as usize * 2, rows + margin as usize * 2, 255);
        flatten_gradients(
            &mut flattened_gradient_a,
            &mut flattened_gradient_b,
            &self.layers.gradient_a,
            &self.layers.gradient_b,
            &self.layers.layers,
            &mut gradient_dump,
            margin,
            cols,
            rows,
            get_rect,
        );

        let mut final_decal_image = ImageRGB::filled(FINAL_WIDTH, FINAL_HEIGHT, ColorRGB::WHITE);
        if let Some(decals) = self.layers.decals.as_ref() {
            let mut dump = ImageRGB::filled(
                cols + margin as usize * 2,
                rows + margin as usize * 2,
                ColorRGB::WHITE,
            );
            flatten_decals(
                &mut final_decal_image,
                decals,
                &self.layers.layers,
                &mut dump,
                margin,
                cols,
                rows,
                get_rect,
            );
        }

        ColorsStage {
            final_image,
            final_decal_image,
            shadow_image,
            fog_image,
            flattened_gradient_a,
            flattened_gradient_b,
            any_decals: self.layers.decals.is_some()
        }
    }
}

fn restore_ineligible(
    final_image: &mut ImageRGB,
    before: &ImageRGB,
    hit_layers: &Image<Option<u8>>,
    minimum_layer: u8,
) {
    debug_assert_eq!(final_image.width * final_image.height, hit_layers.pixels().len());
    for (index, hit) in hit_layers.pixels().iter().enumerate() {
        if hit.is_none_or(|layer| layer < minimum_layer) {
            let x = (index % final_image.width) as i32;
            let y = (index / final_image.width) as i32;
            final_image.set_pixel(x, y, before.pixels()[index]);
        }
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
    let middle = tile_center(IVec2::new(pnt.x, pnt.y));
    let base = middle
        - tile_origin(camera_tile_pos)
        - Vec2::new(camera_pixel.x as f32, camera_pixel.y as f32);
    let center_point = depth_pnt(base, dp);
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
        copy_pixels32_transparent(
            final_image,
            short_cuts,
            LRect {
                l: rct.l + dx,
                t: rct.t + dy,
                r: rct.r + dx,
                b: rct.b + dy,
            },
            src_rect,
            Some(color),
        );
    }
    let center_color = match batch {
        ShortcutHoleBatch::BeforeDepth10 => ColorRGB::new(51, 10, 0),
        ShortcutHoleBatch::BeforeDepth20 => ColorRGB::new(41, 9, 0),
        ShortcutHoleBatch::AfterFinal => ColorRGB::new(31, 8, 0),
    };
    copy_pixels32_transparent(final_image, short_cuts, rct, src_rect, Some(center_color));
}

/// Draw one shortcut batch without the old final-image inverse restoration.
/// The caller restores ineligible pixels using the base hit layer.
fn draw_shortcut_holes_batch(
    level: &Level,
    camera_tile_pos: IVec2,
    short_cuts: &ImageRGB,
    final_image: &mut ImageRGB,
    camera_pixel: IVec2,
    batch: ShortcutHoleBatch,
) {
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
}

fn padded_background_mask(layer: &ImageRGB, margin: i32) -> Image1 {
    let layer_width = layer.width;
    let layer_height = layer.height;
    let margin = margin as usize;
    let mask_width = layer_width + margin * 2;
    let mask_height = layer_height + margin * 2;
    let mut mask = Image1::new(mask_width, mask_height, true);
    let layer_data = layer.pixels();
    let mask_data = mask.pixels_mut();
    for y in 0..layer_height {
        let src_row = &layer_data[y * layer_width..(y + 1) * layer_width];
        let dst_start = (y + margin) * mask_width + margin;
        let dst_row = &mut mask_data[dst_start..dst_start + layer_width];
        for (dst, src) in dst_row.iter_mut().zip(src_row) {
            if *src != ColorRGB::WHITE {
                *dst = false;
            }
        }
    }
    mask
}

/// Flatten both gradient channels in one pass so the padded layer mask is
/// rebuilt once per depth instead of once per channel.
#[allow(clippy::too_many_arguments)]
fn flatten_gradients(
    output_a: &mut Image8,
    output_b: &mut Image8,
    gradients_a: &[Image8; LAYER_COUNT],
    gradients_b: &[Image8; LAYER_COUNT],
    layers: &[ImageRGB; LAYER_COUNT],
    dump: &mut Image8,
    margin: i32,
    cols: usize,
    rows: usize,
    get_rect: LRect,
) {
    for lr in (0..LAYER_COUNT).rev() {
        let pst = depth_rect(lr as i32 - 5);
        let mask = padded_background_mask(&layers[lr], margin);
        flatten_gradient_layer(
            output_a,
            &gradients_a[lr],
            dump,
            margin,
            cols,
            rows,
            pst,
            get_rect,
            &mask,
        );
        flatten_gradient_layer(
            output_b,
            &gradients_b[lr],
            dump,
            margin,
            cols,
            rows,
            pst,
            get_rect,
            &mask,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn flatten_gradient_layer(
    output: &mut Image8,
    gradient: &Image8,
    dump: &mut Image8,
    margin: i32,
    cols: usize,
    rows: usize,
    pst: LRect,
    get_rect: LRect,
    mask: &Image1,
) {
    dump.copy_rect_from(margin as usize, margin as usize, gradient, 0, 0, cols, rows);
    copy_gradient_masked(output, dump, pst, get_rect, mask);
    output.set_pixel(0, 0, 0);
    output.set_pixel(FINAL_WIDTH as i32 - 1, FINAL_HEIGHT as i32 - 1, 0);
}

#[allow(clippy::too_many_arguments)]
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
    for lr in (0..LAYER_COUNT).rev() {
        let dp = lr as i32 - 5;
        let pst = depth_rect(dp);
        dump.copy_rect_from(
            margin as usize,
            margin as usize,
            &decals[lr],
            0,
            0,
            cols,
            rows,
        );
        let mask = padded_background_mask(&layers[lr], margin);
        copy_pixels32_masked(output, dump, pst, get_rect, None, &mask);
        output.set_pixel(0, 0, ColorRGB::BLACK);
        output.set_pixel(
            FINAL_WIDTH as i32 - 1,
            FINAL_HEIGHT as i32 - 1,
            ColorRGB::BLACK,
        );
    }
}
