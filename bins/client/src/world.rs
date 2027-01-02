//! Map streaming: Region_C.dat -> ground canvas + unclipped cover-ground & BuildinObj sprites.
//!
//! Scene space: a region is 512 x 1024 scene points; screen x = scene x,
//! screen y = scene y / 2 - ((z * 887) >> 10), so a region is 512 x 512 on screen.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::tasks::{block_on, futures_lite::future, AsyncComputeTaskPool, Task};
use jx_spr::Spr;

use crate::files::{draw_size, frame_image, rgba_image, Files};

pub const REGION_W: i32 = 512;
pub const REGION_H: i32 = 512; // on screen
pub const GROUND_Z: f32 = -100.0;
const CELL: i32 = 32;
const MAX_PENDING: usize = 16;

#[derive(Resource, Default)]
pub struct MapView {
    pub dir: Option<PathBuf>,
    region_pixels: HashMap<(i32, i32), Vec<u8>>,
    region_ground_handles: HashMap<(i32, i32), Handle<Image>>,
    region_missing_cells: HashMap<(i32, i32), Vec<(i32, i32)>>,
    /// regions being decoded on worker threads
    pending: HashMap<(i32, i32), Task<Option<Prepared>>>,
    /// one GPU image per (sprite, frame), shared by every object using it
    images: HashMap<(String, usize), Handle<Image>>,
    pub loaded: HashMap<(i32, i32), Entity>,
    pub missing: HashSet<(i32, i32)>,
    pub obstacles: HashMap<(i32, i32), jx_data::Obstacles>,
    region_bios: HashMap<(i32, i32), Vec<BioSortEntry>>,
}

struct BioSortEntry {
    entity: Entity,
    name: String,
    local_x: f32,
    local_y: f32,
    is_line: bool,
    is_anim: bool,
    is_above: bool,
    order: u16,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    op1: (i32, i32),
    op2: (i32, i32),
    base_foot: f32,
    cur_foot: f32,
}

#[derive(Clone, Copy)]
struct SortCandidate {
    entity: Option<Entity>,
    is_line: bool,
    op1: (i32, i32),
    op2: (i32, i32),
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    foot: f32,
}

impl MapView {
    /// Can the player stand at this scene point? Unknown regions are solid.
    pub fn walkable(&self, x: f32, y: f32) -> bool {
        let ((rx, ry), cell, dx, dy) =
            jx_data::locate_with_offset(x.floor() as i32, y.floor() as i32);
        self.obstacles
            .get(&(rx, ry))
            .is_some_and(|g| !jx_data::is_blocked_at(g, cell, dx, dy))
    }

    pub fn reset_for_warp(&mut self, commands: &mut Commands) {
        self.pending.clear();
        for (_, e) in self.loaded.drain() {
            commands.entity(e).despawn();
        }
        self.missing.clear();
        self.obstacles.clear();
        self.region_pixels.clear();
        self.region_ground_handles.clear();
        self.region_missing_cells.clear();
        self.region_bios.clear();
        // Release cached frame images from the previous map so animated sprites do not leak VRAM.
        self.images.clear();
    }
}

/// `MapList.ini`: `53=luong_ho_khu\ba_lang_huyen` -> `maps/luong_ho_khu/ba_lang_huyen`
pub fn map_dir(files: &Files, world: i32) -> Option<PathBuf> {
    let text = files.text("settings/MapList.ini")?;
    let want = format!("{world}=");
    let line = text.lines().find(|l| l.trim().starts_with(&want))?;
    let rel = line.trim()[want.len()..].trim().replace('\\', "/");
    let rel_low = rel.to_ascii_lowercase();
    let dir_low = files.root.join("maps").join(&rel_low);
    let dir = files.root.join("maps").join(&rel);
    let dir_new = files.root.join("maps").join(jx_data::ten_file::to_new(&rel_low).as_ref());
    if let Some(on_disk) = [&dir_new, &dir_low, &dir].into_iter().find(|d| d.is_dir()) {
        return Some(on_disk.clone());
    }
    if files.has_map_dir(&dir_new) {
        return Some(dir_new);
    }
    (files.pak_count() > 0).then_some(dir_low)
}

fn region_file(dir: &Path, rx: i32, ry: i32) -> PathBuf {
    let vdir = dir.join(format!("v_{ry:03}"));
    let low = vdir.join(format!("{rx:03}_region_c.dat"));
    if low.exists() {
        low
    } else {
        vdir.join(format!("{rx:03}_Region_C.dat"))
    }
}

fn u32_at(d: &[u8], p: usize) -> Option<usize> {
    Some(u32::from_le_bytes(d.get(p..p + 4)?.try_into().ok()?) as usize)
}
fn u16_at(d: &[u8], p: usize) -> Option<usize> {
    Some(u16::from_le_bytes(d.get(p..p + 2)?.try_into().ok()?) as usize)
}

fn name_of(b: &[u8]) -> String {
    jx_data::decode_gbk(b.split(|&c| c == 0).next().unwrap_or(&[]))
}

/// `KRepresentShell2::CoordinateTransform`: screen_y = y / 2 - z * sqrt(3)/2.
pub fn scene_to_screen(x: i32, y: i32, z: i32) -> (i32, i32) {
    (x, (y >> 1) - ((z * 887) >> 10))
}

/// Foot position -> global depth in `[0, 100)`. Larger screen y draws on top.
pub fn depth(screen_y: f32) -> f32 {
    screen_y / 10_000.0
}

/// Global Z for an `nNumBiosAbove` (`is_above`) `BuildinObj` slice.
///
/// - When paired with a lower `NORM` slice sharing `(name, op1, op2)` (e.g. multi-region
///   buildings `house037\a.spr` in Long Tuyền thôn, `house072\1.spr` in Ba Lăng Huyện,
///   `house072\4.spr` in Tương Dương), keep the upper slice on the same depth plane as
///   its resolved base wall so players/NPCs/trees in front are never occluded.
/// - When unpaired (e.g. overhead street archway `b013_v2_top.spr` in Tương Dương whose
///   pillars are separate `.spr` files), render in the overhead pass (`z >= 110.0`) so
///   players and riders walk underneath.
fn resolve_above_bio_z(
    name: &str,
    op1: (i32, i32),
    op2: (i32, i32),
    order: u16,
    base_foot: f32,
    base_feet: &HashMap<(&str, (i32, i32), (i32, i32)), f32>,
) -> f32 {
    if let Some(&wall_foot) = base_feet.get(&(name, op1, op2)) {
        depth(wall_foot) + (order as f32 + 1.0) * 1e-5
    } else {
        110.0 + (order as f32) * 0.1 + depth(base_foot) * 0.001
    }
}

fn bio_global_z(bio: &Bio) -> f32 {
    if bio.is_above {
        110.0 + (bio.order as f32) * 0.1 + depth(bio.foot) * 0.001
    } else {
        depth(bio.foot)
    }
}

/// Global Z in `[-90, -10]` ordered by `(bOrder, nLayer, nPositionY)`.
fn cover_z(order: u8, layer: i16, pos_y: i32) -> f32 {
    -90.0
        + (order as f32).min(7.0) * 10.0
        + ((layer as i32).clamp(-64, 64) + 64) as f32 * 0.07
        + (pos_y as f32).clamp(0.0, 500_000.0) * 1e-7
}

/// Alpha-blend tight frame `src` (sw x sh RGBA) into the 512x512 canvas at (x, y).
fn blit(canvas: &mut [u8], src: &[u8], sw: i32, sh: i32, x: i32, y: i32) {
    let sy0 = 0.max(-y);
    let sy1 = sh.min(REGION_H - y);
    let sx0 = 0.max(-x);
    let sx1 = sw.min(REGION_W - x);
    for sy in sy0..sy1 {
        let dy = (y + sy) as usize;
        for sx in sx0..sx1 {
            let s = ((sy * sw + sx) * 4) as usize;
            let a = src[s + 3] as u32;
            if a == 0 {
                continue;
            }
            let d = (dy * REGION_W as usize + (x + sx) as usize) * 4;
            if a == 255 {
                canvas[d..d + 4].copy_from_slice(&src[s..s + 4]);
            } else {
                let ia = 255 - a;
                for c in 0..3 {
                    canvas[d + c] = ((src[s + c] as u32 * a + canvas[d + c] as u32 * ia) / 255) as u8;
                }
                canvas[d + 3] = 255;
            }
        }
    }
}

/// Section `index` of a combined region file.
fn section(d: &[u8], index: usize) -> Option<&[u8]> {
    let n = u32_at(d, 0)?;
    if index >= n {
        return None;
    }
    let off = u32_at(d, 4 + index * 8)?;
    let len = u32_at(d, 8 + index * 8)?;
    let base = 4 + n * 8;
    d.get(base + off..base + off + len)
}

/// Render only the `KSPRCrunode` base terrain tiles into a 512x512 RGBA buffer.
/// `KSPRCoverGroundObj` sprites routinely cross region boundaries and are spawned unclipped.
/// Each ground tile in `Ground.dat` is 64x64 (`2*CELL x 2*CELL`) on even `(h, v)` coordinates.
const TILE_SIZE: i32 = CELL * 2;

fn is_placeholder_tile(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower.ends_with("regiontiledefault.spr") || lower.ends_with("tiledefault.spr")
}

fn fill_missing_tile_from_buf(
    canvas: &mut [u8],
    h: i32,
    v: i32,
    src_buf: &[u8],
    src_h: i32,
    src_v: i32,
    only_uncovered: bool,
) {
    let expected_len = (REGION_W * REGION_H * 4) as usize;
    if src_buf.len() < expected_len || canvas.len() < expected_len {
        return;
    }
    let stride = (REGION_W * 4) as usize;
    let dst_x0 = h * CELL;
    let dst_y0 = v * CELL;
    let src_x0 = src_h * CELL;
    let src_y0 = src_v * CELL;
    if dst_x0 < 0
        || dst_x0 >= REGION_W
        || dst_y0 < 0
        || dst_y0 >= REGION_H
        || src_x0 < 0
        || src_x0 >= REGION_W
        || src_y0 < 0
        || src_y0 >= REGION_H
    {
        return;
    }

    for py in 0..TILE_SIZE {
        let dy = dst_y0 + py;
        let sy = src_y0 + py;
        if dy < 0 || dy >= REGION_H || sy < 0 || sy >= REGION_H {
            continue;
        }
        for px in 0..TILE_SIZE {
            let dx = dst_x0 + px;
            let sx = src_x0 + px;
            if dx < 0 || dx >= REGION_W || sx < 0 || sx >= REGION_W {
                continue;
            }
            let s_off = sy as usize * stride + sx as usize * 4;
            let d_off = dy as usize * stride + dx as usize * 4;
            if !only_uncovered || canvas[d_off + 3] == 0 {
                canvas[d_off..d_off + 4].copy_from_slice(&src_buf[s_off..s_off + 4]);
            }
        }
    }
}

