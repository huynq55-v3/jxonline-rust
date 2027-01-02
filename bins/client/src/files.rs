//! Case-insensitive view of data/client plus a decoded-sprite cache.
//! The original game used Windows paths; the loose tree is on Linux.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use jx_data::Layer;
use jx_pak::PakFile;
use jx_spr::{Sheet, Spr, SprFrame};

/// Cheap to clone: region decoding runs on worker threads.
#[derive(Resource, Clone)]
pub struct Files(std::sync::Arc<FilesInner>);

impl std::ops::Deref for Files {
    type Target = FilesInner;
    fn deref(&self) -> &FilesInner {
        &self.0
    }
}

pub struct FilesInner {
    /// The folder of the lowest layer.
    pub root: PathBuf,
    /// Files of all layers. The maps of the lowest layer are not here.
    index: HashMap<String, PathBuf>,
    /// Files that an upper layer takes away from the lower ones, the `.pak` files included.
    hidden: HashSet<String>,
    /// Tables of upper layers whose rows come after the rows of the lower ones, the highest first.
    added: HashMap<String, Vec<PathBuf>>,
    pak_loose: HashMap<String, PathBuf>,
    paks: Vec<Mutex<PakFile>>,
    pak_id_map: HashMap<u32, usize>,
    sprites: RwLock<HashMap<String, Option<Arc<Spr>>>>,
}

pub fn key(vpath: &str) -> String {
    let mut s = vpath.replace('\\', "/").to_lowercase();
    while s.contains("//") {
        s = s.replace("//", "/");
    }
    s.trim_start_matches('/').to_string()
}

/// Convert a virtual path (UTF-8, `/` or `\`) into its XPack GBK hash ID (`KPakList::FileNameToId`).
pub fn pak_id(vpath: &str) -> u32 {
    let mut s = vpath.replace('/', "\\");
    while s.contains("\\\\") {
        s = s.replace("\\\\", "\\");
    }
    let trimmed = s.trim_start_matches('\\');
    let mut win = String::with_capacity(trimmed.len() + 1);
    win.push('\\');
    win.push_str(trimmed);
    let gbk = jx_data::encode_gbk(&win);
    jx_pak::file_name_to_id(&gbk)
}

fn find_package_ini(dir: &Path) -> Option<PathBuf> {
    for name in [
        "packagexp.ini",
        "PackageXP.ini",
        "PACKAGEXP.INI",
        "package.ini",
        "Package.ini",
        "PACKAGE.INI",
    ] {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn scan_loose_asset_dirs(pak_root: &Path) -> HashMap<String, PathBuf> {
    const ALLOWED_DIRS: &[&str] = &["spr", "ui", "settings", "script", "font", "music", "sound"];
    let mut out = HashMap::new();
    let Ok(rd) = std::fs::read_dir(pak_root) else {
        return out;
    };
    let mut stack = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if ALLOWED_DIRS.iter().any(|&a| a.eq_ignore_ascii_case(name)) {
                    stack.push(p);
                }
            }
        }
    }
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(rel) = p.strip_prefix(pak_root) {
                out.insert(key(&rel.to_string_lossy()), p);
            }
        }
    }
    out
}

/// All files below `root` with their keys.
fn files_in(root: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for p in rd.flatten().map(|e| e.path()) {
            if p.is_dir() {
                stack.push(p);
            } else if let Ok(rel) = p.strip_prefix(root) {
                found.push((key(&rel.to_string_lossy()), p));
            }
        }
    }
    found
}

/// The path of the RON file that can take the place of a `.spr` file.
fn sheet_of(vpath: &str) -> Option<String> {
    let (name, format) = vpath.rsplit_once('.')?;
    format.eq_ignore_ascii_case("spr").then(|| format!("{name}.ron"))
}

/// The frames of a PNG file, with the RON text that describes them.
fn read_sheet(png: &[u8], ron: &str) -> Result<Spr, String> {
    let sheet = Sheet::parse(ron)?;
    let image = Image::from_buffer(
        png,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::Default,
        RenderAssetUsages::default(),
    )
    .map_err(|err| err.to_string())?;
    let image = match image.texture_descriptor.format {
        TextureFormat::Rgba8UnormSrgb => image,
        _ => image.convert(TextureFormat::Rgba8UnormSrgb).ok_or("the colors of the picture are not supported")?,
    };
    sheet.cut(image.width(), image.height(), image.data.as_deref().unwrap_or_default())
}

