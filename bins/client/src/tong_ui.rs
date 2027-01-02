//! Guild window using the SHXT layouts. Server snapshots are committed only at
//! `tong_end`; commands never change local membership or permissions optimistically.
//!
//! Client wire contract for the pending gameserver integration (#534/#536):
//! `tong_state <name> <master> <camp> <money> <0|1>`, zero or more
//! `tong_member <rank> <name>` / `tong_applicant <name>`, then `tong_end`.
//! `tong_none` clears membership; `tong_create_open` opens the creation prompt.
//! Names use underscores for spaces, ranks follow jx-role's TongFigure.
//! Commands are `tong_open`, `tong_create <camp> <name>`, `tong_apply <name>`,
//! `tong_approve/reject/kick/transfer <name>`, `tong_appoint <name> <rank>`,
//! `tong_recruit <0|1>`, and `tong_leave`. The server must enforce permissions.

use std::collections::HashMap;

use bevy::input::keyboard::KeyboardInput;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;

use crate::bitmap_font::BitmapText;
use crate::ui::{parse_ini, Rect4, Section};
use crate::ui_kit::{
    hit_test_opt, wheel_line_delta, InputOutcome, KeyboardFocusOwner, ModalPromptResult,
    ModalPromptState, PromptValue, ScrollListState, TextField, UiKeyboardFocus, UiWindow,
    UiWindowClosed,
};
use crate::ui_manager::{UiLayer, UiPointerState, UiSurface, UiSurfaceKind};
use crate::{Form, Net};

pub const TONG_MAIN_WINDOW_ID: &str = "tong_main";
pub const TONG_APPOINT_WINDOW_ID: &str = "tong_appoint";
pub const TONG_CREATE_WINDOW_ID: &str = "tong_create";
const TONG_APPLY_PROMPT_TAG: &str = "tong_apply";
const TONG_CONFIRM_PROMPT_TAG: &str = "tong_confirm";

