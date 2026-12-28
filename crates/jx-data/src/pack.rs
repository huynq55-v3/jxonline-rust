//! A game pack: a folder with `pack.json` that says which data a game uses.
//!
//! A pack lies on top of its base pack and replaces only the files that it has.
//! The base is a folder beside the pack.

use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value};

use crate::vfs::normalize;

/// The place where a new character begins. Without `at`, it is the middle of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Start {
    pub map: i32,
    pub at: Option<(i32, i32)>,
}

/// One data folder of a pack, and the files of lower layers that the pack takes away.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layer {
    pub dir: PathBuf,
    pub hide: HashSet<String>,
}

/// A pack with everything that it takes over from its base packs.
#[derive(Clone, Debug)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub start: Start,
    pub modules: Vec<String>,
    /// Data folders, the highest layer first.
    pub server: Vec<Layer>,
    pub client: Vec<Layer>,
}

/// The text names the file and the field that are wrong.
#[derive(Debug, PartialEq, Eq)]
pub struct PackError(String);

impl std::fmt::Display for PackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PackError {}

struct Manifest {
    id: String,
    name: String,
    base: Option<String>,
    start: Start,
    modules: Option<Vec<String>>,
    server: Vec<Layer>,
    client: Vec<Layer>,
}

/// The folder `packs/jx` of the original game: in the current folder,
/// or else beside the program or in a folder above it.
pub fn original_pack_dir() -> PathBuf {
    let near = PathBuf::from("packs/jx");
    if near.is_dir() {
        return near;
    }
    let program = std::env::current_exe().unwrap_or_default();
    program.ancestors().skip(1).map(|dir| dir.join(&near)).find(|dir| dir.is_dir()).unwrap_or(near)
}

impl Pack {
    pub fn open(dir: impl AsRef<Path>) -> Result<Self, PackError> {
        let dir = dir.as_ref();
        let top = Manifest::read(dir)?;
        let mut pack = Pack {
            id: top.id,
            name: top.name,
            start: top.start,
            modules: Vec::new(),
            server: top.server,
            client: top.client,
        };
        let mut modules = top.modules;
        let mut seen = vec![pack.id.clone()];
        let mut base = top.base;
        while let Some(id) = base {
            if seen.contains(&id) {
                return Err(PackError(format!(
                    "{}: base: the packs use each other in a circle: {} -> {id}",
                    dir.join("pack.json").display(),
                    seen.join(" -> ")
                )));
            }
            let lower = Manifest::read(&dir.join("..").join(&id))?;
            if lower.id != id {
                return Err(PackError(format!("base: the pack in folder {id} has the id {}", lower.id)));
            }
            pack.server.extend(lower.server);
            pack.client.extend(lower.client);
            modules = modules.or(lower.modules);
            base = lower.base;
            seen.push(id);
        }
        pack.modules = modules.unwrap_or_default();
        Ok(pack)
    }

    pub fn has_module(&self, id: &str) -> bool {
        self.modules.iter().any(|module| module == id)
    }
}

impl Manifest {
    fn read(dir: &Path) -> Result<Self, PackError> {
        let path = dir.join("pack.json");
        let fail = |text: String| PackError(format!("{}: {text}", path.display()));
        let text = fs::read_to_string(&path).map_err(|err| fail(err.to_string()))?;
        let value: Value = serde_json::from_str(&text).map_err(|err| fail(err.to_string()))?;
        let fields = value.as_object().ok_or_else(|| fail("must be an object".to_string()))?;
        Self::parse(fields, dir).map_err(fail)
    }