impl Files {
    pub fn scan(root: &Path) -> Self {
        Self::scan_layers(&[], root)
    }

    /// `upper` are the layers on top of `root`, the highest first.
    pub fn scan_layers(upper: &[Layer], root: &Path) -> Self {
        let env_pak = std::env::var("JX_PAK_ROOT")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);
        let pak_root = env_pak
            .as_deref()
            .or_else(|| find_package_ini(root).map(|_| root));
        Self::mount(upper, root, pak_root)
    }

    pub fn scan_with_pak(root: &Path, pak_root: Option<&Path>) -> Self {
        Self::mount(&[], root, pak_root)
    }

    fn mount(upper: &[Layer], root: &Path, pak_root: Option<&Path>) -> Self {
        let mut index = HashMap::new();
        let mut hidden = HashSet::new();
        let mut added: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for layer in upper {
            let files = files_in(&layer.dir);
            // A `.spr` file of this layer also wins over a RON file of the lower layers.
            let covered: Vec<String> = files.iter().filter_map(|(key, _)| sheet_of(key)).collect();
            for (key, path) in files {
                if hidden.contains(&key) || index.contains_key(&key) {
                    continue;
                }
                if layer.add.contains(&key) {
                    added.entry(key).or_default().push(path);
                } else {
                    index.insert(key, path);
                }
            }
            hidden.extend(layer.hide.iter().cloned());
            hidden.extend(covered);
        }
        let mut stack = vec![root.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    // maps hold ~13k region files and are addressed directly
                    if p.file_name().is_some_and(|n| n == "maps") && dir == root {
                        continue;
                    }
                    stack.push(p);
                } else if let Ok(rel) = p.strip_prefix(root) {
                    let key = key(&rel.to_string_lossy());
                    if !hidden.contains(&key) {
                        index.entry(key).or_insert(p);
                    }
                }
            }
        }

        let mut pak_loose = HashMap::new();
        let mut paks: Vec<Mutex<PakFile>> = Vec::new();
        let mut pak_id_map: HashMap<u32, usize> = HashMap::new();

        if let Some(pr) = pak_root {
            if pr != root {
                pak_loose = scan_loose_asset_dirs(pr);
            }
            if let Some(ini) = find_package_ini(pr) {
                match jx_pak::read_package_list(pr, &ini) {
                    Ok(list) => {
                        for pak_path in &list.files {
                            match jx_pak::open_pak(pak_path) {
                                Ok(pak) => {
                                    let idx = paks.len();
                                    for id in pak.entry_ids() {
                                        pak_id_map.entry(id).or_insert(idx);
                                    }
                                    paks.push(Mutex::new(pak));
                                }
                                Err(e) => warn!("skip pak {}: {e}", pak_path.display()),
                            }
                        }
                        info!(
                            "mounted {} pak archives ({} unique entries) + {} loose overlay files from {}",
                            paks.len(),
                            pak_id_map.len(),
                            pak_loose.len(),
                            pr.display()
                        );
                    }
                    Err(e) => warn!("failed to read {}: {e}", ini.display()),
                }
            } else if !pak_loose.is_empty() {
                info!(
                    "mounted {} loose overlay files from {} (no package.ini)",
                    pak_loose.len(),
                    pr.display()
                );
            }
        }

        info!("indexed {} client files", index.len());
        Self(std::sync::Arc::new(FilesInner {
            root: root.to_path_buf(),
            index,
            hidden,
            added,
            pak_loose,
            paks,
            pak_id_map,
            sprites: RwLock::new(HashMap::new()),
        }))
    }
}

impl FilesInner {
    pub fn find(&self, vpath: &str) -> Option<&PathBuf> {
        let k = key(vpath);
        self.index.get(&k).or_else(|| self.pak_loose.get(&k).filter(|_| !self.hidden.contains(&k)))
    }

