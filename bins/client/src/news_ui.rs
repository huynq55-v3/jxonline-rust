//! Authentic SHXT 2006 scrolling news banner (`KUiNewsMessage` / `tan_van_tieu_tuc_lai_lieu.ini`).
//!
//! Server packets handled:
//! - `news 0 <msg>`: global/local plain news (`AddGlobalNews` / `AddLocalNews`), plays once.
//! - `news 1 <count> <msg>`: counted news (`AddGlobalCountNews` / `AddLocalCountNews`), repeats `count` times.
//! - `news 2 <secs> <msg>`: timed news (`AddLocalTimeNews` / `AddLoaclTimeNews`), active for `secs` seconds.

use std::collections::VecDeque;

use bevy::prelude::*;

use crate::bitmap_font::{Align, BitmapText, UiFont};
use crate::files::Files;
use crate::rich_text;
use crate::ui::parse_ini;
use crate::ui_manager::UiLayer;

/// Authentic SHXT 2006 INI path (`新闻消息来了.ini` -> `tan_van_tieu_tuc_lai_lieu.ini`).
const NEWS_INI_PATH: &str = "ui/ui3/tan_van_tieu_tuc_lai_lieu.ini";
/// Fallback secondary cap to avoid unbounded repetition from malformed scripts.
const MAX_NEWS_COUNT: u32 = 20;
const MAX_NEWS_QUEUE: usize = 32;
/// Estimated width per glyph column at `Font=14` for smooth scroll travel math.
const EST_GLYPH_PX: f32 = 8.0;

#[derive(Clone, Debug, PartialEq)]
pub struct NewsLayout {
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub indent_h: f32,
    pub indent_v: f32,
    pub font_size: f32,
    pub text_color: Color,
    pub shadow_color: Color,
    pub show_interval_s: f32,
    pub scroll_interval_s: f32,
}

impl Default for NewsLayout {
    fn default() -> Self {
        Self {
            top: 30.0,
            width: 400.0,
            height: 16.0,
            indent_h: 11.0,
            indent_v: 2.0,
            font_size: UiFont::MD_F32,
            text_color: Color::srgb_u8(255, 253, 122),
            shadow_color: Color::srgba(0.0, 0.0, 0.0, 80.0 / 255.0),
            show_interval_s: 20.0,
            scroll_interval_s: 0.125,
        }
    }
}

impl NewsLayout {
    pub fn load(files: &Files) -> Self {
        let Some(txt) = files
            .text(NEWS_INI_PATH)
            .or_else(|| files.text("ui/ui3/UiNewsMessage.ini"))
        else {
            return Self::default();
        };
        Self::parse(&txt)
    }

    pub fn parse(txt: &str) -> Self {
        let mut out = Self::default();
        let sections = parse_ini(txt);
        let Some(main) = sections.iter().find(|s| s.name.eq_ignore_ascii_case("Main")) else {
            return out;
        };
        if let Some(v) = main.str("Top").and_then(|s| s.trim().parse::<f32>().ok()) {
            out.top = v.max(0.0);
        }
        if let Some(v) = main.str("Width").and_then(|s| s.trim().parse::<f32>().ok()) {
            out.width = v.max(120.0);
        }
        if let Some(v) = main.str("Height").and_then(|s| s.trim().parse::<f32>().ok()) {
            out.height = v.max(14.0);
        }
        if let Some(v) = main.str("IndentH").and_then(|s| s.trim().parse::<f32>().ok()) {
            out.indent_h = v.max(0.0);
        }
        if let Some(v) = main.str("IndentV").and_then(|s| s.trim().parse::<f32>().ok()) {
            out.indent_v = v.max(0.0);
        }
        if let Some(v) = main.str("Font").and_then(|s| s.trim().parse::<f32>().ok()) {
            out.font_size = v.clamp(12.0, 18.0);
        }
        if let Some(rgb) = main.str("TextColor").and_then(parse_rgb) {
            out.text_color = Color::srgb_u8(rgb.0, rgb.1, rgb.2);
        }
        let shadow_alpha = main
            .str("ShadowColorAlpha")
            .and_then(|s| s.trim().parse::<f32>().ok())
            .map(|a| (a / 255.0).clamp(0.0, 1.0))
            .unwrap_or(80.0 / 255.0);
        if let Some(rgb) = main.str("ShadowColor").and_then(parse_rgb) {
            out.shadow_color = Color::srgba(
                rgb.0 as f32 / 255.0,
                rgb.1 as f32 / 255.0,
                rgb.2 as f32 / 255.0,
                shadow_alpha,
            );
        }
        if let Some(ms) = main.str("ShowInterval").and_then(|s| s.trim().parse::<f32>().ok()) {
            out.show_interval_s = (ms / 1000.0).max(1.0);
        }
        if let Some(ms) = main.str("ScrollInterval").and_then(|s| s.trim().parse::<f32>().ok()) {
            out.scroll_interval_s = (ms / 1000.0).clamp(0.04, 1.0);
        }
        out
    }
}