fn fill_missing_tile_fallback_color(canvas: &mut [u8], h: i32, v: i32) {
    let expected_len = (REGION_W * REGION_H * 4) as usize;
    if canvas.len() < expected_len {
        return;
    }
    let stride = (REGION_W * 4) as usize;
    let dst_x0 = h * CELL;
    let dst_y0 = v * CELL;
    // Natural earthy/mossy terrain fallback instead of solid black when no valid tile is available yet
    let jitter = (((h.wrapping_mul(31) ^ v.wrapping_mul(17)) & 0x0F) as i32) - 7;
    let r = (66 + jitter).clamp(24, 140) as u8;
    let g = (78 + jitter).clamp(28, 150) as u8;
    let b = (52 + jitter).clamp(20, 120) as u8;

    for py in 0..TILE_SIZE {
        let dy = dst_y0 + py;
        if dy < 0 || dy >= REGION_H {
            continue;
        }
        for px in 0..TILE_SIZE {
            let dx = dst_x0 + px;
            if dx < 0 || dx >= REGION_W {
                continue;
            }
            let d_off = dy as usize * stride + dx as usize * 4;
            canvas[d_off] = r;
            canvas[d_off + 1] = g;
            canvas[d_off + 2] = b;
            canvas[d_off + 3] = 255;
        }
    }
}

fn patch_missing_tiles_from_neighbors(
    canvas: &mut [u8],
    missing_cells: &[(i32, i32)],
    neighbor_pixels: &[&[u8]],
) {
    if missing_cells.is_empty() {
        return;
    }
    if neighbor_pixels.is_empty() {
        for &(h, v) in missing_cells {
            fill_missing_tile_fallback_color(canvas, h, v);
        }
        return;
    }

    let tiles_per_axis = (REGION_W / TILE_SIZE).max(1);
    for &(h, v) in missing_cells {
        let hash = (h.unsigned_abs() as usize).wrapping_mul(7)
            ^ (v.unsigned_abs() as usize).wrapping_mul(13);
        let n_idx = hash % neighbor_pixels.len();
        let src_h = ((hash % tiles_per_axis as usize) as i32) * 2;
        let src_v = (((hash / 3) % tiles_per_axis as usize) as i32) * 2;
        fill_missing_tile_from_buf(canvas, h, v, neighbor_pixels[n_idx], src_h, src_v, false);
    }
}

fn render_region_with_missing(files: &Files, d: &[u8]) -> Option<(Vec<u8>, Vec<(i32, i32)>)> {
    let g = section(d, 4)?; // Ground.dat
    let mut canvas = vec![0u8; (REGION_W * REGION_H * 4) as usize];
    // Alpha tracks coverage while painting. Ground entries may span multiple
    // 64px cells, and some cells have no entry at all.
    let nodes = u32_at(g, 0)?;
    let mut p = 12;
    for _ in 0..nodes {
        let (h, v, frame, len) = (u16_at(g, p)?, u16_at(g, p + 2)?, u16_at(g, p + 4)?, u16_at(g, p + 6)?);
        let name = name_of(g.get(p + 8..p + 8 + len)?);
        p += 8 + len;
        if is_placeholder_tile(&name) {
            continue;
        }
        if let Some(s) = files.spr(&name) {
            if let Some(f) = s.frame(frame) {
                blit(
                    &mut canvas,
                    &f.rgba,
                    f.width as i32,
                    f.height as i32,
                    h as i32 * CELL + f.offset_x as i32,
                    v as i32 * CELL + f.offset_y as i32,
                );
            }
        }
    }

    let missing_cells = repair_ground_coverage(&mut canvas);
    Some((canvas, missing_cells))
}

/// Fill only unpainted pixels. A ground sprite can cover several cells and
/// omitted entries can leave holes even when no sprite lookup failed.
fn repair_ground_coverage(canvas: &mut [u8]) -> Vec<(i32, i32)> {
    let mut missing_cells = Vec::new();
    let mut valid_tiles = Vec::new();
    for v in (0..REGION_H / CELL).step_by(2) {
        for h in (0..REGION_W / CELL).step_by(2) {
            let covered = (0..TILE_SIZE).all(|dy| {
                (0..TILE_SIZE).all(|dx| {
                    let i = (((v * CELL + dy) * REGION_W + h * CELL + dx) * 4) as usize;
                    canvas[i + 3] != 0
                })
            });
            if covered {
                valid_tiles.push((h, v));
            } else {
                missing_cells.push((h, v));
            }
        }
    }
    // Fill uncovered pixels from the nearest real tile without overwriting
    // terrain already drawn by a larger or partially transparent sprite.
    if !missing_cells.is_empty() && !valid_tiles.is_empty() {
        let snapshot = canvas.to_vec();
        for &(h, v) in &missing_cells {
            let &(sh, sv) = valid_tiles
                .iter()
                .min_by_key(|&&(vh, vv)| (vh - h).pow(2) + (vv - v).pow(2))
                .unwrap();
            fill_missing_tile_from_buf(canvas, h, v, &snapshot, sh, sv, true);
        }
        missing_cells.clear();
    }
    missing_cells
}

pub fn render_region(files: &Files, d: &[u8]) -> Option<Vec<u8>> {
    render_region_with_missing(files, d).map(|(pixels, _)| pixels)
}

pub struct CoverObj {
    pub x: i32,
    pub y: i32,
    pub name: String,
    pub frame: usize,
    pub order: u8,
    pub layer: i16,
}

/// `KSPRCoverGroundObj` from `Ground.dat` (section 4), 146 bytes with `pack(2)`.
pub fn cover_objects(d: &[u8]) -> Vec<CoverObj> {
    let Some(g) = section(d, 4) else { return Vec::new() };
    let Some(objs) = u32_at(g, 4) else { return Vec::new() };
    let Some(obj_off) = u32_at(g, 8) else { return Vec::new() };
    let mut out = Vec::with_capacity(objs.min(512));
    for i in 0..objs {
        let q = obj_off + i * 146;
        let Some(o) = g.get(q..q + 146) else { break };
        out.push(CoverObj {
            x: i32::from_le_bytes(o[0..4].try_into().unwrap()),
            y: i32::from_le_bytes(o[4..8].try_into().unwrap()),
            name: name_of(&o[8..136]),
            frame: u16::from_le_bytes([o[140], o[141]]) as usize,
            order: o[143],
            layer: i16::from_le_bytes([o[144], o[145]]),
        });
    }
    out
}

/// Animated map sprite (multi-frame BuildinObj/CoverGroundObj such as water, fire,
/// smoke/chimney effects, trees, grass and flowers). Frame images come from the
/// client's shared SPR frame cache; `offsets` preserves per-frame tight-bbox placement.
#[derive(Component)]
pub struct WorldAnim {
    frames: Vec<Handle<Image>>,
    offsets: Vec<(i16, i16)>,
    base: Vec3,
    off0: (i16, i16),
    elapsed: f32,
    interval: f32,
    idx: usize,
}

pub struct Bio {
    pub name: String,
    pub frame: usize,
    /// top-left (when `frame_draw`) or ref-spot (otherwise) in global screen space
    pub x: i32,
    pub y: i32,
    pub foot: f32,
    pub op1: (i32, i32),
    pub op2: (i32, i32),
    pub is_line: bool,
    pub order: u16,
    pub is_above: bool,
    pub frame_draw: bool,
}

/// BuildinObj.Dat: trees, houses, walls, roofs. 16-byte head + 228-byte records.
pub fn buildin_objects(d: &[u8]) -> Vec<Bio> {
    let Some(b) = section(d, 5) else { return Vec::new() };
    if b.len() < 16 {
        return Vec::new();
    }
    let nb = u32_at(b, 0).unwrap_or(0);
    let na = u16_at(b, 10).unwrap_or(0); // nNumBiosAbove
    let mut out = Vec::with_capacity(nb.min(1024));
    let i32_at = |r: &[u8], p: usize| i32::from_le_bytes(r[p..p + 4].try_into().unwrap());
    for i in 0..nb {
        let Some(r) = b.get(16 + i * 228..16 + (i + 1) * 228) else { break };
        let props = u32::from_le_bytes(r[0..4].try_into().unwrap());
        let img1 = (i32_at(r, 4), i32_at(r, 8), i32_at(r, 12));
        let frame = u16::from_le_bytes([r[188], r[189]]) as usize;
        let ani_speed = u16::from_le_bytes([r[192], r[193]]);
        let order = u16::from_le_bytes([r[194], r[195]]);
        let op1 = (i32_at(r, 196), i32_at(r, 200), i32_at(r, 204));
        let op2 = (i32_at(r, 208), i32_at(r, 212), i32_at(r, 216));
        let is_above = i >= nb.saturating_sub(na);
        let frame_draw = ani_speed == 0;
        let (x, y) = if frame_draw {
            scene_to_screen(img1.0, img1.1, img1.2)
        } else {
            scene_to_screen(op1.0, op1.1, op1.2)
        };
        // Point-sorted objects store their base at oPos1.y; line/tree objects span oPos1..oPos2.
        let is_line = (props & 0x300) != 0;
        let foot = if !is_line {
            (op1.1 as f32) * 0.5
        } else {
            ((op1.1 + op2.1) as f32) * 0.25
        };
        out.push(Bio {
            name: name_of(&r[56..184]),
            frame,
            x,
            y,
            foot,
            op1: (op1.0, op1.1),
            op2: (op2.0, op2.1),
            is_line,
            order,
            is_above,
            frame_draw,
        });
    }
    out
}

/// Everything about a region that can be computed off the main thread.
struct Prepared {
    pixels: Vec<u8>,
    missing_cells: Vec<(i32, i32)>,
    covers: Vec<(CoverObj, Arc<Spr>)>,
    bios: Vec<(Bio, Arc<Spr>)>,
    obstacles: Option<jx_data::Obstacles>,
}

