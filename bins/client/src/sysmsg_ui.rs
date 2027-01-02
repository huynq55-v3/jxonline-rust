//! Authentic SHXT 2006 bottom-right system notification center (`KUiSysMsgCentre`, `系统消息.ini`).
//!
//! RE reference: `re/dump/game_y_unpacked.exe` (`0x43ff30..0x44151c`, `RE.md` Phần 30):
//! - Single `24×24` circular notification button at the bottom-right corner above the HUD bar,
//!   displaying the highest-priority pending icon (`\Spr\Ui\系统消息图标\*.spr`, 2 frames:
//!   green ↔ red/amber blink for actionable messages, static frame 0 for info-only notices).
//! - Hovering the button reveals `[MsgText]` (`Color=0,255,0`, `Font=12`) on a translucent dark bar.
//! - Left-click pops the confirmation dialog (`Đồng ý` / `Cự tuyệt` / `Xem nhẹ`) or opens the
//!   target window (`F3`+`F5` on level-up, `F12` on quest update).
//! - Right-click (`0x440338`) silently dismisses the top message without replying to the server.
//! - Info-only notices (`byConfirmType == 1`) auto-expire after `(priority + 1) * 30s`;
//!   actionable invites (`FriendInvite`, `TeamInvite`, `TradeInvite`) persist until handled.

use bevy::prelude::*;

use crate::audio::{Audio, UiSound};
use crate::bitmap_font::{Align, BitmapText, UiFont};
use crate::files::Files;
use crate::friend_ui::wire_token;
use crate::hud_ui::{InGameUiState, UiBlocker};
use crate::quest_ui::QuestJournalState;
use crate::ui::{load_spr_frame, load_spr_frames, Ini};
use crate::ui_kit::{hit_test_opt, set_node_visible, sync_window_node, UiWindow};
use crate::ui_manager::{BOTTOM_HUD_H, UiLayer, UiPointerState, UiSurface, UiSurfaceKind};
use crate::{Form, Net};

/// Default expiry interval for non-actionable `SMCT_NONE` messages (`0x440047`: `0x7530 = 30000ms`).
pub const SYSMSG_DISAPPEAR_SECS: f64 = 30.0;
const ICON_SCALE: f32 = 1.24;
const ICON_SIZE_PX: f32 = 30.0; // (24.0 * 1.24).round()
const BLINK_HZ: f32 = 2.2;
const CONTAINER_W: f32 = 280.0;
const CONTAINER_H: f32 = 54.0;
const CONTAINER_RIGHT: f32 = 12.0;
pub const CONTAINER_BOTTOM: f32 = BOTTOM_HUD_H + 8.0;
/// `KUiInformation3` (`提示3.ini`, `0x4337a0`): slim single-row confirm bar anchored directly above the bottom-right icon.
pub const CONFIRM_BAR_BOTTOM: f32 = CONTAINER_BOTTOM + ICON_SIZE_PX + 6.0;
const ICON_LAYER: i32 = UiLayer::HUD_QUICKBAR + 2;

const COLOR_MSG_TEXT: Color = Color::srgb_u8(0, 255, 0);
/// Exact `提示3.ini` `[Info]` color (`202, 230, 171`).
const COLOR_DIALOG_TEXT: Color = Color::srgb_u8(202, 230, 171);
/// Exact `提示3.ini` `[FirstBtn]`/`[SecondBtn]`/`[BtnClose]` normal & hover colors.
const COLOR_BTN_TEXT: Color = Color::srgb_u8(255, 252, 178);
const COLOR_BTN_OVER: Color = Color::srgb_u8(255, 253, 122);
const COLOR_BTN_OVER_BORDER: Color = Color::srgb_u8(255, 0, 0);
/// `提示3.ini` `[Main]`: `Image=\Spr\Ui3\npc对话条\对话条2.spr` (433×120 jade-lattice frame).
const SPR_CONFIRM_BG: &str = r"\Spr\Ui3\npc对话条\对话条2.spr";
const BORDER_GOLD: Color = Color::srgba(0.72, 0.60, 0.34, 0.82);
const BTN_BG: Color = Color::NONE;
const BTN_HOVER_BG: Color = Color::srgba(0.55, 0.47, 0.39, 0.40);
const HOVER_TEXT_BG: Color = Color::srgba(0.0, 30.0 / 255.0, 19.0 / 255.0, 0.86);

/// Authentic SHXT 2006 `SYS_MESSAGE_TYPE` icon slots from `Ui/ui3/系统消息.ini`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SysMsgIcon {
    /// `MsgIcon_1`: `系统.spr` (yellow `!`).
    System = 0,
    /// `MsgIcon_2`: `升级.spr` (level-up person + up arrow).
    Player = 1,
    /// `MsgIcon_3`: `组队.spr` (two people — party invite/apply).
    Team = 2,
    /// `MsgIcon_4`: `聊天.spr` (envelope — friend invite/chat).
    Friend = 3,
    /// `MsgIcon_5`: `任务.spr` (quest emblem).
    Mission = 4,
    /// `MsgIcon_6`: `帮会.spr` (guild banner).
    Tong = 5,
    /// `MsgIcon_7`: `交易.spr` (money pouch — trade invite).
    Trade = 6,
}

