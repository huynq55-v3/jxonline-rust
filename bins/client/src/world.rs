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

use crate::files::{frame_image, rgba_image, Files};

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
    local_x: f32,
    local_y: f32,
    is_line: bool,
    is_anim: bool,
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
    base_foot: f32,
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

/// `MapList.ini`: `53=两湖区\巴陵县` -> `maps/两湖区/巴陵县`
pub fn map_dir(files: &Files, world: i32) -> Option<PathBuf> {
    let text = files.text("settings/MapList.ini")?;
    let want = format!("{world}=");
    let line = text.lines().find(|l| l.trim().starts_with(&want))?;
    let rel = line.trim()[want.len()..].trim().replace('\\', "/");
    let rel_low = rel.to_ascii_lowercase();
    let dir_low = files.root.join("maps").join(&rel_low);
    if dir_low.is_dir() {
        return Some(dir_low);
    }
    let dir = files.root.join("maps").join(&rel);
    if dir.is_dir() {
        return Some(dir);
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

/// Global Z for a `BuildinObj` slice.
///
/// Upper slices flagged `nNumBiosAbove` (`is_above`) often share the exact same
/// base (`op1`/`op2`) as their lower `NORM` slices in the adjacent southern region
/// (for example `house072\4.spr` in Tương Dương 193/209). Sorting them at
/// `depth(bio.foot)` keeps upper and lower slices on the same depth plane instead
/// of forcing them to jump to `z = 110.0` over every tree, NPC, and player.
/// Only truly unpositioned overhead slices (`foot <= 0.0`) remain at `z >= 110.0`.
fn bio_global_z(bio: &Bio) -> f32 {
    if bio.is_above && bio.foot <= 0.0 {
        110.0 + (bio.order as f32) * 0.1
    } else if bio.is_above {
        depth(bio.foot) + (bio.order as f32) * 1e-5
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
            canvas[d_off..d_off + 4].copy_from_slice(&src_buf[s_off..s_off + 4]);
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
        fill_missing_tile_from_buf(canvas, h, v, neighbor_pixels[n_idx], src_h, src_v);
    }
}

fn render_region_with_missing(files: &Files, d: &[u8]) -> Option<(Vec<u8>, Vec<(i32, i32)>)> {
    let g = section(d, 4)?; // Ground.dat
    let mut canvas = vec![0u8; (REGION_W * REGION_H * 4) as usize];
    for px in canvas.chunks_exact_mut(4) {
        px[3] = 255;
    }
    let nodes = u32_at(g, 0)?;
    let mut p = 12;
    let mut missing_cells: Vec<(i32, i32)> = Vec::new();
    let mut valid_tiles: Vec<(i32, i32)> = Vec::new();
    for _ in 0..nodes {
        let (h, v, frame, len) = (u16_at(g, p)?, u16_at(g, p + 2)?, u16_at(g, p + 4)?, u16_at(g, p + 6)?);
        let name = name_of(g.get(p + 8..p + 8 + len)?);
        p += 8 + len;
        let (hi, vi) = (h as i32, v as i32);
        if is_placeholder_tile(&name) {
            missing_cells.push((hi, vi));
            continue;
        }
        if let Some(s) = files.spr(&name) {
            if let Some(f) = s.frame(frame) {
                blit(
                    &mut canvas,
                    &f.rgba,
                    f.width as i32,
                    f.height as i32,
                    hi * CELL + f.offset_x as i32,
                    vi * CELL + f.offset_y as i32,
                );
                valid_tiles.push((hi, vi));
            } else {
                missing_cells.push((hi, vi));
            }
        } else {
            missing_cells.push((hi, vi));
        }
    }
    // If this region already has valid 64x64 terrain tiles, clone from its own nearest valid
    // tile so partially-painted border regions stay seamless without cross-biome seams.
    if !missing_cells.is_empty() && !valid_tiles.is_empty() {
        let snapshot = canvas.clone();
        for &(h, v) in &missing_cells {
            let &(sh, sv) = valid_tiles
                .iter()
                .min_by_key(|&&(vh, vv)| (vh - h).pow(2) + (vv - v).pow(2))
                .unwrap();
            fill_missing_tile_from_buf(&mut canvas, h, v, &snapshot, sh, sv);
        }
        missing_cells.clear();
    }
    Some((canvas, missing_cells))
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
    let bytes = std::fs::read(path).ok().or_else(|| {
        let rel = path.strip_prefix(&files.root).ok()?;
        files.read(&rel.to_string_lossy())
    })?; // holes in the bounding rect are normal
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
                Sprite::from_image(handles[idx].clone()),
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
                    Sprite::from_image(handle),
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
                Sprite::from_image(handles[idx].clone()),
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
                    Sprite::from_image(handle),
                    Anchor::TOP_LEFT,
                    Transform::from_translation(pos),
                ))
                .id()
        };
        commands.entity(e).add_child(child);
        if !bio.is_above {
            bio_entries.push(BioSortEntry {
                entity: child,
                local_x: pos.x,
                local_y: pos.y,
                is_line: bio.is_line,
                is_anim,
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
    }

    view.region_bios.insert(k, bio_entries);
    view.loaded.insert(k, e);
    resolve_region_line_depths(commands, view, k);
}

/// Adjust a line/wall BuildinObj's 1D sort Y so overlapping point props and smaller
/// line-sorted props/walls in front of the line segment (`op1 -> op2`) are never
/// clipped behind it (e.g. Ba Lang Huyen grocery props vs `house067_2\3.spr`, and
/// Yamen gate stone lion `石狮大右.spr` vs `house092\psd(fz)\a.spr`).
fn resolve_line_foot(
    self_entity: Option<Entity>,
    line_op1: (i32, i32),
    line_op2: (i32, i32),
    line_bbox: (i32, i32, i32, i32),
    base_foot: f32,
    candidates: &[SortCandidate],
) -> f32 {
    let (a, b) = if line_op1.0 <= line_op2.0 {
        (line_op1, line_op2)
    } else {
        (line_op2, line_op1)
    };
    let dx = (b.0 - a.0) as f64;
    if dx.abs() < 1.0 {
        return base_foot;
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
        if !c.is_line {
            let px = c.op1.0 as f64;
            let py = c.op1.1 as f64 * 0.5;
            let cross = dx * (py - ay) - dy * (px - a.0 as f64);
            if cross > 0.0 {
                front_limit = Some(front_limit.map_or(c.base_foot - 0.1, |fl| fl.min(c.base_foot - 0.1)));
                if base_foot >= c.base_foot {
                    let want = (c.base_foot - 0.1).max(min_y);
                    upper_cap = Some(upper_cap.map_or(want, |u| u.min(want)));
                }
            } else if cross < 0.0 && base_foot <= c.base_foot {
                let want = (c.base_foot + 0.1).min(max_y);
                lower_floor = Some(lower_floor.map_or(want, |l| l.max(want)));
            }
        } else {
            let (p, q) = if c.op1.0 <= c.op2.0 {
                (c.op1, c.op2)
            } else {
                (c.op2, c.op1)
            };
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
                .any(|&(u, v)| (u.0 - v.0).abs() <= 8 && (u.1 - v.1).abs() <= 8)
            {
                continue;
            }
            // Require meaningful X overlap to ignore 1px seam touches.
            if lx1.min(c.x1) - lx0.max(c.x0) < 4 {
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
                let yl = ay + dy * (mx - a.0 as f64) / dx;
                c.base_foot as f64 - yl
            };
            if diff > 1.0 {
                front_limit = Some(front_limit.map_or(c.base_foot - 0.1, |fl| fl.min(c.base_foot - 0.1)));
                if base_foot >= c.base_foot {
                    let want = (c.base_foot - 0.1).max(min_y);
                    upper_cap = Some(upper_cap.map_or(want, |u| u.min(want)));
                }
            } else if diff < -1.0 && base_foot <= c.base_foot {
                let want = (c.base_foot + 0.1).min(max_y);
                lower_floor = Some(lower_floor.map_or(want, |l| l.max(want)));
            }
        }
    }

    // Prefer keeping front objects unclipped when both sides conflict.
    if let Some(u) = upper_cap {
        u
    } else if let Some(l) = lower_floor {
        match front_limit {
            Some(fl) => l.min(fl).max(base_foot),
            None => l,
        }
    } else {
        base_foot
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
    for rk in keys {
        // Gather both point and line BuildinObjs from `rk`'s own 3×3 neighborhood so updating
        // `rk` triggered by a far neighbor never drops objects on `rk`'s opposite edge.
        let mut candidates = Vec::new();
        for dy in -1..=1 {
            for dx in -1..=1 {
                if let Some(entries) = view.region_bios.get(&(rk.0 + dx, rk.1 + dy)) {
                    for b in entries {
                        candidates.push(SortCandidate {
                            entity: Some(b.entity),
                            is_line: b.is_line,
                            op1: b.op1,
                            op2: b.op2,
                            x0: b.x0,
                            y0: b.y0,
                            x1: b.x1,
                            y1: b.y1,
                            base_foot: b.base_foot,
                        });
                    }
                }
            }
        }
        let Some(entries) = view.region_bios.get_mut(&rk) else {
            continue;
        };
        for b in entries.iter_mut() {
            if !b.is_line || b.is_anim {
                continue;
            }
            let want = resolve_line_foot(
                Some(b.entity),
                b.op1,
                b.op2,
                (b.x0, b.y0, b.x1, b.y1),
                b.base_foot,
                &candidates,
            );
            if (want - b.cur_foot).abs() > 0.01 {
                b.cur_foot = want;
                commands.entity(b.entity).insert(Transform::from_xyz(
                    b.local_x,
                    b.local_y,
                    depth(want) - GROUND_Z,
                ));
            }
        }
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
        let spr = |rel: &str| {
            let bytes = std::fs::read(path.join(rel)).ok()?;
            jx_spr::decode(&bytes).ok()
        };
        // Variant/directional atlases must stay static on their map-selected frame.
        for rel in [
            r"游戏资源\美术图素\城市\通用\室外\道路\road002.spr",
            r"游戏资源\美术图素\城市\通用\室外\牌坊\building013\tga(fz)\b013_v2_top.spr",
            r"游戏资源\美术图素\野外\花花草草\grass_1025_04.spr",
            r"游戏资源\美术图素\野外\树木\中树.spr",
        ] {
            if let Some(s) = spr(rel) {
                assert!(!is_loop_anim(&s), "variant atlas must be static: {rel}");
            }
        }
        // Genuine loop animations stay animated.
        for rel in [
            r"游戏资源\地图动画\水波\水波_00.spr",
            r"游戏资源\地图动画\火\篝火.spr",
            r"游戏资源\地图动画\熔岩\毒烟.spr",
            r"游戏资源\地图动画\城市村镇\city-moc004_004.spr",
        ] {
            if let Some(s) = spr(rel) {
                assert!(is_loop_anim(&s), "loop animation must animate: {rel}");
            }
        }
    }

    #[test]
    fn above_buildin_slice_sorts_by_foot_depth_with_its_base() {
        let base_slice = Bio {
            name: "house072/4.spr".into(),
            frame: 6,
            x: 49106,
            y: 53824,
            foot: 54178.5,
            op1: (49106, 108267),
            op2: (49280, 108447),
            is_line: true,
            order: 0,
            is_above: false,
            frame_draw: true,
        };
        let upper_slice = Bio {
            frame: 0,
            y: 53489,
            is_above: true,
            ..Bio {
                name: base_slice.name.clone(),
                ..base_slice
            }
        };
        let tree_behind = 53776.5;
        let front_player = 54300.0;

        assert!((bio_global_z(&upper_slice) - bio_global_z(&base_slice)).abs() < 1e-4);
        assert!(bio_global_z(&upper_slice) > depth(tree_behind));
        assert!(
            bio_global_z(&upper_slice) < depth(front_player),
            "player standing south of the building must not be occluded by its is_above slice"
        );

        let unpositioned_above = Bio {
            foot: 0.0,
            is_above: true,
            order: 1,
            name: "overlay.spr".into(),
            ..upper_slice
        };
        assert!(bio_global_z(&unpositioned_above) >= 110.0);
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
        // 桶.spr f=5: op1=(51083, 101328), bbox=(51083, 50567, 51189, 50665), foot=50664.0 (strictly in front of line)
        let barrel = SortCandidate {
            entity: None,
            is_line: false,
            op1: (51083, 101328),
            op2: (0, 0),
            x0: 51083,
            y0: 50567,
            x1: 51189,
            y1: 50665,
            base_foot: 50664.0,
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
            base_foot: 50660.5,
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
    fn line_wall_depth_sorts_against_overlapping_line_props_yamen_gate() {
        let mk_line = |op1: (i32, i32), op2: (i32, i32), bbox: (i32, i32, i32, i32), base_foot: f32| {
            SortCandidate {
                entity: None,
                is_line: true,
                op1,
                op2,
                x0: bbox.0,
                y0: bbox.1,
                x1: bbox.2,
                y1: bbox.3,
                base_foot,
            }
        };
        let mk_point = |op1: (i32, i32), bbox: (i32, i32, i32, i32), base_foot: f32| {
            SortCandidate {
                entity: None,
                is_line: false,
                op1,
                op2: (0, 0),
                x0: bbox.0,
                y0: bbox.1,
                x1: bbox.2,
                y1: bbox.3,
                base_foot,
            }
        };

        // 1. Ba Lang Huyen Yamen gate left wing (`house092\a.spr` f=4) vs stone lion (`石狮大右.spr` f=0,1).
        let left_wing = mk_line((52175, 101369), (52453, 101625), (52175, 50463, 52453, 50813), 50748.5);
        let lion_f0 = mk_line((52146, 101395), (52185, 101433), (52146, 50614, 52185, 50717), 50707.0);
        let lion_f1 = mk_line((52185, 101433), (52233, 101385), (52185, 50614, 52233, 50717), 50704.5);

        let left_foot = resolve_line_foot(
            None,
            left_wing.op1,
            left_wing.op2,
            (left_wing.x0, left_wing.y0, left_wing.x1, left_wing.y1),
            left_wing.base_foot,
            &[lion_f0, lion_f1],
        );
        assert!(
            left_foot < 50704.5 && left_foot >= 50684.5,
            "expected left wing behind stone lion in [50684.5, 50704.5), got {left_foot}"
        );
        // Smaller stone lion segments must not be pushed around by the larger wall.
        assert_eq!(
            resolve_line_foot(None, lion_f0.op1, lion_f0.op2, (lion_f0.x0, lion_f0.y0, lion_f0.x1, lion_f0.y1), lion_f0.base_foot, &[left_wing]),
            lion_f0.base_foot
        );
        assert_eq!(
            resolve_line_foot(None, lion_f1.op1, lion_f1.op2, (lion_f1.x0, lion_f1.y0, lion_f1.x1, lion_f1.y1), lion_f1.base_foot, &[left_wing]),
            lion_f1.base_foot
        );

        // 2. Right wing (`house092\a.spr` f=5) vs back white wall (`白墙\135.spr` f=2) and front tree.
        let right_wing = mk_line((52453, 101625), (52739, 101365), (52453, 50463, 52739, 50813), 50747.5);
        let back_wall = mk_line((52452, 101562), (52493, 101603), (52452, 50668, 52493, 50802), 50791.2);
        let front_tree = mk_point((52568, 101595), (52498, 50615, 52652, 50807), 50797.5);
        let right_foot = resolve_line_foot(
            None,
            right_wing.op1,
            right_wing.op2,
            (right_wing.x0, right_wing.y0, right_wing.x1, right_wing.y1),
            right_wing.base_foot,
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
            right_wing.base_foot,
            &[back_wall, front_close],
        );
        assert!(
            clamped_foot < front_close.base_foot && clamped_foot >= right_wing.base_foot,
            "expected clamped foot in [{}, {}), got {clamped_foot}",
            right_wing.base_foot,
            front_close.base_foot
        );

        // 4. Connected wall joints sharing an endpoint (<= 8 scene units) stay unchanged.
        let joint_seg = mk_line((52175, 101369), (52100, 101420), (52100, 50500, 52175, 50720), 50697.25);
        let unchanged_joint = resolve_line_foot(
            None,
            left_wing.op1,
            left_wing.op2,
            (left_wing.x0, left_wing.y0, left_wing.x1, left_wing.y1),
            left_wing.base_foot,
            &[joint_seg],
        );
        assert_eq!(unchanged_joint, left_wing.base_foot);
    }
}

pub fn stream(
    mut commands: Commands,
    files: Res<Files>,
    mut images: ResMut<Assets<Image>>,
    mut view: ResMut<MapView>,
    cam: Query<&Transform, With<Camera2d>>,
    win: Query<&Window>,
) {
    let Some(dir) = view.dir.clone() else { return };
    let Ok(t) = cam.single() else { return };
    let (win_w, win_h) = win.iter().next().map(|w| (w.width(), w.height())).unwrap_or((1920.0, 1080.0));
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
