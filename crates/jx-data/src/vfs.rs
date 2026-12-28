use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::pack::Layer;
use crate::text::decode_text_utf8_first;

#[derive(Debug)]
pub enum DataError {
    Io(io::Error),
    Missing(String),
}

impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DataError::Io(err) => write!(f, "{err}"),
            DataError::Missing(path) => write!(f, "missing {path}"),
        }
    }
}

impl std::error::Error for DataError {}

impl From<io::Error> for DataError {
    fn from(err: io::Error) -> Self {
        DataError::Io(err)
    }
}

/// Loose GameServer tree. A file is opened when something asks for it.
/// The tree can have several layers: the first layer that has a file wins.
/// Startup does not walk `\maps`, so the region grid is not scanned up front.
/// Lookup matches Windows: `\` and `/` are the same, and ASCII case does not matter.
#[derive(Debug)]
pub struct DataRoot {
    /// The highest layer first. There is always at least one.
    layers: Vec<Layer>,
    cache: RefCell<HashMap<String, Option<PathBuf>>>,
}

impl DataRoot {
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, DataError> {
        Self::open_layers(vec![Layer { dir: root.into(), hide: HashSet::new() }])
    }

    /// The highest layer comes first. The last one is the complete tree of the game.
    pub fn open_layers(layers: Vec<Layer>) -> Result<Self, DataError> {
        let not_found = |text: String| DataError::Io(io::Error::new(io::ErrorKind::NotFound, text));
        if layers.is_empty() {
            return Err(not_found("no data root".to_string()));
        }
        if let Some(layer) = layers.iter().find(|layer| !layer.dir.is_dir()) {
            return Err(not_found(format!("data root {} is not a directory", layer.dir.display())));
        }
        Ok(Self {
            layers,
            cache: RefCell::new(HashMap::new()),
        })
    }

    /// The folder of the lowest layer.
    pub fn root(&self) -> &Path {
        &self.layers[self.layers.len() - 1].dir
    }

    /// The folders of all layers, the highest first.
    pub fn folders(&self) -> impl Iterator<Item = &Path> {
        self.layers.iter().map(|layer| layer.dir.as_path())
    }

    /// True when a layer takes this file of the lower layers away.
    pub fn hides(&self, virtual_path: &str) -> bool {
        let key = normalize(virtual_path);
        self.layers.iter().any(|layer| layer.hide.contains(&key))
    }

    pub fn exists(&self, virtual_path: &str) -> bool {
        self.resolve(virtual_path).is_some()
    }

    /// Filesystem path for a virtual file, after the case-insensitive lookup.
    pub fn path(&self, virtual_path: &str) -> Option<PathBuf> {
        self.resolve(virtual_path)
    }

    pub fn read(&self, virtual_path: &str) -> Result<Vec<u8>, DataError> {
        let path = self
            .resolve(virtual_path)
            .ok_or_else(|| DataError::Missing(virtual_path.to_string()))?;
        Ok(fs::read(path)?)
    }

    pub fn read_text(&self, virtual_path: &str) -> Result<String, DataError> {
        Ok(decode_text_utf8_first(&self.read(virtual_path)?))
    }

    /// Relative paths under `prefix`, using `/`, lowercase. Walks only that folder.
    pub fn list_under(&self, prefix: &str) -> Vec<String> {
        let mut found: Vec<String> = self.files_under(prefix).into_iter().map(|(key, _)| key).collect();
        found.sort_unstable();
        found
    }

    /// The files under `prefix` with their virtual paths, in the order of the disk.
    /// Of a file that several layers have, only the highest one is in the list.
    pub fn files_under(&self, prefix: &str) -> Vec<(String, PathBuf)> {
        let prefix = normalize(prefix);
        let mut found = Vec::new();
        let mut taken: HashSet<String> = HashSet::new();
        for layer in &self.layers {
            let mut files = Vec::new();
            if let Some(dir) = find_under(&layer.dir, &prefix).filter(|path| path.is_dir()) {
                let _ = walk_files(&dir, &prefix, &mut files);
            }
            files.retain(|(key, _)| !taken.contains(key));
            taken.extend(files.iter().map(|(key, _)| key.clone()));
            taken.extend(layer.hide.iter().cloned());
            found.extend(files);
        }
        found
    }

    fn resolve(&self, virtual_path: &str) -> Option<PathBuf> {
        let key = normalize(virtual_path);
        if let Some(hit) = self.cache.borrow().get(&key) {
            return hit.clone();
        }
        let mut found = None;
        for layer in &self.layers {
            found = find_under(&layer.dir, &key).filter(|path| path.is_file());
            if found.is_some() || layer.hide.contains(&key) {
                break;
            }
        }
        self.cache.borrow_mut().insert(key, found.clone());
        found
    }
}

fn find_under(root: &Path, key: &str) -> Option<PathBuf> {
    let mut current = root.to_path_buf();
    for part in key.split('/').filter(|part| !part.is_empty()) {
        if part == "." || part == ".." {
            return None;
        }
        current = find_child(&current, part)?;
    }
    Some(current)
}