impl SysMsgIcon {
    pub const ALL: [Self; 7] = [
        Self::System,
        Self::Player,
        Self::Team,
        Self::Friend,
        Self::Mission,
        Self::Tong,
        Self::Trade,
    ];

    pub fn ini_section(self) -> &'static str {
        match self {
            Self::System => "MsgIcon_1",
            Self::Player => "MsgIcon_2",
            Self::Team => "MsgIcon_3",
            Self::Friend => "MsgIcon_4",
            Self::Mission => "MsgIcon_5",
            Self::Tong => "MsgIcon_6",
            Self::Trade => "MsgIcon_7",
        }
    }

    pub fn default_spr(self) -> &'static str {
        match self {
            Self::System => r"\Spr\Ui\系统消息图标\系统.spr",
            Self::Player => r"\Spr\Ui\系统消息图标\升级.spr",
            Self::Team => r"\Spr\Ui\系统消息图标\组队.spr",
            Self::Friend => r"\Spr\Ui\系统消息图标\聊天.spr",
            Self::Mission => r"\Spr\Ui\系统消息图标\任务.spr",
            Self::Tong => r"\Spr\Ui\系统消息图标\帮会.spr",
            Self::Trade => r"\Spr\Ui\系统消息图标\交易.spr",
        }
    }
}

/// Action executed when the player left-clicks the bottom-right icon (`KUiSysMsgCentre::PopupMsg`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SysMsgAction {
    /// `byConfirmType = 1` (`SMCT_NONE`): static icon, auto-expires after `(priority + 1) * 30s`.
    InfoOnly,
    /// `byConfirmType = 6` (`SMCT_UI_ATTRIBUTE_SKILL`): opens Status (`F3`) + Skills (`F5`).
    OpenAttributeSkill,
    /// Opens Quest Journal (`F12`).
    OpenQuest,
    /// `byConfirmType = 7` (`SMCT_UI_TEAM_INVITE`): opens 3-button confirm for party invite.
    TeamInvite { leader_id: u32, leader_name: String },
    /// Join application sent to a recruiting leader (`team_apply_req` -> `team_reply_apply`).
    TeamApply { applicant_id: u32, applicant_name: String },
    /// `byConfirmType = 11` (`SMCT_UI_FRIEND_INVITE`): opens 3-button confirm for friend invite.
    FriendInvite { requester: String },
    /// `byConfirmType = 12` (`SMCT_UI_TRADE`): opens 3-button confirm for trade request.
    TradeInvite { peer_name: String },
}

impl SysMsgAction {
    /// Whether the icon blinks between Frame 0 and Frame 1 (`0x441387`: `byConfirmType != 1`).
    pub fn blinks(&self) -> bool {
        !matches!(self, Self::InfoOnly)
    }

    /// Whether left-clicking opens the 3-button (`Đồng ý` / `Cự tuyệt` / `Xem nhẹ`) modal dialog.
    pub fn needs_confirm(&self) -> bool {
        matches!(
            self,
            Self::TeamInvite { .. }
                | Self::TeamApply { .. }
                | Self::FriendInvite { .. }
                | Self::TradeInvite { .. }
        )
    }

    /// Wire command sent on `Accept` (`Đồng ý`) / `Refuse` (`Cự tuyệt`) / `Ignore` (`Xem nhẹ`).
    /// Matches `KUiSysMsgCentre::OnConfirmOperFinished` (`0x4404e0`): `Ignore` never sends a command.
    pub fn confirm_command(&self, choice: SysMsgConfirmBtn) -> Option<String> {
        if choice == SysMsgConfirmBtn::Ignore {
            return None;
        }
        let accept = choice == SysMsgConfirmBtn::Accept;
        match self {
            Self::TeamInvite { leader_id, .. } => {
                Some(format!("team_reply {leader_id} {}", u8::from(accept)))
            }
            Self::TeamApply { applicant_id, .. } => {
                Some(format!("team_reply_apply {applicant_id} {}", u8::from(accept)))
            }
            Self::FriendInvite { requester } => {
                let tok = wire_token(requester);
                (!tok.is_empty()).then(|| {
                    if accept {
                        format!("friend_accept {tok}")
                    } else {
                        format!("friend_refuse {tok}")
                    }
                })
            }
            Self::TradeInvite { .. } => {
                Some(if accept { "trade_accept" } else { "trade_decline" }.into())
            }
            Self::InfoOnly | Self::OpenAttributeSkill | Self::OpenQuest => None,
        }
    }
}

/// One queued notification in `KUiSysMsgCentre`.
#[derive(Clone, Debug, PartialEq)]
pub struct SysMsgItem {
    pub icon: SysMsgIcon,
    pub text: String,
    pub priority: u8,
    pub action: SysMsgAction,
    pub arrived_at: f64,
}

impl SysMsgItem {
    /// Expiration duration in seconds for `InfoOnly` messages (`0x440778`).
    pub fn expire_secs(&self) -> Option<f64> {
        matches!(self.action, SysMsgAction::InfoOnly)
            .then_some((self.priority as f64 + 1.0) * SYSMSG_DISAPPEAR_SECS)
    }
}