const SCALE: f32 = 1.0;
const ROWS: usize = 20;
const GOLD: Color = Color::srgb_u8(255, 253, 122);
const TEXT: Color = Color::srgb_u8(255, 252, 178);
const BG: Color = Color::srgba(0.12, 0.10, 0.07, 0.96);
const SELECT: Color = Color::srgba(0.6, 0.55, 0.34, 0.8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Rank {
    #[default]
    Member,
    Manager,
    Director,
    Master,
}

impl Rank {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "0" => Some(Self::Member),
            "1" => Some(Self::Manager),
            "2" => Some(Self::Director),
            "3" => Some(Self::Master),
            _ => None,
        }
    }
    fn wire(self) -> u8 {
        match self {
            Self::Member => 0,
            Self::Manager => 1,
            Self::Director => 2,
            Self::Master => 3,
        }
    }
    fn tab(self) -> usize {
        match self {
            Self::Director | Self::Master => 0,
            Self::Manager => 1,
            Self::Member => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Member {
    name: String,
    rank: Rank,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Guild {
    name: String,
    master: String,
    camp: u8,
    money: i64,
    recruiting: bool,
    members: Vec<Member>,
    applicants: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Prompt {
    Create { name: String, camp: u8 },
    Apply(String),
    Appoint { name: String, rank: Rank },
    Confirm { text: String, command: String },
}

#[derive(Resource)]
pub struct TongState {
    pub open: bool,
    pub(crate) prompt: Option<Prompt>,
    guild: Option<Guild>,
    building: Option<Guild>,
    tab: usize,
    selected: Option<String>,
    applicant: Option<String>,
    left_list: ScrollListState,
    right_list: ScrollListState,
    /// Tracks whether `ModalPromptState` is currently synced for `Prompt::Apply` / `Prompt::Confirm`.
    modal_dispatched: bool,
}

impl Default for TongState {
    fn default() -> Self {
        Self {
            open: false,
            prompt: None,
            guild: None,
            building: None,
            tab: 0,
            selected: None,
            applicant: None,
            left_list: ScrollListState::new(ROWS),
            right_list: ScrollListState::new(ROWS),
            modal_dispatched: false,
        }
    }
}

fn wire_name(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 16
        || name.chars().any(|c| c.is_control() || c == '_' || (c.is_whitespace() && c != ' '))
    {
        return None;
    }
    Some(name.replace(' ', "_"))
}
fn display_name(s: &str) -> String {
    s.replace('_', " ")
}

impl TongState {
    /// Handle server lines. Malformed snapshots never replace the last complete one.
    pub fn handle_line(&mut self, line: &str) -> bool {
        let p: Vec<_> = line.split_whitespace().collect();
        match p.first().copied() {
            Some("tong_create_open") => {
                self.open = true;
                self.prompt = Some(Prompt::Create {
                    name: String::new(),
                    camp: 0,
                });
            }
            Some("tong_none") => {
                if p.len() != 1 { return true; }
                if matches!(self.prompt, Some(Prompt::Appoint { .. } | Prompt::Confirm { .. })) {
                    self.prompt = None;
                }
                self.guild = None;
                self.building = None;
                self.clear_selection();
            }
            Some("tong_state") => {
                self.building = (|| {
                    if p.len() != 6 {
                        return None;
                    }
                    let camp = p[3].parse::<u8>().ok().filter(|n| (1..=3).contains(n))?;
                    let recruiting = match p[5] {
                        "0" => false,
                        "1" => true,
                        _ => return None,
                    };
                    Some(Guild {
                        name: display_name(p[1]),
                        master: display_name(p[2]),
                        camp,
                        money: p[4].parse::<i64>().ok().filter(|n| *n >= 0)?,
                        recruiting,
                        ..default()
                    })
                })();
            }
            Some("tong_member") => {
                let parsed = (|| {
                    if p.len() != 3 {
                        return None;
                    }
                    Some(Member {
                        name: display_name(p[2]),
                        rank: Rank::parse(p[1])?,
                    })
                })();
                match (self.building.as_mut(), parsed) {
                    (Some(g), Some(m))
                        if !g.members.iter().any(|old| old.name == m.name)
                            && g.members.len() < 1000 =>
                    {
                        g.members.push(m)
                    }
                    _ => self.building = None,
                }
            }
            Some("tong_applicant") => {
                if let (Some(g), Some(name)) = (self.building.as_mut(), p.get(1)) {
                    if p.len() == 2 && g.applicants.len() < 1000 {
                        g.applicants.push(display_name(name));
                    } else {
                        self.building = None;
                    }
                } else {
                    self.building = None;
                }
            }
            Some("tong_end") => {
                if p.len() != 1 {
                    self.building = None;
                    return true;
                }
                if let Some(g) = self.building.take() {
                    let masters: Vec<_> = g.members.iter().filter(|m| m.rank == Rank::Master).collect();
                    let mut applicants = std::collections::HashSet::new();
                    if masters.len() != 1 || masters[0].name != g.master
                        || !g.applicants.iter().all(|name| applicants.insert(name)
                            && !g.members.iter().any(|m| &m.name == name))
                    {
                        return true;
                    }
                    let changed_members = self.guild.as_ref().is_none_or(|old|
                        old.name != g.name || old.master != g.master || old.members != g.members);
                    if changed_members && matches!(self.prompt, Some(Prompt::Appoint { .. } | Prompt::Confirm { .. })) {
                        self.prompt = None;
                    }
                    self.guild = Some(g);
                    self.clear_selection();
                }
            }
            _ => return false,
        }
        true
    }

    fn clear_selection(&mut self) {
        self.selected = None;
        self.applicant = None;
        self.left_list.offset = 0;
        self.right_list.offset = 0;
    }
    fn mine(&self, me: &str) -> Option<Rank> {
        self.guild
            .as_ref()?
            .members
            .iter()
            .find(|m| m.name == me)
            .map(|m| m.rank)
    }
    fn members(&self) -> Vec<&Member> {
        self.guild
            .iter()
            .flat_map(|g| g.members.iter())
            .filter(|m| m.rank.tab() == self.tab)
            .collect()
    }
    fn can_manage(&self, me: &str, target: &str) -> bool {
        let Some(mine) = self.mine(me) else {
            return false;
        };
        let Some(other) = self
            .guild
            .as_ref()
            .and_then(|g| g.members.iter().find(|m| m.name == target))
        else {
            return false;
        };
        target != me && mine > other.rank && mine >= Rank::Director
    }
    fn open_panel(&mut self) -> &'static str {
        self.open = true;
        "tong_open"
    }
    fn action(&mut self, action: Button, me: &str) -> Option<String> {
        match action {
            Button::Close => {
                self.open = false;
                self.prompt = None;
            }
            Button::Refresh => return Some("tong_open".into()),
            Button::Create if self.guild.is_none() => {
                self.prompt = Some(Prompt::Create {
                    name: String::new(),
                    camp: 0,
                })
            }
            Button::Apply if self.guild.is_none() => {
                self.prompt = Some(Prompt::Apply(String::new()))
            }
            Button::Tab(tab) if tab < 3 => {
                self.tab = tab;
                self.clear_selection();
            }
            Button::Recruit if self.mine(me).is_some_and(|r| r >= Rank::Director) => {
                return Some(format!(
                    "tong_recruit {}",
                    u8::from(!self.guild.as_ref()?.recruiting)
                ));
            }
            Button::Kick | Button::Transfer | Button::Appoint => {
                let target = self.selected.clone()?;
                if !self.can_manage(me, &target) {
                    return None;
                }
                if action == Button::Appoint && self.mine(me) == Some(Rank::Master) {
                    self.prompt = Some(Prompt::Appoint {
                        name: target,
                        rank: Rank::Member,
                    });
                } else if action == Button::Kick {
                    self.prompt = Some(Prompt::Confirm {
                        text: format!("Đuổi {target} khỏi bang?"),
                        command: format!("tong_kick {}", wire_name(&target)?),
                    });
                } else if action == Button::Transfer && self.mine(me) == Some(Rank::Master) {
                    self.prompt = Some(Prompt::Confirm {
                        text: format!("Truyền vị cho {target}?"),
                        command: format!("tong_transfer {}", wire_name(&target)?),
                    });
                }
            }
            Button::Leave if self.mine(me).is_some() => {
                self.prompt = Some(Prompt::Confirm {
                    text: "Rời bang hội?".into(),
                    command: "tong_leave".into(),
                })
            }
            Button::Approve | Button::Reject
                if self.mine(me).is_some_and(|r| r >= Rank::Director) =>
            {
                let name = wire_name(self.applicant.as_ref()?)?;
                return Some(format!(
                    "{} {name}",
                    if action == Button::Approve {
                        "tong_approve"
                    } else {
                        "tong_reject"
                    }
                ));
            }
            _ => {}
        }
        None
    }
    fn confirm(&mut self) -> Option<String> {
        let command = match self.prompt.as_ref()? {
            Prompt::Create { name, camp } if (1..=3).contains(camp) => {
                format!("tong_create {camp} {}", wire_name(name)?)
            }
            Prompt::Apply(name) => format!("tong_apply {}", wire_name(name)?),
            Prompt::Appoint { name, rank } => {
                format!("tong_appoint {} {}", wire_name(name)?, rank.wire())
            }
            Prompt::Confirm { command, .. } => command.clone(),
            _ => return None,
        };
        self.prompt = None;
        Some(command)
    }
}

impl PartialOrd for Rank {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.wire().cmp(&other.wire()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Close,
    Refresh,
    Create,
    Apply,
    Kick,
    Transfer,
    Appoint,
    Leave,
    Recruit,
    Approve,
    Reject,
    Tab(usize),
    Confirm,
    Cancel,
    Camp(u8),
    Rank(Rank),
}

struct Layout(HashMap<String, Section>);
impl Layout {
    fn parse(text: &str) -> Self {
        Self(
            parse_ini(text.trim_start_matches('\u{feff}'))
                .into_iter()
                .map(|s| (s.name.to_ascii_lowercase(), s))
                .collect(),
        )
    }
    fn rect(&self, name: &str) -> Rect4 {
        self.0
            .get(&name.to_ascii_lowercase())
            .map(Section::rect)
            .unwrap_or_default()
    }
    fn image(&self, name: &str) -> Option<&str> {
        self.0
            .get(&name.to_ascii_lowercase())?
            .str("image")
            .filter(|s| !s.is_empty())
    }
}

fn load_layout(files: &crate::files::Files, name: &str) -> Layout {
    Layout::parse(
        &files
            .text(&format!(r"\Ui\ui3\{name}.ini"))
            .unwrap_or_default(),
    )
}
fn px(n: f32) -> Val {
    Val::Px(n * SCALE)
}
fn rect_node(r: Rect4) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(r.x),
        top: px(r.y),
        width: px(r.w),
        height: px(r.h),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}
fn root_node(w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Percent(50.0),
        top: Val::Percent(50.0),
        margin: UiRect {
            left: px(-w / 2.0),
            top: px(-h / 2.0),
            ..default()
        },
        width: px(w),
        height: px(h),
        display: Display::None,
        ..default()
    }
}
#[derive(Component)]
pub(crate) struct Root(u8);
#[derive(Component, Clone, Copy)]
pub(crate) struct Action(u8, Button);
#[derive(Component)]
pub(crate) struct ButtonFrames {
    frames: Vec<Handle<Image>>,
    up: usize,
    down: usize,
    over: usize,
    disabled: usize,
}
#[derive(Component, Clone, Copy)]
pub(crate) enum Label {
    Name,
    Master,
    Camp,
    Count,
    Money,
    Left(usize),
    Right(usize),
    Prompt,
    Entry,
}
#[derive(Component, Clone, Copy)]
pub(crate) struct Row(bool, usize);

fn add_button(
    p: &mut ChildSpawnerCommands,
    layout: &Layout,
    files: &crate::files::Files,
    images: &mut Assets<Image>,
    root: u8,
    section: &str,
    action: Button,
    label: &str,
) {
    let rect = layout.rect(section);
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let frames = layout
        .image(section)
        .map(|path| crate::ui::load_spr_frames(files, images, path))
        .unwrap_or_default();
    if let Some(image) = frames.first() {
        let number = |key: &str, fallback: usize| {
            layout
                .0
                .get(&section.to_ascii_lowercase())
                .and_then(|s| s.num(key))
                .map(|n| n.max(0.0) as usize)
                .unwrap_or(fallback)
        };
        let art = ButtonFrames {
            up: number("up", 0),
            down: number("down", 1),
            over: number("over", 0),
            disabled: number("disableframe", 0),
            frames: frames.clone(),
        };
        p.spawn((
            rect_node(rect),
            ImageNode::new(image.clone()),
            Action(root, action),
            art,
        ));
    } else {
        p.spawn((
            rect_node(rect),
            BackgroundColor(BG),
            BitmapText::label(label, 12.0 * SCALE, TEXT),
            Action(root, action),
        ));
    }
}
fn add_label(p: &mut ChildSpawnerCommands, layout: &Layout, section: &str, label: Label) {
    let r = layout.rect(section);
    if r.w > 0.0 && r.h > 0.0 {
        p.spawn((
            rect_node(r),
            BitmapText::label("", 12.0 * SCALE, GOLD),
            label,
        ));
    }
}
fn background(
    p: &mut ChildSpawnerCommands,
    layout: &Layout,
    files: &crate::files::Files,
    images: &mut Assets<Image>,
    w: f32,
    h: f32,
) {
    let rect = Rect4 {
        x: 0.0,
        y: 0.0,
        w,
        h,
    };
    if let Some(image) = layout
        .image("Main")
        .and_then(|path| crate::ui::load_spr_frame(files, images, path, 0))
    {
        p.spawn((rect_node(rect), ImageNode::new(image)));
    } else {
        p.spawn((rect_node(rect), BackgroundColor(BG)));
    }
}

pub fn spawn_tong_ui(
    commands: &mut Commands,
    files: &crate::files::Files,
    images: &mut Assets<Image>,
) {
    let layout = load_layout(files, "bang_hoi_quan_ly_gioi_dien");
    let appoint = load_layout(files, "bang_hoi_chuc_vi_nhiem_menh");
    let main = layout.rect("Main");
    let w = if main.w > 0.0 { main.w } else { 433.0 };
    let h = if main.h > 0.0 { main.h } else { 463.0 };
    commands
        .spawn((
            root_node(w, h),
            GlobalZIndex(UiLayer::POPUP),
            UiSurface::new(UiSurfaceKind::TongPanel, UiLayer::POPUP),
            UiWindow::new(TONG_MAIN_WINDOW_ID, UiSurfaceKind::TongPanel, UiLayer::POPUP),
            Root(0),
        ))
        .with_children(|p| {
            background(p, &layout, files, images, w, h);
            for (section, label) in [
                ("TextTongName", Label::Name),
                ("TextMasterName", Label::Master),
                ("Faction", Label::Camp),
                ("MemberCount", Label::Count),
                ("Money", Label::Money),
            ] {
                add_label(p, &layout, section, label);
            }
            for (section, btn, name) in [
                ("BtnDirectorList", Button::Tab(0), "Trưởng lão"),
                ("BtnManagerList", Button::Tab(1), "Đội trưởng"),
                ("BtnMemberList", Button::Tab(2), "Bang chúng"),
                ("BtnDismiss", Button::Kick, "Đuổi"),
                ("BtnAssign", Button::Appoint, "Phong chức"),
                ("BtnDemise", Button::Transfer, "Truyền vị"),
                ("BtnLeave", Button::Leave, "Rời bang"),
                ("BtnRecruit", Button::Recruit, "Chiêu mộ"),
                ("BtnApply", Button::Apply, "Xin vào"),
                ("BtnRefresh", Button::Refresh, "Làm mới"),
                ("BtnClose", Button::Close, "Đóng"),
            ] {
                add_button(p, &layout, files, images, 0, section, btn, name);
            }
            for side in 0..2 {
                let r = layout.rect(if side == 0 { "ListLeft" } else { "ListRight" });
                for i in 0..ROWS {
                    let row = Rect4 {
                        y: r.y + i as f32 * (r.h / ROWS as f32),
                        h: r.h / ROWS as f32,
                        ..r
                    };
                    p.spawn((
                        rect_node(row),
                        BackgroundColor(Color::NONE),
                        BitmapText::label("", 12.0 * SCALE, TEXT),
                        Row(side == 1, i),
                        if side == 0 {
                            Label::Left(i)
                        } else {
                            Label::Right(i)
                        },
                    ));
                }
            }
            for (x, btn, label) in [
                (229.0, Button::Approve, "Duyệt"),
                (321.0, Button::Reject, "Từ chối"),
            ] {
                p.spawn((
                    rect_node(Rect4 {
                        x,
                        y: 391.0,
                        w: 64.0,
                        h: 20.0,
                    }),
                    BackgroundColor(BG),
                    BitmapText::label(label, 12.0 * SCALE, TEXT),
                    Action(0, btn),
                ));
            }
            // Available when not in a guild; the original creation window is opened by Lua.
            p.spawn((
                rect_node(Rect4 {
                    x: 135.0,
                    y: 391.0,
                    w: 70.0,
                    h: 20.0,
                }),
                BackgroundColor(BG),
                BitmapText::label("Lập bang", 12.0 * SCALE, TEXT),
                Action(0, Button::Create),
            ));
        });
    let m = appoint.rect("Main");
    let mw = if m.w > 0.0 { m.w } else { 216.0 };
    let mh = if m.h > 0.0 { m.h } else { 290.0 };
    commands
        .spawn((
            root_node(mw, mh),
            GlobalZIndex(UiLayer::POPUP + 3),
            UiSurface::new(UiSurfaceKind::KitWindow, UiLayer::POPUP + 3),
            UiWindow::new(TONG_APPOINT_WINDOW_ID, UiSurfaceKind::KitWindow, UiLayer::POPUP + 3)
                .modal(true),
            Root(1),
        ))
        .with_children(|p| {
            background(p, &appoint, files, images, mw, mh);
            add_label(p, &appoint, "PlayerName", Label::Prompt);
            for (section, btn, label) in [
                ("BtnMember", Button::Rank(Rank::Member), "Bang chúng"),
                ("BtnManager", Button::Rank(Rank::Manager), "Đội trưởng"),
                ("BtnDirector", Button::Rank(Rank::Director), "Trưởng lão"),
                ("BtnConfirm", Button::Confirm, "Xác nhận"),
                ("BtnCancel", Button::Cancel, "Hủy"),
            ] {
                add_button(p, &appoint, files, images, 1, section, btn, label);
            }
        });
    // Creation modal (guild name + 3 camp choices); Apply & Confirm use shared `ui_kit::ModalPrompt`.
    commands
        .spawn((
            root_node(280.0, 165.0),
            GlobalZIndex(UiLayer::POPUP + 3),
            UiSurface::new(UiSurfaceKind::KitWindow, UiLayer::POPUP + 3),
            UiWindow::new(TONG_CREATE_WINDOW_ID, UiSurfaceKind::KitWindow, UiLayer::POPUP + 3)
                .modal(true),
            Root(2),
            BackgroundColor(BG),
        ))
        .with_children(|p| {
            p.spawn((
                rect_node(Rect4 {
                    x: 8.0,
                    y: 8.0,
                    w: 264.0,
                    h: 34.0,
                }),
                BitmapText::label("", 14.0 * SCALE, GOLD),
                Label::Prompt,
            ));
            p.spawn((
                rect_node(Rect4 {
                    x: 12.0,
                    y: 47.0,
                    w: 256.0,
                    h: 24.0,
                }),
                BackgroundColor(Color::srgba(0.04, 0.04, 0.04, 1.0)),
                BitmapText::label("", 12.0 * SCALE, TEXT),
                Label::Entry,
            ));
            for (i, label) in ["Chính", "Tà", "Trung lập"].into_iter().enumerate() {
                p.spawn((
                    rect_node(Rect4 {
                        x: 10.0 + i as f32 * 88.0,
                        y: 83.0,
                        w: 82.0,
                        h: 23.0,
                    }),
                    BackgroundColor(BG),
                    BitmapText::label(label, 12.0 * SCALE, TEXT),
                    Action(2, Button::Camp(i as u8 + 1)),
                ));
            }
            for (x, action, label) in [
                (12.0, Button::Confirm, "Xác nhận"),
                (145.0, Button::Cancel, "Hủy"),
            ] {
                p.spawn((
                    rect_node(Rect4 {
                        x,
                        y: 127.0,
                        w: 123.0,
                        h: 25.0,
                    }),
                    BackgroundColor(BG),
                    BitmapText::label(label, 12.0 * SCALE, TEXT),
                    Action(2, action),
                ));
            }
        });
}

impl TongState {
    fn root_visible(&self, root: u8) -> bool {
        if !self.open {
            return false;
        }
        match root {
            0 => true,
            1 => matches!(self.prompt, Some(Prompt::Appoint { .. })),
            _ => matches!(self.prompt, Some(Prompt::Create { .. })),
        }
    }

    fn is_kit_modal_prompt(&self) -> bool {
        matches!(self.prompt, Some(Prompt::Apply(_) | Prompt::Confirm { .. }))
    }

    fn button_visible(&self, root: u8, b: Button, me: &str, modal: bool) -> bool {
        if !self.root_visible(root) {
            return false;
        }
        if modal {
            if root == 0 {
                return false;
            }
            return match b {
                Button::Confirm | Button::Cancel => self.prompt.is_some(),
                Button::Camp(_) => matches!(self.prompt, Some(Prompt::Create { .. })),
                Button::Rank(_) => matches!(self.prompt, Some(Prompt::Appoint { .. })),
                _ => false,
            };
        }
        if root != 0 {
            return false;
        }
        let in_guild = self.guild.is_some();
        match b {
            Button::Close => true,
            Button::Refresh => self.applicant.is_none(),
            Button::Create | Button::Apply => !in_guild,
            Button::Tab(_) => in_guild,
            Button::Kick => self.mine(me).is_some_and(|r| r >= Rank::Director),
            Button::Transfer | Button::Appoint => {
                self.mine(me) == Some(Rank::Master) && self.applicant.is_none()
            }
            Button::Leave => {
                in_guild
                    && self.applicant.is_none()
                    && self.mine(me).is_some_and(|r| r != Rank::Master)
            }
            Button::Recruit => self.mine(me).is_some_and(|r| r >= Rank::Director),
            Button::Approve | Button::Reject => {
                self.applicant.is_some() && self.mine(me).is_some_and(|r| r >= Rank::Director)
            }
            _ => false,
        }
    }

    fn button_enabled(&self, b: Button, me: &str) -> bool {
        if matches!(b, Button::Kick | Button::Transfer | Button::Appoint) {
            return self
                .selected
                .as_deref()
                .is_some_and(|s| self.can_manage(me, s));
        }
        true
    }

    fn click(&mut self, b: Button, me: &str) -> Option<String> {
        match b {
            Button::Cancel => self.prompt = None,
            Button::Confirm => return self.confirm(),
            Button::Camp(c) => {
                if let Some(Prompt::Create { camp, .. }) = &mut self.prompt {
                    *camp = c;
                }
            }
            Button::Rank(r) => {
                if let Some(Prompt::Appoint { rank, .. }) = &mut self.prompt {
                    *rank = r;
                }
            }
            _ => return self.action(b, me),
        }
        None
    }

    fn edit(&mut self, key: &KeyboardInput) -> Option<String> {
        let Some(Prompt::Create { name, .. }) = self.prompt.as_mut() else {
            return None;
        };
        let mut field = TextField::new().with_max_chars(16).with_initial(name.clone());
        match field.handle_key(key) {
            InputOutcome::Submit => self.confirm(),
            InputOutcome::Changed => {
                field.value.retain(|c| c != '_');
                *name = field.value;
                None
            }
            InputOutcome::Cancel | InputOutcome::Unchanged => None,
        }
    }

    fn row_text(&self, right: bool, row: usize, me: &str) -> (String, bool) {
        if right {
            if !self.mine(me).is_some_and(|r| r >= Rank::Director) {
                return (String::new(), false);
            }
            let name = self
                .guild
                .as_ref()
                .and_then(|g| g.applicants.get(row + self.right_list.offset));
            (
                name.cloned().unwrap_or_default(),
                name.is_some_and(|n| self.applicant.as_ref() == Some(n)),
            )
        } else {
            let member = self.members().get(row + self.left_list.offset).copied();
            (
                member.map(|m| m.name.clone()).unwrap_or_default(),
                member.is_some_and(|m| self.selected.as_ref() == Some(&m.name)),
            )
        }
    }
    fn select_row(&mut self, right: bool, row: usize, me: &str) {
        if right {
            if self.mine(me).is_some_and(|r| r >= Rank::Director) {
                self.applicant = self
                    .guild
                    .as_ref()
                    .and_then(|g| g.applicants.get(row + self.right_list.offset))
                    .cloned();
                if self.applicant.is_some() {
                    self.selected = None;
                }
            }
        } else {
            self.selected = self
                .members()
                .get(row + self.left_list.offset)
                .map(|m| m.name.clone());
            if self.selected.is_some() {
                self.applicant = None;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn update_tong_ui(
    f: Res<Form>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut keyboard: MessageReader<KeyboardInput>,
    mut wheel: MessageReader<MouseWheel>,
    mut prompt_results: MessageReader<ModalPromptResult>,
    mut win_closed: MessageReader<UiWindowClosed>,
    mut pointer: ResMut<UiPointerState>,
    mut kb_focus: ResMut<UiKeyboardFocus>,
    mut modal_prompt: ResMut<ModalPromptState>,
    net: Res<Net>,
    mut chat: ResMut<crate::chat_ui::ChatState>,
    dialog: Res<crate::dialog_ui::DialogState>,
    mut state: ResMut<TongState>,
    buttons: Query<(&Action, &ComputedNode, &UiGlobalTransform)>,
    rows: Query<(&Row, &ComputedNode, &UiGlobalTransform)>,
) {
    if !f.in_game {
        state.open = false;
        state.prompt = None;
        state.modal_dispatched = false;
        kb_focus.release(KeyboardFocusOwner::TongPrompt);
        keyboard.clear();
        wheel.clear();
        prompt_results.clear();
        win_closed.clear();
        return;
    }

    // Handle `Esc` closures for Tong `UiWindow`s (main panel, Appoint modal, Create modal).
    for ev in win_closed.read() {
        match ev.id {
            TONG_MAIN_WINDOW_ID => {
                state.open = false;
                state.prompt = None;
                state.modal_dispatched = false;
            }
            TONG_APPOINT_WINDOW_ID | TONG_CREATE_WINDOW_ID => {
                state.prompt = None;
                state.modal_dispatched = false;
            }
            _ => {}
        }
    }

    // Consume shared `ui_kit::ModalPrompt` results for `Apply` and `Confirm`.
    for ev in prompt_results.read() {
        if ev.tag == TONG_APPLY_PROMPT_TAG {
            state.modal_dispatched = false;
            if let Some(PromptValue::Text(name)) = &ev.value {
                state.prompt = Some(Prompt::Apply(name.clone()));
                if let Some(cmd) = state.confirm() {
                    let _ = net.tx.send(cmd);
                }
            } else {
                state.prompt = None;
            }
        } else if ev.tag == TONG_CONFIRM_PROMPT_TAG {
            state.modal_dispatched = false;
            if matches!(ev.value, Some(PromptValue::Confirmed)) {
                if let Some(cmd) = state.confirm() {
                    let _ = net.tx.send(cmd);
                }
            } else {
                state.prompt = None;
            }
        }
    }

    // If membership changed externally and cleared `state.prompt`, dismiss our active ModalPrompt.
    if !state.is_kit_modal_prompt() && state.modal_dispatched {
        state.modal_dispatched = false;
        if modal_prompt
            .active
            .as_ref()
            .is_some_and(|a| matches!(a.tag, TONG_APPLY_PROMPT_TAG | TONG_CONFIRM_PROMPT_TAG))
        {
            modal_prompt.cancel();
        }
    }

    let toggle_requested = std::mem::take(&mut chat.tong_toggle);
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let requested = ctrl
        && !alt
        && keys.just_pressed(KeyCode::KeyP)
        && !kb_focus.is_blocked()
        && !dialog.open
        && !dialog.dead
        && pointer.active_modal.is_none();
    if requested || toggle_requested {
        if state.open {
            state.open = false;
            state.prompt = None;
            state.modal_dispatched = false;
        } else {
            let cmd = state.open_panel();
            let _ = net.tx.send(cmd.into());
        }
    }

    // Sync `Prompt::Create` keyboard focus via `UiKeyboardFocus`.
    let creating = state.open && matches!(state.prompt, Some(Prompt::Create { .. }));
    if creating {
        kb_focus.claim(KeyboardFocusOwner::TongPrompt);
        for key in keyboard.read() {
            if let Some(cmd) = state.edit(key) {
                let _ = net.tx.send(cmd);
            }
        }
    } else {
        kb_focus.release(KeyboardFocusOwner::TongPrompt);
        keyboard.clear();
    }

    // Dispatch `Prompt::Apply` / `Prompt::Confirm` into shared `ui_kit::ModalPrompt`.
    if state.open && state.is_kit_modal_prompt() && !state.modal_dispatched {
        match &state.prompt {
            Some(Prompt::Apply(initial)) => {
                modal_prompt.open_text(
                    TONG_APPLY_PROMPT_TAG,
                    "Tên bang muốn xin vào",
                    TextField::new().with_max_chars(16).with_initial(initial.clone()),
                );
                state.modal_dispatched = true;
            }
            Some(Prompt::Confirm { text, .. }) => {
                modal_prompt.open_confirm(TONG_CONFIRM_PROMPT_TAG, "Bang hội", text.clone());
                state.modal_dispatched = true;
            }
            _ => {}
        }
    }

    let modal = state.prompt.is_some();
    if state.is_kit_modal_prompt() {
        wheel.clear();
        return;
    }
    let surface = if modal {
        UiSurfaceKind::KitWindow
    } else {
        UiSurfaceKind::TongPanel
    };
    if !state.open || !pointer.allows(surface) {
        wheel.clear();
        return;
    }
    let phys_cursor = pointer.cursor_phys;
    if !modal {
        let scroll_side = rows
            .iter()
            .find(|(_, n, t)| hit_test_opt(phys_cursor, n, t))
            .map(|(r, _, _)| r.0);
        let delta = wheel_line_delta(&mut wheel);
        if let Some(right) = scroll_side {
            let total = if right {
                state.guild.as_ref().map_or(0, |g| g.applicants.len())
            } else {
                state.members().len()
            };
            let list = if right {
                &mut state.right_list
            } else {
                &mut state.left_list
            };
            list.set_total(total);
            list.scroll_wheel(delta);
        }
    } else {
        wheel.clear();
    }
    if !mouse.just_released(MouseButton::Left) || !pointer.allows_left(surface) {
        return;
    }
    if let Some((a, _, _)) = buttons.iter().find(|(a, n, t)| {
        state.button_visible(a.0, a.1, &f.role, modal)
            && state.button_enabled(a.1, &f.role)
            && hit_test_opt(phys_cursor, n, t)
    }) {
        pointer.consume_left();
        if let Some(cmd) = state.click(a.1, &f.role) {
            let _ = net.tx.send(cmd);
        }
    } else if !modal {
        if let Some((r, _, _)) = rows.iter().find(|(_, n, t)| hit_test_opt(phys_cursor, n, t)) {
            pointer.consume_left();
            state.select_row(r.0, r.1, &f.role);
        }
    }
}

pub fn sync_tong_ui(
    f: Res<Form>,
    state: Res<TongState>,
    pointer: Res<UiPointerState>,
    mut roots: Query<(&Root, &mut UiWindow, &mut Node), (Without<Action>, Without<Label>)>,
    mut buttons: Query<
        (
            &Action,
            &mut Node,
            Option<&ButtonFrames>,
            Option<&mut ImageNode>,
            Option<&mut BackgroundColor>,
            &ComputedNode,
            &UiGlobalTransform,
        ),
        (Without<Root>, Without<Label>),
    >,
    mut labels: Query<
        (
            &Label,
            &mut BitmapText,
            &mut Node,
            Option<&mut BackgroundColor>,
        ),
        (Without<Root>, Without<Action>),
    >,
) {
    for (root, mut win, mut node) in &mut roots {
        let vis = state.root_visible(root.0);
        if win.open != vis {
            win.open = vis;
        }
        node.display = if vis { Display::Flex } else { Display::None };
    }
    for (action, mut node, art, image, bg, bounds, transform) in &mut buttons {
        let root = action.0;
        let b = action.1;
        let modal_button = root != 0;
        let visible = state.button_visible(root, b, &f.role, modal_button);
        node.display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        let checked = match b {
            Button::Tab(i) => state.tab == i,
            Button::Recruit => state.guild.as_ref().is_some_and(|g| g.recruiting),
            Button::Camp(c) => {
                matches!(state.prompt, Some(Prompt::Create { camp, .. }) if camp == c)
            }
            Button::Rank(r) => {
                matches!(state.prompt, Some(Prompt::Appoint { rank, .. }) if rank == r)
            }
            _ => false,
        };
        if let Some(mut bg) = bg {
            bg.0 = if checked { SELECT } else { BG };
        }
        if let (Some(art), Some(mut image)) = (art, image) {
            let hot = pointer
                .cursor_phys
                .is_some_and(|pt| bounds.contains_point(*transform, pt));
            let enabled = state.button_enabled(b, &f.role);
            let index = if !enabled {
                art.disabled
            } else if checked {
                art.down
            } else if hot {
                art.over
            } else {
                art.up
            };
            if let Some(frame) = art.frames.get(index) {
                if image.image != *frame {
                    image.image = frame.clone();
                }
            }
        }
    }
    for (label, mut text, mut node, bg) in &mut labels {
        let g = state.guild.as_ref();
        let (value, selected) = match *label {
            Label::Name => (g.map_or(String::new(), |g| g.name.clone()), false),
            Label::Master => (g.map_or(String::new(), |g| g.master.clone()), false),
            Label::Camp => (
                g.map_or(String::new(), |g| {
                    match g.camp {
                        1 => "Chính",
                        2 => "Tà",
                        _ => "Trung lập",
                    }
                    .into()
                }),
                false,
            ),
            Label::Count => (
                g.map_or(String::new(), |g| g.members.len().to_string()),
                false,
            ),
            Label::Money => (g.map_or(String::new(), |g| g.money.to_string()), false),
            Label::Left(i) => state.row_text(false, i, &f.role),
            Label::Right(i) => state.row_text(true, i, &f.role),
            Label::Prompt => (
                match &state.prompt {
                    Some(Prompt::Create { .. }) => "Tên và phe bang hội".into(),
                    Some(Prompt::Apply(_)) => "Tên bang muốn xin vào".into(),
                    Some(Prompt::Appoint { name, .. }) => format!("Phong chức: {name}"),
                    Some(Prompt::Confirm { text, .. }) => text.clone(),
                    None => String::new(),
                },
                false,
            ),
            Label::Entry => (
                match &state.prompt {
                    Some(Prompt::Create { name, .. }) | Some(Prompt::Apply(name)) => name.clone(),
                    _ => String::new(),
                },
                false,
            ),
        };
        if text.text != value {
            text.text = value;
        }
        if let Some(mut bg) = bg {
            bg.0 = if selected { SELECT } else { Color::NONE };
        }
        if matches!(*label, Label::Entry) {
            node.display = if matches!(state.prompt, Some(Prompt::Create { .. } | Prompt::Apply(_)))
            {
                Display::Flex
            } else {
                Display::None
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guild() -> TongState {
        let mut t = TongState::default();
        for line in [
            "tong_state Hoa_Son Master 1 200 1",
            "tong_member 3 Master",
            "tong_member 2 Director",
            "tong_member 1 Manager",
            "tong_member 0 Member",
            "tong_applicant New_Player",
            "tong_end",
        ] {
            assert!(t.handle_line(line));
        }
        t
    }

    #[test]
    fn snapshots_are_atomic_and_rank_tabs_are_distinct() {
        let mut t = guild();
        assert_eq!(t.members().len(), 2);
        t.action(Button::Tab(1), "Master");
        assert_eq!(t.members()[0].name, "Manager");
        t.handle_line("tong_state invalid");
        t.handle_line("tong_end");
        assert_eq!(t.guild.as_ref().unwrap().name, "Hoa Son");
        t.handle_line("tong_state Other Master 1 0 0");
        t.handle_line("tong_member 9 Invalid");
        t.handle_line("tong_end");
        assert_eq!(t.guild.as_ref().unwrap().name, "Hoa Son");
        assert!(t.can_manage("Master", "Member"));
        assert!(!t.can_manage("Director", "Master"));
    }

    #[test]
    fn commands_require_selection_and_confirmation() {
        let mut t = guild();
        t.select_row(false, 1, "Master");
        assert!(t.action(Button::Transfer, "Director").is_none());
        assert!(t.prompt.is_none());
        t.action(Button::Appoint, "Master");
        assert!(matches!(t.prompt, Some(Prompt::Appoint { .. })));
        t.click(Button::Rank(Rank::Manager), "Master");
        assert_eq!(t.confirm().as_deref(), Some("tong_appoint Director 1"));
        t.select_row(true, 0, "Master");
        assert_eq!(
            t.action(Button::Approve, "Master").as_deref(),
            Some("tong_approve New_Player")
        );
        assert!(t.action(Button::Approve, "Member").is_none());
    }

    #[test]
    fn incomplete_or_inconsistent_snapshots_preserve_current_guild() {
        let mut t = guild();
        let original = t.guild.clone();
        for lines in [
            vec!["tong_state Other Master 1 10 1", "tong_end"],
            vec!["tong_state Other Master 1 10 1", "tong_member 3 Other", "tong_end"],
            vec!["tong_state Other Master 1 10 1", "tong_member 3 Master", "tong_member 3 Other", "tong_end"],
            vec!["tong_state Other Master 1 10 1", "tong_member 3 Master", "tong_applicant Master", "tong_end"],
            vec!["tong_state Other Master 1 10 1", "tong_member 3 Master", "tong_end extra"],
            vec!["tong_none extra"],
        ] {
            for line in lines { assert!(t.handle_line(line)); }
            assert_eq!(t.guild, original);
        }
    }

    #[test]
    fn membership_changes_cancel_pending_management_actions() {
        let mut t = guild();
        t.select_row(false, 1, "Master");
        t.action(Button::Appoint, "Master");
        assert!(t.prompt.is_some());
        for line in ["tong_state Hoa_Son Master 1 200 1", "tong_member 3 Master", "tong_end"] {
            t.handle_line(line);
        }
        assert!(t.prompt.is_none());
        assert!(t.confirm().is_none());
        assert!(wire_name("Hoa\tSon").is_none());
        assert!(wire_name("Hoa\u{a0}Son").is_none());
    }

    #[test]
    fn creation_requires_valid_name_and_camp() {
        let mut t = TongState::default();
        t.action(Button::Create, "Me");
        assert!(t.confirm().is_none());
        t.prompt = Some(Prompt::Create {
            name: "Hoa Son".into(),
            camp: 2,
        });
        assert_eq!(t.confirm().as_deref(), Some("tong_create 2 Hoa_Son"));
        assert!(wire_name("bad_name").is_none());
    }

    #[test]
    fn systems_run_with_disjoint_ui_queries() {
        let mut app = App::new();
        app.init_resource::<Form>()
            .init_resource::<TongState>()
            .init_resource::<UiPointerState>();
        app.add_systems(Update, sync_tong_ui);
        app.update();
    }

    #[test]
    fn reject_hides_refresh_and_modal_roots_are_mutually_exclusive() {
        let mut t = guild();
        t.open = true;
        assert!(t.button_visible(0, Button::Refresh, "Master", false));
        assert!(!t.button_visible(0, Button::Reject, "Master", false));
        t.select_row(true, 0, "Master");
        assert!(!t.button_visible(0, Button::Refresh, "Master", false));
        assert!(t.button_visible(0, Button::Reject, "Master", false));

        t.select_row(false, 1, "Master");
        t.action(Button::Appoint, "Master");
        assert!(t.button_visible(1, Button::Confirm, "Master", true));
        assert!(!t.button_visible(2, Button::Confirm, "Master", true));

        t.prompt = Some(Prompt::Create {
            name: "Hoa Son".into(),
            camp: 1,
        });
        assert!(!t.button_visible(1, Button::Confirm, "Master", true));
        assert!(t.button_visible(2, Button::Confirm, "Master", true));

        // Apply & Confirm are delegated to shared `ui_kit::ModalPrompt`, so neither legacy modal root shows.
        t.prompt = Some(Prompt::Confirm {
            text: "Confirm".into(),
            command: "tong_leave".into(),
        });
        assert!(t.is_kit_modal_prompt());
        assert!(!t.button_visible(1, Button::Confirm, "Master", true));
        assert!(!t.button_visible(2, Button::Confirm, "Master", true));

        t.action(Button::Close, "Master");
        assert!(!t.open);
        assert!(t.prompt.is_none());
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn shxt_layout_contains_required_controls() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let files = crate::files::Files::scan(&root);
        let main = load_layout(&files, "bang_hoi_quan_ly_gioi_dien");
        let appoint = load_layout(&files, "bang_hoi_chuc_vi_nhiem_menh");
        for section in [
            "Main",
            "ListLeft",
            "ListRight",
            "BtnAssign",
            "BtnDemise",
            "BtnLeave",
            "BtnRecruit",
        ] {
            assert!(main.rect(section).w > 0.0, "{section}");
        }
        for section in [
            "Main",
            "BtnMember",
            "BtnManager",
            "BtnDirector",
            "BtnConfirm",
            "BtnCancel",
        ] {
            assert!(appoint.rect(section).w > 0.0, "{section}");
        }
    }

    #[test]
    fn layout_reads_bom_and_button_rectangles() {
        let layout = Layout::parse("\u{feff}[Main]\nWidth=433\nHeight=463\n[BtnLeave]\nLeft=229\nTop=391\nWidth=64\nHeight=20");
        assert_eq!(layout.rect("Main").w, 433.0);
        assert!(layout.rect("BtnLeave").contains(Vec2::new(230.0, 392.0)));
    }
}