fn parse_rgb(raw: &str) -> Option<(u8, u8, u8)> {
    let mut it = raw.split(',').map(|p| p.trim().parse::<u8>().ok());
    Some((it.next()??, it.next()??, it.next()??))
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewsItem {
    pub text: String,
    pub remaining_passes: u32,
    pub expires_at: Option<f64>,
}

#[derive(Resource, Default)]
pub struct NewsState {
    pub layout: NewsLayout,
    pub queue: VecDeque<NewsItem>,
    pub active: Option<NewsItem>,
    /// Current horizontal pixel offset inside the clipping bar (`width` -> `-text_width`).
    pub scroll_x: f32,
    /// Accumulated time waiting for next scroll step (`ScrollInterval`).
    pub scroll_accum: f32,
    /// Pause timer between consecutive passes of the same counted/timed news.
    pub wait_until: f64,
    /// Last displayed text to avoid duplicating identical announcements.
    pub dirty: bool,
}

impl NewsState {
    pub fn with_layout(layout: NewsLayout) -> Self {
        Self { layout, ..Default::default() }
    }

    /// Parses a server `news ...` payload (without the leading `"news "` prefix) and enqueues it.
    /// Returns the plain/cleaned text for optional `SysRoom` mirroring.
    pub fn push_protocol(&mut self, rest: &str, now_s: f64) -> Option<String> {
        let mut it = rest.splitn(2, ' ');
        let kind = it.next()?;
        let body = it.next()?.trim();
        if body.is_empty() {
            return None;
        }
        let item = match kind {
            "0" => NewsItem {
                text: body.to_string(),
                remaining_passes: 1,
                expires_at: None,
            },
            "1" => {
                let mut parts = body.splitn(2, ' ');
                let count = parts
                    .next()
                    .and_then(|s| s.parse::<u32>().ok())
                    .unwrap_or(1)
                    .clamp(1, MAX_NEWS_COUNT);
                let msg = parts.next()?.trim();
                if msg.is_empty() {
                    return None;
                }
                NewsItem {
                    text: msg.to_string(),
                    remaining_passes: count,
                    expires_at: None,
                }
            }
            "2" => {
                let mut parts = body.splitn(2, ' ');
                let secs = parts
                    .next()
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or(60.0)
                    .clamp(1.0, 3600.0);
                let msg = parts.next()?.trim();
                if msg.is_empty() {
                    return None;
                }
                NewsItem {
                    text: msg.to_string(),
                    remaining_passes: u32::MAX,
                    expires_at: Some(now_s + secs),
                }
            }
            _ => return None,
        };
        let plain = rich_text::parse(&item.text, self.layout.text_color)
            .into_iter()
            .map(|(ch, _)| ch)
            .collect::<String>()
            .trim()
            .to_string();
        if self.queue.len() >= MAX_NEWS_QUEUE {
            self.queue.pop_front();
        }
        self.queue.push_back(item);
        self.dirty = true;
        (!plain.is_empty()).then_some(plain)
    }

    pub fn estimated_text_width(&self, text: &str) -> f32 {
        let cols = rich_text::parse(text, self.layout.text_color).len() as f32;
        (cols * EST_GLYPH_PX).max(self.layout.font_size * 2.0)
    }

    /// Advances the marquee state by `dt` seconds at `now_s`.
    pub fn tick(&mut self, dt: f32, now_s: f64) {
        if self.active.is_none() {
            if now_s < self.wait_until {
                return;
            }
            while let Some(next) = self.queue.pop_front() {
                if next.expires_at.is_some_and(|t| now_s >= t) {
                    continue;
                }
                self.scroll_x = self.layout.width - self.layout.indent_h;
                self.scroll_accum = 0.0;
                self.active = Some(next);
                self.dirty = true;
                break;
            }
            return;
        }
        let step_s = self.layout.scroll_interval_s.max(0.04);
        self.scroll_accum += dt.max(0.0);
        // Smooth step cadence derived from original `ScrollInterval=125ms` (~8 px/step -> 64 px/s).
        let speed_px_per_s = EST_GLYPH_PX / step_s;
        if self.scroll_accum > 0.0 {
            self.scroll_x -= speed_px_per_s * self.scroll_accum;
            self.scroll_accum = 0.0;
        }
        let Some(cur_text) = self.active.as_ref().map(|c| c.text.clone()) else { return };
        let text_w = self.estimated_text_width(&cur_text);
        if self.scroll_x < -text_w - self.layout.indent_h {
            let Some(ref mut cur) = self.active else { return };
            let expired = cur.expires_at.is_some_and(|t| now_s >= t);
            if !expired && cur.remaining_passes > 1 {
                cur.remaining_passes -= 1;
                let again = cur.clone();
                self.active = None;
                self.wait_until = if self.queue.is_empty() {
                    now_s + self.layout.show_interval_s.min(4.0) as f64
                } else {
                    now_s + 0.5
                };
                self.queue.push_back(again);
            } else {
                self.active = None;
                self.wait_until = now_s + 0.35;
            }
            self.dirty = true;
        }
    }
}

#[derive(Component)]
pub struct NewsRoot;

#[derive(Component)]
pub struct NewsTextNode;

pub fn spawn_news_ui(commands: &mut Commands, files: &Files) {
    let layout = NewsLayout::load(files);
    let l = layout.clone();
    commands.insert_resource(NewsState::with_layout(layout));
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(l.top),
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                height: Val::Px(l.height + l.indent_v * 2.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                display: Display::None,
                ..default()
            },
            GlobalZIndex(UiLayer::HUD_QUICKBAR + 2),
            Pickable::IGNORE,
            NewsRoot,
        ))
        .with_children(|outer| {
            outer
                .spawn((
                    Node {
                        width: Val::Px(l.width),
                        height: Val::Px(l.height + l.indent_v * 2.0),
                        overflow: Overflow::clip(),
                        position_type: PositionType::Relative,
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
                    Pickable::IGNORE,
                ))
                .with_children(|bar| {
                    bar.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(l.width),
                            top: Val::Px(l.indent_v),
                            ..default()
                        },
                        BitmapText {
                            text: String::new(),
                            size: l.font_size.round() as u32,
                            color: l.text_color,
                            border: l.shadow_color,
                            align: Align::Left,
                            ..default()
                        },
                        Pickable::IGNORE,
                        NewsTextNode,
                    ));
                });
        });
}