fn prepare(files: &Files, path: &Path) -> Option<Prepared> {
    let bytes = files.read_map_file(path)?; // holes in the bounding rect are normal
    let (pixels, missing_cells) = render_region_with_missing(files, &bytes)?;
    let covers = cover_objects(&bytes)
        .into_iter()
        .filter_map(|c| files.spr(&c.name).map(|s| (c, s)))
        .collect();
    let bios = buildin_objects(&bytes)
        .into_iter()
        .filter_map(|b| files.spr(&b.name).map(|s| (b, s)))
        .collect();
    Some(Prepared {
        pixels,
        missing_cells,
        covers,
        bios,
        obstacles: jx_data::obstacles_of(&bytes),
    })
}

fn cached_frame_image(
    cache: &mut HashMap<(String, usize), Handle<Image>>,
    images: &mut Assets<Image>,
    name: &str,
    frame: usize,
    spr: &Spr,
) -> Option<Handle<Image>> {
    let key = (name.to_lowercase(), frame);
    if let Some(h) = cache.get(&key) {
        return Some(h.clone());
    }
    let img = frame_image(spr, frame)?;
    let h = images.add(img);
    cache.insert(key, h.clone());
    Some(h)
}

/// Draws the image of a frame in the size of the frame.
fn frame_sprite(spr: &Spr, frame: usize, image: Handle<Image>) -> Sprite {
    Sprite { custom_size: spr.frame(frame).and_then(draw_size), ..Sprite::from_image(image) }
}

fn anim_interval_secs(spr: &Spr) -> f32 {
    // SPR interval is milliseconds. Legacy foliage/tree sprites store 1 as "no explicit
    // interval", so use a gentle default sway speed for those.
    let ms = if spr.interval > 1 { spr.interval as f32 } else { 170.0 };
    (ms / 1000.0).clamp(0.04, 2.0)
}

fn is_loop_anim(spr: &Spr) -> bool {
    // True looping animations (water/fire/smoke/city effects) have a single
    // direction and a positive SPR interval. Sprites with directions > 1 or
    // interval <= 1 are directional/variant atlases (roads, archway variants,
    // grass patches, trees); cycling those frames makes the world flicker.
    spr.frames.len() > 1 && spr.directions <= 1 && spr.interval > 1
}

fn cached_frame_set(
    cache: &mut HashMap<(String, usize), Handle<Image>>,
    images: &mut Assets<Image>,
    name: &str,
    spr: &Spr,
) -> Option<(Vec<Handle<Image>>, Vec<(i16, i16)>)> {
    if spr.frames.is_empty() {
        return None;
    }
    let mut handles = Vec::with_capacity(spr.frames.len());
    let mut offsets = Vec::with_capacity(spr.frames.len());
    for f in 0..spr.frames.len() {
        let frame = spr.frame(f)?;
        let h = cached_frame_image(cache, images, name, f, spr)?;
        handles.push(h);
        offsets.push((frame.offset_x, frame.offset_y));
    }
    Some((handles, offsets))
}

fn make_world_anim(
    frames: Vec<Handle<Image>>,
    offsets: Vec<(i16, i16)>,
    base: Vec3,
    idx: usize,
    spr: &Spr,
) -> Option<WorldAnim> {
    if frames.len() <= 1 {
        return None;
    }
    let off0 = *offsets.get(idx)?;
    let interval = anim_interval_secs(spr);
    // Deterministic per-object phase from its placement so neighbouring sprites do
    // not pulse in lockstep.
    let seed = (base.x * 13.0 + base.y * 7.0).abs();
    let phase = (seed % 1000.0) / 1000.0 * interval;
    Some(WorldAnim {
        frames,
        offsets,
        base,
        off0,
        elapsed: phase,
        interval,
        idx,
    })
}