/// Runtime state of `KUiSysMsgCentre`.
#[derive(Resource, Default, Debug)]
pub struct SysMsgState {
    pub queue: Vec<SysMsgItem>,
    /// Confirmation dialog currently open after the player left-clicked the icon.
    pub active_confirm: Option<SysMsgItem>,
    hovered_icon: bool,
    hovered_btn: Option<SysMsgConfirmBtn>,
}

impl SysMsgState {
    pub fn clear(&mut self) {
        self.queue.clear();
        self.active_confirm = None;
        self.hovered_icon = false;
        self.hovered_btn = None;
    }

    /// Enqueues a notification with authentic SHXT deduplication (`FilterSameMsg` `0x440950`).
    /// Returns `true` if inserted, `false` if filtered as duplicate.
    pub fn push(&mut self, item: SysMsgItem) -> bool {
        let same = |other: &SysMsgItem| {
            other.icon == item.icon && other.action == item.action && other.text == item.text
        };
        if self.active_confirm.as_ref().is_some_and(same) || self.queue.iter().any(same) {
            return false;
        }
        self.queue.push(item);
        true
    }

    /// `byConfirmType = 11`: `"%s hy vọng cùng với Bạn trở thành hảo hữu"` (`0x53a1c0`).
    pub fn push_friend_invite(&mut self, requester: impl Into<String>, now: f64) -> bool {
        let requester = requester.into();
        self.push(SysMsgItem {
            icon: SysMsgIcon::Friend,
            text: format!("{requester} hy vọng cùng với Bạn trở thành hảo hữu"),
            priority: 2,
            action: SysMsgAction::FriendInvite { requester },
            arrived_at: now,
        })
    }

    /// `byConfirmType = 7`: `"%s mời Bạn gia nhập nhóm của họ"` (`0x53a210`).
    pub fn push_team_invite(
        &mut self,
        leader_id: u32,
        leader_name: impl Into<String>,
        now: f64,
    ) -> bool {
        let leader_name = leader_name.into();
        self.push(SysMsgItem {
            icon: SysMsgIcon::Team,
            text: format!("{leader_name} mời Bạn gia nhập nhóm của họ"),
            priority: 2,
            action: SysMsgAction::TeamInvite {
                leader_id,
                leader_name,
            },
            arrived_at: now,
        })
    }

    /// Party join application queued for the recruiting leader (`team_apply_req`).
    pub fn push_team_apply(
        &mut self,
        applicant_id: u32,
        applicant_name: impl Into<String>,
        now: f64,
    ) -> bool {
        let applicant_name = applicant_name.into();
        self.push(SysMsgItem {
            icon: SysMsgIcon::Team,
            text: format!("{applicant_name} xin gia nhập nhóm của Bạn"),
            priority: 2,
            action: SysMsgAction::TeamApply {
                applicant_id,
                applicant_name,
            },
            arrived_at: now,
        })
    }

    /// `byConfirmType = 12`: `"%s hy vọng cùng với Bạn giao dịch"` (`0x53a19c`).
    pub fn push_trade_invite(&mut self, peer_name: impl Into<String>, now: f64) -> bool {
        let peer_name = peer_name.into();
        self.push(SysMsgItem {
            icon: SysMsgIcon::Trade,
            text: format!("{peer_name} hy vọng cùng với Bạn giao dịch"),
            priority: 2,
            action: SysMsgAction::TradeInvite { peer_name },
            arrived_at: now,
        })
    }

    /// Clears pending/active trade invites when a trade session opens or closes.
    pub fn clear_trade_invites(&mut self) {
        self.queue
            .retain(|it| !matches!(it.action, SysMsgAction::TradeInvite { .. }));
        if self
            .active_confirm
            .as_ref()
            .is_some_and(|it| matches!(it.action, SysMsgAction::TradeInvite { .. }))
        {
            self.active_confirm = None;
        }
    }

    /// `byConfirmType = 6`: Level-up notification (`升级.spr`), click opens `F3` + `F5`.
    pub fn push_level_up(&mut self, level: i32, now: f64) -> bool {
        // Replace any older level-up notification so rapid multi-leveling stays clean.
        self.queue
            .retain(|it| !matches!(it.action, SysMsgAction::OpenAttributeSkill));
        self.push(SysMsgItem {
            icon: SysMsgIcon::Player,
            text: format!("Chúc mừng bạn đã thăng lên cấp {level}! Bấm để cộng điểm."),
            priority: 1,
            action: SysMsgAction::OpenAttributeSkill,
            arrived_at: now,
        })
    }

    /// Quest journal update notification (`任务.spr`), click opens `F12`.
    pub fn push_mission_notice(&mut self, text: impl Into<String>, now: f64) -> bool {
        self.queue
            .retain(|it| !matches!(it.action, SysMsgAction::OpenQuest));
        self.push(SysMsgItem {
            icon: SysMsgIcon::Mission,
            text: text.into(),
            priority: 0,
            action: SysMsgAction::OpenQuest,
            arrived_at: now,
        })
    }

    /// Non-actionable system alert (`系统.spr`, yellow `!`), auto-expires after 30s.
    #[allow(dead_code)]
    pub fn push_system_notice(&mut self, text: impl Into<String>, now: f64) -> bool {
        self.push(SysMsgItem {
            icon: SysMsgIcon::System,
            text: text.into(),
            priority: 0,
            action: SysMsgAction::InfoOnly,
            arrived_at: now,
        })
    }

