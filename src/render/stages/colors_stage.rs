use crate::database;
use crate::geometry::{FINAL_HEIGHT, FINAL_WIDTH};
use crate::image_util::{Image1, Image8};
use crate::image_util::{ColorRGB, ImageRGB, blend_channel};
use crate::level::Level;
use crate::render::level_text::build_level_text_into;

pub struct ColorsStage {
    pub final_image: ImageRGB,
    pub final_decal_image: ImageRGB,
    pub shadow_image: ImageRGB,
    pub fog_image: ImageRGB,
    pub flattened_gradient_a: Image8,
    pub flattened_gradient_b: Image8,
    pub any_decals: bool,
}

pub struct FinishedStage {
    image: ImageRGB,
}

impl ColorsStage {
    pub fn render_colors(
        self,
        grime_active: bool,
        grime_on_gradients: bool,
        bkg_fix: bool,
    ) -> FinishedStage {
        let ColorsStage{
            mut final_image,
            final_decal_image,
            shadow_image,
            fog_image,
            flattened_gradient_a,
            flattened_gradient_b,
            any_decals,
        } = self;
        let fog_dpts_l: Vec<ColorRGB> = fog_depth_samples().into_iter().rev().collect();
        let mut decal_colors = Vec::new();
        let mut rain_bow_mask = Image1::new(FINAL_WIDTH, FINAL_HEIGHT, true);
        {
            let final_image = &mut final_image;
            let final_decal_image = &final_decal_image;
            let shadow = &shadow_image;
            let fog = &fog_image;
            let gradient_a = &flattened_gradient_a;
            let gradient_b = &flattened_gradient_b;
            let fog_dpts_l = &fog_dpts_l;
            let decal_colors = &mut decal_colors;
            let rain_bow_mask = &mut rain_bow_mask;

            if bkg_fix && decal_colors.is_empty() {
                decal_colors.push(ColorRGB::WHITE);
            }
            let rainbow_decal_color = if any_decals {
                database::prop_database()
                    .prop_colors()
                    .first()
                    .map(|prop| prop.color)
                    .unwrap_or(ColorRGB::new(254, 1, 254))
            } else {
                ColorRGB::WHITE
            };

            for y in 0..FINAL_HEIGHT {
                for x in 0..FINAL_WIDTH {
                    let index = y * FINAL_WIDTH + x;
                    let get_color = final_image.pixels()[index];
                    if get_color == ColorRGB::WHITE {
                        continue;
                    }
                    if get_color.g > 7 && get_color.g < 11 {
                        continue;
                    }
                    if get_color == ColorRGB::new(0, 11, 0) {
                        final_image.set_pixel(x as i32, y as i32, ColorRGB::new(10, 0, 0));
                        continue;
                    }
                    let fg_dp = fog_dpts_l
                        .iter()
                        .position(|color| *color == fog.pixels()[index])
                        .map_or(0, |position| position + 1) as i32;
                    let mut fog_fac = (255.0 - fog.pixels()[index].r as f32) / 255.0;
                    fog_fac = (fog_fac - 0.0275) * (1.0 / 0.9411);

                    let mut rain_bow_fac = 0.0f32;
                    if fog_fac <= 0.2 {
                        for (dx, dy) in [
                            (-2, 0),
                            (0, -2),
                            (2, 0),
                            (0, 2),
                            (-1, -1),
                            (1, -1),
                            (1, 1),
                            (-1, 1),
                        ] {
                            let nx = (x as i32 + dx).clamp(0, 1339) as usize;
                            let ny = (y as i32 + dy).clamp(0, 799) as usize;
                            let mut other_fog_fac = (255.0
                                - fog.pixels()[ny * FINAL_WIDTH + nx].r
                                    as f32)
                                / 255.0;
                            other_fog_fac = (other_fog_fac - 0.0275) * (1.0 / 0.9411);
                            let diff = fog_fac - other_fog_fac;
                            if diff.abs() > 0.0333 {
                                rain_bow_fac += diff.clamp(0.0, 1.0) + 1.0;
                            }
                            if rain_bow_fac > 5.0 {
                                break;
                            }
                        }
                    }
                    let rain_bow_fac = fog_fac <= 0.2 && rain_bow_fac > 5.0;
                    let (pal_col, effect_color, dark) = palette_for(get_color);
                    let mut red = (pal_col as i32 - 1) * 30 + fg_dp;
                    if shadow.pixels()[index] != ColorRGB::BLACK {
                        red += 90;
                    }
                    let mut green_col = effect_color as i32;
                    if grime_active {
                        let should_add = (rain_bow_fac || !rain_bow_mask.get(x as i32, y as i32))
                            && (grime_on_gradients || !matches!(green_col, 1..=3));
                        if should_add {
                            green_col += 4;
                            if rain_bow_fac {
                                rainbowify_pixel(final_image, rain_bow_mask, x, y);
                            }
                        }
                    }
                    let mut blue = 0u8;
                    if effect_color > 0 {
                        if effect_color == 3 {
                            blue = get_color.r;
                        } else if effect_color == 1 {
                            blue = 255 - gradient_a.pixels()[index];
                        } else {
                            blue = 255 - gradient_b.pixels()[index];
                        }
                        if bkg_fix && blue == 255 {
                            blue = 254;
                        }
                    } else if any_decals {
                        let decal_color = final_decal_image.pixels()[index];
                        if decal_color != ColorRGB::WHITE {
                            if decal_color == rainbow_decal_color {
                                if grime_active
                                    && (grime_on_gradients || !matches!(green_col, 1..=3))
                                    && !does_green_mean_rainbow(green_col as u8)
                                {
                                    green_col += 4;
                                }
                            } else {
                                let mut decal_index = decal_colors
                                    .iter()
                                    .position(|color| *color == decal_color)
                                    .map_or(0, |position| position + 1);
                                if decal_index == 0 && decal_colors.len() < 255 {
                                    decal_colors.push(decal_color);
                                    decal_index = decal_colors.len();
                                }
                                blue = (256 - decal_index).clamp(0, 255) as u8;
                                green_col += 8;
                            }
                        }
                    }
                    final_image.set_pixel(
                        x as i32,
                        y as i32,
                        ColorRGB::new(
                            red.clamp(0, 255) as u8,
                            (green_col + dark as i32 * 16).clamp(0, 255) as u8,
                            blue,
                        ),
                    );
                }
            }
        }
        FinishedStage { image: final_image }
    }
}

