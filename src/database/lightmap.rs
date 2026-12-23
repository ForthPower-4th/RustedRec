use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use anyhow::{Context, Result, bail};
use log::warn;
use png::Transformations;

use crate::image_util::Image8;

/// C# `LightMap` (software path): a grayscale image of
/// `level_width * 20 + 300` by `level_height * 20 + 300` pixels.
///
/// White means lit, black means shadow. The extra 300 px border keeps light
/// brushes that extend past the level usable.
pub(crate) struct Lightmap {
    image: Image8,
}

impl Lightmap {
    /// Creates a fully lit (white) light map for a level of the given size.
    pub fn new(level_width: usize, level_height: usize) -> Self {
        let width = level_width * 20 + 300;
        let height = level_height * 20 + 300;
        Self {
            image: Image8 {
                width,
                height,
                data: vec![255; width * height].into_boxed_slice(),
            },
        }
    }

    /// Builds a light map from a PNG, cropping its white border and centering
    /// it on a `(level_width * 20 + 300) x (level_height * 20 + 300)` canvas.
    pub fn from_png(
        path: impl AsRef<Path>,
        level_width: usize,
        level_height: usize,
    ) -> Result<Self> {
        let path = path.as_ref();
        let file =
            File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
        let mut decoder = png::Decoder::new(BufReader::new(file));
        decoder.set_transformations(Transformations::normalize_to_color8());

        let mut reader = decoder
            .read_info()
            .context("failed to read lightmap PNG header")?;
        let buffer_size = reader
            .output_buffer_size()
            .context("lightmap PNG is too large")?;
        let mut buffer = vec![0; buffer_size];
        let info = reader
            .next_frame(&mut buffer)
            .context("failed to decode lightmap PNG")?;

        let width = info.width as usize;
        let height = info.height as usize;
        if width == 0 || height == 0 {
            warn!("Invalid lightmap image, loaded fallback");
            return Ok(Self::new(level_width, level_height));
        }

        buffer.truncate(info.buffer_size());
        let pixels = to_grayscale(buffer, info.color_type)?;
        let lightmap = Self::new(level_width, level_height);
        let Some((crop, crop_width, crop_height)) = crop_white_border(&pixels, width, height)
        else {
            return Ok(lightmap);
        };

        if crop_width != lightmap.width() || crop_height != lightmap.height() {
            warn!("Cropped light map");
        }

        let cropped: Vec<u8> = (0..crop_height)
            .flat_map(|y| {
                let row = crop + y * width;
                pixels[row..row + crop_width].iter().copied()
            })
            .collect();
        Ok(lightmap.blit_centered(&cropped, crop_width, crop_height))
    }

    pub fn width(&self) -> usize {
        self.image.width
    }

    pub fn height(&self) -> usize {
        self.image.height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.image.data
    }

    fn blit_centered(mut self, source: &[u8], source_width: usize, source_height: usize) -> Self {
        let dst_x = (self.image.width as isize - source_width as isize) / 2;
        let dst_y = (self.image.height as isize - source_height as isize) / 2;
        let dst_width = self.image.width;
        let dst_height = self.image.height;

        for y in 0..source_height {
            let dy = dst_y + y as isize;
            if !(0..dst_height as isize).contains(&dy) {
                continue;
            }
            for x in 0..source_width {
                let dx = dst_x + x as isize;
                if !(0..dst_width as isize).contains(&dx) {
                    continue;
                }
                self.image.data[dy as usize * dst_width + dx as usize] =
                    source[y * source_width + x];
            }
        }
        self
    }
}

fn to_grayscale(buffer: Vec<u8>, color_type: png::ColorType) -> Result<Vec<u8>> {
    use png::ColorType::*;

    Ok(match color_type {
        Grayscale => buffer,
        GrayscaleAlpha => buffer.chunks_exact(2).map(|pixel| pixel[0]).collect(),
        Rgb => buffer
            .chunks_exact(3)
            .map(|pixel| luminance(pixel[0], pixel[1], pixel[2]))
            .collect(),
        Rgba => buffer
            .chunks_exact(4)
            .map(|pixel| luminance(pixel[0], pixel[1], pixel[2]))
            .collect(),
        Indexed => bail!("lightmap palette was not expanded"),
    })
}

fn luminance(red: u8, green: u8, blue: u8) -> u8 {
    (red as f32 * 0.299 + green as f32 * 0.587 + blue as f32 * 0.114).round() as u8
}

/// Returns `(start offset, width, height)` of the non-white bounding box.
fn crop_white_border(pixels: &[u8], width: usize, height: usize) -> Option<(usize, usize, usize)> {
    let mut min_x = width;
    let mut min_y = height;
    let mut max_x = 0;
    let mut max_y = 0;

    for y in 0..height {
        for x in 0..width {
            if pixels[y * width + x] == 255 {
                continue;
            }
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }

    if min_x == width {
        return None;
    }

    let crop_width = max_x - min_x + 1;
    let crop_height = max_y - min_y + 1;
    Some((min_y * width + min_x, crop_width, crop_height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_and_centers_png() {
        let path = std::env::current_dir()
            .unwrap()
            .join(format!("lightmap_test_{}.png", std::process::id()));
        {
            let file = File::create(&path).unwrap();
            let mut encoder = png::Encoder::new(file, 8, 8);
            encoder.set_color(png::ColorType::Grayscale);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            let mut data = vec![255u8; 8 * 8];
            data[3 * 8 + 3] = 0;
            writer.write_image_data(&data).unwrap();
            writer.finish().unwrap();
        }

        let lightmap = Lightmap::from_png(&path, 1, 1).unwrap();
        std::fs::remove_file(&path).ok();

        assert_eq!(lightmap.width(), 320);
        assert_eq!(lightmap.height(), 320);
        assert_eq!(lightmap.pixels()[159 * 320 + 159], 0);
        assert_eq!(lightmap.pixels()[0], 255);
    }
}