    /// Index of the highest-priority pending item (`GetHighestPriorityHeap` `0x4414e0`).
    /// Ties preserve FIFO arrival order.
    pub fn top_index(&self) -> Option<usize> {
        let mut best: Option<(usize, u8)> = None;
        for (i, item) in self.queue.iter().enumerate() {
            if best.is_none_or(|(_, p)| item.priority > p) {
                best = Some((i, item.priority));
            }
        }
        best.map(|(i, _)| i)
    }

    pub fn top(&self) -> Option<&SysMsgItem> {
        self.top_index().and_then(|i| self.queue.get(i))
    }

    /// Removes and returns the top priority item (left-click / right-click).
    pub fn pop_top(&mut self) -> Option<SysMsgItem> {
        let idx = self.top_index()?;
        Some(self.queue.remove(idx))
    }

    /// Expires `InfoOnly` notifications past `(priority + 1) * 30s` (`Breathe` `0x440740`).
    pub fn expire_old(&mut self, now: f64) {
        self.queue.retain(|item| {
            item.expire_secs()
                .is_none_or(|ttl| now - item.arrived_at < ttl)
        });
    }

    /// Handles left-click on the bottom-right icon (`PopupMsg` `0x440d60`).
    /// If a confirmation dialog is already open, closes it (matching `0x44035d`).
    /// Otherwise pops the top item: confirmable items populate `active_confirm`, while
    /// direct-action items return their `SysMsgAction` for immediate execution.
    pub fn on_left_click_icon(&mut self) -> Option<SysMsgAction> {
        if self.active_confirm.take().is_some() {
            return None;
        }
        let item = self.pop_top()?;
        if item.action.needs_confirm() {
            self.active_confirm = Some(item);
            None
        } else {
            Some(item.action)
        }
    }

    /// Handles right-click on the bottom-right icon (`0x440338`: `DeleteMsgInHeap`).
    pub fn on_right_click_icon(&mut self) -> bool {
        self.pop_top().is_some()
    }

    /// Answers the currently open confirmation dialog (`OnConfirmOperFinished` `0x4404e0`).
    pub fn answer_confirm(&mut self, choice: SysMsgConfirmBtn) -> Option<String> {
        let item = self.active_confirm.take()?;
        item.action.confirm_command(choice)
    }
}

#[derive(Resource, Default)]
pub(crate) struct SysMsgAssets {
    /// Two frames (`[frame0_green, frame1_red]`) per `SysMsgIcon` variant.
    frames: [Vec<Handle<Image>>; 7],
}

#[derive(Component)]
pub(crate) struct SysMsgIconBtn;

#[derive(Component)]
pub(crate) struct SysMsgBadgeRoot;

#[derive(Component)]
pub(crate) struct SysMsgBadgeText;

#[derive(Component)]
pub(crate) struct SysMsgHoverBox;

#[derive(Component)]
pub(crate) struct SysMsgHoverText;

#[derive(Component)]
pub(crate) struct SysMsgConfirmRoot;

#[derive(Component)]
pub(crate) struct SysMsgConfirmText;

/// Authentic SHXT 2006 3-button confirmation choices (`0x53a128`, `0x53a11c`, `0x53a110`).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum SysMsgConfirmBtn {
    Accept,
    Refuse,
    Ignore,
}

impl SysMsgConfirmBtn {
    pub fn label(self) -> &'static str {
        match self {
            Self::Accept => "Đồng ý",
            Self::Refuse => "Cự tuyệt",
            Self::Ignore => "Xem nhẹ",
        }
    }
}

pub fn load_sysmsg_ini(files: &Files) -> Ini {
    Ini::load(files, "系统消息")
}

