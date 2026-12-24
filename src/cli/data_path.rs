//! Runtime data location helpers.
//!
//! `path.txt` stores the *parent* directory. The renderer uses:
//! `<parent>/data` and `<parent>/assets/drizzle-cast`.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

pub const PATH_FILE_NAME: &str = "path.txt";

pub fn exe_dir() -> Result<PathBuf> {
    let exe = std::env::current_exe().context("failed to locate the current executable")?;
    exe.parent()
        .map(Path::to_path_buf)
        .ok_or_else(|| anyhow::anyhow!("executable has no parent directory"))
}

pub fn read_path_txt() -> Result<Option<PathBuf>> {
    read_path_txt_from(&exe_dir()?)
}

pub fn read_path_txt_from(exe_dir: &Path) -> Result<Option<PathBuf>> {
    let file = exe_dir.join(PATH_FILE_NAME);
    if !file.is_file() {
        return Ok(None);
    }
    let text = fs::read_to_string(&file)
        .with_context(|| format!("failed to read {}", file.display()))?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let configured = PathBuf::from(trimmed);
    let parent = if configured.is_relative() {
        exe_dir.join(configured)
    } else {
        configured
    };
    let parent = std::path::absolute(&parent)
        .with_context(|| format!("failed to resolve data parent {}", parent.display()))?;
    if is_valid_parent(&parent) {
        Ok(Some(parent))
    } else {
        Ok(None)
    }
}

pub fn write_path_txt(parent: &Path) -> Result<PathBuf> {
    write_path_txt_at(&exe_dir()?, parent)
}

pub fn write_path_txt_at(exe_dir: &Path, parent: &Path) -> Result<PathBuf> {
    let parent = std::path::absolute(parent)
        .with_context(|| format!("failed to resolve data parent {}", parent.display()))?;
    let file = exe_dir.join(PATH_FILE_NAME);
    fs::write(&file, format!("{}\n", parent.display()))
        .with_context(|| format!("failed to write {}", file.display()))?;
    Ok(parent)
}

/// Resolve the parent directory used by `-render`.
///
/// Precedence matches the CLI contract: an executable-adjacent `data/`
/// directory first, then `path.txt`, otherwise `None`.
pub fn resolve_render_parent() -> Result<Option<PathBuf>> {
    resolve_render_parent_from(&exe_dir()?)
}

pub fn resolve_render_parent_from(exe_dir: &Path) -> Result<Option<PathBuf>> {
    if is_valid_parent(exe_dir) {
        return Ok(Some(std::path::absolute(exe_dir).unwrap_or_else(|_| exe_dir.to_path_buf())));
    }
    read_path_txt_from(exe_dir)
}

pub fn data_root(parent: &Path) -> PathBuf {
    parent.join("data")
}

pub fn cast_root(parent: &Path) -> PathBuf {
    parent.join("assets").join("drizzle-cast")
}

/// A usable Drizzle data folder needs the init files that the renderer loads
/// before it can render anything.
pub fn is_data_root(data: &Path) -> bool {
    [
        data.join("Graphics").join("Init.txt"),
        data.join("Materials").join("Init.txt"),
        data.join("Effects").join("Init.txt"),
        data.join("Props").join("Init.txt"),
    ]
    .iter()
    .all(|path| path.is_file())
}

pub fn is_cast_root(cast: &Path) -> bool {
    cast.is_dir()
        && fs::read_dir(cast)
            .map(|mut entries| {
                entries.any(|entry| entry.is_ok_and(|entry| entry.path().is_file()))
            })
            .unwrap_or(false)
}

fn is_valid_parent(parent: &Path) -> bool {
    is_data_root(&data_root(parent)) && is_cast_root(&cast_root(parent))
}

pub fn validate_parent(parent: &Path) -> Result<()> {
    let data = data_root(parent);
    if !data.is_dir() {
        bail!(
            "{} is missing the data directory ({})",
            parent.display(),
            data.display()
        );
    }
    if !is_data_root(&data) {
        bail!(
            "{} is not a valid Drizzle data directory (expected Graphics/Init.txt, \
             Materials/Init.txt, Effects/Init.txt and Props/Init.txt)",
            data.display()
        );
    }
    let cast = cast_root(parent);
    if !cast.is_dir() {
        bail!(
            "{} is missing the Cast directory ({})",
            parent.display(),
            cast.display()
        );
    }
    if !is_cast_root(&cast) {
        bail!("{} is empty; expected drizzle-cast files", cast.display());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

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

    fn make_valid_data(parent: &Path) {
        for directory in ["Graphics", "Materials", "Effects", "Props"] {
            let directory = data_root(parent).join(directory);
            fs::create_dir_all(&directory).unwrap();
            fs::write(directory.join("Init.txt"), "").unwrap();
        }
    }

    fn make_valid_cast(parent: &Path) {
        let cast = cast_root(parent);
        fs::create_dir_all(&cast).unwrap();
        fs::write(cast.join("member.png"), b"").unwrap();
    }

    #[test]
    fn exe_level_data_wins_over_path_txt() {
        let exe = temp_dir("exe_data");
        let other = temp_dir("other_data");
        make_valid_data(&exe);
        make_valid_cast(&exe);
        make_valid_data(&other);
        make_valid_cast(&other);
        fs::write(exe.join(PATH_FILE_NAME), other.display().to_string()).unwrap();

        let resolved = resolve_render_parent_from(&exe).unwrap().unwrap();
        assert_eq!(resolved, exe);
        fs::remove_dir_all(exe).unwrap();
        fs::remove_dir_all(other).unwrap();
    }

    #[test]
    fn path_txt_parent_is_used_when_exe_data_is_absent() {
        let exe = temp_dir("path_txt");
        let other = temp_dir("configured");
        make_valid_data(&other);
        make_valid_cast(&other);
        fs::write(
            exe.join(PATH_FILE_NAME),
            format!("{}\n", other.display()),
        )
        .unwrap();

        let resolved = resolve_render_parent_from(&exe).unwrap().unwrap();
        assert_eq!(resolved, other);
        fs::remove_dir_all(exe).unwrap();
        fs::remove_dir_all(other).unwrap();
    }

    #[test]
    fn incomplete_exe_data_falls_back_to_path_txt() {
        let exe = temp_dir("broken_exe_data");
        let other = temp_dir("configured_after_broken");
        fs::create_dir_all(exe.join("data")).unwrap();
        fs::write(exe.join(PATH_FILE_NAME), other.display().to_string()).unwrap();
        make_valid_data(&other);
        make_valid_cast(&other);

        let resolved = resolve_render_parent_from(&exe).unwrap().unwrap();
        assert_eq!(resolved, other);
        fs::remove_dir_all(exe).unwrap();
        fs::remove_dir_all(other).unwrap();
    }

    #[test]
    fn validate_parent_requires_valid_data_and_nonempty_cast() {
        let parent = temp_dir("validate");
        make_valid_data(&parent);
        assert!(validate_parent(&parent).is_err());
        fs::create_dir_all(cast_root(&parent)).unwrap();
        assert!(validate_parent(&parent).is_err());
        make_valid_cast(&parent);
        validate_parent(&parent).unwrap();
        fs::remove_dir_all(parent).unwrap();
    }
}
