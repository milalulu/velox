//! Fine-grained user preferences. Everything here is persisted as JSON in the
//! Velox data dir so a restart restores the exact interface the user chose.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    // Message area
    pub show_timestamps: bool,
    pub show_read_receipts: bool,
    pub show_sender_names: bool,
    pub show_reactions: bool,
    pub show_pinned_banner: bool,
    pub show_typing_in_header: bool,
    pub compact_messages: bool,
    pub bubble_max_width: u8,
    // Chat list
    pub show_unread_badges: bool,
    pub show_list_previews: bool,
    pub show_avatars: bool,
    // Composer
    pub show_attach_button: bool,
    pub show_emoji_button: bool,
    pub show_sticker_button: bool,
    pub show_schedule_button: bool,
    pub ctrl_enter_to_send: bool,
    // Behavior
    pub auto_scroll_on_new: bool,
    pub show_fps_badge: bool,
    pub confirm_before_delete: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            show_timestamps: true,
            show_read_receipts: true,
            show_sender_names: true,
            show_reactions: true,
            show_pinned_banner: true,
            show_typing_in_header: true,
            compact_messages: false,
            bubble_max_width: 70,
            show_unread_badges: true,
            show_list_previews: true,
            show_avatars: true,
            show_attach_button: true,
            show_emoji_button: true,
            show_sticker_button: true,
            show_schedule_button: true,
            ctrl_enter_to_send: false,
            auto_scroll_on_new: true,
            show_fps_badge: false,
            confirm_before_delete: true,
        }
    }
}

impl Prefs {
    pub fn path() -> PathBuf {
        crate::network::data_dir().join("velox-prefs.json")
    }

    pub fn load() -> Self {
        std::fs::read(Self::path())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = std::fs::write(Self::path(), bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip() {
        let prefs = Prefs::default();
        let bytes = serde_json::to_vec(&prefs).unwrap();
        let loaded: Prefs = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(loaded.show_timestamps, prefs.show_timestamps);
        assert_eq!(loaded.bubble_max_width, prefs.bubble_max_width);
        assert_eq!(loaded.ctrl_enter_to_send, prefs.ctrl_enter_to_send);
    }
}
