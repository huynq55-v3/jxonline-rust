//! Authentic Minh Phụng / Võ Lâm Truyền Kỳ gameplay & UI systems:
//! 1. `UiWorldMap` — World map modal (`G` or minimap world-map icon) with click-to-warp across loaded maps.
//! 2. `UiShop` — NPC Shop modal (`Sale()` in Lua or `B`) to buy potions & equipment with silver.
//! 3. Horse Riding visual aura & `H` / toolbar toggle (`horse` command).
//! 4. `KMissle` flying skill projectiles & impact burst visual effects.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::audio::{Audio, UiSound};
use crate::dialog_ui::DialogState;
use crate::files::Files;
use crate::hud_ui::{
    clean_asset_path, HudActions, HudBtnAction, InGameUiState, MagicItemCatalog, PlayerStats,
    SkillCatalog, GAME_FPS,
};
use crate::{Form, Net, Player};

pub(crate) const TEXT_GOLD: Color = Color::srgb(0.98, 0.85, 0.48);
pub(crate) const TEXT_MAIN: Color = Color::srgb(0.95, 0.92, 0.84);
pub(crate) const TEXT_MUTED: Color = Color::srgb(0.70, 0.66, 0.58);
pub(crate) const TEXT_JADE: Color = Color::srgb(0.45, 0.92, 0.65);

#[allow(unused_imports)]
pub use crate::shop_ui::{
    spawn_shop_ui, update_shop_confirm_ui, update_shop_ui, ShopBtnArt, ShopBuyBtn, ShopCatalog,
    ShopCloseBtn, ShopConfirmAction, ShopConfirmBtnArt, ShopConfirmHeading, ShopConfirmHint,
    ShopConfirmNameText, ShopConfirmOverlay, ShopConfirmPriceText, ShopConfirmQtyText,
    ShopConfirmQueries, ShopConfirmState, ShopEntryView, ShopInputParams, ShopItemsContainer,
    ShopModeBtn, ShopOverlay, ShopPageBtn, ShopQtyLabel, ShopQtyPresetBtn, ShopQtyStepBtn,
    ShopRepairAllBtn, ShopSellBtn, ShopSellWhiteBtn, ShopState, ShopUiQueries,
};
#[allow(unused_imports)]
pub use crate::world_map_ui::{
    spawn_world_map_ui, update_world_map, WorldMapBtn, WorldMapBtnLabel, WorldMapCanvas,
    WorldMapCloseBtn, WorldMapKind, WorldMapNode, WorldMapOverlay, WorldMapQueries, WorldMapSign,
    WorldMapState, WorldMapStatusText, WORLD_MAP_NODES,
};

// ============================================================================
// 3. Horse Riding (`H` / toolbar button) & Quick-Slot Potions (`1` to `9`)
// ============================================================================

#[derive(Component)]
pub struct HorseAura;

pub fn handle_horse_and_potions(
    f: Res<Form>,
    hotkeys: crate::hotkeys::Hotkeys,
    dialog: Res<DialogState>,
    kb_focus: Option<Res<crate::ui_kit::UiKeyboardFocus>>,
    ui_state: Res<InGameUiState>,
    inv: Res<crate::inv_ui::InventoryState>,
    magics: Res<MagicItemCatalog>,
    net: Res<Net>,
    audio: Res<Audio>,
    mut actions: ResMut<HudActions>,
    stats: Res<PlayerStats>,
    mut aura_q: Query<(&mut Transform, &mut Visibility), With<HorseAura>>,
    player_q: Query<&Player>,
    mut auto_mounted: Local<bool>,
) {
    if !f.in_game {
        return;
    }
    if !*auto_mounted && std::env::var_os("JX_MOUNT").is_some() {
        *auto_mounted = true;
        let _ = net.tx.send("horse".into());
    }
    if dialog.dead || stats.hp <= 0 {
        actions.use_potion = None;
    } else if !kb_focus.as_deref().is_some_and(|k| k.is_blocked()) && !dialog.open {
        if hotkeys.pressed(crate::hotkeys::HotkeyAction::ToggleHorse)
            || std::mem::take(&mut actions.toggle_horse)
        {
            let _ = net.tx.send("horse".into());
            audio.play_ui(UiSound::WndOpenClose);
        }
        let allow_pot_hotkeys = !(ui_state.inventory_open && inv.hovered_is_quick_bindable(&magics));
        let pot_slot = allow_pot_hotkeys
            .then(|| crate::hud_ui::pressed_quick_slot(&hotkeys.keys))
            .flatten()
            .or_else(|| actions.use_potion.take());
        if let Some(slot) = pot_slot {
            let _ = net.tx.send(format!("usepotion {slot}"));
        }
    }

    // Legacy flat HorseAura hidden now that PlayerHorse renders the real 8-dir steed sprite
    if let (Ok(_p), Ok((_tf, mut vis))) = (player_q.single(), aura_q.single_mut()) {
        *vis = Visibility::Hidden;
    }
}

// ============================================================================
// 4. KMissle — Data-Driven Skill Projectiles & Impact Burst Visuals
// ============================================================================

