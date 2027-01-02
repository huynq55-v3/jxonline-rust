//! Reusable item slot building block (`ItemSlot`) and client-wide icon cache (`ItemIconCache`).
//!
//! Automatically renders `.spr` item icons with aspect-preserving fit, SHXT quality/usability
//! backgrounds & animated gold/purple borders (`item_face`), stack counts, hover detection,
//! and direct tooltip integration with `item_hover`.

use std::collections::HashMap;

use bevy::prelude::*;

use crate::bag_layout::{item_rect, CELL, GRID_LEFT, GRID_TOP, SCALE};
use crate::bitmap_font::BitmapText;
use crate::files::Files;
use crate::hud_ui::{load_icon, PlayerStats};
use crate::inv_ui::{item_grid_pos, ClientItem, BAG_GRID_H, BAG_GRID_W};
use crate::item_face::{item_back, item_glow, spawn_item_back, spawn_item_ring, ItemFace, GRID_INSET};
use crate::item_hover::CELL_MOUSE_OVER;
use crate::ui::Rect4;
use crate::ui_kit::hit_test;
use crate::ui_manager::{UiPointerState, UiSurfaceKind};
use crate::Form;

/// Single shared cache of loaded item `.spr` icon textures across all UI screens.
#[derive(Resource, Default)]
pub struct ItemIconCache {
    handles: HashMap<String, Handle<Image>>,
}

impl ItemIconCache {
    /// Load (or fetch cached) frame 0 of an item icon `.spr`.
    pub fn get_or_load(
        &mut self,
        files: &Files,
        images: &mut Assets<Image>,
        vpath: &str,
    ) -> Option<Handle<Image>> {
        if vpath.is_empty() {
            return None;
        }
        load_icon(files, images, &mut self.handles, vpath)
    }

    pub fn len(&self) -> usize {
        self.handles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handles.is_empty()
    }

    pub fn contains(&self, vpath: &str) -> bool {
        self.handles.contains_key(vpath)
    }
}

/// Geometry specification for a multi-cell SHXT item grid (`bag`, `store_box`, `trade`, etc.).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemGridSpec {
    pub origin: (f32, f32),
    pub cols: usize,
    pub rows: usize,
    pub scale: f32,
    pub cell_px: f32,
    pub inset: f32,
    pub count_font_px: f32,
}

impl ItemGridSpec {
    /// Standard SHXT grid at `(left, top)` in 800×600 ini pixels with `cols × rows` cells.
    pub const fn shxt_grid(origin: (f32, f32), cols: usize, rows: usize) -> Self {
        Self {
            origin,
            cols,
            rows,
            scale: SCALE,
            cell_px: CELL,
            inset: GRID_INSET,
            count_font_px: 9.0 * SCALE,
        }
    }

    /// Standard 6×10 `[ItemBox]` shared by the bag (`UiItem.ini`) and chest (`UiStoreBox.ini`).
    pub const fn shxt_bag() -> Self {
        Self::shxt_grid((GRID_LEFT, GRID_TOP), BAG_GRID_W, BAG_GRID_H)
    }

    pub const fn total_cells(&self) -> usize {
        self.cols * self.rows
    }

    /// Scaled pixel rectangle for a tile spanning `w_cells × h_cells` starting at `(gx, gy)`.
    pub fn tile_rect(&self, gx: usize, gy: usize, w_cells: usize, h_cells: usize) -> Rect4 {
        let (l, t, px_w, px_h) = item_rect(gx, gy, w_cells, h_cells);
        Rect4 {
            x: l * self.scale,
            y: t * self.scale,
            w: px_w * self.scale,
            h: px_h * self.scale,
        }
    }

    /// Inner icon pixel size respecting SHXT `UnitBorder=2`.
    pub fn icon_inner_size(&self, dims: (usize, usize)) -> Vec2 {
        let (_, _, px_w, px_h) = item_rect(0, 0, dims.0, dims.1);
        Vec2::new(
            (px_w - 2.0).max(1.0) * self.scale,
            (px_h - 2.0).max(1.0) * self.scale,
        )
    }
}

