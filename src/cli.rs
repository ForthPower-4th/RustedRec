mod data_path;
mod download;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::Parser;
use crate::database;
use crate::diagnostics;
use crate::render::do_render::render_all_cameras_from_data_with_name;

#[derive(Debug, Parser)]
#[command(
    name = "rusted_rec",
    version,
    about = "Rain World Drizzle level renderer",
    after_help = "Single-dash long options (-setdata, -render, -downloaddata, -help) are also accepted."
)]
struct Cli {
    /// Set the data parent directory and write it to path.txt beside the executable.
    #[arg(long = "setdata", value_name = "DIR")]
    setdata: Option<PathBuf>,

    /// Render a level with every camera.
    #[arg(long = "render", value_name = "LEVEL")]
    render: Option<PathBuf>,

    /// Download Drizzle data and Cast assets.
    #[arg(long = "downloaddata")]
    downloaddata: bool,

    /// Output directory for -render, or parent data directory for -downloaddata.
    #[arg(short = 'o', long = "output", value_name = "DIR")]
    output: Option<PathBuf>,

    /// Dump development databases and exit.
    #[arg(long, hide = true)]
    diagnostics: bool,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse_from(normalized_args());
    let actions = [
        cli.setdata.is_some(),
        cli.render.is_some(),
        cli.downloaddata,
        cli.diagnostics,
    ]
    .into_iter()
    .filter(|action| *action)
    .count();
    if actions == 0 {
        println!("No action specified. Use --help to see available commands.");
        return Ok(());
    }
    if actions > 1 {
        bail!("only one of -setdata, -render, -downloaddata or --diagnostics may be used");
    }

    if let Some(parent) = cli.setdata {
        if cli.output.is_some() {
            bail!("-o is not valid with -setdata");
        }
        let parent = std::path::absolute(&parent)
            .with_context(|| format!("failed to resolve {}", parent.display()))?;
        data_path::validate_parent(&parent)?;
        let stored = data_path::write_path_txt(&parent)?;
        println!("data parent set to {}", stored.display());
        return Ok(());
    }

    if cli.downloaddata {
        let parent = match cli.output {
            Some(path) => std::path::absolute(&path)
                .with_context(|| format!("failed to resolve {}", path.display()))?,
            None => data_path::exe_dir()?,
        };
        println!("Downloading Drizzle data and Cast assets...");
        download::download_all(&parent)?;
        data_path::validate_parent(&parent)?;
        let stored = data_path::write_path_txt(&parent)?;
        println!("data: {}", data_path::data_root(&parent).display());
        println!("cast: {}", data_path::cast_root(&parent).display());
        println!("path.txt -> {}", stored.display());
        return Ok(());
    }

    if cli.diagnostics {
        if cli.output.is_some() {
            bail!("-o is not valid with --diagnostics");
        }
        let parent = resolve_or_remind()?;
        configure_paths(&parent);
        diagnostics::run()?;
        return Ok(());
    }

    let level_path = cli.render.expect("action count checked");
    let parent = resolve_or_remind()?;
    configure_paths(&parent);

    let data = std::fs::read_to_string(&level_path)
        .with_context(|| format!("failed to read {}", level_path.display()))?;
    let lightmap_path = level_path.with_extension("png");
    let lightmap = lightmap_path.exists().then_some(lightmap_path.as_path());
    let stem = level_path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("render");
    let (images, txt) = render_all_cameras_from_data_with_name(&data, lightmap, stem)?;

    let output_dir = match cli.output {
        Some(path) => path,
        None => level_path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("../.."))
            .to_path_buf(),
    };
    std::fs::create_dir_all(&output_dir)
        .with_context(|| format!("failed to create {}", output_dir.display()))?;
    for (index, image) in images.into_iter().enumerate() {
        let path = output_dir.join(format!("{stem}_{}.png", index + 1));
        image
            .write_png(&path)
            .with_context(|| format!("failed to write {}", path.display()))?;
        println!("wrote {}", path.display());
    }
    let txt_path = output_dir.join(txt_file_name(&level_path, &output_dir, stem));
    std::fs::write(&txt_path, txt)
        .with_context(|| format!("failed to write {}", txt_path.display()))?;
    println!("wrote {}", txt_path.display());
    Ok(())
}

fn txt_file_name(level_path: &Path, output_dir: &Path, stem: &str) -> String {
    let input_dir = level_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("../.."));
    let same_dir = match (
        std::fs::canonicalize(input_dir),
        std::fs::canonicalize(output_dir),
    ) {
        (Ok(input), Ok(output)) => input == output,
        _ => false,
    };
    if same_dir {
        format!("{stem}.drizzle.txt")
    } else {
        format!("{stem}.txt")
    }
}

fn resolve_or_remind() -> Result<PathBuf> {
    let Some(parent) = data_path::resolve_render_parent()? else {
        bail!(
            "no usable data folder found. Put data/ and assets/drizzle-cast/ beside the executable, \
             run -setdata <parent>, or run -downloaddata."
        );
    };
    Ok(parent)
}

fn configure_paths(parent: &Path) {
    database::set_data_path(data_path::data_root(parent));
    database::set_cast_path(data_path::cast_root(parent));
}

fn normalized_args() -> Vec<OsString> {
    normalize_args(std::env::args_os())
}

fn normalize_args<I>(args: I) -> Vec<OsString>
where
    I: IntoIterator<Item = OsString>,
{
    args.into_iter()
        .map(|arg| match arg.to_str() {
            Some("-setdata") => OsString::from("--setdata"),
            Some("-render") => OsString::from("--render"),
            Some("-downloaddata") => OsString::from("--downloaddata"),
            Some("-help") => OsString::from("--help"),
            _ => arg,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_flags_can_be_written_with_a_single_dash() {
        let args = normalize_args(
            ["rusted_rec", "-setdata", "D:/data"]
                .into_iter()
                .map(OsString::from),
        );
        let cli = Cli::try_parse_from(args).unwrap();
        assert_eq!(cli.setdata, Some(PathBuf::from("D:/data")));
    }

    #[test]
    fn help_can_be_written_with_a_single_dash() {
        let args = normalize_args(
            ["rusted_rec", "-help"]
                .into_iter()
                .map(OsString::from),
        );
        let err = Cli::try_parse_from(args).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::DisplayHelp);
    }
}
