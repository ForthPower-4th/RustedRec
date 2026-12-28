//! Development benchmark for light-stage throughput across cameras.
//!
//! Usage:
//!   bench_light_cameras <level.txt> --parent <Rained-dir> [--cameras N]

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use rusted_rec::database;
use rusted_rec::render::do_render::benchmark_light_cameras_from_data;

fn main() -> Result<()> {
    env_logger::init();

    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if raw_args.len() < 2 {
        bail!(
            "usage: bench_light_cameras <level.txt> --parent <Rained-dir> \
             [--cameras N]"
        );
    }

    let level_path = PathBuf::from(&raw_args[0]);
    let mut parent: Option<PathBuf> = None;
    let mut camera_limit: Option<usize> = None;

    let mut index = 1;
    while index < raw_args.len() {
        match raw_args[index].as_str() {
            "--parent" => {
                index += 1;
                parent = Some(PathBuf::from(
                    raw_args.get(index).context("--parent needs a directory")?,
                ));
            }
            "--cameras" => {
                index += 1;
                camera_limit = Some(
                    raw_args
                        .get(index)
                        .context("--cameras needs a count")?
                        .parse()
                        .context("camera count must be a number")?,
                );
            }
            other => bail!("unknown argument: {other}"),
        }
        index += 1;
    }

    if let Some(parent) = parent {
        let data = parent.join("data");
        let cast = parent.join("assets").join("drizzle-cast");
        if !data.is_dir() {
            bail!("data directory does not exist: {}", data.display());
        }
        if !cast.is_dir() {
            bail!("cast directory does not exist: {}", cast.display());
        }
        database::set_data_path(data);
        database::set_cast_path(cast);
    }

    let data = std::fs::read_to_string(&level_path)
        .with_context(|| format!("failed to read {}", level_path.display()))?;
    let lightmap = level_path.with_extension("png");
    let lightmap = lightmap.exists().then_some(lightmap.as_path());
    let level_name = level_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("level")
        .to_owned();

    let duration = benchmark_light_cameras_from_data(
        &data,
        lightmap,
        level_name,
        camera_limit,
    )?;
    println!(
        "cameras={} threads={} light_ms={:.3}",
        camera_limit.map_or_else(|| "all".to_owned(), |value| value.to_string()),
        std::env::var("RAYON_NUM_THREADS").unwrap_or_else(|_| "default".to_owned()),
        duration.as_secs_f64() * 1000.0
    );
    Ok(())
}