    fn parse(fields: &Map<String, Value>, dir: &Path) -> Result<Self, String> {
        const KNOWN: [&str; 8] = ["id", "name", "base", "start", "modules", "server", "client", "hide"];
        if let Some(name) = fields.keys().find(|name| !KNOWN.contains(&name.as_str())) {
            return Err(format!("{name}: unknown field"));
        }
        let hide: HashSet<String> =
            texts(fields, "hide")?.unwrap_or_default().iter().map(|path| normalize(path)).collect();
        let layers = |name: &str| -> Result<Vec<Layer>, String> {
            texts(fields, name)?
                .unwrap_or_default()
                .into_iter()
                .map(|folder| {
                    if !stays_inside(&folder) {
                        return Err(format!("{name}: {folder} leaves the folder of the pack"));
                    }
                    let dir = dir.join(&folder);
                    if !dir.is_dir() {
                        return Err(format!("{name}: there is no folder {folder}"));
                    }
                    Ok(Layer { dir, hide: hide.clone() })
                })
                .collect()
        };
        Ok(Self {
            id: pack_id("id", &text(fields, "id")?)?,
            name: text(fields, "name")?,
            base: match fields.get("base") {
                None => None,
                Some(_) => Some(pack_id("base", &text(fields, "base")?)?),
            },
            start: start(fields)?,
            modules: texts(fields, "modules")?,
            server: layers("server")?,
            client: layers("client")?,
        })
    }
}

fn text(fields: &Map<String, Value>, name: &str) -> Result<String, String> {
    match fields.get(name) {
        None => Err(format!("{name}: missing")),
        Some(Value::String(text)) if !text.trim().is_empty() => Ok(text.clone()),
        Some(_) => Err(format!("{name}: must be a text that is not empty")),
    }
}

fn texts(fields: &Map<String, Value>, name: &str) -> Result<Option<Vec<String>>, String> {
    let Some(value) = fields.get(name) else {
        return Ok(None);
    };
    let wrong = || format!("{name}: must be a list of texts");
    let list = value.as_array().ok_or_else(wrong)?;
    list.iter().map(|item| item.as_str().map(str::to_string).ok_or_else(wrong)).collect::<Result<_, _>>().map(Some)
}

fn start(fields: &Map<String, Value>) -> Result<Start, String> {
    let place = fields.get("start").ok_or("start: missing")?;
    let place = place.as_object().ok_or("start: must be an object")?;
    let number = |name: &str| match place.get(name) {
        None => Ok(None),
        Some(value) => value
            .as_i64()
            .and_then(|number| i32::try_from(number).ok())
            .map(Some)
            .ok_or_else(|| format!("start.{name}: must be a whole number")),
    };
    let map = number("map")?.ok_or("start.map: missing")?;
    let at = match (number("x")?, number("y")?) {
        (Some(x), Some(y)) => Some((x, y)),
        (None, None) => None,
        _ => return Err("start: needs both x and y, or neither".to_string()),
    };
    Ok(Start { map, at })
}

/// An ID is also the name of a folder, so it has only plain characters.
fn pack_id(field: &str, id: &str) -> Result<String, String> {
    if id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') {
        Ok(id.to_string())
    } else {
        Err(format!("{field}: {id} may only have a-z, 0-9 and -"))
    }
}