pub fn spawn_sysmsg_ui(commands: &mut Commands, files: &Files, images: &mut Assets<Image>) {
    let ini = load_sysmsg_ini(files);
    let mut frames: [Vec<Handle<Image>>; 7] = Default::default();
    for icon in SysMsgIcon::ALL {
        let spr_path = ini
            .find(icon.ini_section())
            .and_then(|sec| sec.keys.get("image").map(String::as_str))
            .filter(|s| !s.is_empty())
            .unwrap_or(icon.default_spr());
        let mut loaded = load_spr_frames(files, images, spr_path);
        if loaded.is_empty() && spr_path != icon.default_spr() {
            loaded = load_spr_frames(files, images, icon.default_spr());
        }
        frames[icon as usize] = loaded;
    }
    let default_img = frames[SysMsgIcon::System as usize]
        .first()
        .cloned()
        .unwrap_or_default();
    let confirm_bg_img = load_spr_frame(files, images, SPR_CONFIRM_BG, 0).unwrap_or_default();
    commands.insert_resource(SysMsgAssets { frames });

    // 1. Bottom-right `KUiSysMsgCentre` anchor (click-through container; ONLY the icon button blocks).
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(CONTAINER_RIGHT),
                bottom: Val::Px(CONTAINER_BOTTOM),
                width: Val::Px(CONTAINER_W),
                height: Val::Px(CONTAINER_H),
                ..default()
            },
            GlobalZIndex(ICON_LAYER),
        ))
        .with_children(|root| {
            // Single `24×24` (scaled `30×30`) circular icon button at top-right of `[Main]`.
            root.spawn((
                Node {
                    display: Display::None,
                    position_type: PositionType::Absolute,
                    right: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Px(ICON_SIZE_PX),
                    height: Val::Px(ICON_SIZE_PX),
                    ..default()
                },
                ImageNode {
                    image: default_img,
                    ..default()
                },
                UiBlocker,
                UiSurface::new(UiSurfaceKind::SysMsgIcon, ICON_LAYER),
                SysMsgIconBtn,
            ))
            .with_children(|btn| {
                // Pending count badge when > 1 notifications are queued.
                btn.spawn((
                    Node {
                        display: Display::None,
                        position_type: PositionType::Absolute,
                        right: Val::Px(-2.0),
                        bottom: Val::Px(-2.0),
                        min_width: Val::Px(14.0),
                        height: Val::Px(14.0),
                        padding: UiRect::horizontal(Val::Px(3.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(7.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.75, 0.12, 0.08, 0.95)),
                    BorderColor::all(BORDER_GOLD),
                    SysMsgBadgeRoot,
                ))
                .with_children(|b| {
                    b.spawn((
                        BitmapText {
                            text: String::new(),
                            size: UiFont::XS,
                            color: Color::WHITE,
                            align: Align::Center,
                            ..default()
                        },
                        SysMsgBadgeText,
                    ));
                });
            });

            // Hover preview bar (`[MsgText]`, `Color=0,255,0`) right below the icon.
            root.spawn((
                Node {
                    display: Display::None,
                    position_type: PositionType::Absolute,
                    right: Val::Px(0.0),
                    top: Val::Px(ICON_SIZE_PX + 2.0),
                    max_width: Val::Px(CONTAINER_W),
                    padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(HOVER_TEXT_BG),
                BorderColor::all(Color::srgba(0.45, 0.38, 0.24, 0.75)),
                SysMsgHoverBox,
            ))
            .with_children(|bar| {
                bar.spawn((
                    BitmapText {
                        text: String::new(),
                        size: UiFont::SM,
                        color: COLOR_MSG_TEXT,
                        align: Align::Right,
                        ..default()
                    },
                    SysMsgHoverText,
                ));
            });
        });

    // 2. Authentic SHXT `KUiInformation3` (`提示3.ini`, `0x4334f0..0x4337dd`):
    //    slim single-row bar skinned with `\Spr\Ui3\npc对话条\对话条2.spr` (9-slice jade corners),
    //    anchored at the bottom-right directly above the blinking icon.
    commands
        .spawn((
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                right: Val::Px(CONTAINER_RIGHT),
                bottom: Val::Px(CONFIRM_BAR_BOTTOM),
                padding: UiRect::axes(Val::Px(22.0), Val::Px(6.0)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                ..default()
            },
            ImageNode {
                image: confirm_bg_img,
                image_mode: NodeImageMode::Sliced(TextureSlicer {
                    border: BorderRect::axes(20.0, 12.0),
                    ..default()
                }),
                ..default()
            },
            GlobalZIndex(UiLayer::POPUP),
            UiBlocker,
            UiSurface::new(UiSurfaceKind::SysMsgConfirm, UiLayer::POPUP),
            UiWindow::new("sysmsg_confirm", UiSurfaceKind::SysMsgConfirm, UiLayer::POPUP).closable_by_esc(false),
            SysMsgConfirmRoot,
        ))
        .with_children(|bar| {
            bar.spawn((
                BitmapText {
                    text: String::new(),
                    size: UiFont::SM,
                    color: COLOR_DIALOG_TEXT,
                    align: Align::Left,
                    ..default()
                },
                SysMsgConfirmText,
            ));
            for btn in [
                SysMsgConfirmBtn::Accept,
                SysMsgConfirmBtn::Refuse,
                SysMsgConfirmBtn::Ignore,
            ] {
                bar.spawn((
                    Node {
                        padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(BTN_BG),
                    BitmapText {
                        text: btn.label().into(),
                        size: UiFont::SM,
                        color: COLOR_BTN_TEXT,
                        align: Align::Center,
                        ..default()
                    },
                    btn,
                ));
            }
        });
}

#[allow(clippy::too_many_arguments)]
pub fn update_sysmsg_ui(
    f: Res<Form>,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    net: Res<Net>,
    audio: Res<Audio>,
    mut pointer: ResMut<UiPointerState>,
    mut state: ResMut<SysMsgState>,
    mut ui_state: ResMut<InGameUiState>,
    mut quests: Option<ResMut<QuestJournalState>>,
    icon_q: Query<(&ComputedNode, &UiGlobalTransform), With<SysMsgIconBtn>>,
    btn_q: Query<(&SysMsgConfirmBtn, &ComputedNode, &UiGlobalTransform)>,
) {
    if !f.in_game {
        if !state.queue.is_empty() || state.active_confirm.is_some() {
            state.clear();
        }
        return;
    }

    let now = time.elapsed_secs_f64();
    state.expire_old(now);

    let cursor = pointer.cursor_phys;

    // 1. Confirmation dialog interactions (`Đồng ý` / `Cự tuyệt` / `Xem nhẹ`).
    if state.active_confirm.is_some() {
        let hovered = if pointer.allows(UiSurfaceKind::SysMsgConfirm) {
            btn_q
                .iter()
                .find_map(|(b, cn, tf)| hit_test_opt(cursor, cn, tf).then_some(*b))
        } else {
            None
        };
        if hovered.is_some() && hovered != state.hovered_btn {
            audio.play_ui(UiSound::OverOutgameBtn);
        }
        state.hovered_btn = hovered;
        if let Some(choice) = hovered {
            if mouse.just_released(MouseButton::Left)
                && pointer.allows_left(UiSurfaceKind::SysMsgConfirm)
            {
                pointer.consume_left();
                if let Some(cmd) = state.answer_confirm(choice) {
                    let _ = net.tx.send(cmd);
                }
                audio.play_ui(UiSound::WndOpenClose);
                state.hovered_btn = None;
                return;
            }
        }
    } else {
        state.hovered_btn = None;
    }

    // 2. Bottom-right icon interactions (hover, left-click open, right-click quick dismiss).
    let over_icon = !state.queue.is_empty()
        && pointer.allows(UiSurfaceKind::SysMsgIcon)
        && icon_q.iter().any(|(cn, tf)| hit_test_opt(cursor, cn, tf));
    if over_icon && !state.hovered_icon {
        audio.play_ui(UiSound::OverOutgameBtn);
    }
    state.hovered_icon = over_icon;

    if over_icon {
        if mouse.just_released(MouseButton::Left) && pointer.allows_left(UiSurfaceKind::SysMsgIcon) {
            pointer.consume_left();
            if let Some(action) = state.on_left_click_icon() {
                match action {
                    SysMsgAction::OpenAttributeSkill => {
                        ui_state.status_open = true;
                        ui_state.skills_open = true;
                    }
                    SysMsgAction::OpenQuest => {
                        if let Some(quests) = &mut quests {
                            quests.open = true;
                        }
                    }
                    SysMsgAction::InfoOnly
                    | SysMsgAction::TeamInvite { .. }
                    | SysMsgAction::TeamApply { .. }
                    | SysMsgAction::FriendInvite { .. }
                    | SysMsgAction::TradeInvite { .. } => {}
                }
            }
            audio.play_ui(UiSound::WndOpenClose);
        } else if mouse.just_released(MouseButton::Right)
            && pointer.allows_right(UiSurfaceKind::SysMsgIcon)
        {
            pointer.consume_right();
            if state.on_right_click_icon() {
                audio.play_ui(UiSound::WndOpenClose);
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sync_sysmsg_ui(
    f: Res<Form>,
    time: Res<Time>,
    state: Res<SysMsgState>,
    assets: Option<Res<SysMsgAssets>>,
    mut icon_q: Query<
        (&mut Node, &mut ImageNode),
        (
            With<SysMsgIconBtn>,
            Without<SysMsgBadgeRoot>,
            Without<SysMsgHoverBox>,
            Without<SysMsgConfirmRoot>,
        ),
    >,
    mut badge_root_q: Query<
        &mut Node,
        (
            With<SysMsgBadgeRoot>,
            Without<SysMsgIconBtn>,
            Without<SysMsgHoverBox>,
            Without<SysMsgConfirmRoot>,
        ),
    >,
    mut badge_txt_q: Query<
        &mut BitmapText,
        (
            With<SysMsgBadgeText>,
            Without<SysMsgHoverText>,
            Without<SysMsgConfirmText>,
            Without<SysMsgConfirmBtn>,
        ),
    >,
    mut hover_box_q: Query<
        &mut Node,
        (
            With<SysMsgHoverBox>,
            Without<SysMsgIconBtn>,
            Without<SysMsgBadgeRoot>,
            Without<SysMsgConfirmRoot>,
        ),
    >,
    mut hover_txt_q: Query<
        &mut BitmapText,
        (
            With<SysMsgHoverText>,
            Without<SysMsgBadgeText>,
            Without<SysMsgConfirmText>,
            Without<SysMsgConfirmBtn>,
        ),
    >,
    mut confirm_root_q: Query<
        (&mut UiWindow, &mut Node),
        (
            With<SysMsgConfirmRoot>,
            Without<SysMsgIconBtn>,
            Without<SysMsgBadgeRoot>,
            Without<SysMsgHoverBox>,
        ),
    >,
    mut confirm_txt_q: Query<
        &mut BitmapText,
        (
            With<SysMsgConfirmText>,
            Without<SysMsgBadgeText>,
            Without<SysMsgHoverText>,
            Without<SysMsgConfirmBtn>,
        ),
    >,
    mut confirm_btn_q: Query<
        (&SysMsgConfirmBtn, &mut BackgroundColor, &mut BitmapText),
        (
            Without<SysMsgBadgeText>,
            Without<SysMsgHoverText>,
            Without<SysMsgConfirmText>,
        ),
    >,
) {
    let top = if f.in_game { state.top() } else { None };
    let blink_frame = ((time.elapsed_secs() * BLINK_HZ) as usize) & 1;

    for (mut node, mut img) in &mut icon_q {
        set_node_visible(&mut node, top.is_some());
        if let (Some(item), Some(assets)) = (top, assets.as_deref()) {
            let frames = &assets.frames[item.icon as usize];
            let idx = if item.action.blinks() && frames.len() > 1 { blink_frame } else { 0 };
            if let Some(h) = frames.get(idx).or_else(|| frames.first()) {
                if img.image != *h {
                    img.image = h.clone();
                }
            }
        }
    }

    let show_badge = f.in_game && state.queue.len() > 1;
    for mut node in &mut badge_root_q {
        set_node_visible(&mut node, show_badge);
    }
    if show_badge {
        let count_str = state.queue.len().to_string();
        for mut txt in &mut badge_txt_q {
            if txt.text != count_str {
                txt.text = count_str.clone();
            }
        }
    }

    let show_hover = state.hovered_icon && top.is_some() && state.active_confirm.is_none();
    for mut node in &mut hover_box_q {
        set_node_visible(&mut node, show_hover);
    }
    if let Some(item) = top.filter(|_| show_hover) {
        for mut txt in &mut hover_txt_q {
            if txt.text != item.text {
                txt.text = item.text.clone();
            }
        }
    }

    let active = if f.in_game { state.active_confirm.as_ref() } else { None };
    for (mut win, mut node) in &mut confirm_root_q {
        sync_window_node(&mut win, &mut node, active.is_some());
    }
    if let Some(item) = active {
        for mut txt in &mut confirm_txt_q {
            if txt.text != item.text {
                txt.text = item.text.clone();
            }
        }
        for (btn, mut bg, mut txt) in &mut confirm_btn_q {
            let hot = state.hovered_btn == Some(*btn);
            bg.0 = if hot { BTN_HOVER_BG } else { BTN_BG };
            txt.color = if hot { COLOR_BTN_OVER } else { COLOR_BTN_TEXT };
            txt.border = if hot { COLOR_BTN_OVER_BORDER } else { Color::BLACK };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sysmsg_queue_priority_dedup_and_click_commands_383() {
        let mut st = SysMsgState::default();

        // Lower-priority quest/system notices queue behind higher-priority invites.
        assert!(st.push_system_notice("Tin hệ thống", 1.0));
        assert!(st.push_mission_notice("Nhiệm vụ mới", 2.0));
        assert!(st.push_level_up(10, 3.0));
        assert!(st.push_friend_invite("Tiểu Long Nữ", 4.0));
        assert!(st.push_team_invite(42, "Dương Quá", 5.0));
        assert!(st.push_trade_invite("Quách Tĩnh", 6.0));

        // Duplicate invite is filtered (`FilterSameMsg` 0x440950).
        assert!(!st.push_friend_invite("Tiểu Long Nữ", 7.0));
        assert_eq!(st.queue.len(), 6);

        // 1. Highest priority FIFO: FriendInvite first (priority 2, arrived at 4.0).
        assert_eq!(st.top().unwrap().icon, SysMsgIcon::Friend);
        assert!(st.top().unwrap().action.blinks());
        assert!(st.active_confirm.is_none(), "invites never auto-popup before clicking icon");

        // Left-click opens confirm modal instead of immediately sending.
        assert_eq!(st.on_left_click_icon(), None);
        assert_eq!(
            st.active_confirm.as_ref().map(|m| m.text.as_str()),
            Some("Tiểu Long Nữ hy vọng cùng với Bạn trở thành hảo hữu")
        );
        assert_eq!(
            st.answer_confirm(SysMsgConfirmBtn::Accept),
            Some("friend_accept Tiểu_Long_Nữ".into())
        );
        assert!(st.active_confirm.is_none());

        // 2. Next priority 2: TeamInvite -> Refuse.
        assert_eq!(st.top().unwrap().icon, SysMsgIcon::Team);
        assert_eq!(st.on_left_click_icon(), None);
        assert_eq!(
            st.answer_confirm(SysMsgConfirmBtn::Refuse),
            Some("team_reply 42 0".into())
        );

        // 3. Next priority 2: TradeInvite -> Ignore (`Xem nhẹ`) sends nothing.
        assert_eq!(st.top().unwrap().icon, SysMsgIcon::Trade);
        assert_eq!(st.on_left_click_icon(), None);
        assert_eq!(st.answer_confirm(SysMsgConfirmBtn::Ignore), None);

        // 4. Next priority 1: Level-up -> direct `OpenAttributeSkill` action.
        assert_eq!(st.top().unwrap().icon, SysMsgIcon::Player);
        assert_eq!(st.on_left_click_icon(), Some(SysMsgAction::OpenAttributeSkill));
        assert!(st.active_confirm.is_none());

        // 5. Right-click silently dismisses top remaining item (System notice).
        assert_eq!(st.top().unwrap().icon, SysMsgIcon::System);
        assert!(!st.top().unwrap().action.blinks());
        assert!(st.on_right_click_icon());

        // 6. Mission notice remains -> left-click returns `OpenQuest`.
        assert_eq!(st.top().unwrap().icon, SysMsgIcon::Mission);
        assert_eq!(st.on_left_click_icon(), Some(SysMsgAction::OpenQuest));
        assert!(st.queue.is_empty());
    }

    #[test]
    fn sysmsg_info_only_expires_after_30s_while_invites_persist_383() {
        let mut st = SysMsgState::default();
        st.push_system_notice("Thông báo 30 giây", 10.0);
        st.push_friend_invite("Alice", 10.0);
        st.push_team_invite(7, "Bob", 10.0);
        st.push_trade_invite("Charlie", 10.0);

        st.expire_old(39.9);
        assert_eq!(st.queue.len(), 4);

        // At t = 40.0s (30.0s elapsed), only InfoOnly expires; invites stay blinking.
        st.expire_old(40.0);
        assert_eq!(st.queue.len(), 3);
        assert!(st
            .queue
            .iter()
            .all(|it| !matches!(it.action, SysMsgAction::InfoOnly)));

        // Trade open/close clears pending trade invites.
        st.clear_trade_invites();
        assert_eq!(st.queue.len(), 2);
    }

    #[test]
    fn sysmsg_confirm_commands_cover_all_buttons_383() {
        let fr = SysMsgAction::FriendInvite {
            requester: "Hoàng Dung".into(),
        };
        assert_eq!(
            fr.confirm_command(SysMsgConfirmBtn::Accept),
            Some("friend_accept Hoàng_Dung".into())
        );
        assert_eq!(
            fr.confirm_command(SysMsgConfirmBtn::Refuse),
            Some("friend_refuse Hoàng_Dung".into())
        );
        assert_eq!(fr.confirm_command(SysMsgConfirmBtn::Ignore), None);

        let tm = SysMsgAction::TeamInvite {
            leader_id: 99,
            leader_name: "Kiều Phong".into(),
        };
        assert_eq!(
            tm.confirm_command(SysMsgConfirmBtn::Accept),
            Some("team_reply 99 1".into())
        );
        assert_eq!(
            tm.confirm_command(SysMsgConfirmBtn::Refuse),
            Some("team_reply 99 0".into())
        );
        assert_eq!(tm.confirm_command(SysMsgConfirmBtn::Ignore), None);

        let tr = SysMsgAction::TradeInvite {
            peer_name: "Đoàn Dự".into(),
        };
        assert_eq!(
            tr.confirm_command(SysMsgConfirmBtn::Accept),
            Some("trade_accept".into())
        );
        assert_eq!(
            tr.confirm_command(SysMsgConfirmBtn::Refuse),
            Some("trade_decline".into())
        );
        assert_eq!(tr.confirm_command(SysMsgConfirmBtn::Ignore), None);

        // Placement must sit strictly above the bottom HUD bar, and the confirmation bar
        // (`KUiInformation3` / `提示3.ini`) must anchor directly above the bottom-right icon.
        assert!(
            CONTAINER_BOTTOM >= BOTTOM_HUD_H,
            "SysMsg icon must sit above BOTTOM_HUD_H ({BOTTOM_HUD_H})"
        );
        assert!(
            CONFIRM_BAR_BOTTOM >= CONTAINER_BOTTOM + ICON_SIZE_PX,
            "KUiInformation3 confirm bar must sit directly above the bottom-right icon"
        );
        assert_eq!((24.0 * ICON_SCALE).round(), ICON_SIZE_PX);
    }

    #[test]
    fn team_apply_sysmsg_confirm_commands_620() {
        let mut st = SysMsgState::default();
        assert!(st.push_team_apply(77, "Doan Du", 10.0));
        assert!(!st.push_team_apply(77, "Doan Du", 11.0), "duplicate must be filtered");
        let item = st.queue.pop().unwrap();
        assert_eq!(item.icon, SysMsgIcon::Team);
        assert!(item.action.needs_confirm());
        assert_eq!(
            item.action.confirm_command(SysMsgConfirmBtn::Accept).as_deref(),
            Some("team_reply_apply 77 1")
        );
        assert_eq!(
            item.action.confirm_command(SysMsgConfirmBtn::Refuse).as_deref(),
            Some("team_reply_apply 77 0")
        );
        assert_eq!(item.action.confirm_command(SysMsgConfirmBtn::Ignore), None);
    }

    #[test]
    fn sync_sysmsg_ui_runs_safely_in_pregame_before_assets_spawn_383() {
        let mut world = World::new();
        world.insert_resource(Form::default());
        world.insert_resource(Time::<()>::default());
        world.insert_resource(SysMsgState::default());
        // Intentionally do NOT insert `SysMsgAssets` (pregame before `spawn_sysmsg_ui`).
        let mut schedule = Schedule::default();
        schedule.add_systems(sync_sysmsg_ui);
        schedule.run(&mut world);
    }

    #[test]
    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    fn loads_shxt_sysmsg_ini_and_all_icon_spr_assets_383() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        if !root.is_dir() {
            return;
        }
        let files = Files::scan(&root);
        let ini = load_sysmsg_ini(&files);
        assert_eq!(ini.color("MsgText", "Color"), COLOR_MSG_TEXT);
        assert!(
            files.spr(SPR_CONFIRM_BG).is_some(),
            "missing SHXT confirm bar sprite: {SPR_CONFIRM_BG}"
        );
        for icon in SysMsgIcon::ALL {
            let spr_path = ini
                .find(icon.ini_section())
                .and_then(|s| s.keys.get("image").map(String::as_str))
                .expect("missing MsgIcon section in 系统消息.ini");
            let sp = files
                .spr(spr_path)
                .unwrap_or_else(|| panic!("missing SHXT SysMsg icon: {spr_path}"));
            assert_eq!((sp.width, sp.height), (24, 24), "{spr_path} must be 24x24");
            assert_eq!(sp.frames.len(), 2, "{spr_path} must have 2 blink frames");
        }
    }
}
