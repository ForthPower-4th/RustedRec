//! Downloads the Drizzle data archive and splits it into `data/` and
//! `assets/drizzle-cast/`.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use zip::ZipArchive;

pub const DATA_URL: &str =
    "https://github.com/SlimeCubed/Drizzle.Data/archive/refs/heads/community.zip";

pub fn download_all(parent: &Path) -> Result<()> {
    let data_root = parent.join("data");
    let cast_root = parent.join("assets").join("drizzle-cast");
    fs::create_dir_all(parent)
        .with_context(|| format!("failed to create {}", parent.display()))?;

    let archive_path = temp_archive_path(parent);
    let result = download_archive(&archive_path)
        .and_then(|()| extract_archive(&archive_path, &data_root, &cast_root));
    let _ = fs::remove_file(&archive_path);
    result
}

fn temp_archive_path(parent: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    parent.join(format!(
        ".rusted_rec_drizzle_data_{}_{nanos}.zip",
        std::process::id()
    ))
}

fn download_archive(path: &Path) -> Result<()> {
    let mut curl = Command::new("curl");
    curl.args([
        "--location",
        "--fail",
        "--show-error",
        "--progress-bar",
        "--retry",
        "3",
        "--retry-delay",
        "2",
        "--output",
    ])
    .arg(path)
    .arg(DATA_URL);
    if cfg!(windows) {
        // Schannel's revocation check is unavailable on some networks (and
        // the system date may be ahead of the certificate's CRL).
        curl.arg("--ssl-no-revoke");
    }
    let status = curl
        .status()
        .context("failed to run curl; curl.exe is required for -downloaddata")?;
    if !status.success() {
        bail!("curl failed to download Drizzle data: {status}");
    }
    Ok(())
}

/// Extract the archive's `Data` entries into `data_root`, and its `Cast`
/// entries into `cast_root`.
pub fn extract_archive(archive_path: &Path, data_root: &Path, cast_root: &Path) -> Result<()> {
    let file = File::open(archive_path)
        .with_context(|| format!("failed to open {}", archive_path.display()))?;
    let mut archive = ZipArchive::new(file).context("failed to read Drizzle data archive")?;
    fs::create_dir_all(data_root)
        .with_context(|| format!("failed to create {}", data_root.display()))?;
    fs::create_dir_all(cast_root)
        .with_context(|| format!("failed to create {}", cast_root.display()))?;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .with_context(|| format!("failed to read archive entry {index}"))?;
        let Some(enclosed) = entry.enclosed_name() else {
            bail!("archive entry {index} has an unsafe path");
        };
        let mut components = enclosed.components();
        // The archive has a single top-level directory, e.g.
        // `Drizzle.Data-community/`. Discard it.
        if components.next().is_none() {
            continue;
        }
        let mut remaining: Vec<_> = components.collect();
        let is_cast = remaining
            .first()
            .is_some_and(|component| component.as_os_str() == "Cast");
        if is_cast {
            remaining.remove(0);
        }
        let relative = remaining.iter().fold(PathBuf::new(), |path, component| {
            path.join(component.as_os_str())
        });
        if relative.as_os_str().is_empty() {
            continue;
        }
        let root = if is_cast { cast_root } else { data_root };
        let target = root.join(&relative);
        if entry.is_dir() {
            fs::create_dir_all(&target)
                .with_context(|| format!("failed to create {}", target.display()))?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("failed to create {}", parent.display()))?;
            }
            let mut output = File::create(&target)
                .with_context(|| format!("failed to create {}", target.display()))?;
            io::copy(&mut entry, &mut output)
                .with_context(|| format!("failed to extract {}", target.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target")
            .join("test-tmp")
            .join(format!(
                "rusted_rec_{label}_{}_{nanos}",
                std::process::id()
            ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn archive_entries_are_split_into_data_and_cast() {
        let dir = temp_dir("archive");
        let archive_path = dir.join("sample.zip");
        {
            let file = File::create(&archive_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let options = SimpleFileOptions::default();
            writer
                .start_file("Drizzle.Data-community/Graphics/sample.png", options)
                .unwrap();
            writer.write_all(b"graphics").unwrap();
            writer
                .start_file("Drizzle.Data-community/Cast/test.png", options)
                .unwrap();
            writer.write_all(b"cast").unwrap();
            writer.finish().unwrap();
        }

        let data_root = dir.join("data");
        let cast_root = dir.join("assets").join("drizzle-cast");
        fs::create_dir_all(&cast_root).unwrap();
        fs::write(cast_root.join("test.png"), b"old").unwrap();
        extract_archive(&archive_path, &data_root, &cast_root).unwrap();

        assert_eq!(
            fs::read(data_root.join("Graphics").join("sample.png")).unwrap(),
            b"graphics"
        );
        assert!(!data_root.join("Cast").exists());
        assert_eq!(
            fs::read(cast_root.join("test.png")).unwrap(),
            b"cast"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