/// Map screen-space vector `(vx, vy_screen)` (down positive) to `dirs` evenly spaced directions
/// clockwise starting from South (matching `KMissleRes` and `npcres::dir8_from_screen`).
pub fn dir_from_screen(vx: f32, vy_screen: f32, dirs: usize) -> usize {
    if dirs <= 1 {
        return 0;
    }
    let angle = (-vx).atan2(vy_screen).rem_euclid(std::f32::consts::TAU);
    ((angle / std::f32::consts::TAU) * dirs as f32).round() as usize % dirs
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnimInfo {
    pub total_frames: usize,
    pub dirs: usize,
    pub interval: u32,
}

impl AnimInfo {
    pub fn parse(cell: &str) -> Self {
        let clean = cell.trim().trim_matches('"');
        let mut parts = clean.split(',').filter_map(|s| s.trim().parse::<u32>().ok());
        let total_frames = parts.next().unwrap_or(0) as usize;
        let dirs = parts.next().unwrap_or(1).max(1) as usize;
        let interval = parts.next().unwrap_or(1).max(1);
        Self {
            total_frames,
            dirs,
            interval,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MissleDef {
    #[allow(dead_code)]
    pub id: u16,
    pub move_kind: i32,
    pub param1: i32,
    pub param2: i32,
    pub height: i32,
    pub speed: i32,
    pub z_speed: i32,
    pub z_acc: i32,
    pub life_time: i32,
    pub loop_play: bool,
    pub sub_loop: bool,
    pub sub_start: usize,
    pub sub_stop: usize,
    #[allow(dead_code)]
    pub multi_show: bool,
    #[allow(dead_code)]
    pub col_follow_target: bool,
    #[allow(dead_code)]
    pub red_lum: u8,
    #[allow(dead_code)]
    pub green_lum: u8,
    #[allow(dead_code)]
    pub blue_lum: u8,
    #[allow(dead_code)]
    pub light_radius: i32,
    pub start_spr: String,
    pub start_info: AnimInfo,
    pub start_snd: String,
    pub fly_spr: String,
    pub fly_b_spr: String,
    pub fly_info: AnimInfo,
    pub fly_snd: String,
    pub vanish_spr: String,
    pub vanish_b_spr: String,
    pub vanish_info: AnimInfo,
    pub vanish_snd: String,
    pub collide_spr: String,
    pub collide_info: AnimInfo,
    pub collide_snd: String,
}

#[derive(Resource, Default)]
pub struct MissleCatalog(pub HashMap<u16, MissleDef>);

impl MissleCatalog {
    pub fn load(files: &Files) -> Self {
        let mut map = HashMap::new();
        let Some(txt) = files.text("settings/Missles.txt") else {
            warn!("missing settings/Missles.txt");
            return Self(map);
        };
        let mut lines = txt.lines();
        let Some(hdr_line) = lines.next() else {
            return Self(map);
        };
        let hdr: Vec<&str> = hdr_line.trim_end_matches('\r').split('\t').map(str::trim).collect();
        let col = |name: &str| hdr.iter().position(|h| h.eq_ignore_ascii_case(name));
        let Some(c_id) = col("MissleId") else {
            return Self(map);
        };
        let c_mk = col("MoveKind");
        let c_p1 = col("Param1");
        let c_p2 = col("Param2");
        let c_h = col("MissleHeight");
        let c_spd = col("Speed");
        let c_zspd = col("Zspeed");
        let c_zacc = col("Zacc");
        let c_lt = col("LifeTime");
        let c_loop = col("LoopPlay");
        let c_sub_loop = col("SubLoop");
        let c_sub_start = col("SubStart");
        let c_sub_stop = col("SubStop");
        let c_a1 = col("AnimFile1");
        let c_i1 = col("AnimFileInfo1");
        let c_s1 = col("SndFile1");
        let c_a2 = col("AnimFile2");
        let c_ab2 = col("AnimFileB2");
        let c_i2 = col("AnimFileInfo2");
        let c_s2 = col("SndFile2");
        let c_a3 = col("AnimFile3");
        let c_ab3 = col("AnimFileB3");
        let c_i3 = col("AnimFileInfo3");
        let c_s3 = col("SndFile3");
        let c_a4 = col("AnimFile4");
        let c_i4 = col("AnimFileInfo4");
        let c_s4 = col("SndFile4");
        let c_multi_show = col("MultiShow");
        let c_col_follow = col("ColFollowTarget");
        let c_red_lum = col("RedLum");
        let c_green_lum = col("GreenLum");
        let c_blue_lum = col("BlueLum");
        let c_light_radius = col("LightRadius");

        let cell_str = |cells: &[&str], idx: Option<usize>| -> String {
            idx.and_then(|i| cells.get(i))
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        let cell_i32 = |cells: &[&str], idx: Option<usize>| -> i32 {
            idx.and_then(|i| cells.get(i))
                .and_then(|s| s.trim().parse::<i32>().ok())
                .unwrap_or(0)
        };

        for line in lines {
            let cells: Vec<&str> = line.trim_end_matches('\r').split('\t').collect();
            let Ok(id) = cells.get(c_id).map(|s| s.trim()).unwrap_or("").parse::<u16>() else {
                continue;
            };
            map.insert(
                id,
                MissleDef {
                    id,
                    move_kind: cell_i32(&cells, c_mk),
                    param1: cell_i32(&cells, c_p1),
                    param2: cell_i32(&cells, c_p2),
                    height: cell_i32(&cells, c_h),
                    speed: cell_i32(&cells, c_spd),
                    z_speed: cell_i32(&cells, c_zspd),
                    z_acc: cell_i32(&cells, c_zacc),
                    life_time: cell_i32(&cells, c_lt),
                    loop_play: cell_i32(&cells, c_loop) != 0,
                    sub_loop: cell_i32(&cells, c_sub_loop) != 0,
                    sub_start: cell_i32(&cells, c_sub_start).max(0) as usize,
                    sub_stop: cell_i32(&cells, c_sub_stop).max(0) as usize,
                    multi_show: cell_i32(&cells, c_multi_show) != 0,
                    col_follow_target: cell_i32(&cells, c_col_follow) != 0,
                    red_lum: cell_i32(&cells, c_red_lum).clamp(0, 255) as u8,
                    green_lum: cell_i32(&cells, c_green_lum).clamp(0, 255) as u8,
                    blue_lum: cell_i32(&cells, c_blue_lum).clamp(0, 255) as u8,
                    light_radius: cell_i32(&cells, c_light_radius).max(0),
                    start_spr: clean_asset_path(&cell_str(&cells, c_a1)),
                    start_info: AnimInfo::parse(&cell_str(&cells, c_i1)),
                    start_snd: clean_asset_path(&cell_str(&cells, c_s1)),
                    fly_spr: clean_asset_path(&cell_str(&cells, c_a2)),
                    fly_b_spr: clean_asset_path(&cell_str(&cells, c_ab2)),
                    fly_info: AnimInfo::parse(&cell_str(&cells, c_i2)),
                    fly_snd: clean_asset_path(&cell_str(&cells, c_s2)),
                    vanish_spr: clean_asset_path(&cell_str(&cells, c_a3)),
                    vanish_b_spr: clean_asset_path(&cell_str(&cells, c_ab3)),
                    vanish_info: AnimInfo::parse(&cell_str(&cells, c_i3)),
                    vanish_snd: clean_asset_path(&cell_str(&cells, c_s3)),
                    collide_spr: clean_asset_path(&cell_str(&cells, c_a4)),
                    collide_info: AnimInfo::parse(&cell_str(&cells, c_i4)),
                    collide_snd: clean_asset_path(&cell_str(&cells, c_s4)),
                },
            );
        }
        info!("loaded {} client missle definitions", map.len());
        Self(map)
    }

    pub fn for_skill<'a>(&'a self, skills: &SkillCatalog, skill_id: u16) -> Option<&'a MissleDef> {
        let meta = skills.0.get(&skill_id)?;
        if meta.child_skill_id == 0 {
            return None;
        }
        // In Kingsoft VLTK 1, melee skills (SkillStyle == 1) and buffs (SkillStyle == 2)
        // reference a sub-SkillId in ChildSkillId rather than a direct MissleId.
        if matches!(meta.skill_style, 1 | 2) && meta.child_skill_id != skill_id {
            if let Some(sub) = skills.0.get(&meta.child_skill_id) {
                if sub.child_skill_id > 0 {
                    return self.0.get(&sub.child_skill_id);
                }
            }
        }
        self.0.get(&meta.child_skill_id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateLayer {
    Head,
    Body,
    Foot,
}

#[derive(Clone, Debug)]
pub struct StateGraphicDef {
    #[allow(dead_code)]
    pub id: u16,
    pub spr_path: String,
    pub layer: StateLayer,
    pub fps: f32,
}

#[derive(Resource, Default)]
pub struct StateGraphicCatalog(pub HashMap<u16, StateGraphicDef>);

impl StateGraphicCatalog {
    pub fn load(files: &Files) -> Self {
        let mut map = HashMap::new();
        let Some(txt) = files.text("settings/npcres/trang_thai_do_hinh_doi_chieu_bieu.txt") else {
            warn!("missing settings/npcres/trang_thai_do_hinh_doi_chieu_bieu.txt");
            return Self(map);
        };
        for (row_idx, line) in txt.lines().skip(1).enumerate() {
            let trimmed = line.trim_end_matches('\r');
            if trimmed.trim().is_empty() {
                continue;
            }
            let cells: Vec<&str> = trimmed.split('\t').collect();
            let id_from_col0: Option<u16> = cells
                .first()
                .and_then(|s| {
                    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
                    digits.parse::<u16>().ok()
                });
            let id = id_from_col0.unwrap_or((row_idx + 1) as u16);
            let raw_spr = cells.get(1).copied().unwrap_or("").trim();
            if raw_spr.is_empty() || raw_spr.eq_ignore_ascii_case("special") || raw_spr == "特殊" || raw_spr == "0" {
                continue;
            }
            let spr_path = clean_asset_path(raw_spr);
            let pos_str = cells.get(2).copied().unwrap_or("").trim();
            let layer = if pos_str.eq_ignore_ascii_case("head") || pos_str == "头顶" {
                StateLayer::Head
            } else if pos_str.eq_ignore_ascii_case("foot") || pos_str == "脚底" {
                StateLayer::Foot
            } else {
                StateLayer::Body
            };
            let raw_fps = cells
                .get(8)
                .and_then(|s| s.trim().parse::<f32>().ok())
                .unwrap_or(14.0);
            let fps = raw_fps.clamp(8.0, 22.0);
            map.insert(
                id,
                StateGraphicDef {
                    id,
                    spr_path,
                    layer,
                    fps,
                },
            );
        }
        info!("loaded {} client state graphic definitions", map.len());
        Self(map)
    }
}

#[derive(Component)]
pub struct PlayerBuffEffect {
    pub skill_id: u16,
    pub is_aura: bool,
    pub is_skill_state: bool,
    pub layer: StateLayer,
    pub spr_path: String,
    pub t: f32,
    pub duration: f32,
    pub fps: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum MissileMotion {
    /// Stationary at `target_scene` (ground traps, target-zone bursts, falling sky-drops).
    Stationary,
    /// Straight line from `start_scene` to `target_scene` (`MoveKind == 1`).
    Straight,
    /// Cubic Bézier curve `P0 -> C1 -> C2 -> P3` with dynamic tangent orientation `B'(u)`.
    /// Used for authentic VLTK 1 converging trajectories:
    /// - `MoveKind == 100`: Cửu Cung Phi Tinh (`342`) & Tán Hoa Tiêu (`341`) 5-star converging fan
    /// - `MoveKind == 5` on `form == 3`: frost petals converging on the target
    /// - `MoveKind == 5` on `form == 0/1`: Phi Long Tại Thiên (`357`), Thiên Hạ Vô Cẩu (`359`), Thiên La Địa Võng (`58`)
    CubicBezier { c1: Vec2, c2: Vec2 },
    /// Circular arc / orbit (`MoveKind == 3`, `MISSLE_MMK_Circle`, e.g. Bách Độc Xuyên Tâm `384`).
    /// Mirrors `KMissle.cpp:642-688`: sweeps `sweep` radians from `start_angle` around `center`.
    Orbit { center: Vec2, radius: f32, start_angle: f32, sweep: f32 },
}

#[derive(Component)]
pub struct SkillMissile {
    pub start_scene: Vec2,
    pub target_scene: Vec2,
    pub dir_vec: Vec2,
    pub height: i32,
    pub z_speed: i32,
    pub z_acc: i32,
    pub move_kind: i32,
    pub motion: MissileMotion,
    pub delay: f32,
    pub t: f32,
    pub duration: f32,
    pub loop_play: bool,
    pub interval: u32,
    pub spr_path: String,
    pub end_spr: String,
    pub end_info: AnimInfo,
    pub end_snd: String,
    pub fly_skill_id: u16,
    pub fly_interval: f32,
    pub fly_timer: f32,
    pub fly_emitted: u8,
    pub end_skill_id: u16,
    pub skill_level: i32,
    pub depth: u8,
}

#[derive(Component)]
pub struct ImpactBurst {
    pub scene_pos: Vec2,
    pub height: i32,
    pub delay: f32,
    pub t: f32,
    pub duration: f32,
    pub spr_path: String,
    pub snd_path: String,
}

/// Rotate a scene-space vector by `angle_rad` in isometric 2:1 screen space so
/// circles, fans, and parallel walls look geometrically balanced on screen.
fn rotate_iso(v: Vec2, angle_rad: f32) -> Vec2 {
    let sx = v.x;
    let sy = v.y * 0.5;
    let (s, c) = angle_rad.sin_cos();
    Vec2::new(sx * c - sy * s, (sx * s + sy * c) * 2.0)
}

/// Evaluate cubic Bézier position `B(u)` and instantaneous velocity tangent `B'(u)`.
fn eval_cubic_bezier(p0: Vec2, c1: Vec2, c2: Vec2, p3: Vec2, u: f32) -> (Vec2, Vec2) {
    let v = 1.0 - u;
    let pos = p0 * (v * v * v)
        + c1 * (3.0 * v * v * u)
        + c2 * (3.0 * v * u * u)
        + p3 * (u * u * u);
    let tan = (c1 - p0) * (3.0 * v * v)
        + (c2 - c1) * (6.0 * v * u)
        + (p3 - c2) * (3.0 * u * u);
    (pos, tan)
}

pub(crate) fn position_spr_effect(
    files: &Files,
    cache: &mut crate::AnimCache,
    images: &mut Assets<Image>,
    spr_path: &str,
    frame_idx: usize,
    scene_pos: Vec2,
    height: i32,
    z_bias: f32,
    tf: &mut Transform,
    sp: &mut Sprite,
    vis: &mut Visibility,
) -> Option<(usize, usize)> {
    let spr = files.spr(spr_path)?;
    let dirs = (spr.directions as usize).max(1);
    let fpd = (spr.frames.len() / dirs).max(1);
    let clamped_frame = frame_idx.min(spr.frames.len().saturating_sub(1));
    if let (Some(f), Some(img)) = (
        spr.frame(clamped_frame),
        cache.get_or_insert(images, spr_path, &spr, clamped_frame),
    ) {
        if sp.image != img {
            sp.image = img;
            sp.custom_size = crate::files::draw_size(f);
        }
        let (cx, cy) = spr.ref_spot();
        let base_x = scene_pos.x;
        let base_y = -scene_pos.y * 0.5 + (height as f32) * 0.866;
        let z = crate::world::depth(scene_pos.y * 0.5) + z_bias;
        tf.translation = Vec3::new(
            base_x + (f.offset_x as i32 - cx) as f32,
            base_y - (f.offset_y as i32 - cy) as f32,
            z,
        );
        *vis = Visibility::Visible;
        Some((dirs, fpd))
    } else {
        None
    }
}

fn burst_duration(files: &Files, spr_path: &str, info: AnimInfo) -> f32 {
    let fpd = if info.total_frames > 0 {
        (info.total_frames / info.dirs.max(1)).max(1)
    } else if let Some(spr) = files.spr(spr_path) {
        let dirs = (spr.directions as usize).max(1);
        (spr.frames.len() / dirs).max(1)
    } else {
        6
    };
    let interval = info.interval.clamp(1, 3);
    let ticks = (fpd as u32 * interval).max(3);
    (ticks as f32 / GAME_FPS).clamp(0.18, 1.2)
}

fn spawn_impact_burst_delayed(
    commands: &mut Commands,
    files: &Files,
    spr_path: &str,
    info: AnimInfo,
    snd_path: &str,
    scene_pos: Vec2,
    height: i32,
    delay: f32,
) {
    if spr_path.is_empty() {
        return;
    }
    let duration = burst_duration(files, spr_path, info);
    commands.spawn((
        Sprite::default(),
        bevy::sprite::Anchor::TOP_LEFT,
        Transform::from_xyz(
            scene_pos.x,
            -scene_pos.y * 0.5 + (height as f32) * 0.866,
            crate::world::depth(scene_pos.y * 0.5) + 0.06,
        ),
        Visibility::Hidden,
        ImpactBurst {
            scene_pos,
            height,
            delay,
            t: 0.0,
            duration,
            spr_path: spr_path.to_string(),
            snd_path: snd_path.to_string(),
        },
    ));
}

pub(crate) fn spawn_impact_burst(
    commands: &mut Commands,
    files: &Files,
    spr_path: &str,
    info: AnimInfo,
    scene_pos: Vec2,
    height: i32,
) {
    spawn_impact_burst_delayed(commands, files, spr_path, info, "", scene_pos, height, 0.0);
}

fn start_skill_points(parent_form: i32, child: u16, caster: Vec2, target: Vec2) -> (Vec2, Vec2) {
    match child {
        329 => (caster, caster),
        331 => (caster, target),
        _ if parent_form == 6 => (target, target),
        _ => (caster, target),
    }
}

fn frost_petal_start(caster: Vec2, angle: f32) -> Vec2 {
    caster + rotate_iso(Vec2::new(34.0, 0.0), angle)
}

/// Cast sound and cast effect at the caster, without missiles.
#[allow(clippy::too_many_arguments)]
fn spawn_cast_effect(
    commands: &mut Commands,
    files: &Files,
    audio: &Audio,
    sex: i32,
    skill_id: u16,
    meta: &crate::hud_ui::SkillMeta,
    from_scene: Vec2,
    to_scene: Vec2,
) {
    audio.play_skill_sfx(meta.cast_snd(sex));
    if !meta.pre_cast_spr.is_empty() && files.spr(&meta.pre_cast_spr).is_some() {
        spawn_impact_burst(
            commands,
            files,
            &meta.pre_cast_spr,
            AnimInfo::default(),
            from_scene,
            10,
        );
        // Blink skills (e.g. 710 Mê Ảnh Tung) leave an afterimage at departure AND arrival!
        if skill_id == 710 && from_scene.distance_squared(to_scene) > 64.0 {
            spawn_impact_burst(
                commands,
                files,
                &meta.pre_cast_spr,
                AnimInfo::default(),
                to_scene,
                10,
            );
        }
    }
}
#[allow(clippy::too_many_arguments)]
fn spawn_skill_visuals(
    commands: &mut Commands,
    files: &Files,
    skills: &SkillCatalog,
    missles: &MissleCatalog,
    states: &StateGraphicCatalog,
    audio: &Audio,
    sex: i32,
    attack_speed: i32,
    skill_id: u16,
    skill_level: i32,
    from_scene: Vec2,
    to_scene: Vec2,
    base_delay: f32,
    depth: u8,
) {
    if depth > 2 {
        return;
    }
    let Some(meta) = skills.0.get(&skill_id) else {
        return;
    };
    if depth == 0 && (base_delay <= 0.0 || meta.is_melee_run_attack()) {
        spawn_cast_effect(commands, files, audio, sex, skill_id, meta, from_scene, to_scene);
    }
    let (start_skill_id, start_level) = meta.effective_start_skill(skill_level);
    if start_skill_id > 0 && start_skill_id != skill_id && (1..64).contains(&start_level) && depth < 2 {
        let (start_from, start_to) =
            start_skill_points(meta.missles_form, start_skill_id, from_scene, to_scene);
        spawn_skill_visuals(
            commands,
            files,
            skills,
            missles,
            states,
            audio,
            sex,
            attack_speed,
            start_skill_id,
            start_level,
            start_from,
            start_to,
            base_delay,
            depth + 1,
        );
    }

    // Melee (SkillStyle == 1) and buff/debuff (SkillStyle == 2) skills delegate to their
    // sub-skill's MisslesForm & ChildSkillNum (e.g. 318->317, 322->326, 323->327, 324->407, 325->408).
    // - `DoRunAttack` (`MisslesForm == 11`, e.g. `40` Đoạn Hồn Thích): delay child impact until dash lands at `to_scene`.
    // - `Melee_ManyAttack` (`MisslesForm == 12, ChildSkillNum > 1`, e.g. Truy Tinh 5 hits): stagger by attack-speed-scaled step!
    if matches!(meta.skill_style, 1 | 2)
        && meta.child_skill_id > 0
        && meta.child_skill_id != skill_id
        && skills.0.contains_key(&meta.child_skill_id)
    {
        if meta.is_melee_run_attack() {
            spawn_skill_visuals(
                commands,
                files,
                skills,
                missles,
                states,
                audio,
                sex,
                attack_speed,
                meta.child_skill_id,
                skill_level,
                to_scene,
                to_scene,
                base_delay,
                depth + 1,
            );
            return;
        }
        let waves = if meta.is_melee_many_attack() {
            meta.child_skill_num.clamp(1, 6) as usize
        } else {
            1
        };
        let step_s = meta.melee_combo_step_secs(attack_speed);
        for w in 0..waves {
            spawn_skill_visuals(
                commands,
                files,
                skills,
                missles,
                states,
                audio,
                sex,
                attack_speed,
                meta.child_skill_id,
                skill_level,
                from_scene,
                to_scene,
                base_delay + w as f32 * step_s,
                depth + 1,
            );
        }
        return;
    }

    let Some(def) = missles.for_skill(skills, skill_id) else {
        return;
    };
    if !def.start_spr.is_empty() {
        spawn_impact_burst_delayed(
            commands,
            files,
            &def.start_spr,
            def.start_info,
            &def.start_snd,
            from_scene,
            def.height,
            base_delay,
        );
        if base_delay <= 0.0 {
            audio.play_skill_sfx(&def.start_snd);
        }
    }

    let vanish_sid = meta.effective_vanish_skill(skill_level);
    let collide_sid = meta.effective_collide_skill(skill_level);
    let end_skill_id = if vanish_sid > 0 && vanish_sid != skill_id {
        vanish_sid
    } else if collide_sid > 0 && collide_sid != skill_id {
        collide_sid
    } else {
        0
    };

    if def.fly_spr.is_empty() || files.spr(&def.fly_spr).is_none() {
        if base_delay <= 0.0 {
            audio.play_skill_sfx(&def.fly_snd);
        }
        // Target curse/debuff skills (`MisslesForm == 6`, e.g. Vạn Độc Thực Tâm, Xuyên Tâm Độc Thích,
        // Xích Diệm Thực Thiên) are rendered persistently on cursed NPCs by `tick_npc_curse_effects`
        // driven by server `StateSpecialId` sync; skip spawning a short-lived stationary missile here.
        if meta.state_special_id > 0 && meta.skill_style == 0 && meta.missles_form == 6 && !meta.is_aura {
            return;
        }
        if meta.state_special_id > 0 && meta.skill_style != 2 && !meta.is_aura && from_scene.distance_squared(to_scene) > 4.0 {
            if let Some(st) = states.0.get(&meta.state_special_id) {
                if files.spr(&st.spr_path).is_some() {
                    let h = match st.layer {
                        StateLayer::Foot => 0,
                        StateLayer::Body => 22,
                        StateLayer::Head => 56,
                    };
                    commands.spawn((
                        Sprite::default(),
                        bevy::sprite::Anchor::TOP_LEFT,
                        Transform::from_xyz(
                            to_scene.x,
                            -to_scene.y * 0.5 + (h as f32) * 0.866,
                            crate::world::depth(to_scene.y * 0.5) + 0.06,
                        ),
                        Visibility::Hidden,
                        SkillMissile {
                            start_scene: to_scene,
                            target_scene: to_scene,
                            dir_vec: Vec2::new(0.0, 1.0),
                            height: h,
                            z_speed: 0,
                            z_acc: 0,
                            move_kind: 0,
                            motion: MissileMotion::Stationary,
                            delay: base_delay,
                            t: 0.0,
                            duration: 2.6,
                            loop_play: true,
                            interval: 1,
                            spr_path: st.spr_path.clone(),
                            end_spr: String::new(),
                            end_info: AnimInfo::default(),
                            end_snd: String::new(),
                            fly_skill_id: 0,
                            fly_interval: 1.0,
                            fly_timer: 1.0,
                            fly_emitted: 0,
                            end_skill_id: 0,
                            skill_level,
                            depth: depth + 1,
                        },
                    ));
                }
            }
        }
        // Skills with no flight sprite (e.g. 322->326 Phá Thiên Trảm 3-slash wall, 323->327 Truy Tinh 5-hit,
        // 249 Tiểu Lý Phi Đao) still show their full formation hit/vanish bursts cleanly!
        if !matches!(skill_id, 1 | 2 | 53) {
            let (burst_spr, burst_info, burst_snd) = if !def.collide_spr.is_empty() {
                (&def.collide_spr, def.collide_info, &def.collide_snd)
            } else {
                (&def.vanish_spr, def.vanish_info, &def.vanish_snd)
            };
            if !burst_spr.is_empty() {
                let burst_count = meta.effective_missile_count(skill_level).min(5);
                if burst_count > 1 && meta.missles_form == 0 {
                    let aim = {
                        let d = to_scene - from_scene;
                        if d.length_squared() > 1.0 { d.normalize() } else { Vec2::new(0.0, 1.0) }
                    };
                    let perp = rotate_iso(aim, std::f32::consts::FRAC_PI_2);
                    let perp_norm = if perp.length_squared() > 0.001 {
                        perp / (perp.x * perp.x + (perp.y * 0.5) * (perp.y * 0.5)).sqrt().max(0.001)
                    } else {
                        Vec2::new(1.0, 0.0)
                    };
                    for i in 0..burst_count {
                        let offset_idx = i as f32 - (burst_count as f32 - 1.0) * 0.5;
                        let pos = to_scene + perp_norm * (offset_idx * 26.0);
                        let snd = if i == 0 { burst_snd.as_str() } else { "" };
                        spawn_impact_burst_delayed(
                            commands,
                            files,
                            burst_spr,
                            burst_info,
                            snd,
                            pos,
                            def.height,
                            base_delay + i as f32 * 0.04,
                        );
                    }
                } else {
                    spawn_impact_burst_delayed(
                        commands,
                        files,
                        burst_spr,
                        burst_info,
                        burst_snd,
                        to_scene,
                        def.height,
                        base_delay,
                    );
                }
                if base_delay <= 0.0 {
                    audio.play_skill_sfx(burst_snd);
                }
            }
        }
        if end_skill_id > 0 && depth < 2 {
            spawn_skill_visuals(
                commands,
                files,
                skills,
                missles,
                states,
                audio,
                sex,
                attack_speed,
                end_skill_id,
                skill_level,
                to_scene,
                to_scene,
                base_delay,
                depth + 1,
            );
        }
        return;
    }

    if base_delay <= 0.0 {
        audio.play_skill_sfx(&def.fly_snd);
    }
    let count = meta.effective_missile_count(skill_level);
    let aim = {
        let d = to_scene - from_scene;
        if d.length_squared() > 1.0 {
            d
        } else {
            Vec2::new(0.0, 140.0)
        }
    };
    let aim_dist = aim.length().clamp(96.0, 440.0);
    let aim_unit = aim.normalize();
    let stationary = def.move_kind == 0 || (def.speed == 0 && def.move_kind != 3);
    let is_homing = def.move_kind == 5;

    // Build authentic VLTK 1 missile trajectories: (start, target, delay, motion, duration_override).
    let mut trajectories: Vec<(Vec2, Vec2, f32, MissileMotion, Option<f32>)> = Vec::with_capacity(count);
    if def.move_kind == 3 {
        // `MISSLE_MMK_Circle` (`KMissle.cpp:642-688`, e.g. 384 Bách Độc Xuyên Tâm / M190):
        // - `Param1 != 0`: clockwise (`m_nAngle++`), `0`: counter-clockwise (`m_nAngle--`).
        // - `Param2 == 0`: sweeps out from the caster (`from_scene`) in a wide circular arc
        //   through the target (`to_scene`); `Param2 != 0`: orbits in place around `to_scene`.
        // - Angular sweep follows `LifeTime / 64` full turns (`MaxMissleDir = 64`) over `LifeTime / 18` seconds.
        let orbit_n = count.max(1);
        let dir_sign = if def.param1 != 0 { 1.0f32 } else { -1.0f32 };
        let sweep_mag = (def.life_time.max(16) as f32 / 64.0) * std::f32::consts::TAU;
        let sweep = dir_sign * sweep_mag;
        let dur = (def.life_time.max(12) as f32 / GAME_FPS).clamp(0.45, 4.0);
        let aim_angle = (aim.y * 0.5).atan2(aim.x);
        for i in 0..orbit_n {
            let phase = std::f32::consts::TAU * (i as f32 / orbit_n as f32);
            if def.param2 == 0 {
                let radius = ((def.speed.max(20) + 50) as f32 * 1.15)
                    .max(aim_dist * 0.58)
                    .clamp(72.0, 155.0);
                // Align the chord at u≈0.60 with `aim_angle` so the blade spawns at `from_scene`
                // and carves a wide sweeping crescent through `to_scene`.
                let start_angle = aim_angle - dir_sign * (std::f32::consts::FRAC_PI_2 + 0.30 * sweep_mag) + phase;
                let center = from_scene - rotate_iso(Vec2::new(radius, 0.0), start_angle);
                trajectories.push((
                    from_scene,
                    to_scene,
                    0.0,
                    MissileMotion::Orbit { center, radius, start_angle, sweep },
                    Some(dur),
                ));
            } else {
                let radius = ((def.speed.max(20) + 50) as f32).clamp(64.0, 140.0);
                let start_angle = aim_angle + phase;
                let start_pt = to_scene + rotate_iso(Vec2::new(radius, 0.0), start_angle);
                trajectories.push((
                    start_pt,
                    to_scene,
                    0.0,
                    MissileMotion::Orbit { center: to_scene, radius, start_angle, sweep },
                    Some(dur),
                ));
            }
        }
    } else {
        match meta.missles_form {
            // 0: Parallel Wall — straight (328 Tam Nga Tề Tuyết 3 kiếm) OR homing converging wall
            //    (357 Phi Long Tại Thiên 4 rồng, 359 Thiên Hạ Vô Cẩu 3 bổng: fan wide then converge on target!)
            0 if count > 1 => {
                let perp = rotate_iso(aim_unit, std::f32::consts::FRAC_PI_2);
                let perp_norm = if perp.length_squared() > 0.001 {
                    perp / (perp.x * perp.x + (perp.y * 0.5) * (perp.y * 0.5)).sqrt().max(0.001)
                } else {
                    Vec2::new(1.0, 0.0)
                };
                if is_homing {
                    let mid1 = from_scene.lerp(to_scene, 0.36);
                    let mid2 = from_scene.lerp(to_scene, 0.74);
                    let dur = (aim_dist / ((def.speed.max(18) as f32) * GAME_FPS)).clamp(0.40, 0.78);
                    for i in 0..count {
                        let offset_idx = i as f32 - (count as f32 - 1.0) * 0.5;
                        let c1 = mid1 + perp_norm * (offset_idx * 68.0);
                        let c2 = mid2 + perp_norm * (offset_idx * 24.0);
                        trajectories.push((
                            from_scene,
                            to_scene,
                            0.0,
                            MissileMotion::CubicBezier { c1, c2 },
                            Some(dur),
                        ));
                    }
                } else {
                    for i in 0..count {
                        let offset_idx = i as f32 - (count as f32 - 1.0) * 0.5;
                        let off = perp_norm * (offset_idx * 30.0);
                        trajectories.push((
                            from_scene + off,
                            to_scene + off,
                            0.0,
                            MissileMotion::Straight,
                            None,
                        ));
                    }
                }
            }
            // 1: Line Burst — staggered straight (50 Truy Tâm Tiễn, 368 Nhân Kiếm) OR homing converging fan (58 Thiên La Địa Võng!)
            1 if is_homing => {
                let n = count.max(3);
                let cone = 76.0_f32.to_radians();
                let dur = (aim_dist / ((def.speed.max(16) as f32) * GAME_FPS)).clamp(0.42, 0.78);
                for i in 0..n {
                    let frac = i as f32 / (n - 1).max(1) as f32;
                    let angle = -cone * 0.5 + cone * frac;
                    let c1 = from_scene + rotate_iso(aim_unit * (aim_dist * 0.52).max(110.0), angle);
                    let c2 = to_scene + rotate_iso(-aim_unit * (aim_dist * 0.25).max(48.0), -angle * 0.35);
                    trajectories.push((
                        from_scene,
                        to_scene,
                        0.0,
                        MissileMotion::CubicBezier { c1, c2 },
                        Some(dur),
                    ));
                }
            }
            1 if count > 1 => {
                let capped = count.min(6);
                for i in 0..capped {
                    trajectories.push((
                        from_scene,
                        to_scene,
                        i as f32 * 0.08,
                        MissileMotion::Straight,
                        None,
                    ));
                }
            }
            // 2: Fan Spread
            //    - MoveKind == 5: fan out WIDE then CURVE INWARD & CONVERGE on target
            //    - others (336 Băng Tung Vô Ảnh, 341 Tán Hoa Tiêu, 342 Cửu Cung Phi Tinh, 128 Kháng Long Hữu Hối): crisp straight fan
            2 if count > 1 => {
                if is_homing {
                    let cone = 92.0_f32.to_radians();
                    let dur = (aim_dist / ((def.speed.max(22) as f32) * GAME_FPS)).clamp(0.38, 0.72);
                    for i in 0..count {
                        let frac = i as f32 / (count - 1) as f32;
                        let angle = -cone * 0.5 + cone * frac;
                        let c1 = from_scene + rotate_iso(aim_unit * (aim_dist * 0.54).max(115.0), angle);
                        let c2 = to_scene + rotate_iso(-aim_unit * (aim_dist * 0.26).max(52.0), -angle * 0.4);
                        trajectories.push((
                            from_scene,
                            to_scene,
                            0.0,
                            MissileMotion::CubicBezier { c1, c2 },
                            Some(dur),
                        ));
                    }
                } else {
                    // `KSkill::CastSpread` (`0x08105f00`): integer `count / 2` center, `Param1` steps of 1/64 turn.
                    // Short-lived melee shockwaves (e.g. `325 -> 408` Truy Phong Quyết, `Missle 141`,
                    // `Speed=24, LifeTime=3`) must stay at authentic melee range (`speed * life_time`),
                    // rather than overshooting 220px like ranged fan skills.
                    let step_rad = meta.param1 as f32 * std::f32::consts::TAU / 64.0;
                    let fly_len = if def.life_time > 0 && def.life_time <= 8 && def.speed > 0 {
                        (def.speed as f32 * def.life_time as f32)
                            .max(aim_dist.min(96.0))
                            .clamp(56.0, 120.0)
                    } else {
                        aim_dist.max(220.0)
                    };
                    for i in 0..count {
                        let angle = (i as i32 - (count as i32 / 2)) as f32 * step_rad;
                        let ray = rotate_iso(aim_unit * fly_len, angle);
                        trajectories.push((
                            from_scene,
                            from_scene + ray,
                            0.0,
                            MissileMotion::Straight,
                            None,
                        ));
                    }
                }
            }
            // 3: 360° Circle
            //    - 331 starts on a ring around the caster and converges on the target.
            //    - Skill 243 (82->243 Tứ Tượng Đồng Quy): 4 ice pillars rush INWARD from diamond ring into target!
            //    - Standard (301 Bạo Vũ Lê Hoa 8-way, 112 Bích Hải Triều Sinh 16-way): radiate outward in 360°
            3 => {
                let n = count.max(1);
                if def.move_kind == 5 {
                    let petal_r = 165.0;
                    for i in 0..n {
                        let angle = std::f32::consts::TAU * (i as f32 / n as f32)
                            + std::f32::consts::FRAC_PI_4;
                        let start = if skill_id == 331 {
                            frost_petal_start(from_scene, angle)
                        } else {
                            to_scene
                        };
                        let c1 = start + rotate_iso(Vec2::new(petal_r, 0.0), angle - 0.55);
                        let c2 = to_scene + rotate_iso(Vec2::new(petal_r, 0.0), angle + 0.55);
                        trajectories.push((
                            start,
                            to_scene,
                            0.0,
                            MissileMotion::CubicBezier { c1, c2 },
                            Some(0.68),
                        ));
                    }
                } else if skill_id == 243 {
                    // Authentic Tứ Tượng Đồng Quy (82 -> 243): 4 ice crystals converge inward onto target
                    for i in 0..n {
                        let angle = std::f32::consts::TAU * (i as f32 / n as f32);
                        let start = to_scene + rotate_iso(Vec2::new(90.0, 0.0), angle);
                        trajectories.push((start, to_scene, 0.0, MissileMotion::Straight, Some(0.42)));
                    }
                } else {
                    let origin = from_scene;
                    let radius = if stationary {
                        48.0
                    } else {
                        (def.speed as f32 * def.life_time as f32).max(48.0)
                    };
                    for i in 0..n {
                        let angle = std::f32::consts::TAU * (i as f32 / n as f32);
                        let (sin_a, cos_a) = angle.sin_cos();
                        // Pure scene-space circle matching server `spawn_ring_missiles` and
                        // original `KSkill::CastCircle` (`g_DirCos` / `g_DirSin`).
                        let ray = Vec2::new(radius * cos_a, radius * sin_a);
                        let start = if stationary { origin + ray } else { origin };
                        let motion = if stationary {
                            MissileMotion::Stationary
                        } else {
                            MissileMotion::Straight
                        };
                        trajectories.push((start, origin + ray, 0.0, motion, None));
                    }
                }
            }
            // 6: Target Zone / Rain Multi-Drop (302 Bạo Vũ core, 362 Meteor, 105 Vũ Đả Lê Hoa, 108 Mục Dã Lưu Tinh, 375 Lôi Động 4 bolts)
            6 if count > 1 => {
                for i in 0..count {
                    let pos = if i == 0 {
                        to_scene
                    } else {
                        let angle = std::f32::consts::TAU * ((i - 1) as f32 / (count - 1) as f32)
                            + 0.4;
                        to_scene + rotate_iso(Vec2::new(50.0, 0.0), angle)
                    };
                    let start = if stationary { pos } else { from_scene };
                    let motion = if stationary {
                        MissileMotion::Stationary
                    } else {
                        MissileMotion::Straight
                    };
                    trajectories.push((start, pos, i as f32 * 0.08, motion, None));
                }
            }
            // 7: Ground Trap / Self or Target Ring (303..351 traps, 363 fire field, 329 lotus)
            7 if count > 1 => {
                for i in 0..count {
                    let angle = std::f32::consts::TAU * (i as f32 / count as f32);
                    let pos = to_scene + rotate_iso(Vec2::new(42.0, 0.0), angle);
                    let start = if stationary { pos } else { from_scene };
                    let motion = if stationary {
                        MissileMotion::Stationary
                    } else {
                        MissileMotion::Straight
                    };
                    trajectories.push((start, pos, 0.0, motion, None));
                }
            }
            // 12 or other multi-missile special forms
            _ if count > 1 => {
                let cone = 26.0_f32.to_radians();
                for i in 0..count {
                    let frac = i as f32 / (count - 1) as f32;
                    let angle = -cone * 0.5 + cone * frac;
                    let ray = rotate_iso(aim_unit * aim_dist.max(140.0), angle);
                    trajectories.push((
                        from_scene,
                        from_scene + ray,
                        i as f32 * 0.06,
                        MissileMotion::Straight,
                        None,
                    ));
                }
            }
            // Single projectile or stationary zone
            _ => {
                let start = if stationary { to_scene } else { from_scene };
                let motion = if stationary {
                    MissileMotion::Stationary
                } else {
                    MissileMotion::Straight
                };
                trajectories.push((start, to_scene, 0.0, motion, None));
            }
        }
    }

    let fly_sid = meta.effective_fly_skill(skill_level);
    let fly_skill_id = if fly_sid > 0 && fly_sid != skill_id && depth < 2 {
        fly_sid
    } else {
        0
    };
    let fly_interval = if meta.fly_event_time > 0 {
        (meta.fly_event_time as f32 / GAME_FPS).clamp(0.18, 0.52)
    } else {
        0.45
    };

    let (end_spr, end_info, end_snd) = if stationary || meta.missles_form == 3 {
        // For `missles_form == 3`, collision explosions (`AnimFile4`) are driven by server `mhit`
        // events; reaching end-of-range only plays `vanish_spr` (`AnimFile3`), matching
        // `KMissle.cpp` when `AutoExplode == 0`.
        if !def.vanish_spr.is_empty() {
            (def.vanish_spr.clone(), def.vanish_info, def.vanish_snd.clone())
        } else if stationary {
            (def.collide_spr.clone(), def.collide_info, def.collide_snd.clone())
        } else {
            (String::new(), AnimInfo::default(), String::new())
        }
    } else if !def.collide_spr.is_empty() {
        (def.collide_spr.clone(), def.collide_info, def.collide_snd.clone())
    } else {
        (def.vanish_spr.clone(), def.vanish_info, def.vanish_snd.clone())
    };

    let fpd = if def.fly_info.total_frames > 0 {
        (def.fly_info.total_frames / def.fly_info.dirs.max(1)).max(1)
    } else {
        8
    };
    let interval = def.fly_info.interval.max(1);

    for (idx, (s_pos, t_pos, delay, motion, dur_override)) in trajectories.into_iter().enumerate() {
        let dir_vec = {
            let d = t_pos - s_pos;
            if d.length_squared() > 1.0 {
                d
            } else {
                aim
            }
        };
        let is_stat = matches!(motion, MissileMotion::Stationary);
        let is_sky_drop = def.height >= 200 && (def.z_speed < 0 || is_stat);
        let duration = if let Some(d_ov) = dur_override {
            d_ov
        } else if is_stat {
            if fly_skill_id > 0 {
                (def.life_time.clamp(24, 48) as f32 / GAME_FPS).clamp(1.1, 2.2)
            } else if is_sky_drop {
                (def.life_time.max(8) as f32 / GAME_FPS).clamp(0.45, 0.95)
            } else if meta.missles_form == 7 && def.life_time >= 54 {
                (def.life_time as f32 / GAME_FPS).clamp(1.4, 3.2)
            } else {
                let ticks = (fpd as u32 * interval).max(def.life_time.max(0) as u32).max(4);
                (ticks as f32 / GAME_FPS).clamp(0.28, 1.6)
            }
        } else {
            let speed_per_sec = (def.speed.max(12) as f32) * GAME_FPS;
            let seg_dist = s_pos.distance(t_pos).max(1.0);
            let min_dur = if depth > 0 && def.life_time > 0 && def.life_time <= 6 {
                0.07
            } else if def.move_kind == 7 {
                0.34
            } else {
                0.14
            };
            (seg_dist / speed_per_sec).clamp(min_dur, 0.85)
        };
        // Only the primary missile emits chained fly/end sub-skills so multi-missile skills don't explode quadratically.
        let emit_fly = if idx == 0 { fly_skill_id } else { 0 };
        let emit_end = if idx == 0 { end_skill_id } else { 0 };
        // Child skills already staggered by a melee parent (`depth > 0`) should fire on their
        // parent's wave cadence rather than adding another `WaitTime` lag on every strike.
        let wait_delay = if depth == 0 && meta.wait_time > 0 {
            meta.wait_time as f32 / GAME_FPS
        } else {
            0.0
        };
        let init_h = def.height;
        commands.spawn((
            Sprite::default(),
            bevy::sprite::Anchor::TOP_LEFT,
            Transform::from_xyz(
                s_pos.x,
                -s_pos.y * 0.5 + (init_h as f32) * 0.866,
                crate::world::depth(s_pos.y * 0.5) + 0.05,
            ),
            Visibility::Hidden,
            SkillMissile {
                start_scene: s_pos,
                target_scene: t_pos,
                dir_vec,
                height: def.height,
                z_speed: def.z_speed,
                z_acc: def.z_acc,
                move_kind: def.move_kind,
                motion,
                delay: base_delay + wait_delay + delay,
                t: 0.0,
                duration,
                loop_play: def.loop_play
                    || (is_stat
                        && (fly_skill_id > 0 || (meta.missles_form == 7 && def.life_time >= 54))),
                interval,
                spr_path: def.fly_spr.clone(),
                end_spr: end_spr.clone(),
                end_info,
                end_snd: end_snd.clone(),
                fly_skill_id: emit_fly,
                fly_interval,
                fly_timer: 0.06,
                fly_emitted: 0,
                end_skill_id: emit_end,
                skill_level,
                depth,
            },
        ));
    }
}

pub fn tick_skill_missiles(
    mut commands: Commands,
    time: Res<Time>,
    files: Res<Files>,
    skills: Res<SkillCatalog>,
    missles: Res<MissleCatalog>,
    states: Res<StateGraphicCatalog>,
    stats: Res<PlayerStats>,
    audio: Res<Audio>,
    mut cache: ResMut<crate::AnimCache>,
    mut images: ResMut<Assets<Image>>,
    mut actions: ResMut<HudActions>,
    mut missiles: Query<(Entity, &mut Transform, &mut Sprite, &mut Visibility, &mut SkillMissile)>,
    mut bursts: Query<
        (Entity, &mut Transform, &mut Sprite, &mut Visibility, &mut ImpactBurst),
        Without<SkillMissile>,
    >,
) {
    for (skill_id, explicit_lv, from_scene, to_scene, initial_delay) in actions.pending_missiles.drain(..) {
        let lv = explicit_lv.unwrap_or_else(|| stats.skill_level(skill_id));
        spawn_skill_visuals(
            &mut commands,
            &files,
            &skills,
            &missles,
            &states,
            &audio,
            stats.sex,
            stats.attack_speed,
            skill_id,
            lv,
            from_scene,
            to_scene,
            initial_delay,
            0,
        );
    }

    for (skill_id, from_scene, to_scene) in actions.pending_cast_effects.drain(..) {
        if let Some(meta) = skills.0.get(&skill_id) {
            spawn_cast_effect(
                &mut commands, &files, &audio, stats.sex, skill_id, meta, from_scene, to_scene,
            );
        }
    }

    for (skill_id, target_scene) in actions.pending_hit_impacts.drain(..) {
        let Some(def) = missles.for_skill(&skills, skill_id) else {
            continue;
        };
        let (spr, info, snd) = if !def.collide_spr.is_empty() {
            (&def.collide_spr, def.collide_info, &def.collide_snd)
        } else {
            (&def.vanish_spr, def.vanish_info, &def.vanish_snd)
        };
        if !spr.is_empty() {
            spawn_impact_burst(&mut commands, &files, spr, info, target_scene, def.height);
            audio.play_skill_sfx(snd);
        }
    }

    let dt = time.delta_secs();
    let mut deferred_spawns: Vec<(u16, i32, Vec2, Vec2, u8)> = Vec::new();

    for (e, mut tf, mut sp, mut vis, mut m) in &mut missiles {
        if m.delay > 0.0 {
            m.delay -= dt;
            *vis = Visibility::Hidden;
            continue;
        }
        m.t += dt;
        let u = (m.t / m.duration).clamp(0.0, 1.0);
        let (scene_pos, face_dir) = match m.motion {
            MissileMotion::Stationary => (m.target_scene, m.dir_vec),
            MissileMotion::Straight => (m.start_scene.lerp(m.target_scene, u), m.dir_vec),
            MissileMotion::CubicBezier { c1, c2 } => {
                let (pos, tan) = eval_cubic_bezier(m.start_scene, c1, c2, m.target_scene, u);
                let dir = if tan.length_squared() > 0.01 { tan } else { m.dir_vec };
                (pos, dir)
            }
            MissileMotion::Orbit { center, radius, start_angle, sweep } => {
                let ang = start_angle + u * sweep;
                let pos = center + rotate_iso(Vec2::new(radius, 0.0), ang);
                let tan_sign = if sweep >= 0.0 { 1.0 } else { -1.0 };
                let tan = rotate_iso(Vec2::new(0.0, tan_sign), ang);
                (pos, tan)
            }
        };

        let is_sky_drop =
            m.height >= 200 && (m.z_speed < 0 || matches!(m.motion, MissileMotion::Stationary));
        let cur_height = if m.move_kind == 7 {
            // Parabolic lob (e.g. 45 Phích Lịch Đơn, M9 Zacc=40960 in VLOFFLINE)
            let boost = if m.z_acc > 10_000 { 1.15 } else { 1.0 };
            let arc = ((m.z_speed.abs() as f32 / 140.0) * boost).clamp(52.0, 108.0);
            m.height + (arc * 4.0 * u * (1.0 - u)).round() as i32
        } else if is_sky_drop {
            // Sky-drop falling meteor / ice rain (105 Vũ Đả Lê Hoa, 108 Mục Dã Lưu Tinh, 362 Thiên Ngoại Lưu Tinh)
            ((m.height as f32) * (1.0 - u) + 10.0 * u).round() as i32
        } else {
            m.height
        };

        if m.fly_skill_id > 0 && m.depth < 2 && m.fly_emitted < 3 {
            m.fly_timer -= dt;
            if m.fly_timer <= 0.0 {
                m.fly_emitted += 1;
                m.fly_timer = m.fly_interval;
                deferred_spawns.push((m.fly_skill_id, m.skill_level, scene_pos, m.target_scene, m.depth + 1));
            }
        }

        if let Some(spr) = files.spr(&m.spr_path) {
            let dirs = (spr.directions as usize).max(1);
            let fpd = (spr.frames.len() / dirs).max(1);
            let dir = dir_from_screen(face_dir.x, face_dir.y * 0.5, dirs);
            let frame_in_dir = if m.loop_play {
                ((m.t * GAME_FPS / m.interval.max(1) as f32) as usize) % fpd
            } else {
                ((u * fpd as f32) as usize).min(fpd - 1)
            };
            let frame_idx = dir * fpd + frame_in_dir;
            position_spr_effect(
                &files,
                &mut cache,
                &mut images,
                &m.spr_path,
                frame_idx,
                scene_pos,
                cur_height,
                0.05,
                &mut tf,
                &mut sp,
                &mut vis,
            );
            sp.color = Color::WHITE;
        }

        if u >= 1.0 {
            let end_spr = m.end_spr.clone();
            let end_info = m.end_info;
            let end_snd = m.end_snd.clone();
            let tp = m.target_scene;
            let end_h = if is_sky_drop { 10 } else { m.height };
            let end_sid = m.end_skill_id;
            let end_lv = m.skill_level;
            let next_depth = m.depth + 1;
            commands.entity(e).despawn();
            if !end_spr.is_empty() {
                spawn_impact_burst(&mut commands, &files, &end_spr, end_info, tp, end_h);
                audio.play_skill_sfx(&end_snd);
            }
            if end_sid > 0 && next_depth <= 2 {
                deferred_spawns.push((end_sid, end_lv, tp, tp, next_depth));
            }
        }
    }

    for (sid, slv, from_s, to_s, d) in deferred_spawns {
        spawn_skill_visuals(
            &mut commands,
            &files,
            &skills,
            &missles,
            &states,
            &audio,
            stats.sex,
            stats.attack_speed,
            sid,
            slv,
            from_s,
            to_s,
            0.0,
            d,
        );
    }

    for (e, mut tf, mut sp, mut vis, mut b) in &mut bursts {
        if b.delay > 0.0 {
            b.delay -= dt;
            if b.delay <= 0.0 && !b.snd_path.is_empty() {
                audio.play_skill_sfx(&b.snd_path);
            }
            *vis = Visibility::Hidden;
            continue;
        }
        b.t += dt;
        let u = (b.t / b.duration).clamp(0.0, 1.0);
        if let Some(spr) = files.spr(&b.spr_path) {
            let dirs = (spr.directions as usize).max(1);
            let fpd = (spr.frames.len() / dirs).max(1);
            let frame_idx = ((u * fpd as f32) as usize).min(fpd - 1);
            position_spr_effect(
                &files,
                &mut cache,
                &mut images,
                &b.spr_path,
                frame_idx,
                b.scene_pos,
                b.height,
                0.06,
                &mut tf,
                &mut sp,
                &mut vis,
            );
            sp.color = Color::srgba(1.0, 1.0, 1.0, (1.0 - u * 0.2).clamp(0.0, 1.0));
        }
        if u >= 1.0 {
            commands.entity(e).despawn();
        }
    }
}

/// Render persistent VLTK 1 buff & aura overlays (`StateSpecialId` from `trang_thai_do_hinh_doi_chieu_bieu.txt`)
/// following the player (Foot auras like Lưu Thủy / Mộng Điệp / La Hán Trận / Thất Tinh Trận / Vô Hình Cổ,
/// Body shields like Kim Chung Tráo / Hộ Thể Hàn Băng / Túy Điệp Cuồng Vũ,
/// Head buffs like Tọa Vọng Vô Ngã / Tĩnh Tâm Quyết / Thiên Ma Giải Thể).
#[allow(clippy::too_many_arguments)]
pub fn tick_player_buff_effects(
    mut commands: Commands,
    time: Res<Time>,
    files: Res<Files>,
    skills: Res<SkillCatalog>,
    states: Res<StateGraphicCatalog>,
    stats: Res<PlayerStats>,
    mut cache: ResMut<crate::AnimCache>,
    mut images: ResMut<Assets<Image>>,
    mut actions: ResMut<HudActions>,
    player_q: Query<Ref<crate::Player>>,
    mut last_right_aura: Local<Option<u16>>,
    mut last_faction: Local<String>,
    mut effects: Query<(Entity, &mut Transform, &mut Sprite, &mut Visibility, &mut PlayerBuffEffect)>,
) {
    let Ok(player) = player_q.single() else {
        return;
    };
    // New player entity (game entered again after "Thoát game"): re-apply the aura.
    if player.is_added() {
        *last_right_aura = None;
        *last_faction = stats.faction.clone();
    }

    let mut despawned: Vec<Entity> = Vec::new();
    // Despawn all local buff/aura/state sprites immediately when switching faction or resetting to white.
    if *last_faction != stats.faction {
        *last_faction = stats.faction.clone();
        *last_right_aura = None;
        actions.pending_buffs.clear();
        for (e, _, _, _, _) in &effects {
            despawned.push(e);
            commands.entity(e).despawn();
        }
    }

    // Authentic VLTK 1 behavior: selecting an Aura skill (`IsAura == 1`) onto the Right-Click slot
    // immediately activates its foot aura under the character, and switching away turns it off!
    let active_right_aura = stats.right_skill.filter(|sid| {
        skills
            .0
            .get(sid)
            .is_some_and(|m| m.is_aura && m.state_special_id > 0)
            && stats.skills.iter().any(|s| s.id == *sid && s.level >= 1)
    });
    if active_right_aura != *last_right_aura {
        *last_right_aura = active_right_aura;
        for (e, _, _, _, existing) in &effects {
            if existing.is_aura && !despawned.contains(&e) {
                despawned.push(e);
                commands.entity(e).despawn();
            }
        }
        if let Some(aid) = active_right_aura {
            actions.pending_buffs.push(aid);
        }
    }

    for sid in actions.pending_buffs.drain(..) {
        let Some(meta) = skills.0.get(&sid) else {
            continue;
        };
        if meta.state_special_id == 0 {
            continue;
        }
        let Some(st) = states.0.get(&meta.state_special_id) else {
            continue;
        };
        if files.spr(&st.spr_path).is_none() {
            continue;
        }
        for (e, _, _, _, existing) in &effects {
            if ((meta.is_aura && existing.is_aura) || existing.skill_id == sid)
                && !despawned.contains(&e)
            {
                despawned.push(e);
                commands.entity(e).despawn();
            }
        }
        let duration = if meta.is_aura { 180.0 } else { 35.0 };
        commands.spawn((
            Sprite::default(),
            bevy::sprite::Anchor::TOP_LEFT,
            Transform::from_xyz(player.pos.x, -player.pos.y * 0.5, crate::world::depth(player.pos.y * 0.5)),
            Visibility::Hidden,
            PlayerBuffEffect {
                skill_id: sid,
                is_aura: meta.is_aura,
                is_skill_state: false,
                layer: st.layer,
                spr_path: st.spr_path.clone(),
                t: 0.0,
                duration,
                fps: st.fps,
            },
        ));
    }

    // Sync persistent server-driven `AddSkillState` visuals (e.g. skill 441 Thiên Sơn Bảo Lộ -> StateSpecialId 67 `lucky.spr`).
    for active in &stats.skill_states {
        if active.remaining_secs <= 0.0 {
            continue;
        }
        let already = effects
            .iter()
            .any(|(_, _, _, _, b)| b.is_skill_state && b.skill_id == active.skill_id);
        if already {
            continue;
        }
        let Some(meta) = skills.0.get(&active.skill_id) else {
            continue;
        };
        if meta.state_special_id == 0 {
            continue;
        }
        let Some(st) = states.0.get(&meta.state_special_id) else {
            continue;
        };
        if files.spr(&st.spr_path).is_none() {
            continue;
        }
        commands.spawn((
            Sprite::default(),
            bevy::sprite::Anchor::TOP_LEFT,
            Transform::from_xyz(player.pos.x, -player.pos.y * 0.5, crate::world::depth(player.pos.y * 0.5)),
            Visibility::Hidden,
            PlayerBuffEffect {
                skill_id: active.skill_id,
                is_aura: false,
                is_skill_state: true,
                layer: st.layer,
                spr_path: st.spr_path.clone(),
                t: 0.0,
                duration: active.remaining_secs.max(1.0),
                fps: st.fps,
            },
        ));
    }

    let dt = time.delta_secs();
    let riding = stats.horse;
    let dead = stats.hp <= 0;
    for (e, mut tf, mut sp, mut vis, mut b) in &mut effects {
        if despawned.contains(&e) {
            continue;
        }
        b.t += dt;
        if b.is_skill_state {
            if let Some(st) = stats.skill_states.iter().find(|s| s.skill_id == b.skill_id && s.remaining_secs > 0.0) {
                b.duration = b.t + st.remaining_secs;
            } else {
                commands.entity(e).despawn();
                continue;
            }
        } else if b.is_aura {
            if active_right_aura != Some(b.skill_id) {
                commands.entity(e).despawn();
                continue;
            }
            b.duration = b.t + 10.0;
        }
        if dead || b.t >= b.duration {
            commands.entity(e).despawn();
            continue;
        }
        if let Some(spr) = files.spr(&b.spr_path) {
            let dirs = (spr.directions as usize).max(1);
            let fpd = (spr.frames.len() / dirs).max(1);
            let frame_idx = ((b.t * b.fps) as usize) % fpd;
            let (h, z_bias) = match b.layer {
                StateLayer::Foot => (0, -0.015),
                StateLayer::Body => (if riding { 34 } else { 22 }, 0.04),
                StateLayer::Head => (if riding { 74 } else { 58 }, 0.06),
            };
            position_spr_effect(
                &files,
                &mut cache,
                &mut images,
                &b.spr_path,
                frame_idx,
                player.pos,
                h,
                z_bias,
                &mut tf,
                &mut sp,
                &mut vis,
            );
            sp.color = Color::WHITE;
        }
    }
}

#[derive(Component)]
pub struct NpcCurseEffect {
    pub npc_id: u32,
    pub state_id: u16,
    pub layer: StateLayer,
    pub spr_path: String,
    pub t: f32,
    pub fps: f32,
}

/// Render persistent server-driven curse/debuff overlays (`StateSpecialId` from `trang_thai_do_hinh_doi_chieu_bieu.txt`)
/// following each cursed NPC for the full curse duration (e.g. Vạn Độc Thực Tâm 45s-120s, Xuyên Tâm Độc Thích).
#[allow(clippy::too_many_arguments)]
pub fn tick_npc_curse_effects(
    mut commands: Commands,
    time: Res<Time>,
    files: Res<Files>,
    states: Res<StateGraphicCatalog>,
    mut cache: ResMut<crate::AnimCache>,
    mut images: ResMut<Assets<Image>>,
    npcs_q: Query<&crate::NpcMark>,
    remote: Res<crate::RemotePlayers>,
    mut effects: Query<(Entity, &mut Transform, &mut Sprite, &mut Visibility, &mut NpcCurseEffect)>,
) {
    let mut alive_npcs: HashMap<u32, (Vec2, &[u16])> = HashMap::new();
    for npc in &npcs_q {
        if npc.action != crate::npcres::NpcAction::Dead && !npc.curse_state_ids.is_empty() {
            alive_npcs.insert(npc.id, (npc.render_pos, npc.curse_state_ids.as_slice()));
        }
    }
    for (&rid, ids) in &remote.curses {
        if !remote.dead.contains(&rid) && !ids.is_empty() {
            if let Some(&pos) = remote.render_positions.get(&rid).or_else(|| remote.positions.get(&rid)) {
                alive_npcs.insert(rid, (pos, ids.as_slice()));
            }
        }
    }

    let dt = time.delta_secs();
    let mut active_pairs: std::collections::HashSet<(u32, u16)> = std::collections::HashSet::new();
    for (e, mut tf, mut sp, mut vis, mut c) in &mut effects {
        let Some(&(pos, ids)) = alive_npcs.get(&c.npc_id) else {
            commands.entity(e).despawn();
            continue;
        };
        if !ids.contains(&c.state_id) {
            commands.entity(e).despawn();
            continue;
        }
        active_pairs.insert((c.npc_id, c.state_id));
        c.t += dt;
        if let Some(spr) = files.spr(&c.spr_path) {
            let dirs = (spr.directions as usize).max(1);
            let fpd = (spr.frames.len() / dirs).max(1);
            let frame_idx = ((c.t * c.fps) as usize) % fpd;
            let (h, z_bias) = match c.layer {
                StateLayer::Foot => (0, -0.015),
                StateLayer::Body => (22, 0.04),
                StateLayer::Head => (60, 0.06),
            };
            position_spr_effect(
                &files,
                &mut cache,
                &mut images,
                &c.spr_path,
                frame_idx,
                pos,
                h,
                z_bias,
                &mut tf,
                &mut sp,
                &mut vis,
            );
            sp.color = Color::WHITE;
        }
    }

    for (&npc_id, &(pos, ids)) in &alive_npcs {
        for &state_id in ids {
            if active_pairs.contains(&(npc_id, state_id)) {
                continue;
            }
            let Some(st) = states.0.get(&state_id) else {
                continue;
            };
            if files.spr(&st.spr_path).is_none() {
                continue;
            }
            commands.spawn((
                Sprite::default(),
                bevy::sprite::Anchor::TOP_LEFT,
                Transform::from_xyz(pos.x, -pos.y * 0.5, crate::world::depth(pos.y * 0.5)),
                Visibility::Hidden,
                NpcCurseEffect {
                    npc_id,
                    state_id,
                    layer: st.layer,
                    spr_path: st.spr_path.clone(),
                    t: 0.0,
                    fps: st.fps,
                },
            ));
        }
    }
}

#[allow(dead_code)]
pub fn _keep_hud_action_import(_: HudBtnAction) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn emei_child_origins_keep_caster_and_target_distinct() {
        let caster = Vec2::new(32.0, 64.0);
        let target = Vec2::new(400.0, 320.0);
        let (origin, end) = start_skill_points(6, 331, caster, target);
        assert_eq!(end, target);
        for i in 0..3 {
            let angle = std::f32::consts::TAU * i as f32 / 3.0;
            let offset = frost_petal_start(origin, angle) - caster;
            let radius = Vec2::new(offset.x, offset.y * 0.5).length();
            assert!((radius - 34.0).abs() < 0.001);
        }
        assert_eq!(start_skill_points(0, 329, caster, target), (caster, caster));
        assert_eq!(start_skill_points(6, 243, caster, target), (target, target));
    }

    #[test]
    fn dir_from_screen_maps_1_8_16_directions() {
        assert_eq!(dir_from_screen(1.0, -1.0, 1), 0);
        assert_eq!(dir_from_screen(0.0, 1.0, 8), 0);   // S
        assert_eq!(dir_from_screen(-1.0, 1.0, 8), 1);  // SW
        assert_eq!(dir_from_screen(-1.0, 0.0, 8), 2);  // W
        assert_eq!(dir_from_screen(-1.0, -1.0, 8), 3); // NW
        assert_eq!(dir_from_screen(0.0, -1.0, 8), 4);  // N
        assert_eq!(dir_from_screen(1.0, -1.0, 8), 5);  // NE
        assert_eq!(dir_from_screen(1.0, 0.0, 8), 6);   // E
        assert_eq!(dir_from_screen(1.0, 1.0, 8), 7);   // SE

        assert_eq!(dir_from_screen(0.0, 1.0, 16), 0);   // S
        assert_eq!(dir_from_screen(-1.0, 0.0, 16), 4);  // W
        assert_eq!(dir_from_screen(0.0, -1.0, 16), 8);  // N
        assert_eq!(dir_from_screen(1.0, 0.0, 16), 12);  // E
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn loads_skills_and_missles_from_client_tree() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        if !root.is_dir() {
            return;
        }
        let files = Files::scan(&root);
        let skills = SkillCatalog::load(&files);
        let missles = MissleCatalog::load(&files);

        // 53 (Đoản binh vật lý / đánh thường cận chiến) -> M63, không có fly_spr, hit ra dao_kiem_bao_tac.spr
        let m53 = missles.for_skill(&skills, 53).expect("skill 53 missle");
        assert_eq!(m53.id, 63);
        assert!(m53.fly_spr.is_empty());
        assert!(m53.collide_spr.ends_with("dao_kiem_bao_tac.spr"), "got {}", m53.collide_spr);
        assert!(files.spr(&m53.collide_spr).is_some(), "missing {}", m53.collide_spr);
        assert!(skills.0[&53].cast_snd(0).is_empty(), "0 in ManCastSnd should clean to empty");

        // 2 (Đánh xa cơ bản) -> M65, vien_trinh_cong_kich.spr (16 hướng)
        let m2 = missles.for_skill(&skills, 2).expect("skill 2 missle");
        assert_eq!(m2.id, 65);
        assert!(m2.fly_spr.ends_with("vien_trinh_cong_kich.spr"));
        assert_eq!(m2.fly_info.dirs, 16);
        assert!(files.spr(&m2.fly_spr).is_some());

        // 63 (Độc Sa Chưởng) -> M30, VLOFFLINE 16-dir flying poison orb huyen_minh_hap_tinh.spr + hit burst bz_du1_bao_tac.spr
        let m63 = missles.for_skill(&skills, 63).expect("skill 63 missle");
        assert_eq!(m63.id, 30);
        assert!(m63.fly_spr.ends_with("huyen_minh_hap_tinh.spr"), "got {}", m63.fly_spr);
        assert!(files.spr(&m63.fly_spr).is_some());
        assert!(m63.collide_spr.ends_with("bz_du1_bao_tac.spr"));
        assert!(files.spr(&m63.collide_spr).is_some());

        // 65 (Huyết Đao Độc Sát) -> M31, wdu_02_dai_thu_an.spr + bz_du1_bao_tac.spr
        let m65 = missles.for_skill(&skills, 65).expect("skill 65 missle");
        assert_eq!(m65.id, 31);
        assert!(m65.fly_spr.ends_with("wdu_02_dai_thu_an.spr"));
        assert!(m65.collide_spr.ends_with("bz_du1_bao_tac.spr"));
        assert!(files.spr(&m65.fly_spr).is_some());
        assert!(files.spr(&m65.collide_spr).is_some());

        // 68 (U Minh Khô Lâu) -> M32, wdu_03_kho_lau_tac_dan.spr (16 hướng) + bz_du2_bao_tac.spr
        let m68 = missles.for_skill(&skills, 68).expect("skill 68 missle");
        assert_eq!(m68.id, 32);
        assert!(m68.fly_spr.ends_with("wdu_03_kho_lau_tac_dan.spr"));
        assert_eq!(m68.fly_info.dirs, 16);
        assert!(m68.collide_spr.ends_with("bz_du2_bao_tac.spr"));
        assert!(files.spr(&m68.fly_spr).is_some());
        assert!(files.spr(&m68.collide_spr).is_some());

        // 71 (Thiên Cương Địa Sát) -> M33, MoveKind=0 (tại chỗ), wdu_04_cuu_am_bach_cot_trao.spr + vanish wdu_04_cuu_am_bach_cot_trao_tieu_vong.spr
        let m71 = missles.for_skill(&skills, 71).expect("skill 71 missle");
        assert_eq!(m71.id, 33);
        assert_eq!(m71.move_kind, 0);
        assert!(m71.fly_spr.ends_with("wdu_04_cuu_am_bach_cot_trao.spr"));
        assert!(m71.vanish_spr.ends_with("wdu_04_cuu_am_bach_cot_trao_tieu_vong.spr"));
        assert!(files.spr(&m71.fly_spr).is_some());
        assert!(files.spr(&m71.vanish_spr).is_some());

        // 45, 80, 128, 135, 153
        let expected = [
            (45u16, "tm_03_tich_lich_dan.spr"),
            (80u16, "mag_em_01_phieu_tuyet_xuyen_van.spr"),
            (128u16, "mag_gb_05_khang_long_huu_hoi.spr"),
            (135u16, "mag_tr_01_tan_duong_nhu_tuyet.spr"),
            (153u16, "wd_01_no_loi_chi.spr"),
        ];
        for (sid, spr_tail) in expected {
            let m = missles.for_skill(&skills, sid).unwrap_or_else(|| panic!("missing missle for {sid}"));
            assert!(
                m.fly_spr.ends_with(spr_tail),
                "skill {sid}: expected *{spr_tail}, got {}",
                m.fly_spr
            );
            assert!(files.spr(&m.fly_spr).is_some(), "missing SPR {}", m.fly_spr);
        }
    }

    #[test]
    fn physical_world_map_layout_is_valid_and_non_overlapping() {
        for (wid, expected_name) in [
            (174, "Long Tuyền Thôn"),
            (179, "La Tiêu Sơn"),
            (193, "Vũ Di Sơn"),
            (195, "Nhạn Đãng Sơn"),
        ] {
            assert!(
                WORLD_MAP_NODES
                    .iter()
                    .any(|n| n.world_id == wid && n.name == expected_name),
                "{expected_name} ({wid}) missing from WORLD_MAP_NODES"
            );
        }
        let mut seen_ids = std::collections::HashSet::new();
        for n in WORLD_MAP_NODES {
            assert!(seen_ids.insert(n.world_id), "duplicate world_id {}", n.world_id);
        }
        use crate::world_map_ui::{resolve_world_map_layout, WORLD_MAP_CANVAS_H, WORLD_MAP_CANVAS_W};
        let placed = resolve_world_map_layout(WORLD_MAP_NODES);
        for b in &placed {
            assert!(
                b.cx - b.w * 0.5 >= 0.0
                    && b.cx + b.w * 0.5 <= WORLD_MAP_CANVAS_W
                    && b.cy - b.h * 0.5 >= 0.0
                    && b.cy + b.h * 0.5 <= WORLD_MAP_CANVAS_H,
                "box {} out of canvas bounds",
                b.node.name
            );
        }
        for i in 0..placed.len() {
            for j in (i + 1)..placed.len() {
                let a = &placed[i];
                let b = &placed[j];
                let ox = (a.w + b.w) * 0.5 - (a.cx - b.cx).abs();
                let oy = (a.h + b.h) * 0.5 - (a.cy - b.cy).abs();
                assert!(
                    !(ox > 0.0 && oy > 0.0),
                    "overlap between {} and {} (ox={ox:.1}, oy={oy:.1})",
                    a.node.name,
                    b.node.name
                );
            }
        }
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn authentic_skill_formations_chains_and_weapon_limits_match_vltk1() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        if !root.is_dir() {
            return;
        }
        let files = Files::scan(&root);
        let skills = SkillCatalog::load(&files);
        let missles = MissleCatalog::load(&files);

        // Authentic weapon requirements (EqtLimit)
        assert_eq!(skills.0[&302].eqt_limit, 102, "Bạo Vũ Lê Hoa requires Nỏ (102)");
        assert_eq!(skills.0[&342].eqt_limit, 100, "Cửu Cung Phi Tinh requires Phi Tiêu (100)");
        assert_eq!(skills.0[&339].eqt_limit, 101, "Nhiếp Hồn Nguyệt Ảnh requires Phi Đao (101)");
        assert_eq!(skills.0[&249].eqt_limit, 101, "Tiểu Lý Phi Đao requires Phi Đao (101)");
        assert_eq!(skills.0[&318].eqt_limit, -1, "Đạt Ma Độ Giang requires Tay không (-1)");
        assert_eq!(skills.0[&45].eqt_limit, -2, "Phích Lịch Đơn accepts any weapon (-2)");
        assert!(skills.0[&302].check_weapon(102).is_ok());
        assert!(skills.0[&302].check_weapon(101).is_err());

        // Multi-stage skill chains & multi-missile formations (SHXT 2006 90x skills)
        assert_eq!(skills.0[&302].fly_skill_id, 301);
        assert_eq!(skills.0[&301].missles_form, 3);
        assert_eq!(skills.0[&301].child_skill_num, 8);
        assert_eq!(skills.0[&342].missles_form, 2);
        assert_eq!(skills.0[&342].child_skill_num, 5);
        assert_eq!(skills.0[&357].missles_form, 0);
        assert_eq!(skills.0[&357].child_skill_num, 3);
        assert_eq!(skills.0[&362].vanished_skill_id, 363);
        assert_eq!(skills.0[&148].start_skill_id, 192);
        assert_eq!(skills.0[&192].missles_form, 3);
        assert_eq!(skills.0[&192].child_skill_num, 8);
        assert_eq!(skills.0[&138].missles_form, 0);
        assert_eq!(skills.0[&138].child_skill_num, 10);
        assert_eq!(skills.0[&141].missles_form, 3);
        assert_eq!(skills.0[&141].child_skill_num, 16);

        // Parabolic arc & sky-drop vertical physics + sub-missile SPR presence
        let m45 = missles.for_skill(&skills, 45).expect("M35");
        assert_eq!(m45.move_kind, 7);
        assert!(m45.z_speed > 0);
        let m362 = missles.for_skill(&skills, 362).expect("M171");
        assert!(m362.height >= 300 && m362.z_speed < 0);

        for sid in [138u16, 141, 192, 301, 302, 329, 342, 357, 362, 363, 371] {
            let m = missles.for_skill(&skills, sid).unwrap_or_else(|| panic!("missing missle for {sid}"));
            assert!(
                files.spr(&m.fly_spr).is_some(),
                "missing fly SPR for skill {sid}: {}",
                m.fly_spr
            );
        }

        // Melee SkillStyle == 1 sub-skill indirection for Thiếu Lâm & Thiên Vương 90x
        for (sid, expect_mid) in [
            (318u16, 134u16),
            (322, 138),
            (323, 139),
            (324, 140),
            (325, 141),
        ] {
            let m = missles
                .for_skill(&skills, sid)
                .unwrap_or_else(|| panic!("missing melee sub-missle for skill {sid}"));
            assert_eq!(m.id, expect_mid, "skill {sid} should resolve to M{expect_mid}");
            let any_spr = (!m.fly_spr.is_empty() && files.spr(&m.fly_spr).is_some())
                || (!m.collide_spr.is_empty() && files.spr(&m.collide_spr).is_some());
            assert!(any_spr, "skill {sid} (M{expect_mid}) has no loadable fly/collide SPR");
        }

        // Converging Bézier curve math: Phong Sương Toái Ảnh petal loop & Cửu Cung Phi Tinh fan
        let target = Vec2::new(500.0, 500.0);
        let c1 = target + rotate_iso(Vec2::new(165.0, 0.0), 0.2);
        let c2 = target + rotate_iso(Vec2::new(165.0, 0.0), 1.3);
        let (p_start, _) = eval_cubic_bezier(target, c1, c2, target, 0.0);
        let (p_mid, _) = eval_cubic_bezier(target, c1, c2, target, 0.5);
        let (p_end, _) = eval_cubic_bezier(target, c1, c2, target, 1.0);
        assert!(p_start.distance(target) < 0.01);
        assert!(p_mid.distance(target) > 80.0, "petal should arc outward before converging");
        assert!(p_end.distance(target) < 0.01, "petal must converge back onto target");

        // Authentic 10x-120x converging trajectories
        assert_eq!(skills.0[&380].start_skill_id, 331, "Phong Sương Toái Ảnh -> 331");
        assert_eq!(skills.0[&331].missles_form, 3);
        assert_eq!(skills.0[&331].child_skill_num, 4);
        assert_eq!(missles.for_skill(&skills, 331).expect("M144").move_kind, 5);
        assert_eq!(skills.0[&82].start_skill_id, 243, "Tứ Tượng Đồng Quy -> 243");
        assert_eq!(skills.0[&243].child_skill_num, 4);
        assert_eq!(missles.for_skill(&skills, 342).expect("M152").move_kind, 100);
        assert_eq!(missles.for_skill(&skills, 341).expect("M151").move_kind, 100);
        assert_eq!(missles.for_skill(&skills, 58).expect("M67").move_kind, 5);
        assert_eq!(missles.for_skill(&skills, 357).expect("M166").move_kind, 5);
        assert_eq!(missles.for_skill(&skills, 359).expect("M168").move_kind, 5);

        // CollideEvent chains (Nhiếp Hồn Nguyệt Ảnh 339 -> 340 golden falling blade, traps, Thiên La, Huyền Âm, Lôi Động)
        for (sid, expect_colide, expect_mid) in [
            (339u16, 340u16, 150u16),
            (58, 227, 36),
            (303, 304, 128),
            (343, 344, 154),
            (345, 346, 156),
            (347, 348, 158),
            (349, 350, 160),
            (351, 352, 162),
            (355, 383, 204),
            (375, 387, 193),
        ] {
            assert_eq!(
                skills.0[&sid].colide_skill_id, expect_colide,
                "skill {sid} should chain CollideSkillId={expect_colide}"
            );
            let m = missles
                .for_skill(&skills, expect_colide)
                .unwrap_or_else(|| panic!("missing missle for collide skill {expect_colide}"));
            assert_eq!(m.id, expect_mid);
            assert!(
                files.spr(&m.fly_spr).is_some(),
                "missing collide sub-skill SPR for {expect_colide}: {}",
                m.fly_spr
            );
        }

        // Support / Buff / Aura StateGraphicCatalog (trang_thai_do_hinh_doi_chieu_bieu.txt) across all 10 sects
        let states = StateGraphicCatalog::load(&files);
        assert!(states.0.len() >= 60, "expected full StateGraphicCatalog, got {}", states.0.len());
        for (sid, expect_state_id) in [
            (16u16, 45u16),  // La Hán Trận (Thiếu Lâm)
            (15, 52),        // Bất Động Minh Vương (Thiếu Lâm)
            (273, 53),       // Như Lai Thiên Diệp (Thiếu Lâm)
            (33, 46),        // Tĩnh Tâm Quyết (Thiên Vương)
            (42, 49),        // Kim Chung Tráo (Thiên Vương)
            (69, 6),         // Vô Hình Cổ (Ngũ Độc)
            (86, 39),        // Lưu Thủy (Nga Mi)
            (89, 40),        // Mộng Điệp (Nga Mi)
            (92, 41),        // Phật Tâm Từ Hữu (Nga Mi)
            (282, 55),       // Thanh Âm Phạn Xướng (Nga Mi)
            (332, 56),       // Phổ Độ Chúng Sinh (Nga Mi)
            (100, 31),       // Hộ Thể Hàn Băng (Thúy Yên)
            (109, 33),       // Tuyết Ảnh (Thúy Yên)
            (277, 57),       // Hoạt Bất Lưu Thủ (Cái Bang)
            (130, 43),       // Túy Điệp Cuồng Vũ (Cái Bang)
            (150, 30),       // Thiên Ma Giải Thể (Thiên Nhẫn)
            (157, 19),       // Tọa Vọng Vô Ngã (Võ Đang)
            (159, 20),       // Thất Tinh Trận (Võ Đang)
            (178, 16),       // Nhất Khí Tam Thanh (Côn Lôn)
        ] {
            let meta = skills.0.get(&sid).unwrap_or_else(|| panic!("missing support skill {sid}"));
            assert_eq!(meta.state_special_id, expect_state_id, "skill {sid} StateSpecialId");
            let st = states
                .0
                .get(&expect_state_id)
                .unwrap_or_else(|| panic!("missing StateGraphic {expect_state_id} for skill {sid}"));
            assert!(
                files.spr(&st.spr_path).is_some(),
                "missing buff/aura SPR for skill {sid} (state {expect_state_id}): {}",
                st.spr_path
            );
        }
        // PreCastSpr instant support skills (Sư Tử Hống 20)
        for sid in [20u16] {
            let pc = &skills.0[&sid].pre_cast_spr;
            assert!(!pc.is_empty() && files.spr(pc).is_some(), "missing PreCastSpr for {sid}: {pc}");
        }

        // Authentic VLTK 1 HorseLimit rules
        for no_horse_sid in [210u16, 339, 342, 357, 380, 328, 336, 362, 365, 375] {
            assert_eq!(skills.0[&no_horse_sid].horse_limit, 1, "skill {no_horse_sid} requires dismounted");
            assert!(skills.0[&no_horse_sid].check_horse(true).is_err());
            assert!(skills.0[&no_horse_sid].check_horse(false).is_ok());
        }
        for horse_ok_sid in [302u16, 58, 321, 322, 40, 355, 361] {
            assert_eq!(skills.0[&horse_ok_sid].horse_limit, 0, "skill {horse_ok_sid} works on horseback");
            assert!(skills.0[&horse_ok_sid].check_horse(true).is_ok());
        }

        // Authentic VLOFFLINE 9x hidden Lua collide chains + extracted SPR verification
        for (sid, lv, expect_sub, expect_mid) in [
            (336u16, 20, 382u16, 188u16), // Băng Tung Vô Ảnh -> Băng Tâm Tuyết Liên (bang_tam_tuyet_lien_bao_tac.spr)
            (357, 20, 389, 195),          // Phi Long Tại Thiên -> Long Chiến Vu Dã
            (368, 20, 162, 27),           // Nhân Kiếm Hợp Nhất -> Huyền Nhất Vô Tượng
            (372, 20, 373, 179),          // Ngạo Tuyết Tiêu Phong -> Khiếu Phong Tam Liên Kích (ngao_tuyet_tieu_phong.spr)
            (375, 20, 387, 193),          // Lôi Động Cửu Thiên -> 387
        ] {
            let sub = skills.0[&sid].effective_collide_skill(lv);
            assert_eq!(sub, expect_sub, "skill {sid} Lv.{lv} collide sub-skill");
            let m = missles.for_skill(&skills, sub).unwrap_or_else(|| panic!("missing missle for sub {sub}"));
            assert_eq!(m.id, expect_mid);
            let spr = if !m.fly_spr.is_empty() { &m.fly_spr } else { &m.collide_spr };
            assert!(files.spr(spr).is_some(), "missing SPR for VLOFFLINE sub-skill {sub}: {spr}");
        }

        // SHXT 2006 Melee_ManyAttack multi-hit combos & DoRunAttack & TimePerCast cooldowns & level scaling
        assert!(skills.0[&40].is_melee_run_attack(), "Đoạn Hồn Thích (40) is DoRunAttack (MisslesForm=11)");
        assert!(!skills.0[&323].is_melee_run_attack());
        assert!(skills.0[&323].is_melee_many_attack() && skills.0[&323].child_skill_num == 5);
        // `KNpc::DoManyAttack` (`0x0809bb10`): total cycle matches `sum(max(GetMissleGenerateTime(step), 1)) / 18.0`,
        // bypassing `m_AttackFrame` (18) so `325` Chùy 90 (4 ticks), `322` Đao 90 (5 ticks), `324` Thừa Long (5 ticks),
        // and `323` Thương 90 (5*3=15 ticks) strike continuously without an artificial 1s lockout.
        let step_323 = skills.0[&323].melee_combo_step_secs(0);
        assert!((step_323 - 3.0 / 18.0).abs() < 0.005, "step_323={step_323}");
        assert!((skills.0[&323].melee_many_attack_total_secs() - 15.0 / 18.0).abs() < 0.005);
        assert!(skills.0[&325].is_melee_do_many_attack() && !skills.0[&325].is_melee_many_attack());
        assert!((skills.0[&325].melee_many_attack_total_secs() - 4.0 / 18.0).abs() < 0.005);
        assert!(skills.0[&322].is_melee_do_many_attack());
        assert!((skills.0[&322].melee_many_attack_total_secs() - 5.0 / 18.0).abs() < 0.005);
        assert!((skills.0[&324].melee_many_attack_total_secs() - 5.0 / 18.0).abs() < 0.005);
        assert!((skills.0[&41].melee_many_attack_total_secs() - 16.0 / 18.0).abs() < 0.005);
        // Explicit CharAnimId=9 (323 Truy Tinh, 142 Thâu Thiên Hoán Nhật) / CharAnimId=10 (35 Dương Quan)
        // must not randomly flip pose. Mounted spear thrust skills with `HorseLimit != 1` (e.g. `142`)
        // use Attack2 (`RidePuncture` / `HA02`), whereas `323` (`HorseLimit = 1`) stays `Attack`.
        for seq in 0..6u32 {
            assert_eq!(skills.0[&323].cast_action(false, seq), crate::npcres::PlayerAction::Attack);
            assert_eq!(skills.0[&142].cast_action_mounted(false, true, seq), crate::npcres::PlayerAction::Attack2);
            assert_eq!(skills.0[&35].cast_action(false, seq), crate::npcres::PlayerAction::Attack2);
        }
        assert_eq!(skills.0[&325].child_skill_num, 1);
        assert!(skills.0[&318].is_melee_many_attack() && skills.0[&318].child_skill_num == 2);
        assert!(skills.0[&35].is_melee_many_attack() && skills.0[&35].child_skill_num == 3);
        assert!(skills.0[&41].is_melee_many_attack() && skills.0[&41].child_skill_num == 4);
        assert_eq!(skills.0[&20].cooldown_secs(false), 0.0, "Sư Tử Hống TimePerCast=0 in SHXT 2006");
        assert!((skills.0[&40].cooldown_secs(false) - 1.5).abs() < 0.05, "Đoạn Hồn Thích 1.5s CD");
        assert_eq!(skills.0[&357].effective_missile_count(1), 1);
        assert_eq!(skills.0[&357].effective_missile_count(12), 2);
        assert_eq!(skills.0[&357].effective_missile_count(16), 3);
        assert_eq!(skills.0[&357].effective_missile_count(20), 4);
        assert_eq!(skills.0[&336].effective_missile_count(1), 1);
        assert_eq!(skills.0[&336].effective_missile_count(20), 5);
        // cuiyan.lua: 336 has 2 blades at Lv.10 and 3 at Lv.16. Both child skills start at Lv.11.
        assert_eq!([6, 9, 10, 16, 19].map(|lv| skills.0[&336].effective_missile_count(lv)), [1, 2, 2, 3, 4]);
        assert_eq!([10, 11].map(|lv| skills.0[&336].effective_collide_skill(lv)), [0, 382]);
        assert_eq!([10, 11].map(|lv| skills.0[&337].effective_fly_skill(lv)), [0, 338]);
        // VLOFFLINE enemy-targeted curses (Bùa Ngũ Độc/Thiên Nhẫn/Côn Lôn) must NOT self-cast!
        for curse_sid in [20u16, 64, 67, 70, 72, 73, 90, 136, 137, 140, 143, 174, 175, 181] {
            assert!(!skills.0[&curse_sid].is_self_cast(), "curse {curse_sid} must target enemies");
        }
        // SHXT 2006 self/ally buffs & heals must self-cast
        for buff_sid in [15u16, 93, 171, 173, 178, 269, 277] {
            assert!(skills.0[&buff_sid].is_self_cast(), "buff {buff_sid} must self-cast");
        }
        // ClientWeaponSkill.txt basic attacks: 53 short melee, 1 long melee (Côn/Thương), 2 ranged (Ám khí)
        let mut st = PlayerStats::default();
        st.set_weapon_mode(false, false);
        assert_eq!(st.basic_skill_id(), 53);
        st.set_weapon_mode(false, true);
        assert_eq!(st.basic_skill_id(), 1);
        st.set_weapon_mode(true, false);
        assert_eq!(st.basic_skill_id(), 2);
    }
}