/// Spawn a reusable SHXT multi-cell item grid (`cols × rows` hit cells + pooled item tiles).
pub fn spawn_item_grid_nodes<C: Bundle, T: Bundle, I: Bundle, N: Bundle>(
    parent: &mut ChildSpawnerCommands,
    spec: ItemGridSpec,
    cell: impl Fn(u8, u8) -> C,
    tile: impl Fn(usize) -> T,
    icon: impl Fn(usize) -> I,
    count: impl Fn(usize) -> N,
) {
    let cell_scaled = spec.cell_px * spec.scale;
    parent
        .spawn(Node {
            position_type: PositionType::Absolute,
            left: Val::Px(spec.origin.0 * spec.scale),
            top: Val::Px(spec.origin.1 * spec.scale),
            width: Val::Px(spec.cols as f32 * cell_scaled),
            height: Val::Px(spec.rows as f32 * cell_scaled),
            ..default()
        })
        .with_children(|grid| {
            for gy in 0..spec.rows {
                for gx in 0..spec.cols {
                    let r = spec.tile_rect(gx, gy, 1, 1);
                    grid.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(r.x),
                            top: Val::Px(r.y),
                            width: Val::Px(r.w),
                            height: Val::Px(r.h),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        BackgroundColor(Color::NONE),
                        BorderColor::all(Color::NONE),
                        cell(gx as u8, gy as u8),
                    ));
                }
            }
            for idx in 0..spec.total_cells() {
                grid.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Px(cell_scaled),
                        height: Val::Px(cell_scaled),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        overflow: Overflow::clip(),
                        display: Display::None,
                        ..default()
                    },
                    ItemFace::default(),
                    tile(idx),
                ))
                .with_children(|c| {
                    spawn_item_back(c, spec.inset);
                    c.spawn((
                        ImageNode::default(),
                        Node {
                            width: Val::Px(cell_scaled),
                            height: Val::Px(cell_scaled),
                            ..default()
                        },
                        Visibility::Hidden,
                        icon(idx),
                    ));
                    c.spawn((
                        BitmapText::label("", spec.count_font_px, Color::WHITE),
                        Node {
                            position_type: PositionType::Absolute,
                            right: Val::Px(1.0),
                            bottom: Val::Px(0.0),
                            ..default()
                        },
                        count(idx),
                    ));
                    spawn_item_ring(c, spec.inset);
                });
            }
        });
}

/// Position a pooled grid tile `node` for `it` inside `spec`. Returns `(gx, gy, w, h)` in cells.
pub fn place_grid_item_tile(
    node: &mut Node,
    it: &ClientItem,
    idx: usize,
    spec: &ItemGridSpec,
) -> (usize, usize, usize, usize) {
    let (gx, gy) = item_grid_pos(it, idx, spec.cols, spec.rows);
    let (w, h) = it.dims();
    let r = spec.tile_rect(gx, gy, w, h);
    node.display = Display::Flex;
    node.left = Val::Px(r.x);
    node.top = Val::Px(r.y);
    node.width = Val::Px(r.w);
    node.height = Val::Px(r.h);
    (gx, gy, w, h)
}

/// Synchronize a grid item's icon image, size (`UnitBorder=2`), and visibility via shared [`ItemIconCache`].
pub fn sync_grid_item_icon(
    item: Option<&ClientItem>,
    files: &Files,
    images: &mut Assets<Image>,
    cache: &mut ItemIconCache,
    scale: f32,
    node: &mut Node,
    img: &mut ImageNode,
    vis: &mut Visibility,
) {
    *vis = Visibility::Hidden;
    let Some(it) = item else { return };
    let (w, h) = it.dims();
    let (_, _, px_w, px_h) = item_rect(0, 0, w, h);
    node.width = Val::Px((px_w - 2.0).max(1.0) * scale);
    node.height = Val::Px((px_h - 2.0).max(1.0) * scale);
    if let Some(handle) = cache.get_or_load(files, images, &it.icon) {
        if img.image != handle {
            img.image = handle;
        }
        *vis = Visibility::Inherited;
    }
}