fn spawn_prepared(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    view: &mut MapView,
    k: (i32, i32),
    mut p: Prepared,
) {
    if let Some(g) = p.obstacles {
        view.obstacles.insert(k, g);
    }
    if !p.missing_cells.is_empty() {
        let neighbor_offsets = [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ];
        let neighbors: Vec<&[u8]> = neighbor_offsets
            .iter()
            .filter_map(|(dx, dy)| view.region_pixels.get(&(k.0 + dx, k.1 + dy)).map(Vec::as_slice))
            .collect();
        patch_missing_tiles_from_neighbors(&mut p.pixels, &p.missing_cells, &neighbors);
    }
    if !p.missing_cells.is_empty() {
        view.region_missing_cells.insert(k, p.missing_cells.clone());
    }
    let img = images.add(rgba_image(REGION_W as u32, REGION_H as u32, p.pixels.clone()));
    view.region_ground_handles.insert(k, img.clone());
    view.region_pixels.insert(k, p.pixels);

    let e = commands
        .spawn((
            Sprite::from_image(img),
            Anchor::TOP_LEFT,
            Transform::from_xyz((k.0 * REGION_W) as f32, -((k.1 * REGION_H) as f32), GROUND_Z),
            crate::pixel_snap::MapRegion,
        ))
        .id();

    // Backfill any already-spawned adjacent regions that had missing cells before `k` existed
    // (only when `k` itself has real rendered terrain tiles, not synthetic fallback colors)
    // by creating a fresh `Image` asset and updating their `Sprite` handle so Bevy re-uploads to GPU.
    let neighbor_offsets = [
        (-1, 0),
        (1, 0),
        (0, -1),
        (0, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
        (1, 1),
    ];
    if p.missing_cells.is_empty() {
        if let Some(src_buf) = view.region_pixels.get(&k).cloned() {
            for (dx, dy) in neighbor_offsets {
                let nk = (k.0 + dx, k.1 + dy);
                let Some(n_missing) = view.region_missing_cells.get(&nk).cloned() else {
                    continue;
                };
                let Some(&n_entity) = view.loaded.get(&nk) else {
                    continue;
                };
                let Some(n_stored) = view.region_pixels.get_mut(&nk) else {
                    continue;
                };
                patch_missing_tiles_from_neighbors(
                    n_stored,
                    &n_missing,
                    &[src_buf.as_slice()],
                );
                let updated_handle = images.add(rgba_image(
                    REGION_W as u32,
                    REGION_H as u32,
                    n_stored.clone(),
                ));
                view.region_ground_handles.insert(nk, updated_handle.clone());
                commands.entity(n_entity).insert(Sprite::from_image(updated_handle));
            }
        }
    }


    for (cov, spr) in p.covers {
        let pos = Vec3::new(
            (cov.x - k.0 * REGION_W) as f32,
            -(((cov.y >> 1) - k.1 * REGION_H) as f32),
            cover_z(cov.order, cov.layer, cov.y) - GROUND_Z,
        );
        if is_loop_anim(&spr) {
            let Some((handles, offsets)) = cached_frame_set(&mut view.images, images, &cov.name, &spr) else {
                continue;
            };
            let idx = if cov.frame < handles.len() { cov.frame } else { 0 };
            let mut ent = commands.spawn((
                frame_sprite(&spr, idx, handles[idx].clone()),
                Anchor::TOP_LEFT,
                Transform::from_translation(pos),
            ));
            if let Some(anim) = make_world_anim(handles, offsets, pos, idx, &spr) {
                ent.insert(anim);
            }
            let child = ent.id();
            commands.entity(e).add_child(child);
        } else {
            // Static variant/directional frame selected by the map data.
            let Some(handle) = cached_frame_image(&mut view.images, images, &cov.name, cov.frame, &spr) else {
                continue;
            };
            let child = commands
                .spawn((
                    frame_sprite(&spr, cov.frame, handle),
                    Anchor::TOP_LEFT,
                    Transform::from_translation(pos),
                ))
                .id();
            commands.entity(e).add_child(child);
        }
    }

    let mut bio_entries: Vec<BioSortEntry> = Vec::new();
    for (bio, spr) in p.bios {
        let idx = if bio.frame < spr.frames.len() { bio.frame } else { 0 };
        let Some(f) = spr.frame(idx) else { continue };
        let (draw_x, draw_y) = if bio.frame_draw {
            (bio.x, bio.y)
        } else {
            let (cx, cy) = spr.ref_spot();
            (bio.x - cx + f.offset_x as i32, bio.y - cy + f.offset_y as i32)
        };
        let global_z = bio_global_z(&bio);
        let pos = Vec3::new(
            (draw_x - k.0 * REGION_W) as f32,
            -((draw_y - k.1 * REGION_H) as f32),
            global_z - GROUND_Z,
        );
        let is_anim = is_loop_anim(&spr);
        let child = if is_anim {
            let Some((handles, offsets)) = cached_frame_set(&mut view.images, images, &bio.name, &spr) else {
                continue;
            };
            let mut ent = commands.spawn((
                frame_sprite(&spr, idx, handles[idx].clone()),
                Anchor::TOP_LEFT,
                Transform::from_translation(pos),
            ));
            if let Some(anim) = make_world_anim(handles, offsets, pos, idx, &spr) {
                ent.insert(anim);
            }
            ent.id()
        } else {
            let Some(handle) = cached_frame_image(&mut view.images, images, &bio.name, idx, &spr) else {
                continue;
            };
            commands
                .spawn((
                    frame_sprite(&spr, idx, handle),
                    Anchor::TOP_LEFT,
                    Transform::from_translation(pos),
                ))
                .id()
        };
        commands.entity(e).add_child(child);
        bio_entries.push(BioSortEntry {
            entity: child,
            name: bio.name,
            local_x: pos.x,
            local_y: pos.y,
            is_line: bio.is_line,
            is_anim,
            is_above: bio.is_above,
            order: bio.order,
            x0: draw_x,
            y0: draw_y,
            x1: draw_x + f.width as i32,
            y1: draw_y + f.height as i32,
            op1: bio.op1,
            op2: bio.op2,
            base_foot: bio.foot,
            cur_foot: bio.foot,
        });
    }

    view.region_bios.insert(k, bio_entries);
    view.loaded.insert(k, e);
    resolve_region_line_depths(commands, view, k);
}

const LINE_DEPTH_MARGIN: f32 = 0.5;
const JOINT_EPS: i32 = 8;

#[inline]
fn ordered_seg(op1: (i32, i32), op2: (i32, i32)) -> ((i32, i32), (i32, i32)) {
    if op1.0 <= op2.0 {
        (op1, op2)
    } else {
        (op2, op1)
    }
}

#[inline]
fn joints_close(u: (i32, i32), v: (i32, i32)) -> bool {
    (u.0 - v.0).abs() <= JOINT_EPS && (u.1 - v.1).abs() <= JOINT_EPS
}

/// Evaluate the screen-space Y (`scene_y * 0.5`) of the continuous wall polyline
/// containing `line_op1 -> line_op2` at scene X = `px`.
///
/// Multi-frame buildings (such as Ba Lăng Huyện Tửu Lâu `house072\1.spr` `f=8..11`,
/// grocery `house067_2\3.spr` `f=0..3`, and Yamen gate `house092\a.spr` `f=3..6`)
/// split one continuous piecewise-linear wall across several slices meeting at convex
/// or concave corners. Extrapolating a single slice's slope past its `[a.0, b.0]`
/// interval across a convex V-corner reverses front/back classification for trees,
/// props, NPCs, and players standing beside the adjacent wall (e.g. `phu_dung_thu\1.spr`
/// beside `house072\1.spr f=10`, which previously pushed `f=10` in front of both the
/// tree and `Đệ tử Cái Bang`). Walking connected segments and clamping at the
/// outermost polyline endpoints matches original JX1's `KIpotBranch` partitioning.
fn polyline_screen_y_at_x(
    line_op1: (i32, i32),
    line_op2: (i32, i32),
    px: f64,
    candidates: &[SortCandidate],
) -> f64 {
    let (mut cur_a, mut cur_b) = ordered_seg(line_op1, line_op2);
    if px < cur_a.0 as f64 {
        for _ in 0..16 {
            if px >= cur_a.0 as f64 {
                break;
            }
            let mut next_seg = None;
            for c in candidates {
                if !c.is_line {
                    continue;
                }
                let (oa, ob) = ordered_seg(c.op1, c.op2);
                if ob.0 - oa.0 < 1 {
                    continue;
                }
                if joints_close(ob, cur_a) && oa.0 < cur_a.0 {
                    next_seg = Some((oa, ob));
                    break;
                }
            }
            match next_seg {
                Some((oa, ob)) => {
                    cur_a = oa;
                    cur_b = ob;
                }
                None => return cur_a.1 as f64 * 0.5,
            }
        }
    } else if px > cur_b.0 as f64 {
        for _ in 0..16 {
            if px <= cur_b.0 as f64 {
                break;
            }
            let mut next_seg = None;
            for c in candidates {
                if !c.is_line {
                    continue;
                }
                let (oa, ob) = ordered_seg(c.op1, c.op2);
                if ob.0 - oa.0 < 1 {
                    continue;
                }
                if joints_close(oa, cur_b) && ob.0 > cur_b.0 {
                    next_seg = Some((oa, ob));
                    break;
                }
            }
            match next_seg {
                Some((oa, ob)) => {
                    cur_a = oa;
                    cur_b = ob;
                }
                None => return cur_b.1 as f64 * 0.5,
            }
        }
    }
    let dx = (cur_b.0 - cur_a.0) as f64;
    if dx < 1.0 {
        return (cur_a.1 + cur_b.1) as f64 * 0.25;
    }
    let t = ((px - cur_a.0 as f64) / dx).clamp(0.0, 1.0);
    (cur_a.1 as f64 + (cur_b.1 - cur_a.1) as f64 * t) * 0.5
}

/// Adjust a line/wall BuildinObj's 1D sort Y so overlapping point props and smaller
/// line-sorted props/walls in front of the wall polyline are never clipped behind it,
/// without extrapolating a single slice's slope past corners.
fn resolve_line_foot(
    self_entity: Option<Entity>,
    line_op1: (i32, i32),
    line_op2: (i32, i32),
    line_bbox: (i32, i32, i32, i32),
    cur_foot: f32,
    candidates: &[SortCandidate],
) -> f32 {
    let (a, b) = ordered_seg(line_op1, line_op2);
    let dx = (b.0 - a.0) as f64;
    if dx.abs() < 1.0 {
        return cur_foot;
    }
    let ay = a.1 as f64 * 0.5;
    let by = b.1 as f64 * 0.5;
    let dy = by - ay;
    let y_span_l = dy.abs();
    let min_y = ay.min(by) as f32;
    let max_y = ay.max(by) as f32;
    let (lx0, ly0, lx1, ly1) = line_bbox;

    let mut upper_cap: Option<f32> = None; // must draw behind these front objects
    let mut lower_floor: Option<f32> = None; // must draw in front of these back objects
    let mut front_limit: Option<f32> = None; // never raise above any overlapping front object

    for c in candidates {
        if self_entity.is_some() && c.entity == self_entity {
            continue;
        }
        if c.x1 <= lx0 || c.x0 >= lx1 || c.y1 <= ly0 || c.y0 >= ly1 {
            continue;
        }
        // Ignore 1-3px edge grazes (e.g. a distant tree's outermost leaf pixel touching a corner).
        if lx1.min(c.x1) - lx0.max(c.x0) < 4 {
            continue;
        }
        if !c.is_line {
            let px = c.op1.0 as f64;
            let py = c.op1.1 as f64 * 0.5;
            let yl = polyline_screen_y_at_x(line_op1, line_op2, px, candidates);
            let diff = py - yl;
            if diff > 0.5 {
                let cap = c.foot - LINE_DEPTH_MARGIN;
                front_limit = Some(front_limit.map_or(cap, |fl| fl.min(cap)));
                if cur_foot >= c.foot {
                    let want = cap.max(min_y.min(cap));
                    upper_cap = Some(upper_cap.map_or(want, |u| u.min(want)));
                }
            } else if diff < -0.5 && cur_foot <= c.foot {
                // Only raise this slice for a back point whose trunk/foot actually lies within
                // (or immediately adjacent to) this slice's X-span, never for an object behind
                // a different wing of the building.
                if c.op1.0 >= a.0 - JOINT_EPS && c.op1.0 <= b.0 + JOINT_EPS {
                    let want = (c.foot + LINE_DEPTH_MARGIN).min(max_y);
                    lower_floor = Some(lower_floor.map_or(want, |l| l.max(want)));
                }
            }
        } else {
            let (p, q) = ordered_seg(c.op1, c.op2);
            let odx = (q.0 - p.0) as f64;
            let py = p.1 as f64 * 0.5;
            let qy = q.1 as f64 * 0.5;
            let y_span_o = (qy - py).abs();
            // Only adjust the larger-span wall against a smaller line object.
            if y_span_l < y_span_o || (y_span_l == y_span_o && dx <= odx) {
                continue;
            }
            // Skip connected wall joints sharing an endpoint.
            if [(a, p), (a, q), (b, p), (b, q)]
                .iter()
                .any(|&(u, v)| joints_close(u, v))
            {
                continue;
            }
            let ov0 = a.0.max(p.0);
            let ov1 = b.0.min(q.0);
            let diff = if ov0 <= ov1 && odx >= 1.0 {
                let xm = (ov0 + ov1) as f64 * 0.5;
                let yl = ay + dy * (xm - a.0 as f64) / dx;
                let yo = py + (qy - py) * (xm - p.0 as f64) / odx;
                yo - yl
            } else {
                let mx = (p.0 + q.0) as f64 * 0.5;
                if mx < a.0 as f64 - 32.0 || mx > b.0 as f64 + 32.0 {
                    continue;
                }
                let yl = polyline_screen_y_at_x(line_op1, line_op2, mx, candidates);
                c.foot as f64 - yl
            };
            if diff > 1.0 {
                let cap = c.foot - LINE_DEPTH_MARGIN;
                front_limit = Some(front_limit.map_or(cap, |fl| fl.min(cap)));
                if cur_foot >= c.foot {
                    let want = cap.max(min_y.min(cap));
                    upper_cap = Some(upper_cap.map_or(want, |u| u.min(want)));
                }
            } else if diff < -1.0 && cur_foot <= c.foot {
                let mx = (p.0 + q.0) / 2;
                if mx >= a.0 - JOINT_EPS && mx <= b.0 + JOINT_EPS {
                    let want = (c.foot + LINE_DEPTH_MARGIN).min(max_y);
                    lower_floor = Some(lower_floor.map_or(want, |l| l.max(want)));
                }
            }
        }
    }

    // Prefer keeping front objects unclipped when both sides conflict.
    if let Some(u) = upper_cap {
        u
    } else if let Some(l) = lower_floor {
        match front_limit {
            Some(fl) => l.min(fl).max(cur_foot),
            None => l,
        }
    } else {
        cur_foot
    }
}

/// Compute a dynamic ground entity's effective screen-foot Y against nearby diagonal
/// `is_line` walls so characters (player, remote players, NPCs, ground objects) standing
/// in front of the upper half of a diagonal wall are never clipped behind it, and
/// characters standing behind the lower half of a diagonal wall never draw on top of it.
fn resolve_dynamic_entity_foot(
    scene_x: f32,
    scene_y: f32,
    candidates: &[SortCandidate],
) -> f32 {
    let raw_foot = scene_y * 0.5;
    let px = scene_x.round() as i32;
    let py = raw_foot.round() as i32;
    let (cx0, cy0, cx1, cy1) = (px - 36, py - 105, px + 36, py + 8);

    // (required_wall_foot, wall_min_y) for walls behind this entity
    let mut front_of_wall: Option<(f32, f32)> = None;
    // (required_wall_foot, wall_max_y) for walls in front of this entity
    let mut behind_wall: Option<(f32, f32)> = None;

    for w in candidates {
        if !w.is_line {
            continue;
        }
        if w.x1 <= cx0 || w.x0 >= cx1 || w.y1 <= cy0 || w.y0 >= cy1 {
            continue;
        }
        if w.x1.min(cx1) - w.x0.max(cx0) < 4 {
            continue;
        }
        let (a, b) = ordered_seg(w.op1, w.op2);
        if b.0 - a.0 < 1 {
            continue;
        }
        let min_y = (a.1.min(b.1) as f32) * 0.5;
        let max_y = (a.1.max(b.1) as f32) * 0.5;
        let wall_y = polyline_screen_y_at_x(w.op1, w.op2, scene_x as f64, candidates);
        let diff = (raw_foot as f64) - wall_y;
        // Treat entities standing flush on the wall baseline (within 2 screen px, e.g.
        // shopkeeper NPCs anchored right in a doorway like Long Tuyền thôn pharmacy) as in front.
        if diff > -2.0 {
            front_of_wall = Some(match front_of_wall {
                Some((f, my)) if f >= w.foot => (f, my.min(min_y)),
                _ => (w.foot, min_y),
            });
        } else if px >= a.0 - JOINT_EPS && px <= b.0 + JOINT_EPS {
            behind_wall = Some(match behind_wall {
                Some((f, my)) if f <= w.foot => (f, my.max(max_y)),
                _ => (w.foot, max_y),
            });
        }
    }

    if let Some((floor, min_y)) = front_of_wall {
        if raw_foot <= floor + 0.05 {
            let t = ((raw_foot - min_y) / (floor - min_y).max(1.0)).clamp(0.0, 1.0);
            let raised = floor + 0.05 + t * 0.35;
            if let Some((ceil, _)) = behind_wall {
                if ceil > floor + 0.15 {
                    return raised.min(ceil - 0.05);
                }
            }
            return raised;
        }
    }

    if let Some((ceil, max_y)) = behind_wall {
        if raw_foot >= ceil - 0.05 {
            let t = ((raw_foot - ceil) / (max_y - ceil).max(1.0)).clamp(0.0, 1.0);
            let lowered = ceil - 0.40 + t * 0.35;
            if let Some((floor, _)) = front_of_wall {
                return lowered.max(floor + 0.05);
            }
            return lowered;
        }
    }

    raw_foot
}

impl MapView {
    /// Isometric global Z in `[0, 100)` for a dynamic ground entity (player, remote
    /// player, NPC, map object, ground drop) at `(scene_x, scene_y)`, accounting for
    /// diagonal `BuildinObj` wall polylines in the surrounding 3×3 regions.
    pub fn entity_depth(&self, scene_x: f32, scene_y: f32) -> f32 {
        let px = scene_x.floor() as i32;
        let py = (scene_y * 0.5).floor() as i32;
        let rx = px.div_euclid(REGION_W);
        let ry = py.div_euclid(REGION_H);
        let mut candidates = Vec::new();
        for dy in -1..=1 {
            for dx in -1..=1 {
                if let Some(entries) = self.region_bios.get(&(rx + dx, ry + dy)) {
                    for b in entries {
                        if b.is_line && !b.is_above {
                            candidates.push(SortCandidate {
                                entity: Some(b.entity),
                                is_line: true,
                                op1: b.op1,
                                op2: b.op2,
                                x0: b.x0,
                                y0: b.y0,
                                x1: b.x1,
                                y1: b.y1,
                                foot: b.cur_foot,
                            });
                        }
                    }
                }
            }
        }
        if candidates.is_empty() {
            return depth(scene_y * 0.5);
        }
        depth(resolve_dynamic_entity_foot(scene_x, scene_y, &candidates))
    }
}

fn resolve_region_line_depths(commands: &mut Commands, view: &mut MapView, center: (i32, i32)) {
    let mut keys = Vec::with_capacity(9);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let rk = (center.0 + dx, center.1 + dy);
            if view.region_bios.contains_key(&rk) {
                keys.push(rk);
            }
        }
    }
    let mut dirty_entities: HashMap<Entity, (f32, f32, f32)> = HashMap::new();
    // Reset neighborhood lines to `base_foot` before multi-pass relaxation so newly
    // streamed neighbor regions (containing adjacent polyline slices) always converge
    // to the same deterministic solution regardless of region load order.
    for &rk in &keys {
        if let Some(entries) = view.region_bios.get_mut(&rk) {
            for b in entries.iter_mut() {
                if !b.is_above && b.is_line && !b.is_anim && (b.cur_foot - b.base_foot).abs() > 0.01 {
                    b.cur_foot = b.base_foot;
                    dirty_entities.insert(b.entity, (b.local_x, b.local_y, b.cur_foot));
                }
            }
        }
    }
    for _pass in 0..4 {
        let mut changed = false;
        for &rk in &keys {
            let mut candidates = Vec::new();
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if let Some(entries) = view.region_bios.get(&(rk.0 + dx, rk.1 + dy)) {
                        for b in entries {
                            if b.is_above {
                                continue;
                            }
                            candidates.push(SortCandidate {
                                entity: Some(b.entity),
                                is_line: b.is_line,
                                op1: b.op1,
                                op2: b.op2,
                                x0: b.x0,
                                y0: b.y0,
                                x1: b.x1,
                                y1: b.y1,
                                foot: b.cur_foot,
                            });
                        }
                    }
                }
            }
            let Some(entries) = view.region_bios.get_mut(&rk) else {
                continue;
            };
            for b in entries.iter_mut() {
                if b.is_above || !b.is_line || b.is_anim {
                    continue;
                }
                let want = resolve_line_foot(
                    Some(b.entity),
                    b.op1,
                    b.op2,
                    (b.x0, b.y0, b.x1, b.y1),
                    b.cur_foot,
                    &candidates,
                );
                if (want - b.cur_foot).abs() > 0.01 {
                    b.cur_foot = want;
                    dirty_entities.insert(b.entity, (b.local_x, b.local_y, want));
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    for (entity, (lx, ly, foot)) in dirty_entities {
        commands
            .entity(entity)
            .insert(Transform::from_xyz(lx, ly, depth(foot) - GROUND_Z));
    }

    // Reconcile `is_above` slices across the 3×3 neighborhood: paired building upper
    // slices share their resolved base wall's depth plane; unpaired overhead archways
    // (like Tương Dương `b013_v2_top.spr`) stay in the overhead pass (`z >= 110.0`).
    let mut base_feet: HashMap<(&str, (i32, i32), (i32, i32)), f32> = HashMap::new();
    for &rk in &keys {
        if let Some(entries) = view.region_bios.get(&rk) {
            for b in entries {
                if !b.is_above {
                    base_feet
                        .entry((b.name.as_str(), b.op1, b.op2))
                        .and_modify(|f| *f = f.min(b.cur_foot))
                        .or_insert(b.cur_foot);
                }
            }
        }
    }
    let mut above_updates: Vec<(Entity, f32, f32, f32)> = Vec::new();
    for &rk in &keys {
        if let Some(entries) = view.region_bios.get(&rk) {
            for b in entries {
                if b.is_above {
                    let z = resolve_above_bio_z(
                        b.name.as_str(),
                        b.op1,
                        b.op2,
                        b.order,
                        b.base_foot,
                        &base_feet,
                    );
                    above_updates.push((b.entity, b.local_x, b.local_y, z - GROUND_Z));
                }
            }
        }
    }
    for (entity, lx, ly, z) in above_updates {
        commands
            .entity(entity)
            .insert(Transform::from_xyz(lx, ly, z));
    }
}

/// Immediately load the regions overlapping the viewport on spawn so there are no black gaps on frame 1.
pub fn prime_viewport(
    commands: &mut Commands,
    files: &Files,
    images: &mut Assets<Image>,
    view: &mut MapView,
    cam_x: f32,
    cam_y: f32,
    win_w: f32,
    win_h: f32,
) {
    let Some(dir) = view.dir.clone() else { return };
    let scale = (win_h / 600.0).max(0.01);
    let (win_w, win_h) = (win_w / scale, win_h / scale);
    let cx = (cam_x / REGION_W as f32).floor() as i32;
    let cy = (-cam_y / REGION_H as f32).floor() as i32;
    let rx = (win_w / 2.0 / REGION_W as f32).ceil() as i32;
    let ry = (win_h / 2.0 / REGION_H as f32).ceil() as i32;
    for dy in -ry..=ry {
        for dx in -rx..=rx {
            let k = (cx + dx, cy + dy);
            if k.0 < 0 || k.1 < 0 || view.loaded.contains_key(&k) || view.missing.contains(&k) {
                continue;
            }
            if let Some(p) = prepare(files, &region_file(&dir, k.0, k.1)) {
                spawn_prepared(commands, images, view, k, p);
            } else {
                view.missing.insert(k);
            }
        }
    }
}

fn advance_world_anim(anim: &mut WorldAnim, sprite: &mut Sprite, tf: &mut Transform, dt: f32) {
    if anim.frames.len() < 2 || anim.interval <= 0.0 {
        return;
    }
    anim.elapsed += dt;
    if anim.elapsed < anim.interval {
        return;
    }
    let steps = (anim.elapsed / anim.interval).floor().max(1.0) as usize;
    anim.elapsed -= steps as f32 * anim.interval;
    let len = anim.frames.len();
    // Skip multiple full loops without touching the sprite if net index is unchanged.
    let new_idx = (anim.idx + steps) % len;
    if new_idx == anim.idx {
        return;
    }
    anim.idx = new_idx;
    sprite.image = anim.frames[new_idx].clone();
    if let Some(&(ox, oy)) = anim.offsets.get(new_idx) {
        // Tight frames have per-frame bbox offsets. Keep the object anchored to
        // frame 0's placement while following the new frame's canvas offset.
        tf.translation.x = anim.base.x + (ox - anim.off0.0) as f32;
        tf.translation.y = anim.base.y - (oy - anim.off0.1) as f32;
    }
}

/// Advance every multi-frame map sprite (water, fire, smoke, city/chimney effects,
/// swaying trees, grass, flowers) using the SPR frame data already embedded in maps.
pub fn animate_world_sprites(time: Res<Time>, mut q: Query<(&mut WorldAnim, &mut Sprite, &mut Transform)>) {
    let dt = time.delta_secs().min(0.1);
    if dt <= 0.0 {
        return;
    }
    for (mut anim, mut sprite, mut tf) in &mut q {
        advance_world_anim(&mut anim, &mut sprite, &mut tf, dt);
    }
}

#[cfg(test)]
mod animation_tests {
    use super::*;

    fn sample_anim() -> WorldAnim {
        WorldAnim {
            frames: vec![Handle::default(), Handle::default(), Handle::default()],
            offsets: vec![(0, 0), (2, 3), (4, 1)],
            base: Vec3::new(10.0, 20.0, 0.0),
            off0: (0, 0),
            elapsed: 0.0,
            interval: 0.1,
            idx: 0,
        }
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn directional_atlases_are_not_treated_as_looping_animation() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let Ok(root) = jx_data::DataRoot::open(path) else { return };
        let spr = |rel: &str| {
            let bytes = root.read(rel).ok()?;
            jx_spr::decode(&bytes).ok()
        };
        // Variant/directional atlases must stay static on their map-selected frame.
        for rel in [
            r"du_hy_tu_nguyen\my_thuat_do_to\thanh_thi\thong_dung\that_ngoai\dao_lo\road002.spr",
            r"du_hy_tu_nguyen\my_thuat_do_to\thanh_thi\thong_dung\that_ngoai\bai_phuong\building013\tga(fz)\b013_v2_top.spr",
            r"du_hy_tu_nguyen\my_thuat_do_to\da_ngoai\hoa_hoa_thao_thao\grass_1025_04.spr",
            r"du_hy_tu_nguyen\my_thuat_do_to\da_ngoai\thu_moc\trung_thu.spr",
        ] {
            if let Some(s) = spr(rel) {
                assert!(!is_loop_anim(&s), "variant atlas must be static: {rel}");
            }
        }
        // Genuine loop animations stay animated.
        for rel in [
            r"du_hy_tu_nguyen\dia_do_dong_hoa\thuy_ba\thuy_ba_00.spr",
            r"du_hy_tu_nguyen\dia_do_dong_hoa\hoa\cau_hoa.spr",
            r"du_hy_tu_nguyen\dia_do_dong_hoa\dung_nham\doc_yen.spr",
            r"du_hy_tu_nguyen\dia_do_dong_hoa\thanh_thi_thon_tran\city-moc004_004.spr",
        ] {
            if let Some(s) = spr(rel) {
                assert!(is_loop_anim(&s), "loop animation must animate: {rel}");
            }
        }
    }

    #[test]
    fn above_archway_roof_draws_over_supporting_front_pillars_and_riders() {
        let front_pillar = Bio {
            name: "b013_v2_Z2.spr".into(),
            frame: 0,
            x: 53621,
            y: 51992,
            foot: 51106.0,
            op1: (53621, 103984),
            op2: (53641, 104008),
            is_line: true,
            order: u16::MAX,
            is_above: false,
            frame_draw: true,
        };
        let archway_roof = Bio {
            name: "b013_v2_top.spr".into(),
            frame: 0,
            x: 53567,
            y: 51526,
            foot: 51072.0,
            op1: (53567, 103838),
            op2: (53667, 103946),
            is_line: true,
            order: 0,
            is_above: true,
            frame_draw: true,
        };
        assert!(
            bio_global_z(&archway_roof) > bio_global_z(&front_pillar),
            "overhead street archway roof (is_above) must draw above its front pillar and riders"
        );
    }

    #[test]
    fn animated_map_sprite_advances_and_compensates_frame_offset() {
        let mut anim = sample_anim();
        let mut sprite = Sprite::default();
        sprite.image = anim.frames[0].clone();
        let mut tf = Transform::from_translation(anim.base);
        advance_world_anim(&mut anim, &mut sprite, &mut tf, 0.11);
        assert_eq!(anim.idx, 1);
        assert_eq!(tf.translation.x, 12.0);
        assert_eq!(tf.translation.y, 17.0);
        // Multiple ticks wrap around cleanly.
        advance_world_anim(&mut anim, &mut sprite, &mut tf, 0.25);
        assert_eq!(anim.idx, 0);
        assert_eq!(tf.translation.x, 10.0);
        assert_eq!(tf.translation.y, 20.0);
    }

    #[test]
    fn line_wall_depth_sorts_behind_overlapping_front_prop() {
        // Exact Ba Lang Huyen grocery coordinates:
        // house067_2\3.spr f=2: op1=(51127, 101254) -> op2=(51340, 101458), bbox=(51127, 50364, 51340, 50730), base_foot=50678.0
        // dung.spr f=5: op1=(51083, 101328), bbox=(51083, 50567, 51189, 50665), foot=50664.0 (strictly in front of line)
        let barrel = SortCandidate {
            entity: None,
            is_line: false,
            op1: (51083, 101328),
            op2: (0, 0),
            x0: 51083,
            y0: 50567,
            x1: 51189,
            y1: 50665,
            foot: 50664.0,
        };
        let line_foot = resolve_line_foot(
            None,
            (51127, 101254),
            (51340, 101458),
            (51127, 50364, 51340, 50730),
            50678.0,
            &[barrel],
        );
        assert!(
            line_foot < 50664.0 && line_foot >= 50627.0,
            "expected wall foot in [50627.0, 50664.0), got {line_foot}"
        );

        // Non-overlapping prop must not move the wall.
        let too1005 = SortCandidate {
            entity: None,
            is_line: false,
            op1: (51078, 101321),
            op2: (0, 0),
            x0: 51078,
            y0: 50636,
            x1: 51112,
            y1: 50661,
            foot: 50660.5,
        };
        let unchanged = resolve_line_foot(
            None,
            (51127, 101254),
            (51340, 101458),
            (51127, 50364, 51340, 50730),
            50678.0,
            &[too1005],
        );
        assert_eq!(unchanged, 50678.0);
    }

    #[test]
    fn convex_corner_polyline_never_extrapolates_over_front_npcs_or_trees() {
        // Exact Ba Lăng Huyện Tửu Lâu (200/195) coordinates:
        // Left gable wall f=9: (50823, 99886) -> (51057, 100036), foot=49980.5
        // Front doorway wall f=10: (51057, 100036) -> (51318, 99802), bbox=(51057, 49619..50019), foot=49959.5
        // Front doorway wall f=11: (51318, 99802) -> (51552, 99580), bbox=(51318, 49502..49902), foot=49845.5
        // Furong tree f=0: op1=(50929, 99998), bbox=(50799, 49724, 51065, 50000), foot=49999.0
        // Đệ tử Cái Bang NPC: (51214, 99970) -> raw_foot=49985.0
        // Chủ Tửu Lâu NPC: (51371, 99857) -> raw_foot=49928.5
        let f9 = SortCandidate {
            entity: None,
            is_line: true,
            op1: (50823, 99886),
            op2: (51057, 100036),
            x0: 50823,
            y0: 49619,
            x1: 51057,
            y1: 50019,
            foot: 49980.5,
        };
        let mut f10 = SortCandidate {
            entity: None,
            is_line: true,
            op1: (51057, 100036),
            op2: (51318, 99802),
            x0: 51057,
            y0: 49619,
            x1: 51318,
            y1: 50019,
            foot: 49959.5,
        };
        let f11 = SortCandidate {
            entity: None,
            is_line: true,
            op1: (51318, 99802),
            op2: (51552, 99580),
            x0: 51318,
            y0: 49502,
            x1: 51552,
            y1: 49902,
            foot: 49845.5,
        };
        let furong_tree = SortCandidate {
            entity: None,
            is_line: false,
            op1: (50929, 99998),
            op2: (0, 0),
            x0: 50799,
            y0: 49724,
            x1: 51065,
            y1: 50000,
            foot: 49999.0,
        };

        let cands = [f9, f10, f11, furong_tree];
        f10.foot = resolve_line_foot(
            None,
            f10.op1,
            f10.op2,
            (f10.x0, f10.y0, f10.x1, f10.y1),
            f10.foot,
            &cands,
        );
        assert!(
            f10.foot < furong_tree.foot,
            "f=10 must stay behind Furong tree (got {}, tree {})",
            f10.foot,
            furong_tree.foot
        );

        let lines = [f9, f10, f11];
        let gb_npc_foot = resolve_dynamic_entity_foot(51214.0, 99970.0, &lines);
        let innkeeper_foot = resolve_dynamic_entity_foot(51371.0, 99857.0, &lines);
        assert!(
            gb_npc_foot > f10.foot,
            "Đệ tử Cái Bang ({gb_npc_foot}) must draw in front of Tửu Lâu f=10 ({})",
            f10.foot
        );
        assert!(
            innkeeper_foot > f11.foot,
            "Chủ Tửu Lâu ({innkeeper_foot}) must draw in front of Tửu Lâu f=11 ({})",
            f11.foot
        );

        // Player walking right up to the upper-right step of f=11 at (51520, 99630)
        // has raw_foot = 49815.0 < f11.foot (49845.5), yet is strictly south-east (in front)
        // of f=11 (wall_y at 51520 is 49805.2). `resolve_dynamic_entity_foot` must keep them in front!
        let upper_step_player_a = resolve_dynamic_entity_foot(51520.0, 99630.0, &lines);
        let upper_step_player_b = resolve_dynamic_entity_foot(51520.0, 99640.0, &lines);
        assert!(
            upper_step_player_a > f11.foot && upper_step_player_b > upper_step_player_a,
            "players in front of upper diagonal wall must draw in front monotonically: wall={}, a={upper_step_player_a}, b={upper_step_player_b}",
            f11.foot
        );

        // Conversely, an entity behind the lower-left end of f=11 at (51340, 99740)
        // has raw_foot = 49870.0 > f11.foot (49845.5), yet is strictly behind f=11 (wall_y=49890.6).
        let back_entity = resolve_dynamic_entity_foot(51340.0, 99740.0, &lines);
        assert!(
            back_entity < f11.foot,
            "entity behind lower end of diagonal wall must draw behind it: wall={}, got={back_entity}",
            f11.foot
        );
    }

    #[test]
    fn line_wall_depth_sorts_against_overlapping_line_props_yamen_gate() {
        let mk_line = |op1: (i32, i32), op2: (i32, i32), bbox: (i32, i32, i32, i32), foot: f32| {
            SortCandidate {
                entity: None,
                is_line: true,
                op1,
                op2,
                x0: bbox.0,
                y0: bbox.1,
                x1: bbox.2,
                y1: bbox.3,
                foot,
            }
        };
        let mk_point = |op1: (i32, i32), bbox: (i32, i32, i32, i32), foot: f32| {
            SortCandidate {
                entity: None,
                is_line: false,
                op1,
                op2: (0, 0),
                x0: bbox.0,
                y0: bbox.1,
                x1: bbox.2,
                y1: bbox.3,
                foot,
            }
        };

        // 1. Ba Lang Huyen Yamen gate left wing (`house092\a.spr` f=4) vs stone lion (`thach_su_dai_huu.spr` f=0,1).
        let left_wing = mk_line((52175, 101369), (52453, 101625), (52175, 50463, 52453, 50813), 50748.5);
        let lion_f0 = mk_line((52146, 101395), (52185, 101433), (52146, 50614, 52185, 50717), 50707.0);
        let lion_f1 = mk_line((52185, 101433), (52233, 101385), (52185, 50614, 52233, 50717), 50704.5);

        let left_foot = resolve_line_foot(
            None,
            left_wing.op1,
            left_wing.op2,
            (left_wing.x0, left_wing.y0, left_wing.x1, left_wing.y1),
            left_wing.foot,
            &[lion_f0, lion_f1],
        );
        assert!(
            left_foot < 50704.5 && left_foot >= 50684.5,
            "expected left wing behind stone lion in [50684.5, 50704.5), got {left_foot}"
        );
        // Smaller stone lion segments must not be pushed around by the larger wall.
        assert_eq!(
            resolve_line_foot(None, lion_f0.op1, lion_f0.op2, (lion_f0.x0, lion_f0.y0, lion_f0.x1, lion_f0.y1), lion_f0.foot, &[left_wing]),
            lion_f0.foot
        );
        assert_eq!(
            resolve_line_foot(None, lion_f1.op1, lion_f1.op2, (lion_f1.x0, lion_f1.y0, lion_f1.x1, lion_f1.y1), lion_f1.foot, &[left_wing]),
            lion_f1.foot
        );

        // 2. Right wing (`house092\a.spr` f=5) vs back white wall (`bach_tuong\135.spr` f=2) and front tree.
        let right_wing = mk_line((52453, 101625), (52739, 101365), (52453, 50463, 52739, 50813), 50747.5);
        let back_wall = mk_line((52452, 101562), (52493, 101603), (52452, 50668, 52493, 50802), 50791.2);
        let front_tree = mk_point((52568, 101595), (52498, 50615, 52652, 50807), 50797.5);
        let right_foot = resolve_line_foot(
            None,
            right_wing.op1,
            right_wing.op2,
            (right_wing.x0, right_wing.y0, right_wing.x1, right_wing.y1),
            right_wing.foot,
            &[back_wall, front_tree],
        );
        assert!(
            right_foot > 50791.2 && right_foot < 50797.5,
            "expected right wing in (50791.2, 50797.5), got {right_foot}"
        );

        // 3. Raising a wall for a back object must be clamped by `front_limit` so it never clips a front object.
        let front_close = mk_point((52568, 101540), (52498, 50615, 52652, 50807), 50770.0);
        let clamped_foot = resolve_line_foot(
            None,
            right_wing.op1,
            right_wing.op2,
            (right_wing.x0, right_wing.y0, right_wing.x1, right_wing.y1),
            right_wing.foot,
            &[back_wall, front_close],
        );
        assert!(
            clamped_foot < front_close.foot && clamped_foot >= right_wing.foot,
            "expected clamped foot in [{}, {}), got {clamped_foot}",
            right_wing.foot,
            front_close.foot
        );

        // 4. Connected wall joints sharing an endpoint (<= 8 scene units) stay unchanged.
        let joint_seg = mk_line((52175, 101369), (52100, 101420), (52100, 50500, 52175, 50720), 50697.25);
        let unchanged_joint = resolve_line_foot(
            None,
            left_wing.op1,
            left_wing.op2,
            (left_wing.x0, left_wing.y0, left_wing.x1, left_wing.y1),
            left_wing.foot,
            &[joint_seg],
        );
        assert_eq!(unchanged_joint, left_wing.foot);
    }

    #[test]
    fn baling_real_map_regions_pass_all_three_historical_depth_cases() {
        let root = std::path::Path::new("../../data/client");
        if !root.is_dir() {
            return;
        }
        let files = Files::scan(&root);
        let Some(baling) = map_dir(&files, 53) else {
            return;
        };

        // Load actual Ba Lăng Huyện regions covering Tửu Lâu (200/195), Tạp Hóa (#166), and Nha Môn (#589).
        let mut view = MapView::default();
        for ry in 96..=99 {
            for rx in 98..=103 {
                let path = region_file(&baling, rx, ry);
                let Ok(bytes) = std::fs::read(&path) else {
                    continue;
                };
                let mut entries = Vec::new();
                for (ei, bio) in buildin_objects(&bytes).into_iter().enumerate() {
                    if bio.is_above {
                        continue;
                    }
                    let Some(spr) = files.spr(&bio.name) else {
                        continue;
                    };
                    let idx = if bio.frame < spr.frames.len() { bio.frame } else { 0 };
                    let Some(f) = spr.frame(idx) else {
                        continue;
                    };
                    let (draw_x, draw_y) = if bio.frame_draw {
                        (bio.x, bio.y)
                    } else {
                        let (cx, cy) = spr.ref_spot();
                        (bio.x - cx + f.offset_x as i32, bio.y - cy + f.offset_y as i32)
                    };
                    let fake_id = ((ry as u32) << 16) | ((rx as u32) << 8) | (ei as u32 + 1);
                    entries.push(BioSortEntry {
                        entity: Entity::from_raw_u32(fake_id).unwrap(),
                        name: bio.name,
                        local_x: 0.0,
                        local_y: 0.0,
                        is_line: bio.is_line,
                        is_anim: is_loop_anim(&spr),
                        is_above: bio.is_above,
                        order: bio.order,
                        x0: draw_x,
                        y0: draw_y,
                        x1: draw_x + f.width as i32,
                        y1: draw_y + f.height as i32,
                        op1: bio.op1,
                        op2: bio.op2,
                        base_foot: bio.foot,
                        cur_foot: bio.foot,
                    });
                }
                view.region_bios.insert((rx, ry), entries);
            }
        }

        // Run multi-pass relaxation across all loaded regions (independent of load order).
        let keys: Vec<(i32, i32)> = view.region_bios.keys().copied().collect();
        for _ in 0..4 {
            for &rk in &keys {
                let mut cands = Vec::new();
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if let Some(es) = view.region_bios.get(&(rk.0 + dx, rk.1 + dy)) {
                            for b in es {
                                cands.push(SortCandidate {
                                    entity: Some(b.entity),
                                    is_line: b.is_line,
                                    op1: b.op1,
                                    op2: b.op2,
                                    x0: b.x0,
                                    y0: b.y0,
                                    x1: b.x1,
                                    y1: b.y1,
                                    foot: b.cur_foot,
                                });
                            }
                        }
                    }
                }
                if let Some(es) = view.region_bios.get_mut(&rk) {
                    for b in es.iter_mut() {
                        if b.is_line && !b.is_anim {
                            b.cur_foot = resolve_line_foot(
                                Some(b.entity),
                                b.op1,
                                b.op2,
                                (b.x0, b.y0, b.x1, b.y1),
                                b.cur_foot,
                                &cands,
                            );
                        }
                    }
                }
            }
        }

        // Case 1 (Tửu Lâu 200/195): house072\1.spr f=10 (99,97) & f=11 (100,97)
        let f10 = view.region_bios[&(99, 97)]
            .iter()
            .find(|b| b.op1 == (51057, 100036) && b.op2 == (51318, 99802))
            .expect("Tửu Lâu f=10");
        let furong = view.region_bios[&(99, 97)]
            .iter()
            .find(|b| !b.is_line && b.op1 == (50929, 99998))
            .expect("phu_dung_thu\\1.spr");
        let f11 = view.region_bios[&(100, 97)]
            .iter()
            .find(|b| b.op1 == (51318, 99802) && b.op2 == (51552, 99580))
            .expect("Tửu Lâu f=11");
        assert!(f10.cur_foot < furong.cur_foot, "Tửu Lâu f=10 ({}) must draw behind Furong tree ({})", f10.cur_foot, furong.cur_foot);
        assert!(view.entity_depth(51214.0, 99970.0) > depth(f10.cur_foot), "Đệ tử Cái Bang must draw in front of Tửu Lâu f=10");
        assert!(view.entity_depth(51371.0, 99857.0) > depth(f11.cur_foot), "Chủ Tửu Lâu must draw in front of Tửu Lâu f=11");
        assert!(view.entity_depth(51520.0, 99630.0) > depth(f11.cur_foot), "Player on upper-right step must draw in front of Tửu Lâu f=11");

        // Case 2 (Tạp Hóa #166): house067_2\3.spr f=2 (100,98) behind dung.spr (99,98)
        let grocery_f2 = view.region_bios[&(100, 98)]
            .iter()
            .find(|b| b.op1 == (51127, 101254) && b.op2 == (51340, 101458))
            .expect("grocery f=2");
        let barrel = view.region_bios[&(99, 98)]
            .iter()
            .find(|b| !b.is_line && b.op1 == (51083, 101328))
            .expect("dung.spr");
        assert!(grocery_f2.cur_foot < barrel.cur_foot, "grocery wall ({}) must draw behind barrel ({})", grocery_f2.cur_foot, barrel.cur_foot);

        // Case 3 (Cổng Nha Môn #589): house092\a.spr f=4 (102,98) behind thach_su_dai_huu.spr (101,98)
        let yamen_f4 = view.region_bios[&(102, 98)]
            .iter()
            .find(|b| b.op1 == (52175, 101369) && b.op2 == (52453, 101625))
            .expect("Yamen gate f=4");
        let lion = view.region_bios[&(101, 98)]
            .iter()
            .find(|b| b.is_line && b.op1 == (52185, 101433) && b.op2 == (52233, 101385))
            .expect("thach_su_dai_huu.spr f=1");
        assert!(yamen_f4.cur_foot < lion.cur_foot, "Yamen gate ({}) must draw behind stone lion ({})", yamen_f4.cur_foot, lion.cur_foot);
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn paired_above_buildings_sort_with_base_while_archways_stay_overhead() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        if !root.exists() {
            return;
        }
        let files = Files::scan(&root);
        let load_map_bios = |map_id: i32, rx0: i32, rx1: i32, ry0: i32, ry1: i32| -> Option<MapView> {
            let dir = map_dir(&files, map_id)?;
            let mut view = MapView::default();
            for ry in ry0..=ry1 {
                for rx in rx0..=rx1 {
                    let path = region_file(&dir, rx, ry);
                    let Ok(bytes) = std::fs::read(&path) else {
                        continue;
                    };
                    let mut entries = Vec::new();
                    for (ei, bio) in buildin_objects(&bytes).into_iter().enumerate() {
                        let Some(spr) = files.spr(&bio.name) else {
                            continue;
                        };
                        let idx = if bio.frame < spr.frames.len() { bio.frame } else { 0 };
                        let Some(f) = spr.frame(idx) else {
                            continue;
                        };
                        let (draw_x, draw_y) = if bio.frame_draw {
                            (bio.x, bio.y)
                        } else {
                            let (cx, cy) = spr.ref_spot();
                            (bio.x - cx + f.offset_x as i32, bio.y - cy + f.offset_y as i32)
                        };
                        let fake_id = ((ry as u32) << 16) | ((rx as u32) << 8) | (ei as u32 + 1);
                        entries.push(BioSortEntry {
                            entity: Entity::from_raw_u32(fake_id).unwrap(),
                            name: bio.name,
                            local_x: 0.0,
                            local_y: 0.0,
                            is_line: bio.is_line,
                            is_anim: is_loop_anim(&spr),
                            is_above: bio.is_above,
                            order: bio.order,
                            x0: draw_x,
                            y0: draw_y,
                            x1: draw_x + f.width as i32,
                            y1: draw_y + f.height as i32,
                            op1: bio.op1,
                            op2: bio.op2,
                            base_foot: bio.foot,
                            cur_foot: bio.foot,
                        });
                    }
                    view.region_bios.insert((rx, ry), entries);
                }
            }
            Some(view)
        };

        // 1. Long Tuyền thôn (174) pharmacy: Ông chủ dược điếm (50321, 104123)
        //    vs house037\a.spr f=13 (base in r(98,101)) and f=5 (paired is_above in r(98,100)).
        let ltt = load_map_bios(174, 97, 99, 100, 102).expect("long tuyen thon");
        let mut base_feet: HashMap<(&str, (i32, i32), (i32, i32)), f32> = HashMap::new();
        for es in ltt.region_bios.values() {
            for b in es {
                if !b.is_above {
                    base_feet
                        .entry((b.name.as_str(), b.op1, b.op2))
                        .and_modify(|f| *f = f.min(b.cur_foot))
                        .or_insert(b.cur_foot);
                }
            }
        }
        let base_f13 = ltt.region_bios[&(98, 101)]
            .iter()
            .find(|b| !b.is_above && b.op1 == (50275, 104181) && b.op2 == (50357, 104081))
            .expect("house037 f=13");
        let above_f5 = ltt.region_bios[&(98, 100)]
            .iter()
            .find(|b| b.is_above && b.op1 == (50275, 104181) && b.op2 == (50357, 104081))
            .expect("house037 f=5");
        let z_f5 = resolve_above_bio_z(
            &above_f5.name,
            above_f5.op1,
            above_f5.op2,
            above_f5.order,
            above_f5.base_foot,
            &base_feet,
        );
        let npc_z = ltt.entity_depth(50321.0, 104123.0);
        let wall_z = depth(base_f13.cur_foot);
        assert!(z_f5 < 10.0, "paired house037 f=5 must not jump to overhead z>=110, got {z_f5}");
        assert!(npc_z > wall_z, "Ông chủ dược điếm ({npc_z}) must draw in front of house037 f=13 ({wall_z})");
        assert!(npc_z > z_f5, "Ông chủ dược điếm ({npc_z}) must draw in front of house037 f=5 ({z_f5})");

        // 2. Tương Dương (78): unpaired archway b013_v2_top.spr stays overhead (z >= 110.0),
        //    while paired house072\4.spr stays on its base wall depth plane (z < 10.0).
        if let Some(xy) = load_map_bios(78, 93, 106, 98, 107) {
            let mut xy_base: HashMap<(&str, (i32, i32), (i32, i32)), f32> = HashMap::new();
            for es in xy.region_bios.values() {
                for b in es {
                    if !b.is_above {
                        xy_base
                            .entry((b.name.as_str(), b.op1, b.op2))
                            .and_modify(|f| *f = f.min(b.cur_foot))
                            .or_insert(b.cur_foot);
                    }
                }
            }
            let mut checked_arch = false;
            let mut checked_house = false;
            for es in xy.region_bios.values() {
                for b in es {
                    if !b.is_above {
                        continue;
                    }
                    let z = resolve_above_bio_z(&b.name, b.op1, b.op2, b.order, b.base_foot, &xy_base);
                    if b.name.contains("b013_v2_top") {
                        assert!(z >= 110.0, "unpaired archway {} must stay overhead, got {z}", b.name);
                        checked_arch = true;
                    } else if b.name.contains("house072") && b.name.contains("4.spr") {
                        assert!(z < 10.0, "paired house072/4.spr must sort with base wall, got {z}");
                        checked_house = true;
                    }
                }
            }
            assert!(checked_arch, "should have verified Tương Dương b013_v2_top.spr");
            assert!(checked_house, "should have verified Tương Dương house072/4.spr");
        }
    }
}