    /// Is there a map folder in this place in one of the layers? `dir` is below the root.
    pub fn has_map_dir(&self, dir: &Path) -> bool {
        let Ok(rel) = dir.strip_prefix(&self.root) else { return false };
        let prefix = format!("{}/", key(&rel.to_string_lossy()));
        dir.is_dir() || self.index.keys().any(|k| k.starts_with(&prefix))
    }

    /// Read a file of a map. `path` is below the root, but an upper layer can replace the file.
    pub fn read_map_file(&self, path: &Path) -> Option<Vec<u8>> {
        let rel = path.strip_prefix(&self.root).ok()?.to_string_lossy();
        let k = key(&rel);
        if !self.index.contains_key(&k) && !self.hidden.contains(&k) {
            if let Ok(bytes) = std::fs::read(path) {
                return Some(bytes);
            }
        }
        self.read(&rel)
    }

    /// The obstacles of a whole map, with the regions that upper layers replace, add or take away.
    /// `dir` is below the root.
    pub fn map_obstacles(&self, dir: &Path) -> jx_nav::ObstacleMap {
        let mut map = jx_nav::ObstacleMap::load_dir(dir);
        let Ok(rel) = dir.strip_prefix(&self.root) else { return map };
        let prefix = format!("{}/", key(&rel.to_string_lossy()));
        let region = |key: &str| {
            let (row, file) = key.strip_prefix(&prefix)?.split_once('/')?;
            let column = file.strip_suffix("_region_c.dat")?;
            Some((column.parse::<i32>().ok()?, row.strip_prefix("v_")?.parse::<i32>().ok()?))
        };
        for at in self.hidden.iter().filter_map(|key| region(key)) {
            map.regions.remove(&at);
        }
        for (key, path) in &self.index {
            let Some(at) = region(key) else { continue };
            map.regions.remove(&at);
            if let Some(obstacles) = std::fs::read(path).ok().and_then(|bytes| jx_data::obstacles_of(&bytes)) {
                map.regions.insert(at, obstacles);
            }
        }
        map
    }

    pub fn exists(&self, vpath: &str) -> bool {
        let k = key(vpath);
        if self.index.contains_key(&k) || self.added.contains_key(&k) || sheet_of(&k).is_some_and(|ron| self.index.contains_key(&ron)) {
            return true;
        }
        if self.hidden.contains(&k) {
            return false;
        }
        if self.pak_loose.contains_key(&k) {
            return true;
        }
        if !self.pak_id_map.is_empty() {
            let id = pak_id(vpath);
            if self.pak_id_map.contains_key(&id) {
                return true;
            }
        }
        false
    }

    pub fn pak_count(&self) -> usize {
        self.paks.len()
    }

    pub fn pak_summary(&self) -> (usize, usize, usize) {
        (self.paks.len(), self.pak_id_map.len(), self.pak_loose.len())
    }

    pub fn read(&self, vpath: &str) -> Option<Vec<u8>> {
        let table = self.read_highest(vpath);
        let Some(added) = self.added.get(&key(vpath)) else {
            return table;
        };
        let mut added = added.iter().rev().filter_map(|path| std::fs::read(path).ok());
        let table = table.or_else(|| added.next())?;
        added
            .try_fold(table, |table, rows| jx_data::add_rows(vpath, &table, &rows))
            .map_err(|err| warn!("{err}"))
            .ok()
    }

    /// The file of the highest layer that has it, without the rows of `added`.
    fn read_highest(&self, vpath: &str) -> Option<Vec<u8>> {
        let k = key(vpath);
        if let Some(p) = self.index.get(&k) {
            if let Ok(b) = std::fs::read(p) {
                return Some(b);
            }
        }
        if self.hidden.contains(&k) {
            return None;
        }
        if let Some(p) = self.pak_loose.get(&k) {
            if let Ok(b) = std::fs::read(p) {
                return Some(b);
            }
        }
        if !self.pak_id_map.is_empty() {
            let id = pak_id(vpath);
            if let Some(&idx) = self.pak_id_map.get(&id) {
                if let Ok(mut pak) = self.paks[idx].lock() {
                    if let Ok(Some(bytes)) = pak.read_id(id) {
                        return Some(bytes);
                    }
                }
            }
        }
        None
    }

