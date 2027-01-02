//! Reusable SHXT 2006 UI building blocks for Bevy ECS (`Epic #899`).
//!
//! Organized into composable primitives so feature screens stay thin and share
//! pointer hit-testing, `.spr` button state transitions, centralized keyboard focus,
//! and unified `Esc` / modal window lifecycle without duplicating boilerplate.

#![allow(dead_code, unused_imports)]

pub mod button;
pub mod context_menu;
pub mod focus;
pub mod input;
pub mod item_slot;
pub mod prompt;
pub mod scroll_list;
pub mod tab_bar;
pub mod window;

pub use button::{
    spawn_spr_button_from_ini, update_spr_buttons, SprButton, SprButtonFrames, UiButtonClicked,
};
pub use context_menu::{
    clamp_menu_position, spawn_context_menu, sync_context_menu, update_context_menu,
    ActiveContextMenu, ContextMenuItem, ContextMenuSelected, ContextMenuState,
    MAX_CONTEXT_MENU_ITEMS,
};
pub use focus::{sync_keyboard_focus, KeyboardFocusOwner, UiKeyboardFocus};
pub use input::{truncate_utf8_bytes, InputOutcome, NumberField, TextField};
pub use item_slot::{
    place_grid_item_tile, spawn_item_grid_nodes, spawn_item_slot, spawn_item_slot_box,
    sync_grid_item_icon, sync_item_slots, update_item_slots, ItemGridSpec, ItemIconCache, ItemSlot,
};
pub use prompt::{
    spawn_modal_prompt, sync_modal_prompt, update_modal_prompt, ActivePrompt, ModalPromptResult,
    ModalPromptState, PromptKind, PromptValue,
};
pub use scroll_list::{wheel_line_delta, ScrollListState};
pub use tab_bar::{update_tab_bars, TabBarBtn, TabBarState, UiTabSelected};
pub use window::{
    close_esc_windows, centered_scaled_node, scaled_node, set_node_visible, shxt_panel_image, spawn_shxt_window,
    sync_ui_windows, sync_window_node, UiWindow, UiWindowCloseBtn, UiWindowClosed, UiWindowSpec,
};

use bevy::prelude::*;

/// Single source of truth for pointer hit-testing against a laid-out Bevy UI node.
#[inline]
pub fn hit_test(node: &ComputedNode, tf: &UiGlobalTransform, cursor_phys: Vec2) -> bool {
    node.size.x > 0.0 && node.size.y > 0.0 && node.contains_point(*tf, cursor_phys)
}

/// Optional-cursor variant of [`hit_test`].
#[inline]
pub fn hit_test_opt(cursor_phys: Option<Vec2>, node: &ComputedNode, tf: &UiGlobalTransform) -> bool {
    cursor_phys.is_some_and(|pt| hit_test(node, tf, pt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_test_checks_non_empty_bounds_and_point_containment() {
        let mut empty = ComputedNode::default();
        empty.size = Vec2::ZERO;
        let tf = UiGlobalTransform::from(bevy::math::Affine2::from_translation(Vec2::new(100.0, 100.0)));
        assert!(!hit_test(&empty, &tf, Vec2::new(100.0, 100.0)));

        let mut box_node = ComputedNode::default();
        box_node.size = Vec2::new(80.0, 40.0);
        // `ComputedNode::contains_point` centers the rect around `tf.translation`.
        assert!(hit_test(&box_node, &tf, Vec2::new(100.0, 100.0)));
        assert!(hit_test(&box_node, &tf, Vec2::new(61.0, 81.0)));
        assert!(!hit_test(&box_node, &tf, Vec2::new(150.0, 100.0)));
        assert!(!hit_test(&box_node, &tf, Vec2::new(100.0, 130.0)));
    }
}
