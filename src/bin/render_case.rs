//! Render one example level to PNG.
//!
//! Usage:
//!   render_case <level.txt> <camera-index|all> <output.png>
//!
//! `RAINED_DATA` should point at the data directory (defaults to `data`).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use rusted_rec::render::do_render::{
    render_all_cameras_from_data, render_all_cameras_tile_only_from_data, render_camera_from_data,
    render_camera_tile_only_from_data,
};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 && !(args.len() == 4 && args[3] == "--tile-only") {
        bail!("usage: render_case <level.txt> <camera-index|all> <output.png> [--tile-only]");
    }
    let tile_only = args.get(3).is_some_and(|arg| arg == "--tile-only");

    let level_path = Path::new(&args[0]);
    let data = std::fs::read_to_string(level_path)
        .with_context(|| format!("failed to read {}", level_path.display()))?;
    let lightmap = level_path.with_extension("png");
    let lightmap = lightmap.exists().then_some(lightmap.as_path());

    let output = PathBuf::from(&args[2]);
    if args[1] == "all" {
        let images = if tile_only {
            render_all_cameras_tile_only_from_data(&data, lightmap)?
        } else {
            render_all_cameras_from_data(&data, lightmap)?
        };
        for (camera_index, image) in images.into_iter().enumerate() {
            let path = insert_camera_suffix(&output, camera_index);
            image
                .write_png(&path)
                .with_context(|| format!("failed to write {}", path.display()))?;
            println!("wrote {} (camera {camera_index})", path.display());
        }
    } else {
        let camera_index: usize = args[1].parse().context("camera index must be a number")?;
        let image = if tile_only {
            render_camera_tile_only_from_data(&data, lightmap, camera_index)?
        } else {
            render_camera_from_data(&data, lightmap, camera_index)?
        };
        image
            .write_png(&output)
            .with_context(|| format!("failed to write {}", output.display()))?;
        println!("wrote {} (camera {camera_index})", output.display());
    }
    Ok(())
}

fn insert_camera_suffix(path: &Path, camera_index: usize) -> PathBuf {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("render");
    let extension = path.extension().and_then(|ext| ext.to_str());
    let name = match extension {
        Some(extension) => format!("{stem}_cam{camera_index}.{extension}"),
        None => format!("{stem}_cam{camera_index}.png"),
    };
    path.with_file_name(name)
}