    pub fn text(&self, vpath: &str) -> Option<String> {
        self.read(vpath).map(|b| jx_data::decode_text_utf8_first(&b))
    }

    /// `path/name.png` with `path/name.ron` takes the place of `path/name.spr`.
    fn sheet(&self, vpath: &str) -> Option<Result<Spr, String>> {
        // By the key: a map file can name the sprite with its original name.
        let ron_path = sheet_of(&key(vpath))?;
        self.find(&ron_path)?;
        let ron = self.text(&ron_path)?;
        let png = self.read(&format!("{}png", ron_path.strip_suffix("ron")?));
        Some(png.ok_or_else(|| "the PNG file is missing".to_string()).and_then(|png| read_sheet(&png, &ron)))
    }

    /// Decode (and cache) a sprite without holding the cache lock during I/O or RLE decode.
    pub fn spr(&self, vpath: &str) -> Option<Arc<Spr>> {
        if vpath.trim().is_empty() {
            return None;
        }
        let k = key(vpath);
        if let Some(hit) = self.sprites.read().unwrap().get(&k) {
            return hit.clone();
        }
        let loaded = match self.sheet(vpath).or_else(|| Some(jx_spr::decode(&self.read(vpath)?))) {
            None => {
                warn!("missing sprite {vpath}");
                None
            }
            Some(Ok(s)) => Some(Arc::new(s)),
            Some(Err(e)) => {
                warn!("bad sprite {vpath}: {e}");
                None
            }
        };
        let mut cache = self.sprites.write().unwrap();
        cache.entry(k).or_insert_with(|| loaded.clone()).clone()
    }
}

