//! View-other-player equipment window (`data/client/ui/ui3/khan_doi_phuong_ngoan_gia_trang_bi.ini`).
//!
//! Reference consumer of `bins/client/src/ui_kit/` (`UiWindow`, `SprButton`, `ItemSlot`, `ItemIconCache`):
//! - Window chrome, `[Close]` button, `UiSurface` occlusion, and `Esc` closing are handled by `ui_kit::window` + `ui_kit::button`.
//! - All 11 equipment cells delegate icon caching, aspect-ratio fit, quality glow, hover state,
//!   and SHXT tooltips directly to `ui_kit::ItemSlot` + `item_hover`.
//!
//! Wire protocol from gameserver (`c2sViewEquip` `0x080f31d0`, `SendEquipItemInfo` `0x080c2560`):
//! - `equip_view_begin <player_id> <wire_name> <level> <series> <sex> <world_stat> <pk_display> <mate_wire_name>`
//! - `equip_view_item <slot> <item_protocol_fields...>`
//! - `equip_view_end`

use bevy::prelude::*;

use crate::bitmap_font::BitmapText;
use crate::files::Files;
use crate::inv_ui::{format_magic_line_with_param3, ClientItem, EQUIP_SLOT_COUNT, EQUIP_SLOT_LABELS};
use crate::ui::{load_spr_frames, parse_ini, Ini, Rect4};
use crate::ui_kit::{
    spawn_item_slot, spawn_shxt_window, ItemSlot, UiWindow, UiWindowClosed, UiWindowSpec,
};
use crate::ui_manager::{UiLayer, UiSurfaceKind};

/// SHXT 2006 INI section names ordered strictly by server/client equipment slot index (`0..11`).
///
/// Must match `jx_item::EQUIP_SLOT_NAMES` and `inv_ui::EQUIP_SLOT_LABELS`:
/// `0=Mũ, 1=Dây chuyền, 2=Vũ khí, 3=Áo, 4=Đai lưng, 5=Bao tay, 6=Nhẫn 1, 7=Nhẫn 2, 8=Ngọc bội, 9=Giày, 10=Ngựa`.
pub const SLOT_SECTIONS: [&str; EQUIP_SLOT_COUNT] = [
    "Cap",
    "Necklace",
    "Weapon",
    "Cloth",
    "Sash",
    "Bangle",
    "Ring1",
    "Ring2",
    "Pendant",
    "Shoes",
    "Horse",
];

pub const VIEW_EQUIP_WINDOW_ID: &str = "view_equip";
pub const MALE_BG_SPR: &str = r"\spr\ui3\trang_thai_du_trang_bi\khan_doi_phuong_trang_bi-nam.spr";
pub const FEMALE_BG_SPR: &str = r"\spr\ui3\trang_thai_du_trang_bi\khan_doi_phuong_trang_bi-nu.spr";
pub const CLOSE_BTN_SPR: &str = r"\spr\ui3\ky_nang\ky_nang-quan_be.spr";

const LAYOUT_INI_NAME: &str = "khan_doi_phuong_ngoan_gia_trang_bi";
const LAYOUT_INI_PATH: &str = r"\ui\ui3\khan_doi_phuong_ngoan_gia_trang_bi.ini";

#[derive(Clone, Debug, Default)]
pub struct ViewEquipLayout {
    pub male_window: Rect4,
    pub female_window: Rect4,
    pub slots: [Rect4; EQUIP_SLOT_COUNT],
    pub name_rect: Rect4,
    pub pk_rect: Rect4,
    pub world_rank_rect: Rect4,
    pub mate_rect: Rect4,
    pub close_rect: Rect4,
}

fn rect_of(sec: Option<&crate::ui::Section>) -> Rect4 {
    sec.map(crate::ui::Section::rect).unwrap_or_default()
}

