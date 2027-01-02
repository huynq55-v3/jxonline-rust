//! Player choices kept between runs: window mode and size, music and sound volume.
//!
//! The original launcher keeps `FullScreen` in `config.ini` and has one fixed size, 800x600.
//! Here the window size is a choice too, used only when the game runs in a window.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use bevy::window::{Monitor, MonitorSelection, OnMonitor, PrimaryWindow, WindowMode, WindowPosition};

use crate::ui::parse_ini;

/// Window sizes on offer, smallest first.
pub const SIZES: [(u32, u32); 4] = [(800, 600), (1024, 768), (1366, 768), (1920, 1080)];

/// Allowed HUD scale range (`100%..=150%`, step `5%`).
pub const HUD_SCALE_MIN: u16 = 100;
pub const HUD_SCALE_MAX: u16 = 150;
pub const HUD_SCALE_STEP: u16 = 5;
/// Allowed HUD font scale range (`100%..=120%`, step `5%`).
pub const FONT_SCALE_MIN: u16 = 100;
pub const FONT_SCALE_MAX: u16 = 120;
pub const FONT_SCALE_STEP: u16 = 5;
/// Allowed camera zoom percentages at `1920x1080` (`100%`, `150%`, `200%`).
pub const ZOOM_LEVELS: [u16; 3] = [100, 150, 200];
/// Allowed camera zoom percentages at `1366x768` (`100%`, `150%`).
pub const ZOOM_LEVELS_1366: [u16; 2] = [100, 150];

pub fn zoom_levels(size: (u32, u32)) -> &'static [u16] {
    match size {
        (1920, 1080) => &ZOOM_LEVELS,
        (1366, 768) => &ZOOM_LEVELS_1366,
        _ => &[],
    }
}

pub fn clamp_range(val: u16, min: u16, max: u16) -> u16 {
    val.clamp(min, max)
}

pub fn step_range(val: u16, min: u16, max: u16, step: u16, forward: bool) -> u16 {
    if forward {
        val.saturating_add(step).min(max)
    } else {
        val.saturating_sub(step).max(min)
    }
}

/// Only `1366x768` and `1920x1080` may run in fullscreen; `800x600` and `1024x768` are forced windowed.
pub fn allows_fullscreen(size: (u32, u32)) -> bool {
    matches!(size, (1366, 768) | (1920, 1080))
}

/// Maps any legacy/unknown resolution to the nearest supported entry in `SIZES`.
pub fn normalize_size(size: (u32, u32)) -> (u32, u32) {
    if SIZES.contains(&size) {
        size
    } else if size.0 >= 1600 || size.1 >= 900 {
        (1920, 1080)
    } else if size.0 >= 1200 {
        (1366, 768)
    } else if size.0 >= 960 || size.1 >= 700 {
        (1024, 768)
    } else {
        (800, 600)
    }
}

pub fn snap_step(val: u16, choices: [u16; 3]) -> u16 {
    choices
        .into_iter()
        .min_by_key(|&c| (c as i32 - val as i32).abs())
        .unwrap_or(choices[1])
}

pub fn step_choice(val: u16, choices: [u16; 3], forward: bool) -> u16 {
    let idx = choices
        .iter()
        .position(|&c| c == snap_step(val, choices))
        .unwrap_or(0);
    if forward {
        choices[(idx + 1).min(choices.len() - 1)]
    } else {
        choices[idx.saturating_sub(1)]
    }
}

/// Per-resolution HUD and font scaling profile saved independently in `options.ini`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ResProfile {
    /// `100..=150` (%).
    pub hud_scale_pct: u16,
    /// `100..=120` (%).
    pub font_scale_pct: u16,
}

impl Default for ResProfile {
    fn default() -> Self {
        Self { hud_scale_pct: 100, font_scale_pct: 100 }
    }
}

pub fn size_index(size: (u32, u32)) -> usize {
    let n = normalize_size(size);
    SIZES.iter().position(|&s| s == n).unwrap_or(1)
}

pub fn size_section_name(size: (u32, u32)) -> &'static str {
    match normalize_size(size) {
        (800, 600) => "Hud_800x600",
        (1366, 768) => "Hud_1366x768",
        (1920, 1080) => "Hud_1920x1080",
        _ => "Hud_1024x768",
    }
}

