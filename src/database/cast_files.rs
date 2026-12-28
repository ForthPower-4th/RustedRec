use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, RwLock};

/// A one-time index of the Cast asset directory. It stores paths only; image
/// pixels are still decoded lazily by the renderer's asset loader.
struct CastIndex {
    by_name: HashMap<String, PathBuf>,
}

impl CastIndex {
    fn build(cast_root: &Path) -> Self {
        let mut files = Vec::new();
        collect_cast_files(cast_root, &mut files);
        files.sort();

        let mut by_name = HashMap::new();
        for path in files {
            let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let file_name = file_name.to_ascii_lowercase();
            // `file_name` is an exact match. Every suffix after an underscore
            // is also a candidate for the old `ends_with("_{name}")` rule.
            by_name
                .entry(file_name.clone())
                .or_insert_with(|| path.clone());
            for (index, _) in file_name.match_indices('_') {
                by_name
                    .entry(file_name[index + 1..].to_owned())
                    .or_insert_with(|| path.clone());
            }
        }

        Self { by_name }
    }
}

static CAST_INDEXES: LazyLock<RwLock<HashMap<PathBuf, Arc<CastIndex>>>> =
    LazyLock::new(|| RwLock::new(HashMap::new()));

fn cast_index(cast_root: &Path) -> Arc<CastIndex> {
    if let Some(index) = CAST_INDEXES
        .read()
        .expect("cast index cache poisoned")
        .get(cast_root)
        .cloned()
    {
        return index;
    }

    let index = Arc::new(CastIndex::build(cast_root));
    let mut indexes = CAST_INDEXES.write().expect("cast index cache poisoned");
    indexes
        .entry(cast_root.to_path_buf())
        .or_insert(index)
        .clone()
}

/// Resolve a Cast file by exact filename or by the legacy `_{name}` suffix
/// rule. The directory is indexed once per cast root, so this does not scan
/// the filesystem for every requested name.
pub(crate) fn find_cast_member_file(name: &str) -> Option<PathBuf> {
    let cast_root = crate::database::get_cast_path();
    cast_index(&cast_root)
        .by_name
        .get(&name.to_ascii_lowercase())
        .cloned()
}

fn collect_cast_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_cast_files(&path, out);
        } else {
            out.push(path);
        }
    }
}
