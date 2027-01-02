//! Centralized keyboard focus ownership (`UiKeyboardFocus`).
//!
//! Replaces scattered `!chat.typing && !minimap.blocks_keyboard() && !p0.blocks_keyboard() && ...`
//! checks across feature modules. New `ui_kit` widgets claim/release ownership directly,
//! while `sync_keyboard_focus` mirrors legacy input flags during incremental migration.

use bevy::prelude::*;

use crate::chat_ui::ChatState;
use crate::minimap::MinimapState;
use crate::p0_ui::P0State;

/// Logical owner currently holding text/numeric keyboard focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyboardFocusOwner {
    Chat,
    ModalPrompt,
    MinimapCoord,
    P0Input,
    TongPrompt,
    Inline(Entity),
    Custom(&'static str),
}

/// Single resource queried by hotkeys, movement, and input widgets to check keyboard focus.
#[derive(Resource, Default, Debug)]
pub struct UiKeyboardFocus {
    owner: Option<KeyboardFocusOwner>,
    legacy_blocked: bool,
}

impl UiKeyboardFocus {
    /// Claim keyboard focus for `owner`.
    pub fn claim(&mut self, owner: KeyboardFocusOwner) {
        self.owner = Some(owner);
    }

    /// Release focus only if `owner` currently holds it.
    pub fn release(&mut self, owner: KeyboardFocusOwner) {
        if self.owner == Some(owner) {
            self.owner = None;
        }
    }

    /// Clear any explicit focus owner (e.g. when returning to login).
    pub fn clear(&mut self) {
        self.owner = None;
        self.legacy_blocked = false;
    }

    /// Current explicit focus owner, if any.
    pub fn owner(&self) -> Option<KeyboardFocusOwner> {
        self.owner
    }

    /// Returns `true` when `owner` is the active focus owner.
    pub fn is_owned_by(&self, owner: KeyboardFocusOwner) -> bool {
        self.owner == Some(owner)
    }

    /// Returns `true` when any `ui_kit` or legacy text/number input currently owns keyboard input.
    pub fn is_blocked(&self) -> bool {
        self.owner.is_some() || self.legacy_blocked
    }

    /// Returns whether another input currently owns the keyboard.
    pub fn is_blocked_except(&self, owner: KeyboardFocusOwner) -> bool {
        self.legacy_blocked || self.owner.is_some_and(|current| current != owner)
    }

    /// Update the mirrored legacy-blocked flag from existing pre-`ui_kit` resources.
    pub fn set_legacy_blocked(&mut self, blocked: bool) {
        self.legacy_blocked = blocked;
    }
}

/// Mirrors legacy input-blocking flags into [`UiKeyboardFocus`] every frame so all callers
/// using `UiKeyboardFocus::is_blocked()` stay 100% consistent during incremental migration.
pub fn sync_keyboard_focus(
    mut focus: ResMut<UiKeyboardFocus>,
    chat: Option<Res<ChatState>>,
    minimap: Option<Res<MinimapState>>,
    p0: Option<Res<P0State>>,
) {
    if chat.as_deref().is_some_and(|c| c.typing) {
        if focus.owner().is_none() { focus.claim(KeyboardFocusOwner::Chat); }
    } else {
        focus.release(KeyboardFocusOwner::Chat);
    }
    let legacy = minimap.as_deref().is_some_and(|m| m.blocks_keyboard())
        || p0.as_deref().is_some_and(|p| p.blocks_keyboard());
    focus.set_legacy_blocked(legacy);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claim_release_and_legacy_mirror_behavior() {
        let mut focus = UiKeyboardFocus::default();
        assert!(!focus.is_blocked());
        assert_eq!(focus.owner(), None);

        focus.claim(KeyboardFocusOwner::ModalPrompt);
        assert!(focus.is_blocked());
        assert!(focus.is_owned_by(KeyboardFocusOwner::ModalPrompt));

        // Releasing a different owner must not drop ModalPrompt focus.
        focus.release(KeyboardFocusOwner::Chat);
        assert!(focus.is_owned_by(KeyboardFocusOwner::ModalPrompt));

        focus.release(KeyboardFocusOwner::ModalPrompt);
        assert!(!focus.is_blocked());
        assert_eq!(focus.owner(), None);

        assert!(!focus.is_blocked_except(KeyboardFocusOwner::Chat));
        focus.claim(KeyboardFocusOwner::Chat);
        assert!(!focus.is_blocked_except(KeyboardFocusOwner::Chat));
        // Legacy flags also block the current owner.
        focus.set_legacy_blocked(true);
        assert!(focus.is_blocked_except(KeyboardFocusOwner::Chat));
        assert!(focus.is_blocked());
        focus.clear();
        assert!(!focus.is_blocked());
    }

    #[test]
    fn sync_keyboard_focus_tracks_legacy_resources() {
        let mut world = World::new();
        world.init_resource::<UiKeyboardFocus>();
        world.insert_resource(ChatState::welcome("JX"));
        let mut schedule = Schedule::default();
        schedule.add_systems(sync_keyboard_focus);

        schedule.run(&mut world);
        assert!(!world.resource::<UiKeyboardFocus>().is_blocked());

        world.resource_mut::<ChatState>().typing = true;
        schedule.run(&mut world);
        assert!(world.resource::<UiKeyboardFocus>().is_owned_by(KeyboardFocusOwner::Chat));

        world.resource_mut::<UiKeyboardFocus>().claim(KeyboardFocusOwner::ModalPrompt);
        schedule.run(&mut world);
        assert!(world.resource::<UiKeyboardFocus>().is_owned_by(KeyboardFocusOwner::ModalPrompt));
        world.resource_mut::<UiKeyboardFocus>().release(KeyboardFocusOwner::ModalPrompt);
        schedule.run(&mut world);
        assert!(world.resource::<UiKeyboardFocus>().is_owned_by(KeyboardFocusOwner::Chat));

        world.resource_mut::<ChatState>().typing = false;
        schedule.run(&mut world);
        assert!(!world.resource::<UiKeyboardFocus>().is_blocked());
    }
}