const MAX_VOLUME: u8 = 100;

/// A file of the user's configuration directory.
pub fn config_file(name: &str) -> Option<PathBuf> {
    let dir = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    dir("XDG_CONFIG_HOME")
        .or_else(|| dir("APPDATA"))
        .or_else(|| dir("HOME").map(|h| h.join(".config")))
        .map(|d| d.join("jxonline").join(name))
}

/// Shortcut key preset chosen in the Options window (`[ShortcutSet]`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ShortcutSet {
    #[default]
    Default,
    Mix,
}

impl ShortcutSet {
    pub const ALL: [Self; 2] = [Self::Default, Self::Mix];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Mặc định",
            Self::Mix => "Kết hợp",
        }
    }

    pub fn ini_value(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Mix => "Mix",
        }
    }

    pub fn parse_ini(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "default" | "0" | "mac_dinh" => Some(Self::Default),
            "mix" | "1" | "ket_hop" => Some(Self::Mix),
            _ => None,
        }
    }

    pub fn step(self, _forward: bool) -> Self {
        match self {
            Self::Default => Self::Mix,
            Self::Mix => Self::Default,
        }
    }
}

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Options {
    pub fullscreen: bool,
    pub size: (u32, u32),
    /// Virtual world resolution (`[Display] RenderWidth/RenderHeight`), independent of window size.
    pub virtual_size: (u32, u32),
    /// Per-resolution HUD & font scale profiles (`[Hud_800x600]`, `[Hud_1024x768]`, `[Hud_1366x768]`, `[Hud_1920x1080]`).
    pub hud_profiles: [ResProfile; 4],
    /// Saved camera zoom percentage at `1366x768` (`100`, `150`).
    pub zoom_1366_pct: u16,
    /// Saved camera zoom percentage at `1920x1080` (`100`, `150`, `200`).
    pub zoom_1080_pct: u16,
    /// Percent.
    pub music: u8,
    /// Percent.
    pub sound: u8,
    /// Toggle overhead player name tags.
    pub show_player_name: bool,
    /// Toggle overhead player life bars.
    pub show_player_life: bool,
    /// Active hotkey preset (`Mặc định`, `Kết hợp`).
    pub shortcut_set: ShortcutSet,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            fullscreen: true,
            size: (1920, 1080),
            virtual_size: (1920, 1080),
            hud_profiles: [ResProfile::default(); 4],
            zoom_1366_pct: 100,
            zoom_1080_pct: 100,
            music: MAX_VOLUME,
            sound: MAX_VOLUME,
            show_player_name: true,
            show_player_life: true,
            shortcut_set: ShortcutSet::Default,
        }
    }
}

impl Options {
    pub fn active_profile(&self) -> ResProfile {
        self.hud_profiles[size_index(self.virtual_size)]
    }

    pub fn active_profile_mut(&mut self) -> &mut ResProfile {
        let idx = size_index(self.virtual_size);
        &mut self.hud_profiles[idx]
    }

    pub fn active_zoom_pct(&self, size: (u32, u32)) -> u16 {
        match size {
            (1920, 1080) => snap_step(self.zoom_1080_pct, ZOOM_LEVELS),
            (1366, 768) => if self.zoom_1366_pct >= 125 { 150 } else { 100 },
            _ => 100,
        }
    }

    pub fn step_zoom(&mut self, size: (u32, u32), forward: bool) -> Option<(u16, bool)> {
        match size {
            (1920, 1080) => {
                let next = step_choice(self.zoom_1080_pct, ZOOM_LEVELS, forward);
                let changed = next != self.zoom_1080_pct;
                self.zoom_1080_pct = next;
                Some((next, changed))
            }
            (1366, 768) => {
                let next = if forward { 150 } else { 100 };
                let changed = next != self.zoom_1366_pct;
                self.zoom_1366_pct = next;
                Some((next, changed))
            }
            _ => None,
        }
    }