impl ViewEquipLayout {
    pub fn parse(ini_text: &str) -> Self {
        let secs = parse_ini(ini_text);
        let find = |name: &str| secs.iter().find(|s| s.name.eq_ignore_ascii_case(name));
        let slots = std::array::from_fn(|i| rect_of(find(SLOT_SECTIONS[i])));
        Self {
            male_window: rect_of(find("Male")),
            female_window: rect_of(find("Female")),
            slots,
            name_rect: rect_of(find("Name")),
            pk_rect: rect_of(find("PKValue")),
            world_rank_rect: rect_of(find("WorldRank")),
            mate_rect: rect_of(find("MateName")),
            close_rect: rect_of(find("Close")),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ViewedEquipItem {
    pub slot: usize,
    pub raw_fields: String,
    pub parsed: Option<ClientItem>,
}

impl ViewedEquipItem {
    /// Plain-text Vietnamese summary for unit tests / fallback (in-game hover uses `ui_kit::ItemSlot` + `item_hover`).
    pub fn tooltip_text(&self) -> String {
        if let Some(it) = &self.parsed {
            let mut lines = vec![format!("{} (Cấp {})", it.name, it.level)];
            for (i, &(attr_id, val)) in it.magic.iter().enumerate() {
                if attr_id != 0 {
                    let param3 = it.magic_times.get(i).copied().unwrap_or(0);
                    lines.push(format_magic_line_with_param3(attr_id, val, param3));
                }
            }
            lines.join("\n")
        } else {
            let label = EQUIP_SLOT_LABELS.get(self.slot).copied().unwrap_or("Ô");
            format!("{label}: {}", self.raw_fields)
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ViewedPlayerEquip {
    pub player_id: u32,
    pub name: String,
    pub level: i32,
    pub series: u8,
    pub sex: i32,
    pub world_stat: i32,
    pub pk_display: i32,
    pub mate_name: String,
    pub items: Vec<ViewedEquipItem>,
}

#[derive(Resource, Default, Debug)]
pub struct ViewEquipState {
    pub open: bool,
    pub current: Option<ViewedPlayerEquip>,
    building: Option<ViewedPlayerEquip>,
}

#[derive(Resource, Default)]
pub struct ViewEquipAssets {
    pub male_bg: Option<Handle<Image>>,
    pub female_bg: Option<Handle<Image>>,
}

#[derive(Component)]
pub struct ViewEquipRoot;

#[derive(Component)]
pub struct ViewEquipBg;

#[derive(Component, Clone, Copy)]
pub struct ViewEquipSlotTag(pub usize);

#[derive(Component)]
pub enum ViewEquipLabel {
    Name,
    Pk,
    WorldRank,
    Mate,
}

fn decode_wire(s: &str) -> String {
    if s == "-" {
        String::new()
    } else {
        s.replace('_', " ")
    }
}

impl ViewEquipState {
    pub fn close(&mut self) {
        self.open = false;
        self.building = None;
    }

    pub fn item_in_slot(&self, slot: usize) -> Option<&ViewedEquipItem> {
        self.current.as_ref()?.items.iter().find(|it| it.slot == slot)
    }

    /// Parse one server line. Returns `true` when consumed by view-equip.
    pub fn handle_line(&mut self, line: &str) -> bool {
        let mut parts = line.split_whitespace();
        let Some(verb) = parts.next() else {
            return false;
        };
        match verb {
            "equip_view_begin" => {
                let (
                    Some(pid),
                    Some(name),
                    Some(level),
                    Some(series),
                    Some(sex),
                    Some(world_stat),
                    Some(pk_display),
                    Some(mate),
                ) = (
                    parts.next().and_then(|s| s.parse::<u32>().ok()),
                    parts.next(),
                    parts.next().and_then(|s| s.parse::<i32>().ok()),
                    parts.next().and_then(|s| s.parse::<u8>().ok()),
                    parts.next().and_then(|s| s.parse::<i32>().ok()),
                    parts.next().and_then(|s| s.parse::<i32>().ok()),
                    parts.next().and_then(|s| s.parse::<i32>().ok()),
                    parts.next(),
                )
                else {
                    self.building = None;
                    return true;
                };
                self.building = Some(ViewedPlayerEquip {
                    player_id: pid,
                    name: decode_wire(name),
                    level,
                    series,
                    sex,
                    world_stat,
                    pk_display: if pk_display < 5 { 0 } else { pk_display.clamp(5, 10) },
                    mate_name: decode_wire(mate),
                    items: Vec::new(),
                });
                true
            }
            "equip_view_item" => {
                let Some(slot) = parts.next().and_then(|s| s.parse::<usize>().ok()) else {
                    self.building = None;
                    return true;
                };
                if slot >= EQUIP_SLOT_COUNT {
                    self.building = None;
                    return true;
                }
                let field_tokens: Vec<&str> = parts.collect();
                let parsed = ClientItem::parse_fields(&field_tokens);
                let raw_fields = field_tokens.join(" ");
                if let Some(b) = self.building.as_mut() {
                    b.items.push(ViewedEquipItem { slot, raw_fields, parsed });
                }
                true
            }
            "equip_view_end" => {
                if let Some(done) = self.building.take() {
                    self.current = Some(done);
                    self.open = true;
                }
                true
            }
            _ => false,
        }
    }
}

/// Spawn the SHXT 2006 view-other-player equipment window using `ui_kit` building blocks.
pub fn spawn_view_equip_ui(commands: &mut Commands, files: &Files, images: &mut Assets<Image>) {
    let layout = files
        .text(LAYOUT_INI_PATH)
        .map(|t| ViewEquipLayout::parse(&t))
        .unwrap_or_default();
    let ini = Ini::load(files, LAYOUT_INI_NAME);
    let male_bg = load_spr_frames(files, images, MALE_BG_SPR).into_iter().next();
    let female_bg = load_spr_frames(files, images, FEMALE_BG_SPR).into_iter().next();
    let bg_handle = male_bg.clone().or_else(|| female_bg.clone());
    let win = if layout.male_window.w > 0.0 {
        layout.male_window
    } else {
        Rect4 { x: 297.0, y: 80.0, w: 205.0, h: 448.0 }
    };
    commands.insert_resource(ViewEquipAssets { male_bg, female_bg });

    let label = |parent: &mut ChildSpawnerCommands, r: Rect4, tag: ViewEquipLabel| {
        parent.spawn((
            BitmapText::label("", 12.0, Color::srgb_u8(255, 250, 180)),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(r.x),
                top: Val::Px(r.y),
                width: Val::Px(r.w.max(24.0)),
                height: Val::Px(r.h.max(14.0)),
                ..default()
            },
            tag,
        ));
    };

    let (win_ent, _) = spawn_shxt_window(
        commands,
        files,
        images,
        &ini,
        UiWindowSpec {
            id: VIEW_EQUIP_WINDOW_ID,
            surface: UiSurfaceKind::ViewEquipPanel,
            layer: UiLayer::POPUP,
            // Background is swapped dynamically between Male and Female sprites below.
            main_section: "__dynamic_sex_bg__",
            close_section: Some("Close"),
            fallback_rect: win,
            fallback_bg: if bg_handle.is_some() {
                Color::NONE
            } else {
                Color::srgba(0.10, 0.08, 0.06, 0.94)
            },
            closable_by_esc: true,
            modal: false,
        },
        |root| {
            if let Some(bg) = bg_handle {
                root.spawn((
                    ImageNode::new(bg),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        top: Val::Px(0.0),
                        width: Val::Px(win.w),
                        height: Val::Px(win.h),
                        ..default()
                    },
                    ViewEquipBg,
                ));
            }
            label(root, layout.name_rect, ViewEquipLabel::Name);
            label(root, layout.pk_rect, ViewEquipLabel::Pk);
            label(root, layout.world_rank_rect, ViewEquipLabel::WorldRank);
            label(root, layout.mate_rect, ViewEquipLabel::Mate);

            for (slot, r) in layout.slots.iter().enumerate() {
                let slot_ent = spawn_item_slot(
                    root,
                    *r,
                    ItemSlot::new(
                        UiSurfaceKind::ViewEquipPanel,
                        (r.w - 2.0).max(16.0),
                        (r.h - 2.0).max(16.0),
                    )
                    .with_worn_slot(slot),
                );
                root.commands().entity(slot_ent).insert(ViewEquipSlotTag(slot));
            }
        },
    );
    commands.entity(win_ent).insert(ViewEquipRoot);
}

/// Synchronizes `ViewEquipState` with its `UiWindow` shell, dynamic Male/Female background,
/// text labels, and `ui_kit::ItemSlot` items.
pub fn sync_view_equip_ui(
    mut state: ResMut<ViewEquipState>,
    assets: Option<Res<ViewEquipAssets>>,
    mut closed_msgs: MessageReader<UiWindowClosed>,
    mut win_q: Query<&mut UiWindow, With<ViewEquipRoot>>,
    mut bg_q: Query<&mut ImageNode, With<ViewEquipBg>>,
    mut label_q: Query<(&ViewEquipLabel, &mut BitmapText)>,
    mut slot_q: Query<(&ViewEquipSlotTag, &mut ItemSlot)>,
) {
    // Reflect Esc or `[Close]` button closure emitted by `ui_kit`.
    for ev in closed_msgs.read() {
        if ev.id == VIEW_EQUIP_WINDOW_ID {
            state.close();
        }
    }

    for mut win in &mut win_q {
        if win.open != state.open {
            win.open = state.open;
        }
    }
    if !state.open {
        return;
    }
    let Some(cur) = state.current.as_ref() else {
        return;
    };
    if let Some(assets) = assets.as_deref() {
        let want = if cur.sex == 1 {
            assets.female_bg.clone().or_else(|| assets.male_bg.clone())
        } else {
            assets.male_bg.clone().or_else(|| assets.female_bg.clone())
        };
        if let Some(handle) = want {
            for mut img in &mut bg_q {
                if img.image != handle {
                    img.image = handle.clone();
                }
            }
        }
    }
    for (tag, mut text) in &mut label_q {
        let want = match tag {
            ViewEquipLabel::Name => format!("{} (C{})", cur.name, cur.level),
            ViewEquipLabel::Pk => format!("{}", cur.pk_display),
            ViewEquipLabel::WorldRank => format!("{}", cur.world_stat),
            ViewEquipLabel::Mate => cur.mate_name.clone(),
        };
        if text.text != want {
            text.text = want;
        }
    }
    for (slot_tag, mut slot) in &mut slot_q {
        let want = state
            .item_in_slot(slot_tag.0)
            .and_then(|it| it.parsed.clone());
        let same = match (&slot.item, &want) {
            (Some(a), Some(b)) => a.uid == b.uid && a.active_count == b.active_count && a.icon == b.icon,
            (None, None) => true,
            _ => false,
        };
        if !same {
            slot.item = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_sections_match_server_and_client_equip_slot_order() {
        assert_eq!(SLOT_SECTIONS.len(), EQUIP_SLOT_COUNT);
        let expected = [
            (0, "Cap", "Mũ"),
            (1, "Necklace", "Dây chuyền"),
            (2, "Weapon", "Vũ khí"),
            (3, "Cloth", "Áo"),
            (4, "Sash", "Đai lưng"),
            (5, "Bangle", "Bao tay"),
            (6, "Ring1", "Nhẫn 1"),
            (7, "Ring2", "Nhẫn 2"),
            (8, "Pendant", "Ngọc bội"),
            (9, "Shoes", "Giày"),
            (10, "Horse", "Ngựa"),
        ];
        for (idx, section, label) in expected {
            assert_eq!(SLOT_SECTIONS[idx], section, "slot {idx} section mismatch");
            assert_eq!(EQUIP_SLOT_LABELS[idx], label, "slot {idx} label mismatch");
        }
    }

    #[test]
    fn parses_atomic_equip_view_snapshot_with_real_protocol_fields() {
        let mut st = ViewEquipState::default();
        assert!(st.handle_line("equip_view_begin 42 Tieu_Phong 80 0 0 3 7 A_Chau"));
        assert!(!st.open);
        // Real `ItemInstance::protocol_fields` wire format for a Level 80 Weapon (slot 2):
        // uid detail particular series level req_level req_sex quality active min_dmg max_dmg defense price magic icon g... name
        let weapon_line = "equip_view_item 2 101 0 1 0 80 80 -1 2 2 45 95 0 50000 85:180:0,104:20:0 \\spr\\item\\equip\\closeweapon\\obj-weapon-blade01.spr g0:1:50:50:2:3:255:255:0:120:60:-1:10:0:0:0:50000:0:0 Huyen_Thiet_Dao";
        assert!(st.handle_line(weapon_line));
        assert!(st.handle_line("equip_view_end"));
        assert!(st.open);
        let cur = st.current.as_ref().unwrap();
        assert_eq!(cur.player_id, 42);
        assert_eq!(cur.name, "Tieu Phong");
        assert_eq!(cur.level, 80);
        assert_eq!(cur.pk_display, 7);
        assert_eq!(cur.mate_name, "A Chau");
        assert_eq!(cur.items.len(), 1);
        assert_eq!(cur.items[0].slot, 2);
        let parsed = cur.items[0].parsed.as_ref().expect("real protocol_fields must parse");
        assert_eq!(parsed.uid, 101);
        assert_eq!(parsed.level, 80);
        assert_eq!(parsed.min_dmg, 45);
        assert_eq!(parsed.max_dmg, 95);
        assert_eq!(parsed.active_count, 2);
        let tip = cur.items[0].tooltip_text();
        assert!(tip.contains("Sinh lực tối đa +180"), "tip={tip}");
        assert!(tip.contains("Phòng thủ vật lý +20%"), "tip={tip}");

        // Malformed begin must not overwrite previous complete snapshot.
        assert!(st.handle_line("equip_view_begin broken"));
        assert!(st.handle_line("equip_view_end"));
        assert_eq!(st.current.as_ref().unwrap().player_id, 42);

        // PK < 5 clamps to 0, PK > 10 clamps to 10.
        assert!(st.handle_line("equip_view_begin 99 Doan_Du 50 2 0 0 4 -"));
        assert!(st.handle_line("equip_view_end"));
        assert_eq!(st.current.as_ref().unwrap().pk_display, 0);
        assert_eq!(st.current.as_ref().unwrap().mate_name, "");

        assert!(st.handle_line("equip_view_begin 100 Mo_Dung 90 1 0 1 15 -"));
        assert!(st.handle_line("equip_view_end"));
        assert_eq!(st.current.as_ref().unwrap().pk_display, 10);
    }

    #[test]
    fn sync_view_equip_populates_kit_item_slots_and_closes_on_window_closed() {
        let mut world = World::new();
        let mut st = ViewEquipState::default();
        st.handle_line("equip_view_begin 42 Tieu_Phong 80 0 0 3 7 A_Chau");
        st.handle_line("equip_view_item 2 101 0 1 0 80 80 -1 2 2 45 95 0 50000 85:180:0 \\spr\\item\\equip\\closeweapon\\obj-weapon-blade01.spr g0:1:50:50:2:3:255:255:0:120:60:-1:10:0:0:0:50000:0:0 Huyen_Thiet_Dao");
        st.handle_line("equip_view_end");
        world.insert_resource(st);
        world.init_resource::<Messages<UiWindowClosed>>();

        let win_ent = world
            .spawn((
                UiWindow::new(VIEW_EQUIP_WINDOW_ID, UiSurfaceKind::ViewEquipPanel, UiLayer::POPUP),
                ViewEquipRoot,
            ))
            .id();
        let slot2_ent = world
            .spawn((
                ItemSlot::new(UiSurfaceKind::ViewEquipPanel, 48.0, 100.0).with_worn_slot(2),
                ViewEquipSlotTag(2),
            ))
            .id();

        let mut schedule = Schedule::default();
        schedule.add_systems(sync_view_equip_ui);

        // Open -> UiWindow opens and slot 2 receives the parsed weapon item.
        schedule.run(&mut world);
        assert!(world.get::<UiWindow>(win_ent).unwrap().open);
        assert_eq!(world.get::<ItemSlot>(slot2_ent).unwrap().item.as_ref().unwrap().uid, 101);

        // UiWindowClosed event from Esc / Close button closes ViewEquipState and UiWindow.
        world.write_message(UiWindowClosed {
            entity: win_ent,
            id: VIEW_EQUIP_WINDOW_ID,
        });
        schedule.run(&mut world);
        assert!(!world.resource::<ViewEquipState>().open);
        assert!(!world.get::<UiWindow>(win_ent).unwrap().open);
    }

    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    #[test]
    fn loads_shxt_view_equip_layout_and_spr_files() {
        let client_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let text = std::fs::read_to_string(
            client_dir.join("ui/ui3/khan_doi_phuong_ngoan_gia_trang_bi.ini"),
        )
        .expect("view equip ini");
        let layout = ViewEquipLayout::parse(&text);
        assert_eq!(layout.male_window.w, 205.0);
        assert_eq!(layout.male_window.h, 448.0);
        assert_eq!(layout.female_window.w, 205.0);
        // Verify exact INI geometry of slots so Weapon(2) is 50x102 and Necklace(1) is 50x24.
        assert_eq!((layout.slots[1].w, layout.slots[1].h), (50.0, 24.0), "slot 1 must be Necklace");
        assert_eq!((layout.slots[2].w, layout.slots[2].h), (50.0, 102.0), "slot 2 must be Weapon");
        assert_eq!((layout.slots[3].w, layout.slots[3].h), (50.0, 76.0), "slot 3 must be Cloth");
        assert_eq!((layout.slots[4].w, layout.slots[4].h), (50.0, 24.0), "slot 4 must be Sash");
        assert_eq!((layout.slots[5].w, layout.slots[5].h), (24.0, 50.0), "slot 5 must be Bangle");
        for r in layout.slots {
            assert!(r.w > 0.0 && r.h > 0.0);
        }
        assert!(layout.close_rect.w > 0.0);

        for rel in [
            "spr/ui3/trang_thai_du_trang_bi/khan_doi_phuong_trang_bi-nam.spr",
            "spr/ui3/trang_thai_du_trang_bi/khan_doi_phuong_trang_bi-nu.spr",
            "spr/ui3/ky_nang/ky_nang-quan_be.spr",
        ] {
            let bytes = std::fs::read(client_dir.join(rel)).unwrap_or_else(|e| panic!("read {rel}: {e}"));
            let spr = jx_spr::decode(&bytes).unwrap_or_else(|e| panic!("decode {rel}: {e:?}"));
            assert!(spr.width > 0 && spr.height > 0, "{rel} empty size");
            assert!(spr.frame(0).is_some(), "{rel} missing frame 0");
        }
    }
}