/// Reusable item-slot component managed automatically by [`update_item_slots`] and [`sync_item_slots`].
///
/// Any hovered [`ItemSlot`] containing `Some(item)` is picked up automatically by `item_hover`
/// to display the authentic SHXT item tooltip without adding screen-specific branches.
#[derive(Component, Clone, Debug)]
pub struct ItemSlot {
    pub surface: UiSurfaceKind,
    pub max_w: f32,
    pub max_h: f32,
    pub show_stack_count: bool,
    pub show_quality_frame: bool,
    /// When `true`, renders a subtle `?` placeholder if `item` is `Some` but its `.spr` cannot load.
    pub show_missing_mark: bool,
    /// When `Some(equip_slot)`, tooltips light up hidden magic lines using `item.active_count`.
    pub worn_slot: Option<usize>,
    pub item: Option<ClientItem>,
    pub hovered: bool,
}

impl ItemSlot {
    pub fn new(surface: UiSurfaceKind, max_w: f32, max_h: f32) -> Self {
        Self {
            surface,
            max_w: max_w.max(16.0),
            max_h: max_h.max(16.0),
            show_stack_count: true,
            show_quality_frame: true,
            show_missing_mark: false,
            worn_slot: None,
            item: None,
            hovered: false,
        }
    }

    pub fn with_worn_slot(mut self, slot: usize) -> Self {
        self.worn_slot = Some(slot);
        self.show_stack_count = false;
        self
    }

    pub fn with_stack_count(mut self, show: bool) -> Self {
        self.show_stack_count = show;
        self
    }

    pub fn with_quality_frame(mut self, show: bool) -> Self {
        self.show_quality_frame = show;
        self
    }

    pub fn with_missing_mark(mut self, show: bool) -> Self {
        self.show_missing_mark = show;
        self
    }

    /// Compute icon display size for grid dimensions `dims` (`(cols, rows)`),
    /// preserving aspect ratio while fitting inside `(max_w, max_h)`.
    pub fn fit_icon_size(dims: (usize, usize), max_w: f32, max_h: f32) -> Vec2 {
        let cell_px = 26.0;
        let desired_w = (dims.0.max(1) as f32) * cell_px;
        let desired_h = (dims.1.max(1) as f32) * cell_px;
        let scale = (max_w / desired_w).min(max_h / desired_h).min(1.0);
        Vec2::new((desired_w * scale).floor().max(1.0), (desired_h * scale).floor().max(1.0))
    }
}

#[derive(Component, Clone, Copy)]
pub struct ItemSlotIcon {
    pub slot_entity: Entity,
}

#[derive(Component, Clone, Copy)]
pub struct ItemSlotCount {
    pub slot_entity: Entity,
}

#[derive(Component, Clone, Copy)]
pub struct ItemSlotMissingMark {
    pub slot_entity: Entity,
}

fn spawn_item_slot_children(cell: &mut ChildSpawnerCommands, slot_entity: Entity, max_w: f32, max_h: f32) {
    spawn_item_back(cell, 0.0);
    spawn_item_ring(cell, 0.0);
    cell.spawn((
        Node {
            width: Val::Px(max_w),
            height: Val::Px(max_h),
            display: Display::None,
            ..default()
        },
        ImageNode::default(),
        ItemSlotIcon { slot_entity },
    ));
    cell.spawn((
        BitmapText::label("?", 12.0, Color::srgb_u8(168, 162, 146)),
        Node {
            display: Display::None,
            ..default()
        },
        ItemSlotMissingMark { slot_entity },
    ));
    cell.spawn((
        BitmapText::label("", 12.0, Color::WHITE),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(2.0),
            bottom: Val::Px(1.0),
            display: Display::None,
            ..default()
        },
        ItemSlotCount { slot_entity },
    ));
}

/// Spawns a positioned [`ItemSlot`] cell with `item_face` backdrop/glow, icon node, and stack counter.
pub fn spawn_item_slot(
    parent: &mut ChildSpawnerCommands,
    rect: Rect4,
    slot: ItemSlot,
) -> Entity {
    let max_w = slot.max_w;
    let max_h = slot.max_h;
    let mut cell_cmd = parent.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(rect.x),
            top: Val::Px(rect.y),
            width: Val::Px(rect.w.max(16.0)),
            height: Val::Px(rect.h.max(16.0)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::NONE),
        ItemFace::default(),
        slot,
    ));
    let slot_entity = cell_cmd.id();
    cell_cmd.with_children(|cell| {
        spawn_item_slot_children(cell, slot_entity, max_w, max_h);
    });
    slot_entity
}