fn find_child(dir: &Path, name: &str) -> Option<PathBuf> {
    let direct = dir.join(name);
    if direct.exists() {
        return Some(direct);
    }
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().eq_ignore_ascii_case(name) {
            return Some(entry.path());
        }
    }
    None
}

fn walk_files(dir: &Path, prefix: &str, found: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if path.is_dir() {
            let next = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            walk_files(&path, &next, found)?;
            continue;
        }
        if path.is_file() {
            let key = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            found.push((key, path));
        }
    }
    Ok(())
}

pub fn normalize(virtual_path: &str) -> String {
    virtual_path
        .trim()
        .trim_matches(['\\', '/'])
        .replace('\\', "/")
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_path_traversal() {
        let dir = std::env::temp_dir().join(format!("jx-data-vfs-trav-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("settings")).unwrap();
        fs::write(dir.join("secret.txt"), b"secret").unwrap();
        let root = DataRoot::open(&dir).unwrap();
        assert!(!root.exists(r"..\secret.txt"));
        assert!(!root.exists(r"settings\..\..\secret.txt"));
        assert!(root.read_text(r"..\secret.txt").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    /// `top` replaces one file of `low` and hides another one.
    fn two_layers(test: &str) -> (PathBuf, DataRoot) {
        let dir = std::env::temp_dir().join(format!("jx-data-layers-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (path, text) in [
            ("top/Settings/skills.txt", "top"),
            ("top/Settings/new.txt", "new"),
            ("low/settings/Skills.txt", "low"),
            ("low/settings/goods.txt", "goods"),
            ("low/settings/maps/a.txt", "a"),
        ] {
            let path = dir.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let hide = HashSet::from(["settings/goods.txt".to_string()]);
        let root = DataRoot::open_layers(vec![
            Layer { dir: dir.join("top"), hide },
            Layer { dir: dir.join("low"), hide: HashSet::new() },
        ])
        .unwrap();
        (dir, root)
    }

    #[test]
    fn the_highest_layer_with_a_file_wins() {
        let (dir, root) = two_layers("wins");
        assert_eq!(root.read_text(r"\settings\SKILLS.txt").unwrap(), "top");
        assert_eq!(root.read_text(r"\settings\new.txt").unwrap(), "new");
        assert_eq!(root.read_text(r"\settings\maps\a.txt").unwrap(), "a");
        assert_eq!(root.root(), dir.join("low"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_layer_hides_files_below_it() {
        let (dir, root) = two_layers("hides");
        assert!(!root.exists(r"\settings\goods.txt"));
        assert!(root.hides(r"\Settings\Goods.txt") && !root.hides(r"\settings\skills.txt"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_list_has_each_file_of_all_layers_once() {
        let (dir, root) = two_layers("list");
        assert_eq!(root.list_under("settings"), ["settings/maps/a.txt", "settings/new.txt", "settings/skills.txt"]);
        let files = root.files_under("settings");
        let skills = files.iter().find(|(key, _)| key == "settings/skills.txt").unwrap();
        assert_eq!(fs::read_to_string(&skills.1).unwrap(), "top");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_layer_is_an_error() {
        let gone = Layer { dir: std::env::temp_dir().join("jx-data-no-such-layer"), hide: HashSet::new() };
        assert!(DataRoot::open_layers(vec![gone]).is_err());
        assert!(DataRoot::open_layers(Vec::new()).is_err());
    }

    #[test]
    fn ascii_case_and_slashes() {
        let dir = std::env::temp_dir().join(format!("jx-data-vfs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("Settings")).unwrap();
        fs::write(dir.join("Settings/Skills.txt"), b"SkillId\n1\n").unwrap();

        let root = DataRoot::open(&dir).unwrap();
        assert!(root.exists(r"\settings\skills.txt"));
        assert_eq!(root.read_text(r"/Settings/Skills.txt").unwrap(), "SkillId\n1\n");
        assert!(!root.exists(r"\settings\missing.txt"));
        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn reads_utf8_bom_and_gbk_fallback() {
        let dir = std::env::temp_dir().join(format!("jx-data-vfs-enc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("settings")).unwrap();
        let mut utf8_bom = vec![0xEF, 0xBB, 0xBF];
        utf8_bom.extend_from_slice("Thiên Hoàng Long Khí".as_bytes());
        fs::write(dir.join("settings/utf8.txt"), utf8_bom).unwrap();
        let (gbk, _, _) = encoding_rs::GBK.encode("两湖区");
        fs::write(dir.join("settings/gbk.txt"), gbk.as_ref()).unwrap();

        let root = DataRoot::open(&dir).unwrap();
        assert_eq!(root.read_text(r"\settings\utf8.txt").unwrap(), "Thiên Hoàng Long Khí");
        assert_eq!(root.read_text(r"\settings\gbk.txt").unwrap(), "两湖区");
        let _ = fs::remove_dir_all(&dir);
    }
}