pub fn sync_news_ui(
    time: Res<Time>,
    mut news: ResMut<NewsState>,
    opts: Option<Res<crate::options::Options>>,
    mut root_q: Query<(&mut Node, &GlobalZIndex), (With<NewsRoot>, Without<NewsTextNode>)>,
    mut text_q: Query<(&mut Node, &mut BitmapText), With<NewsTextNode>>,
) {
    let dt = time.delta_secs();
    let now_s = time.elapsed_secs_f64();
    let font_pct = opts.as_deref().map_or(100, |o| o.active_profile().font_scale_pct);
    let pct_f = font_pct.clamp(100, 120) as f32 / 100.0;
    news.tick(dt, now_s);
    let active_text = news.active.as_ref().map(|n| n.text.clone());
    let l = &news.layout;
    for (mut root, _) in &mut root_q {
        root.top = Val::Px(l.top);
        root.height = Val::Px((l.height * pct_f).ceil() + l.indent_v * 2.0);
        root.display = if active_text.is_some() {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Some(raw) = active_text {
        let chars = rich_text::parse(&raw, l.text_color);
        let text: String = chars.iter().map(|(c, _)| *c).collect();
        let mut spans: Vec<(usize, Color)> = Vec::new();
        for (i, &(_, col)) in chars.iter().enumerate() {
            if spans.last().is_none_or(|&(_, prev)| prev != col) {
                spans.push((i, col));
            }
        }
        for (mut node, mut bt) in &mut text_q {
            node.left = Val::Px(news.scroll_x.round());
            node.top = Val::Px(l.indent_v);
            if news.dirty || bt.text != text {
                bt.text = text.clone();
                bt.size = l.font_size.round() as u32;
                bt.color = l.text_color;
                bt.border = l.shadow_color;
                bt.spans = spans.clone();
                bt.scalable = true;
            }
        }
    }
    news.dirty = false;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_authentic_shxt_news_ini() {
        let ini = "[Main]\nLeft=200\nTop=30\nWidth=400\nHeight=16\nIndentH=11\nIndentV=2\nFont=14\nShadowColor=0,0,0\nShadowColorAlpha=80\nTextColor=255,253,122\nShowInterval=20000\nScrollInterval=125\n";
        let l = NewsLayout::parse(ini);
        assert_eq!(l.top, 30.0);
        assert_eq!(l.width, 400.0);
        assert_eq!(l.height, 16.0);
        assert_eq!(l.indent_h, 11.0);
        assert_eq!(l.font_size, 14.0);
        assert_eq!(l.text_color, Color::srgb_u8(255, 253, 122));
        assert!((l.scroll_interval_s - 0.125).abs() < 1e-4);
        assert!((l.show_interval_s - 20.0).abs() < 1e-4);
    }

    #[test]
    fn handles_news_0_1_2_protocol_and_scrolls_fifo() {
        let mut s = NewsState::with_layout(NewsLayout::default());
        assert_eq!(
            s.push_protocol("0 Boss <color=yellow>Hỏa Kỳ Lân<color> xuất hiện!", 0.0).as_deref(),
            Some("Boss Hỏa Kỳ Lân xuất hiện!")
        );
        assert_eq!(
            s.push_protocol("1 2 Bảo trì máy chủ sau 5 phút", 0.0).as_deref(),
            Some("Bảo trì máy chủ sau 5 phút")
        );
        assert_eq!(
            s.push_protocol("2 10 Sự kiện Hoa Đăng đang diễn ra", 0.0).as_deref(),
            Some("Sự kiện Hoa Đăng đang diễn ra")
        );
        assert!(s.push_protocol("9 invalid", 0.0).is_none());

        s.tick(0.016, 0.0);
        assert_eq!(s.active.as_ref().unwrap().remaining_passes, 1);
        let start_x = s.scroll_x;
        s.tick(0.5, 0.5);
        assert!(s.scroll_x < start_x, "marquee must scroll left");

        // Advance until first plain news finishes and drops from queue.
        for step in 1..150 {
            s.tick(0.2, 0.5 + step as f64 * 0.2);
            if s.active.as_ref().is_some_and(|a| a.text.contains("Bảo trì")) {
                break;
            }
        }
        assert!(
            s.active.as_ref().is_some_and(|a| a.text.contains("Bảo trì")),
            "second queued item must become active"
        );
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn loads_real_tan_van_tieu_tuc_ini_from_client_data() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        if !root.exists() {
            return;
        }
        let files = Files::scan(&root);
        let l = NewsLayout::load(&files);
        assert_eq!(l.width, 400.0);
        assert_eq!(l.top, 30.0);
        assert_eq!(l.text_color, Color::srgb_u8(255, 253, 122));
    }
}