impl FinishedStage {
    pub fn into_image_and_txt(self) -> ImageRGB {
        self.image
    }

    pub fn into_image_with_text(
        self,
        level: &Level,
        level_name: &str,
    ) -> (ImageRGB, String) {
        (self.into_image_and_txt(),build_level_text_into(level, level_name))
    }
}

fn does_green_mean_rainbow(green: u8) -> bool {
    (green > 3 && green < 8) || (green > 11 && green < 16)
}

fn is_pixel_rainbowed(image: &ImageRGB, px: i32, py: i32) -> bool {
    if px < 1 || py < 1 {
        return false;
    }
    let x = (px - 1) as usize;
    let y = (py - 1) as usize;
    if x >= FINAL_WIDTH
        || y >= FINAL_HEIGHT
    {
        return false;
    }
    let color = image.pixels()[y * FINAL_WIDTH + x];
    if color == ColorRGB::WHITE {
        return false;
    }
    does_green_mean_rainbow(color.g)
}

fn rainbowify_pixel(image: &mut ImageRGB, mask: &mut Image1, x: usize, y: usize) {
    let q = x as i32 + 1;
    let c = y as i32 + 1;
    if q < 2 || c < 2 {
        return;
    }
    if !is_pixel_rainbowed(image, q - 1, c) {
        let px = q - 2;
        let py = c - 1;
        let mut color = image.get_or_white(px, py);
        color.g = color.g.saturating_add(4);
        image.set_pixel(px, py, color);
    }
    if !is_pixel_rainbowed(image, q, c - 1) {
        let px = q - 1;
        let py = c - 2;
        let mut color = image.get_or_white(px, py);
        color.g = color.g.saturating_add(4);
        image.set_pixel(px, py, color);
    }
    mask.set_pixel(q, c - 1, false);
    mask.set_pixel(q - 1, c, false);
}

fn palette_for(color: ColorRGB) -> (u8, u8, u8) {
    let mut pal = 2u8;
    let mut effect = 0u8;
    let mut dark = 0u8;
    match (color.r, color.g, color.b) {
        (255, 0, 0) => pal = 1,
        (0, 255, 0) => pal = 2,
        (0, 0, 255) => pal = 3,
        (255, 0, 255) => {
            pal = 2;
            effect = 1;
        }
        (0, 255, 255) => {
            pal = 2;
            effect = 2;
        }
        (255, 150, 255) => {
            pal = 3;
            effect = 1;
        }
        (150, 255, 255) => {
            pal = 3;
            effect = 2;
        }
        (150, 0, 0) => {
            pal = 1;
            dark = 1;
        }
        (0, 150, 0) => {
            pal = 2;
            dark = 1;
        }
        (0, 0, 150) => {
            pal = 3;
            dark = 1;
        }
        (150, 0, 150) => {
            pal = 1;
            effect = 1;
        }
        (0, 150, 150) => {
            pal = 1;
            effect = 2;
        }
        _ => {}
    }
    if color.g == 255 && color.b == 150 {
        pal = 1;
        effect = 3;
    }
    (pal, effect, dark)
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