pub fn stream(
    mut commands: Commands,
    files: Res<Files>,
    mut images: ResMut<Assets<Image>>,
    mut view: ResMut<MapView>,
    cam: Query<&Transform, With<crate::virtual_res::WorldCamera>>,
    vres: Res<crate::virtual_res::VirtualRes>,
) {
    let Some(dir) = view.dir.clone() else { return };
    let Ok(t) = cam.single() else { return };
    let (win_w, win_h) = vres.view_size();
    let scale = (win_h / 600.0).max(0.01);
    let (win_w, win_h) = (win_w / scale, win_h / scale);
    let cx = (t.translation.x / REGION_W as f32).floor() as i32;
    let cy = (-t.translation.y / REGION_H as f32).floor() as i32;

    let rx_load = ((win_w / 2.0 / REGION_W as f32).ceil() as i32 + 2).max(3);
    let ry_load = ((win_h / 2.0 / REGION_H as f32).ceil() as i32 + 2).max(3);
    let rx_keep = rx_load + 2;
    let ry_keep = ry_load + 2;
    let far = |k: &(i32, i32)| (k.0 - cx).abs() > rx_keep || (k.1 - cy).abs() > ry_keep;

    // drop far regions (and cancel their unfinished work)
    let gone: Vec<_> = view.loaded.keys().filter(|k| far(k)).cloned().collect();
    for k in gone {
        if let Some(e) = view.loaded.remove(&k) {
            commands.entity(e).despawn();
        }
        view.obstacles.remove(&k);
        view.region_pixels.remove(&k);
        view.region_ground_handles.remove(&k);
        view.region_missing_cells.remove(&k);
        view.region_bios.remove(&k);
    }
    view.pending.retain(|k, _| !far(k));

    // collect finished regions (cap per-frame GPU uploads to avoid frame hitches in dense areas)
    const MAX_SPAWN_PER_FRAME: usize = 2;
    let mut spawned_this_frame = 0usize;
    let done: Vec<_> = view.pending.keys().cloned().collect();
    for k in done {
        if spawned_this_frame >= MAX_SPAWN_PER_FRAME {
            break;
        }
        let Some(result) = view.pending.get_mut(&k).and_then(|t| block_on(future::poll_once(t))) else {
            continue;
        };
        view.pending.remove(&k);
        if let Some(p) = result {
            spawn_prepared(&mut commands, &mut images, &mut view, k, p);
            spawned_this_frame += 1;
        } else {
            view.missing.insert(k);
        }
    }

    // start new regions, nearest first
    let mut want: Vec<(i32, i32)> = Vec::new();
    for dy in -ry_load..=ry_load {
        for dx in -rx_load..=rx_load {
            let k = (cx + dx, cy + dy);
            if k.0 >= 0
                && k.1 >= 0
                && !view.loaded.contains_key(&k)
                && !view.pending.contains_key(&k)
                && !view.missing.contains(&k)
            {
                want.push(k);
            }
        }
    }
    want.sort_by_key(|k| (k.0 - cx).pow(2) + (k.1 - cy).pow(2));
    for k in want {
        if view.pending.len() >= MAX_PENDING {
            break;
        }
        let files = files.clone();
        let path = region_file(&dir, k.0, k.1);
        let task = AsyncComputeTaskPool::get().spawn(async move { prepare(&files, &path) });
        view.pending.insert(k, task);
    }
}