pub fn rgba_image(w: u32, h: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// The size on the screen of a frame whose image has another number of pixels.
pub fn draw_size(f: &SprFrame) -> Option<Vec2> {
    f.sharp.as_ref().map(|_| Vec2::new(f.width as f32, f.height as f32))
}

/// Tight frame image (`frame.width x frame.height`), or the sharp one. Draw it with [`draw_size`].
pub fn frame_image(s: &Spr, frame: usize) -> Option<Image> {
    let f = s.frame(frame)?;
    if f.width == 0 || f.height == 0 {
        return None;
    }
    if let Some(sharp) = &f.sharp {
        return Some(rgba_image(sharp.width, sharp.height, sharp.rgba.clone()));
    }
    Some(rgba_image(f.width as u32, f.height as u32, f.rgba.clone()))
}

/// Image for a window, which gives it a size: the sharp one, or else the full canvas.
pub fn window_image(s: &Spr, frame: usize) -> Option<Image> {
    if s.frame(frame)?.sharp.is_some() { frame_image(s, frame) } else { full_frame_image(s, frame) }
}

/// Full sprite canvas (`spr.width x spr.height`) with the frame placed at `(offset_x, offset_y)`.
pub fn full_frame_image(s: &Spr, frame: usize) -> Option<Image> {
    let f = s.frame(frame)?;
    let (w, h) = (s.width as usize, s.height as usize);
    if w == 0 || h == 0 {
        return None;
    }
    let mut canvas = vec![0u8; w * h * 4];
    let (fw, fh) = (f.width as usize, f.height as usize);
    let (ox, oy) = (f.offset_x as i32, f.offset_y as i32);
    for sy in 0..fh {
        let py = sy as i32 + oy;
        if !(0..h as i32).contains(&py) {
            continue;
        }
        for sx in 0..fw {
            let px = sx as i32 + ox;
            if !(0..w as i32).contains(&px) {
                continue;
            }
            let src = (sy * fw + sx) * 4;
            let dst = (py as usize * w + px as usize) * 4;
            canvas[dst..dst + 4].copy_from_slice(&f.rgba[src..src + 4]);
        }
    }
    Some(rgba_image(w as u32, h as u32, canvas))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `top` replaces one file and one region of `low`, adds a map and hides one file.
    fn two_layers(test: &str) -> (PathBuf, Files) {
        let dir = std::env::temp_dir().join(format!("jx-client-layers-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in [
            ("top/Settings/MapList.ini", "1=town\n2=Cave\n"),
            ("top/maps/town/v_001/002_Region_C.dat", "top 2"),
            ("top/maps/Cave/v_001/001_region_c.dat", "cave"),
            ("low/settings/maplist.ini", "1=town\n"),
            ("low/settings/goods.txt", "goods"),
            ("low/maps/town/v_001/001_region_c.dat", "low 1"),
            ("low/maps/town/v_001/002_region_c.dat", "low 2"),
            ("low/maps/town/v_001/003_region_c.dat", "low 3"),
        ] {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let hide = ["settings/goods.txt", "maps/town/v_001/003_region_c.dat"].map(String::from).into();
        let files = Files::mount(&[Layer { dir: dir.join("top"), hide, ..Default::default() }], &dir.join("low"), None);
        (dir, files)
    }

    #[test]
    fn the_highest_layer_with_a_file_wins() {
        let (dir, files) = two_layers("wins");
        assert!(files.text("settings/MapList.ini").unwrap().contains("Cave"));
        assert!(!files.exists(r"\settings\goods.txt"));
        assert!(files.read(r"\settings\goods.txt").is_none() && files.find("settings/goods.txt").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_layer_adds_rows_to_a_table_below_it() {
        let dir = std::env::temp_dir().join(format!("jx-client-add-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (path, text) in [
            ("top/settings/a.txt", "Name\nB\n"),
            ("top/settings/own.txt", "Name\nC\n"),
            ("low/settings/A.txt", "Name\tLevel\nA\t1\n"),
        ] {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let add = ["settings/a.txt", "settings/own.txt"].map(String::from).into();
        let top = Layer { dir: dir.join("top"), add, ..Default::default() };
        let files = Files::mount(&[top], &dir.join("low"), None);
        assert_eq!(files.text(r"\settings\a.txt").unwrap(), "Name\tLevel\nA\t1\r\nB\t\r\n");
        assert_eq!(files.text("settings/own.txt").unwrap(), "Name\nC\n");
        assert!(files.exists("settings/own.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A PNG file with one row of pixels.
    fn png(rgba: &[u8]) -> Vec<u8> {
        let image = rgba_image((rgba.len() / 4) as u32, 1, rgba.to_vec());
        let mut out = std::io::Cursor::new(Vec::new());
        image.try_into_dynamic().unwrap().write_to(&mut out, bevy::image::ImageFormat::Png.as_image_crate_format().unwrap()).unwrap();
        out.into_inner()
    }

    #[test]
    fn a_png_with_a_ron_file_takes_the_place_of_a_spr() {
        let dir = std::env::temp_dir().join(format!("jx-client-sheet-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let picture = png(&[200, 0, 0, 255, 200, 0, 0, 255, 0, 0, 100, 255, 0, 0, 100, 255]);
        let ron = b"(frame: (2, 1), columns: 2, frames: 2, scale: 0.5, anchor: (2, 0))".as_slice();
        for (path, bytes) in [
            ("top/spr/old.spr", b"SPR".as_slice()),
            ("low/spr/wolf.spr", b"SPR"),
            ("low/spr/wolf.ron", ron),
            ("low/spr/wolf.png", &picture),
            ("low/spr/new.ron", ron),
            ("low/spr/new.png", &picture),
            ("low/spr/old.ron", ron),
            ("low/spr/old.png", &picture),
            ("low/spr/half.ron", ron),
            ("low/spr/雪石.ron", ron),
            ("low/spr/雪石.png", &picture),
        ] {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        let files = Files::mount(&[Layer { dir: dir.join("top"), ..Default::default() }], &dir.join("low"), None);

        let wolf = files.spr(r"\Spr\Wolf.spr").unwrap();
        assert_eq!((wolf.width, wolf.height, wolf.frames.len(), wolf.ref_spot()), (1, 1, 2, (1, 0)));
        assert_eq!(wolf.frames[1].rgba, [0, 0, 100, 255]);
        assert_eq!(frame_image(&wolf, 1).unwrap().size(), UVec2::new(2, 1));
        assert_eq!(draw_size(&wolf.frames[1]), Some(Vec2::new(1.0, 1.0)));

        assert!(files.exists("spr/new.spr") && files.spr("spr/new.spr").is_some());
        assert!(files.spr("spr/old.spr").is_none(), "the upper layer wins, and its file is not complete");
        assert!(files.spr("spr/half.spr").is_none(), "the PNG file is missing");
        assert!(files.spr(r"\spr\雪石.spr").is_some(), "a map file names the sprite with its original name");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_map_takes_its_regions_from_all_layers() {
        let (dir, files) = two_layers("map");
        let town = crate::world::map_dir(&files, 1).unwrap();
        let region = |map: &Path, x: i32| files.read_map_file(&map.join(format!("v_001/{x:03}_region_c.dat")));
        assert_eq!(region(&town, 1).unwrap(), b"low 1");
        assert_eq!(region(&town, 2).unwrap(), b"top 2");
        assert_eq!(region(&town, 3), None);
        let cave = crate::world::map_dir(&files, 2).unwrap();
        assert_eq!(region(&cave, 1).unwrap(), b"cave");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_obstacles_of_a_map_come_from_all_layers() {
        let (dir, files) = two_layers("obstacles");
        // One section with the 16 x 32 cells, all of the same kind.
        let region = |kind: i32| {
            let cells = std::iter::repeat_n(kind, 16 * 32);
            [1, 0, 16 * 32 * 4].into_iter().chain(cells).flat_map(i32::to_le_bytes).collect::<Vec<u8>>()
        };
        for (path, kind) in [
            ("top/maps/town/v_001/002_Region_C.dat", 0x11),
            ("top/maps/Cave/v_001/001_region_c.dat", 0x11),
            ("low/maps/town/v_001/001_region_c.dat", 0x12),
            ("low/maps/town/v_001/002_region_c.dat", 0),
            ("low/maps/town/v_001/003_region_c.dat", 0x11),
        ] {
            std::fs::write(dir.join(path), region(kind)).unwrap();
        }
        let of = |world: i32| {
            let map = files.map_obstacles(&crate::world::map_dir(&files, world).unwrap());
            let mut cells: Vec<_> = map.regions.iter().map(|(at, cells)| (*at, cells[0])).collect();
            cells.sort_unstable();
            cells
        };
        assert_eq!(of(1), [((1, 1), 0x12), ((2, 1), 0x11)], "region 2 is replaced, and region 3 is hidden");
        assert_eq!(of(2), [((1, 1), 0x11)], "only the upper layer has this map");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pak_id_matches_gbk_xpack_hash_with_any_slashes() {
        // Known KPakList::FileNameToId vector for `\settings\武器物理攻击对照表.txt`
        assert_eq!(pak_id(r"\settings\武器物理攻击对照表.txt"), 0x4330_f15f);
        assert_eq!(pak_id("settings/武器物理攻击对照表.txt"), 0x4330_f15f);
        assert_eq!(pak_id(r"\\SETTINGS//武器物理攻击对照表.TXT"), 0x4330_f15f);
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn fresh_meat_obj_364_decodes_valid_spr() {
        let client_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        if !client_root.is_dir() {
            return;
        }
        let files = Files::scan_with_pak(&client_root, None);
        let obj_txt = files
            .text("settings/obj/ObjData.txt")
            .expect("ObjData.txt must exist");
        let meat_path = obj_txt
            .lines()
            .skip(1)
            .find_map(|line| {
                let cols: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
                (cols.get(1).map(|s| s.trim()) == Some("364"))
                    .then(|| cols.get(4).map(|s| s.trim().to_string()))
                    .flatten()
            })
            .expect("DataID 364 must exist in ObjData.txt");
        assert_eq!(meat_path, r"\spr\obj\item\zhurou.spr");
        let spr = files
            .spr(&meat_path)
            .expect("zhurou.spr must decode cleanly via jx_spr");
        assert!(!spr.frames.is_empty(), "zhurou.spr must have at least 1 frame");
        let f0 = spr.frame(0).expect("frame 0");
        assert!(f0.width > 0 && f0.height > 0, "frame 0 must have non-zero size");
    }
}