/// Spawns a flex-positioned [`ItemSlot`] box with explicit background and border colors.
pub fn spawn_item_slot_box(
    parent: &mut ChildSpawnerCommands,
    w: f32,
    h: f32,
    bg: Color,
    border: Color,
    border_px: f32,
    slot: ItemSlot,
) -> Entity {
    let max_w = slot.max_w;
    let max_h = slot.max_h;
    let mut cell_cmd = parent.spawn((
        Node {
            width: Val::Px(w.max(16.0)),
            height: Val::Px(h.max(16.0)),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border: UiRect::all(Val::Px(border_px)),
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(bg),
        BorderColor::all(border),
        ItemFace::default(),
        slot,
    ));
    let slot_entity = cell_cmd.id();
    cell_cmd.with_children(|cell| {
        spawn_item_slot_children(cell, slot_entity, max_w, max_h);
    });
    slot_entity
}

/// Updates `ItemSlot::hovered` for all visible slots via [`UiPointerState`] and [`hit_test`].
pub fn update_item_slots(
    form: Res<Form>,
    pointer: Res<UiPointerState>,
    mut slots: Query<(
        &mut ItemSlot,
        &ComputedNode,
        &UiGlobalTransform,
        Option<&InheritedVisibility>,
    )>,
) {
    for (mut slot, cn, tf, vis) in &mut slots {
        let visible = form.in_game && vis.is_none_or(|v| v.get());
        if !visible || !pointer.allows(slot.surface) {
            slot.hovered = false;
            continue;
        }
        slot.hovered = pointer
            .cursor_phys
            .is_some_and(|pt| hit_test(cn, tf, pt));
    }
}

/// Synchronizes `ItemFace`, cached `.spr` icon `ImageNode`, missing-icon `?`, and stack counter for all [`ItemSlot`]s.
pub fn sync_item_slots(
    files: Option<Res<Files>>,
    stats: Option<Res<PlayerStats>>,
    mut images: ResMut<Assets<Image>>,
    mut cache: ResMut<ItemIconCache>,
    mut slot_q: Query<(&ItemSlot, &mut ItemFace)>,
    mut icon_q: Query<
        (&ItemSlotIcon, &mut Node, &mut ImageNode),
        (Without<ItemSlotCount>, Without<ItemSlotMissingMark>),
    >,
    mut missing_q: Query<
        (&ItemSlotMissingMark, &mut Node),
        (Without<ItemSlotIcon>, Without<ItemSlotCount>),
    >,
    mut count_q: Query<
        (&ItemSlotCount, &mut Node, &mut BitmapText),
        (Without<ItemSlotIcon>, Without<ItemSlotMissingMark>),
    >,
) {
    let default_stats = PlayerStats::default();
    let stats_ref = stats.as_deref().unwrap_or(&default_stats);

    for (slot, mut face) in &mut slot_q {
        let want_face = if let Some(item) = slot.item.as_ref() {
            if slot.show_quality_frame {
                ItemFace {
                    back: item_back(item, stats_ref, slot.hovered),
                    glow: item_glow(item),
                }
            } else {
                ItemFace {
                    back: if slot.hovered { CELL_MOUSE_OVER } else { Color::NONE },
                    glow: None,
                }
            }
        } else {
            ItemFace::default()
        };
        if *face != want_face {
            *face = want_face;
        }
    }

    let mut loaded_slots: std::collections::HashSet<Entity> = std::collections::HashSet::new();
    for (icon_ref, mut node, mut img) in &mut icon_q {
        let Ok((slot, _)) = slot_q.get(icon_ref.slot_entity) else {
            continue;
        };
        if let (Some(item), Some(files)) = (slot.item.as_ref(), files.as_deref()) {
            let sz = ItemSlot::fit_icon_size(item.dims(), slot.max_w, slot.max_h);
            if node.width != Val::Px(sz.x) {
                node.width = Val::Px(sz.x);
            }
            if node.height != Val::Px(sz.y) {
                node.height = Val::Px(sz.y);
            }
            if let Some(handle) = cache.get_or_load(files, &mut images, &item.icon) {
                if img.image != handle {
                    img.image = handle;
                }
                if node.display != Display::Flex {
                    node.display = Display::Flex;
                }
                loaded_slots.insert(icon_ref.slot_entity);
                continue;
            }
        }
        if node.display != Display::None {
            node.display = Display::None;
        }
    }

    for (mark_ref, mut node) in &mut missing_q {
        let Ok((slot, _)) = slot_q.get(mark_ref.slot_entity) else {
            continue;
        };
        let show_q = slot.show_missing_mark
            && slot.item.is_some()
            && !loaded_slots.contains(&mark_ref.slot_entity);
        let want = if show_q { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
        }
    }

    for (cnt_ref, mut node, mut txt) in &mut count_q {
        let Ok((slot, _)) = slot_q.get(cnt_ref.slot_entity) else {
            continue;
        };
        let show = slot
            .item
            .as_ref()
            .filter(|it| slot.show_stack_count && it.count > 1)
            .map(|it| it.count.to_string());
        if let Some(want) = show {
            if node.display != Display::Flex {
                node.display = Display::Flex;
            }
            if txt.text != want {
                txt.text = want;
            }
        } else if node.display != Display::None {
            node.display = Display::None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_icon_size_preserves_aspect_ratio_inside_slot_bounds() {
        // Tall 2x3 weapon in 48x100 weapon slot -> fits at natural 52x78 scaled by 48/52
        let sz = ItemSlot::fit_icon_size((2, 3), 48.0, 100.0);
        assert!(sz.x <= 48.0 && sz.y <= 100.0);
        assert!((sz.y / sz.x - 1.5).abs() < 0.1, "sz={sz:?}");

        // 1x1 ring in 22x22 slot -> square 22x22
        let ring = ItemSlot::fit_icon_size((1, 1), 22.0, 22.0);
        assert_eq!(ring, Vec2::new(22.0, 22.0));

        // 2x1 necklace in 48x22 slot -> fits within height 22 while preserving 2:1
        let neck = ItemSlot::fit_icon_size((2, 1), 48.0, 22.0);
        assert!(neck.x <= 48.0 && neck.y <= 22.0);
        assert!((neck.x / neck.y - 2.0).abs() < 0.1, "neck={neck:?}");
    }

    #[test]
    fn update_item_slots_tracks_hover_respecting_surface() {
        let mut world = World::new();
        world.insert_resource(Form { in_game: true, ..Default::default() });
        world.insert_resource(UiPointerState {
            cursor_phys: Some(Vec2::new(100.0, 100.0)),
            top_surface: Some(UiSurfaceKind::ViewEquipPanel),
            pointer_over_ui: true,
            ..Default::default()
        });

        let mut cn = ComputedNode::default();
        cn.size = Vec2::new(48.0, 48.0);
        let tf = UiGlobalTransform::from(bevy::math::Affine2::from_translation(Vec2::new(100.0, 100.0)));
        let ent = world
            .spawn((
                ItemSlot::new(UiSurfaceKind::ViewEquipPanel, 48.0, 48.0).with_worn_slot(2),
                cn,
                tf,
                InheritedVisibility::VISIBLE,
            ))
            .id();

        let mut schedule = Schedule::default();
        schedule.add_systems(update_item_slots);

        schedule.run(&mut world);
        assert!(world.get::<ItemSlot>(ent).unwrap().hovered);

        // Another surface covers ViewEquipPanel -> hover clears
        world.resource_mut::<UiPointerState>().top_surface = Some(UiSurfaceKind::ModalPrompt);
        schedule.run(&mut world);
        assert!(!world.get::<ItemSlot>(ent).unwrap().hovered);
    }

    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    #[test]
    fn item_icon_cache_loads_once_and_reuses_handle() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let files = Files::scan(&root);
        let mut images = Assets::<Image>::default();
        let mut cache = ItemIconCache::default();
        let path = r"\spr\ui3\ky_nang\ky_nang-quan_be.spr";
        let h1 = cache.get_or_load(&files, &mut images, path).expect("first load");
        let count_after_first = images.len();
        let h2 = cache.get_or_load(&files, &mut images, path).expect("cached load");
        assert_eq!(h1, h2);
        assert_eq!(images.len(), count_after_first, "second lookup must not allocate new Image");
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn item_grid_spec_computes_exact_shxt_cell_and_icon_geometry() {
        let bag = ItemGridSpec::shxt_bag();
        assert_eq!((bag.cols, bag.rows, bag.total_cells()), (BAG_GRID_W, BAG_GRID_H, 60));

        let c00 = bag.tile_rect(0, 0, 1, 1);
        let c23 = bag.tile_rect(2, 3, 2, 3);
        assert!((c23.x - 2.0 * CELL * SCALE).abs() < 1e-4);
        assert!((c23.y - 3.0 * CELL * SCALE).abs() < 1e-4);
        assert!((c23.w - 2.0 * c00.w).abs() < 1e-4);
        assert!((c23.h - 3.0 * c00.h).abs() < 1e-4);

        let icon = bag.icon_inner_size((2, 3));
        assert!((icon.x - (2.0 * CELL - 2.0) * SCALE).abs() < 1e-4);
        assert!((icon.y - (3.0 * CELL - 2.0) * SCALE).abs() < 1e-4);
    }

    #[cfg_attr(no_client_data, ignore = "cần data/client")]
    #[test]
    fn item_icon_cache_shared_across_multiple_systems() {
        #[derive(Resource, Default)]
        struct Seen(Vec<Handle<Image>>);

        fn sys_a(
            files: Res<Files>,
            mut images: ResMut<Assets<Image>>,
            mut cache: ResMut<ItemIconCache>,
            mut seen: ResMut<Seen>,
        ) {
            if let Some(h) = cache.get_or_load(&files, &mut images, r"\spr\ui3\ky_nang\ky_nang-quan_be.spr") {
                seen.0.push(h);
            }
        }
        fn sys_b(
            files: Res<Files>,
            mut images: ResMut<Assets<Image>>,
            mut cache: ResMut<ItemIconCache>,
            mut seen: ResMut<Seen>,
        ) {
            if let Some(h) = cache.get_or_load(&files, &mut images, r"\spr\ui3\ky_nang\ky_nang-quan_be.spr") {
                seen.0.push(h);
            }
        }

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/client");
        let mut world = World::new();
        world.insert_resource(Files::scan(&root));
        world.init_resource::<Assets<Image>>();
        world.init_resource::<ItemIconCache>();
        world.init_resource::<Seen>();

        let mut schedule = Schedule::default();
        schedule.add_systems((sys_a, sys_b).chain());
        schedule.run(&mut world);

        let seen = &world.resource::<Seen>().0;
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0], seen[1], "both systems must receive the exact same cached Handle<Image>");
        assert_eq!(world.resource::<Assets<Image>>().len(), 1);
        assert_eq!(world.resource::<ItemIconCache>().len(), 1);
    }

    #[test]
    fn sync_item_slots_shows_missing_mark_when_icon_unavailable() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<ItemIconCache>();

        let mut slot = ItemSlot::new(UiSurfaceKind::TestToolPanel, 40.0, 40.0)
            .with_quality_frame(false)
            .with_missing_mark(true);
        slot.item = Some(ClientItem {
            name: "Thiếu ảnh".into(),
            icon: r"\spr\item\missing_does_not_exist.spr".into(),
            ..Default::default()
        });
        let slot_ent = world.spawn((slot, ItemFace::default())).id();
        let icon_ent = world
            .spawn((Node { display: Display::None, ..default() }, ImageNode::default(), ItemSlotIcon { slot_entity: slot_ent }))
            .id();
        let mark_ent = world
            .spawn((Node { display: Display::None, ..default() }, BitmapText::label("?", 12.0, Color::WHITE), ItemSlotMissingMark { slot_entity: slot_ent }))
            .id();

        let mut schedule = Schedule::default();
        schedule.add_systems(sync_item_slots);
        schedule.run(&mut world);

        assert_eq!(world.get::<Node>(icon_ent).unwrap().display, Display::None);
        assert_eq!(world.get::<Node>(mark_ent).unwrap().display, Display::Flex);
    }
}