fn stays_inside(folder: &str) -> bool {
    !folder.contains('\\')
        && !folder.is_empty()
        && Path::new(folder).components().all(|part| matches!(part, Component::Normal(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder with packs that goes away at the end of the test.
    struct Packs(PathBuf);

    impl Packs {
        fn new(test: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("jx-pack-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn add(&self, folder: &str, json: &str) -> &Self {
            let dir = self.0.join(folder);
            fs::create_dir_all(dir.join("server")).unwrap();
            fs::create_dir_all(dir.join("client")).unwrap();
            fs::write(dir.join("pack.json"), json).unwrap();
            self
        }

        fn open(&self, folder: &str) -> Result<Pack, PackError> {
            Pack::open(self.0.join(folder))
        }

        fn error(&self, json: &str) -> String {
            self.add("wrong", json).open("wrong").unwrap_err().to_string()
        }
    }

    impl Drop for Packs {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const BASE: &str = r#"{"id": "base", "name": "Base", "start": {"map": 53}, "server": ["server"], "modules": ["trade"]}"#;

    #[test]
    fn a_pack_lies_on_its_base() {
        let packs = Packs::new("base");
        packs.add("base", BASE).add(
            "small",
            r#"{"id": "small", "name": "Small", "base": "base", "start": {"map": 9, "x": 512, "y": 1024},
                "server": ["server"], "client": ["client"], "hide": ["\\Settings\\Goods.txt"]}"#,
        );
        let pack = packs.open("small").unwrap();
        assert_eq!((pack.id.as_str(), pack.name.as_str()), ("small", "Small"));
        assert_eq!(pack.start, Start { map: 9, at: Some((512, 1024)) });
        assert_eq!(pack.server.len(), 2);
        assert_eq!(pack.server[0].dir, packs.0.join("small/server"));
        assert!(pack.server[0].hide.contains("settings/goods.txt"));
        assert!(pack.server[1].hide.is_empty());
        assert_eq!(pack.client.len(), 1);
    }

    #[test]
    fn modules_come_from_the_base_unless_the_pack_lists_its_own() {
        let packs = Packs::new("modules");
        packs
            .add("base", BASE)
            .add("same", r#"{"id": "same", "name": "Same", "base": "base", "start": {"map": 1}}"#)
            .add("none", r#"{"id": "none", "name": "None", "base": "base", "start": {"map": 1}, "modules": []}"#);
        assert!(packs.open("same").unwrap().has_module("trade"));
        assert!(!packs.open("none").unwrap().has_module("trade"));
    }

    #[test]
    fn the_original_game_is_a_pack() {
        let pack = Pack::open(original_pack_dir()).unwrap();
        assert_eq!(pack.id, "jx");
        assert_eq!(pack.start, Start { map: 53, at: None });
        assert_eq!(pack.server.len(), 1);
    }

    #[test]
    fn packs_in_a_circle_are_an_error() {
        let packs = Packs::new("circle");
        packs
            .add("a", r#"{"id": "a", "name": "A", "base": "b", "start": {"map": 1}}"#)
            .add("b", r#"{"id": "b", "name": "B", "base": "a", "start": {"map": 1}}"#);
        assert!(packs.open("a").unwrap_err().to_string().contains("a -> b -> a"));
    }

    #[test]
    fn an_error_names_the_field() {
        let packs = Packs::new("errors");
        for (json, field) in [
            (r#"{"name": "A", "start": {"map": 1}}"#, "id: missing"),
            (r#"{"id": "a", "start": {"map": 1}}"#, "name: missing"),
            (r#"{"id": "a", "name": "A"}"#, "start: missing"),
            (r#"{"id": "a", "name": "A", "start": {}}"#, "start.map: missing"),
            (r#"{"id": "a", "name": "A", "start": {"map": "1"}}"#, "start.map: must be"),
            (r#"{"id": "a", "name": "A", "start": {"map": 1, "x": 5}}"#, "start: needs both"),
            (r#"{"id": "../a", "name": "A", "start": {"map": 1}}"#, "id: ../a may only"),
            (r#"{"id": "a", "name": "A", "start": {"map": 1}, "modules": "trade"}"#, "modules: must be a list"),
            (r#"{"id": "a", "name": "A", "start": {"map": 1}, "server": ["none"]}"#, "server: there is no folder"),
            (r#"{"id": "a", "name": "A", "start": {"map": 1}, "sever": []}"#, "sever: unknown field"),
        ] {
            let error = packs.error(json);
            assert!(error.contains("pack.json: ") && error.contains(field), "{error}");
        }
        assert!(packs.error("{").contains("pack.json: "));
        assert!(packs.error(r#"{"id": "a", "name": "A", "start": {"map": 1}, "base": "gone"}"#).contains("gone"));
    }

    #[test]
    fn a_data_folder_stays_inside_the_pack() {
        let packs = Packs::new("inside");
        for folder in ["..", "../base", "server/../..", "/tmp", "", "..\\\\base"] {
            let json = format!(r#"{{"id": "a", "name": "A", "start": {{"map": 1}}, "server": ["{folder}"]}}"#);
            assert!(packs.error(&json).contains("leaves the folder"), "{folder}");
        }
    }
}
