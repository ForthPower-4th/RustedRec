//! Generic PNG pixel diff:
//! `img_diff <a.png> <b.png> [--diff out.png]`.

use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::Path;

use anyhow::{Context, Result, bail};

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let a_path = args
        .next()
        .context("usage: img_diff <a.png> <b.png> [--diff out.png]")?;
    let b_path = args
        .next()
        .context("usage: img_diff <a.png> <b.png> [--diff out.png]")?;
    let mut diff_path = None;
    while let Some(arg) = args.next() {
        if arg == "--diff" {
            diff_path = Some(args.next().context("--diff needs a path")?);
        } else {
            bail!("unknown argument: {arg}");
        }
    }

    let (aw, ah, a) = load_rgba(Path::new(&a_path))?;
    let (bw, bh, b) = load_rgba(Path::new(&b_path))?;

    println!("a: {a_path} {aw}x{ah}");
    println!("b: {b_path} {bw}x{bh}");
    if (aw, ah) != (bw, bh) {
        bail!("size mismatch: {aw}x{ah} vs {bw}x{bh}");
    }

    let mut diff_pixels = 0usize;
    let mut diff_r = 0usize;
    let mut diff_g = 0usize;
    let mut diff_b = 0usize;
    let mut diff_a = 0usize;
    let mut first = Vec::new();
    let mut diff_image = diff_path.as_ref().map(|_| vec![0u8; aw * ah * 4]);

    for index in 0..aw * ah {
        let pa = &a[index * 4..index * 4 + 4];
        let pb = &b[index * 4..index * 4 + 4];
        if pa != pb {
            diff_pixels += 1;
            if pa[0] != pb[0] {
                diff_r += 1;
            }
            if pa[1] != pb[1] {
                diff_g += 1;
            }
            if pa[2] != pb[2] {
                diff_b += 1;
            }
            if pa[3] != pb[3] {
                diff_a += 1;
            }
            if first.len() < 10 {
                first.push((index % aw, index / aw, pa, pb));
            }
        }
        if let Some(out) = &mut diff_image {
            if pa == pb {
                let value = (pa[0] as u16 + pa[1] as u16 + pa[2] as u16) / 3;
                out[index * 4] = value as u8;
                out[index * 4 + 1] = value as u8;
                out[index * 4 + 2] = value as u8;
                out[index * 4 + 3] = 255;
            } else {
                out[index * 4] = 255;
                out[index * 4 + 1] = 0;
                out[index * 4 + 2] = 255;
                out[index * 4 + 3] = 255;
            }
        }
    }

    println!(
        "diff_pixels={diff_pixels} diff_R={diff_r} diff_G={diff_g} diff_B={diff_b} diff_A={diff_a}"
    );
    for (i, (x, y, pa, pb)) in first.iter().enumerate() {
        println!(
            "mismatch[{i}]=({x},{y}) a=({},{},{},{}) b=({},{},{},{})",
            pa[0], pa[1], pa[2], pa[3], pb[0], pb[1], pb[2], pb[3]
        );
    }
    if first.is_empty() {
        println!("mismatch=none");
    }

    if let (Some(path), Some(image)) = (diff_path, diff_image) {
        write_rgba(Path::new(&path), aw, ah, &image)?;
        println!("diff_image={path}");
    }

    Ok(())
}

fn load_rgba(path: &Path) -> Result<(usize, usize, Vec<u8>)> {
    let file = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .with_context(|| format!("failed to read header {}", path.display()))?;
    let mut buffer = vec![0; reader.output_buffer_size().context("PNG too large")?];
    let info = reader
        .next_frame(&mut buffer)
        .with_context(|| format!("failed to decode {}", path.display()))?;
    buffer.truncate(info.buffer_size());

    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => buffer
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => buffer.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        png::ColorType::GrayscaleAlpha => buffer
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Indexed => bail!("indexed PNG was not expanded: {}", path.display()),
    };

    Ok((info.width as usize, info.height as usize, rgba))
}

fn write_rgba(path: &Path, width: usize, height: usize, data: &[u8]) -> Result<()> {
    let file =
        File::create(path).with_context(|| format!("failed to create {}", path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(data)?;
    Ok(())
}