    fn parse(text: &str) -> Self {
        let sections = parse_ini(text);
        let raw_str = |name: &str, key: &str| -> Option<&str> {
            sections.iter().find(|s| s.name == name)?.str(key)
        };
        let num = |name: &str, key: &str| -> Option<u32> {
            raw_str(name, key)?.parse().ok()
        };
        let default = Self::default();
        let size = num("Display", "Width")
            .zip(num("Display", "Height"))
            .map(normalize_size)
            .unwrap_or(default.size);
        let virtual_size = num("Display", "RenderWidth")
            .zip(num("Display", "RenderHeight"))
            .map(normalize_size)
            .unwrap_or(size);
        let fullscreen_raw = num("Display", "FullScreen").map_or(default.fullscreen, |v| v != 0);
        let fullscreen = fullscreen_raw && allows_fullscreen(virtual_size);
        let mut hud_profiles = [ResProfile::default(); 4];
        for (idx, sz) in SIZES.into_iter().enumerate() {
            let sec = size_section_name(sz);
            let hud_pct = num(sec, "HudScale")
                .map(|v| clamp_range(v as u16, HUD_SCALE_MIN, HUD_SCALE_MAX))
                .unwrap_or(100);
            let font_pct = num(sec, "FontScale")
                .map(|v| clamp_range(v as u16, FONT_SCALE_MIN, FONT_SCALE_MAX))
                .unwrap_or(100);
            hud_profiles[idx] = ResProfile { hud_scale_pct: hud_pct, font_scale_pct: font_pct };
        }
        let zoom_1366_pct = num("Display", "Zoom1366")
            .map(|v| if v >= 125 { 150 } else { 100 })
            .unwrap_or(100);
        let zoom_1080_pct = num("Display", "Zoom1080")
            .map(|v| snap_step(v as u16, ZOOM_LEVELS))
            .unwrap_or(100);
        let volume = |key: &str| num("Audio", key).filter(|v| *v <= MAX_VOLUME as u32).map(|v| v as u8);
        Self {
            fullscreen,
            size,
            virtual_size,
            hud_profiles,
            zoom_1366_pct,
            zoom_1080_pct,
            music: volume("Music").unwrap_or(default.music),
            sound: volume("Sound").unwrap_or(default.sound),
            show_player_name: num("Interface", "ShowPlayerName").map_or(default.show_player_name, |v| v != 0),
            show_player_life: num("Interface", "ShowPlayerLife").map_or(default.show_player_life, |v| v != 0),
            shortcut_set: raw_str("Interface", "ShortcutSet")
                .and_then(ShortcutSet::parse_ini)
                .unwrap_or(default.shortcut_set),
        }
    }

    pub fn load() -> Self {
        let text = config_file("options.ini").and_then(|p| std::fs::read_to_string(p).ok());
        Self::parse(&text.unwrap_or_default())
    }

    fn to_ini(&self) -> String {
        let mut s = format!(
            "[Display]\nFullScreen={}\nWidth={}\nHeight={}\nRenderWidth={}\nRenderHeight={}\nZoom1366={}\nZoom1080={}\n\n[Audio]\nMusic={}\nSound={}\n\n[Interface]\nShowPlayerName={}\nShowPlayerLife={}\nShortcutSet={}\n",
            (self.fullscreen && allows_fullscreen(self.virtual_size)) as u8,
            self.size.0,
            self.size.1,
            self.virtual_size.0,
            self.virtual_size.1,
            self.zoom_1366_pct,
            self.zoom_1080_pct,
            self.music,
            self.sound,
            self.show_player_name as u8,
            self.show_player_life as u8,
            self.shortcut_set.ini_value(),
        );
        for (idx, sz) in SIZES.into_iter().enumerate() {
            let p = self.hud_profiles[idx];
            s.push_str(&format!(
                "\n[{}]\nHudScale={}\nFontScale={}\n",
                size_section_name(sz),
                p.hud_scale_pct,
                p.font_scale_pct,
            ));
        }
        s
    }

    fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_ini())
    }

    pub fn save(&self) {
        let Some(path) = config_file("options.ini") else { return };
        if let Err(e) = self.write(&path) {
            warn!("could not save the options: {e}");
        }
    }

    /// Mode and size the window opens with. `forced` is the `JX_WINDOW` size, which wins for
    /// this run and leaves the saved choice alone.
    pub fn start_window(&self, forced: Option<(u32, u32)>) -> (WindowMode, (u32, u32)) {
        let target_size = forced.unwrap_or(self.size);
        let windowed = forced.is_some() || !self.fullscreen || !allows_fullscreen(self.virtual_size);
        (window_mode(!windowed), target_size)
    }
}