#[cfg(test)]
mod xiangyang_ground_tests {
    use super::*;

    #[test]
    fn ground_coverage_preserves_large_tiles_and_fills_implicit_holes() {
        let mut canvas = vec![0; (REGION_W * REGION_H * 4) as usize];
        let large = [40, 80, 120, 255].repeat(128 * 128);
        blit(&mut canvas, &large, 128, 128, 0, 0);
        let pixel = |buf: &[u8], x: usize, y: usize| {
            let i = (y * REGION_W as usize + x) * 4;
            <[u8; 4]>::try_from(&buf[i..i + 4]).unwrap()
        };
        assert!(repair_ground_coverage(&mut canvas).is_empty());
        assert_eq!(pixel(&canvas, 100, 100), [40, 80, 120, 255]);
        assert_eq!(pixel(&canvas, 500, 500), [40, 80, 120, 255]);
        // A partially painted cell must retain its existing pixels.
        let i = (10 * REGION_W as usize + 10) * 4;
        canvas[i..i + 4].fill(0);
        canvas[0..4].copy_from_slice(&[1, 2, 3, 255]);
        assert!(repair_ground_coverage(&mut canvas).is_empty());
        assert_eq!(pixel(&canvas, 0, 0), [1, 2, 3, 255]);
        assert_ne!(pixel(&canvas, 10, 10)[3], 0);

        let mut empty = vec![0; (REGION_W * REGION_H * 4) as usize];
        assert_eq!(repair_ground_coverage(&mut empty).len(), 64);
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn xiangyang_ground_regions_use_real_tiles_645() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let files = Files::scan_with_pak(&root, None);
        let dir = map_dir(&files, 78).expect("map Tương Dương");
        for (x, y) in [(82, 97), (85, 97), (90, 97), (82, 110), (81, 108)] {
            let bytes = files.read_map_file(&region_file(&dir, x, y)).expect("vùng map");
            let (pixels, missing) = render_region_with_missing(&files, &bytes).expect("nền map");
            let black = pixels.chunks_exact(4).filter(|p| p[..3] == [0, 0, 0]).count();
            eprintln!("region {x}/{y}: missing={:?} black={black}", missing.len());
            assert!(missing.is_empty(), "vùng {x}/{y}: thiếu tile {missing:?}");
            assert!(black < (REGION_W * REGION_H / 100) as usize, "vùng {x}/{y}: {black} điểm đen");
        }
    }
}