pub fn window_mode(fullscreen: bool) -> WindowMode {
    if fullscreen {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    }
}

/// Value of `JX_WINDOW`, such as `800x600`.
pub fn parse_size(v: &str) -> Option<(u32, u32)> {
    let (w, h) = v.split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

/// The next offered size above or below `now` that fits a monitor of size `max`.
pub fn step_size(now: (u32, u32), up: bool, max: Option<(u32, u32)>) -> Option<(u32, u32)> {
    let area = |s: (u32, u32)| s.0 * s.1;
    let mut fits = SIZES.into_iter().filter(|s| max.is_none_or(|m| s.0 <= m.0 && s.1 <= m.1));
    if up {
        fits.find(|s| area(*s) > area(now))
    } else {
        fits.rfind(|s| area(*s) < area(now))
    }
}

pub type WindowQuery<'w, 's> =
    Query<'w, 's, (&'static mut Window, Option<&'static OnMonitor>), With<PrimaryWindow>>;

/// Size of the window's monitor in the same logical pixels as the window size.
pub fn monitor_size(on: Option<&OnMonitor>, monitors: &Query<&Monitor>) -> Option<(u32, u32)> {
    let m = on.and_then(|o| monitors.get(o.0).ok()).or_else(|| monitors.iter().next())?;
    let logical = |px: u32| (px as f64 / m.scale_factor).round() as u32;
    Some((logical(m.physical_width), logical(m.physical_height)))
}

pub fn window_size(w: &Window) -> (u32, u32) {
    (w.width().round() as u32, w.height().round() as u32)
}

/// A requested window size that the window manager may not have applied yet.
#[derive(Resource, Default)]
pub struct PendingSize(Option<(Timer, (u32, u32), u8)>);

impl PendingSize {
    /// Leaving full screen, a window manager first restores the size from before it, which
    /// overrides a size asked for at the same time. So the size is asked for again a few times.
    const TRIES: u8 = 5;

    pub fn ask(&mut self, size: (u32, u32)) {
        self.0 = Some((Timer::from_seconds(0.2, TimerMode::Repeating), size, Self::TRIES));
    }

    pub fn cancel(&mut self) {
        self.0 = None;
    }
}

pub fn resize_window(
    time: Res<Time>,
    mut pending: ResMut<PendingSize>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    let Some((timer, size, tries)) = pending.0.as_mut() else { return };
    let first = *tries == PendingSize::TRIES;
    if !timer.tick(time.delta()).just_finished() && !first {
        return;
    }
    if window_size(&window) != *size {
        window.resolution.set(size.0 as f32, size.1 as f32);
    }
    *tries -= 1;
    // Keep the whole window on the screen. Only a change of this value moves the window, so it
    // is cleared first and centred when the new size is in place.
    window.position = if first {
        WindowPosition::Automatic
    } else {
        WindowPosition::Centered(MonitorSelection::Current)
    };
    if *tries == 0 {
        pending.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_survive_a_save_and_a_load() {
        let dir = std::env::temp_dir().join(format!("jx-options-{}", std::process::id()));
        let path = dir.join("jxonline").join("options.ini");
        let o = Options {
            fullscreen: false,
            size: (1024, 768),
            virtual_size: (1024, 768),
            hud_profiles: [
                ResProfile { hud_scale_pct: 100, font_scale_pct: 100 },
                ResProfile { hud_scale_pct: 125, font_scale_pct: 110 },
                ResProfile { hud_scale_pct: 115, font_scale_pct: 105 },
                ResProfile { hud_scale_pct: 150, font_scale_pct: 120 },
            ],
            zoom_1366_pct: 150,
            zoom_1080_pct: 150,
            music: 0,
            sound: 35,
            show_player_name: false,
            show_player_life: true,
            shortcut_set: ShortcutSet::Mix,
        };
        o.write(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(Options::parse(&text), o);
    }

    #[test]
    fn hd_and_full_hd_allow_fullscreen_and_legacy_sizes_normalize() {
        assert!(!allows_fullscreen((800, 600)));
        assert!(!allows_fullscreen((1024, 768)));
        assert!(allows_fullscreen((1366, 768)));
        assert!(allows_fullscreen((1920, 1080)));
        assert_eq!(SIZES, [(800, 600), (1024, 768), (1366, 768), (1920, 1080)]);
        assert!(zoom_levels((800, 600)).is_empty());
        assert!(zoom_levels((1024, 768)).is_empty());
        assert_eq!(zoom_levels((1366, 768)), &[100, 150]);
        assert_eq!(zoom_levels((1920, 1080)), &[100, 150, 200]);

        let legacy = Options::parse("[Display]\nFullScreen=1\nWidth=800\nHeight=600\n");
        assert!(!legacy.fullscreen);
        assert_eq!(legacy.virtual_size, (800, 600));
        let hd = Options::parse("[Display]\nFullScreen=1\nWidth=1366\nHeight=768\nZoom1366=200\n");
        assert!(hd.fullscreen);
        assert_eq!(hd.size, (1366, 768));
        assert_eq!(hd.zoom_1366_pct, 150, "1366x768 zoom caps at 150%");
        let mid = Options::parse("[Display]\nWidth=1280\nHeight=720\n");
        assert_eq!(mid.size, (1366, 768));
        assert!(mid.fullscreen, "1366x768 allows fullscreen like Full HD");

        let mut o = Options::default();
        assert_eq!(o.step_zoom((1366, 768), true), Some((150, true)));
        assert_eq!(o.step_zoom((1366, 768), true), Some((150, false)));
        assert_eq!(o.step_zoom((1366, 768), false), Some((100, true)));
        assert_eq!(o.step_zoom((1024, 768), true), None);
    }

    #[test]
    fn shortcut_set_parses_round_trips_and_defaults_safely() {
        assert_eq!(Options::default().shortcut_set, ShortcutSet::Default);
        // Legacy options.ini without ShortcutSet or with removed Modern falls back to Default.
        assert_eq!(
            Options::parse("[Interface]\nShowPlayerName=0\nShowPlayerLife=1\n").shortcut_set,
            ShortcutSet::Default
        );
        assert_eq!(
            Options::parse("[Interface]\nShortcutSet=Modern\n").shortcut_set,
            ShortcutSet::Default
        );
        assert_eq!(
            Options::parse("[Interface]\nShortcutSet=bogus\n").shortcut_set,
            ShortcutSet::Default
        );
        // Round-trip both presets plus numeric/Vietnamese aliases.
        for set in ShortcutSet::ALL {
            let o = Options { shortcut_set: set, ..default() };
            assert_eq!(Options::parse(&o.to_ini()).shortcut_set, set);
        }
        assert_eq!(ShortcutSet::parse_ini("0"), Some(ShortcutSet::Default));
        assert_eq!(ShortcutSet::parse_ini("mac_dinh"), Some(ShortcutSet::Default));
        assert_eq!(ShortcutSet::parse_ini("DEFAULT"), Some(ShortcutSet::Default));
        assert_eq!(ShortcutSet::parse_ini("ket_hop"), Some(ShortcutSet::Mix));
        assert_eq!(ShortcutSet::parse_ini("1"), Some(ShortcutSet::Mix));
        // Removed Modern returns None from parse_ini.
        assert_eq!(ShortcutSet::parse_ini("modern"), None);
        // Stepping toggles between Default and Mix.
        assert_eq!(ShortcutSet::Default.step(true), ShortcutSet::Mix);
        assert_eq!(ShortcutSet::Mix.step(true), ShortcutSet::Default);
        assert_eq!(ShortcutSet::Default.step(false), ShortcutSet::Mix);
        assert_eq!(ShortcutSet::Mix.step(false), ShortcutSet::Default);
    }

    #[test]
    fn overhead_toggles_default_true_and_parse_independently() {
        let d = Options::default();
        assert!(d.show_player_name && d.show_player_life);
        let parsed = Options::parse("[Interface]\nShowPlayerName=0\nShowPlayerLife=oops\n");
        assert!(!parsed.show_player_name);
        assert!(parsed.show_player_life);
    }

    #[test]
    fn missing_or_broken_values_use_the_defaults() {
        assert_eq!(Options::parse(""), Options::default());
        assert!(Options::default().fullscreen);
        let broken = "[Display]\nFullScreen=x\nWidth=5\nHeight=99999\n[Audio]\nMusic=-1\nSound=900\n";
        assert_eq!(Options::parse(broken), Options::default());
        // One bad value does not lose the others.
        let o = Options::parse("[Display]\nFullScreen=0\nWidth=oops\n[Audio]\nMusic=40\n");
        assert_eq!((o.fullscreen, o.size, o.music), (false, Options::default().size, 40));
    }

    #[test]
    fn only_sizes_that_fit_the_monitor_are_offered() {
        let hd = Some((1920, 1080));
        assert_eq!(step_size((1024, 768), true, hd), Some((1366, 768)));
        assert_eq!(step_size((1366, 768), true, hd), Some((1920, 1080)));
        assert_eq!(step_size((1920, 1080), true, hd), None);
        assert_eq!(step_size((1920, 1080), true, None), None);
        assert_eq!(step_size((800, 600), false, hd), None);
        assert_eq!(step_size((1000, 700), true, hd), Some((1024, 768)));
        assert_eq!(step_size((1000, 700), false, hd), Some((800, 600)));
    }

    #[test]
    fn jx_window_wins_over_the_saved_choice() {
        let o = Options { fullscreen: true, size: (1920, 1080), virtual_size: (1920, 1080), ..default() };
        assert_eq!(o.start_window(None), (window_mode(true), (1920, 1080)));
        assert_eq!(o.start_window(parse_size("800x600")), (WindowMode::Windowed, (800, 600)));
        let windowed = Options { fullscreen: false, ..o };
        assert_eq!(windowed.start_window(parse_size("junk")), (WindowMode::Windowed, (1920, 1080)));
    }

    #[test]
    fn hud_and_font_scale_clamp_and_step_within_new_bounds() {
        assert_eq!(clamp_range(50, HUD_SCALE_MIN, HUD_SCALE_MAX), 100);
        assert_eq!(clamp_range(125, HUD_SCALE_MIN, HUD_SCALE_MAX), 125);
        assert_eq!(clamp_range(200, HUD_SCALE_MIN, HUD_SCALE_MAX), 150);
        assert_eq!(clamp_range(80, FONT_SCALE_MIN, FONT_SCALE_MAX), 100);
        assert_eq!(clamp_range(115, FONT_SCALE_MIN, FONT_SCALE_MAX), 115);
        assert_eq!(clamp_range(200, FONT_SCALE_MIN, FONT_SCALE_MAX), 120);

        assert_eq!(step_range(100, HUD_SCALE_MIN, HUD_SCALE_MAX, HUD_SCALE_STEP, false), 100);
        assert_eq!(step_range(100, HUD_SCALE_MIN, HUD_SCALE_MAX, HUD_SCALE_STEP, true), 105);
        assert_eq!(step_range(150, HUD_SCALE_MIN, HUD_SCALE_MAX, HUD_SCALE_STEP, true), 150);
        assert_eq!(step_range(120, FONT_SCALE_MIN, FONT_SCALE_MAX, FONT_SCALE_STEP, true), 120);
        assert_eq!(step_range(120, FONT_SCALE_MIN, FONT_SCALE_MAX, FONT_SCALE_STEP, false), 115);

        let parsed = Options::parse(
            "[Display]\nWidth=1024\nHeight=768\n[Hud_1024x768]\nHudScale=50\nFontScale=200\n[Hud_1920x1080]\nHudScale=180\nFontScale=80\n",
        );
        assert_eq!(parsed.hud_profiles[1], ResProfile { hud_scale_pct: 100, font_scale_pct: 120 });
        assert_eq!(parsed.hud_profiles[3], ResProfile { hud_scale_pct: 150, font_scale_pct: 100 });
    }

    #[test]
    fn virtual_size_defaults_to_window_size_when_missing() {
        let o = Options::parse("[Display]\nWidth=1024\nHeight=768\n");
        assert_eq!(o.size, (1024, 768));
        assert_eq!(o.virtual_size, (1024, 768));
        let o2 = Options::parse("[Display]\nWidth=1920\nHeight=1080\nRenderWidth=800\nRenderHeight=600\n");
        assert_eq!(o2.size, (1920, 1080));
        assert_eq!(o2.virtual_size, (800, 600));
        assert!(!o2.fullscreen);
    }
}
