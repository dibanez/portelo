//! Keyboard shortcuts that work while a service webview has the focus.
//!
//! Keys pressed inside a service never reach the Portelo UI, so they are
//! caught at the toolkit level, mapped here to an action name and forwarded to
//! the UI, which runs the same actions for keys pressed in its own webview
//! (see `src/lib/shortcuts.ts`; both must stay in sync).

use serde::Serialize;

pub const SHORTCUT_EVENT: &str = "shortcut";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    /// Selects the n-th workspace (1-based, 1 to 9).
    Workspace(u8),
    NextService,
    PreviousService,
    Reload,
    Find,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Back,
    Forward,
    QuickSwitch,
    /// Shows or hides the AI assistant.
    Assistant,
}

impl Shortcut {
    /// Name of the action as the UI knows it.
    pub fn action(self) -> String {
        match self {
            Shortcut::Workspace(n) => format!("workspace:{n}"),
            Shortcut::NextService => "next-service".into(),
            Shortcut::PreviousService => "previous-service".into(),
            Shortcut::Reload => "reload".into(),
            Shortcut::Find => "find".into(),
            Shortcut::ZoomIn => "zoom-in".into(),
            Shortcut::ZoomOut => "zoom-out".into(),
            Shortcut::ZoomReset => "zoom-reset".into(),
            Shortcut::Back => "back".into(),
            Shortcut::Forward => "forward".into(),
            Shortcut::QuickSwitch => "quick-switch".into(),
            Shortcut::Assistant => "assistant".into(),
        }
    }
}

/// Shortcuts of the macOS "Go" menu, with their accelerators (Command on
/// macOS). The menu catches them before any webview, a service included.
#[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
pub fn menu_shortcuts() -> Vec<(Shortcut, String)> {
    let mut items = vec![
        (Shortcut::Back, "CmdOrCtrl+BracketLeft".to_string()),
        (Shortcut::Forward, "CmdOrCtrl+BracketRight".to_string()),
        (Shortcut::Reload, "CmdOrCtrl+R".to_string()),
        (Shortcut::Find, "CmdOrCtrl+F".to_string()),
        (Shortcut::QuickSwitch, "CmdOrCtrl+K".to_string()),
        (Shortcut::Assistant, "CmdOrCtrl+J".to_string()),
        (Shortcut::NextService, "Ctrl+Tab".to_string()),
        (Shortcut::PreviousService, "Ctrl+Shift+Tab".to_string()),
        (Shortcut::ZoomIn, "CmdOrCtrl+Equal".to_string()),
        (Shortcut::ZoomOut, "CmdOrCtrl+Minus".to_string()),
        (Shortcut::ZoomReset, "CmdOrCtrl+0".to_string()),
    ];
    items.extend((1..=9).map(|n| (Shortcut::Workspace(n), format!("CmdOrCtrl+{n}"))));
    items
}

impl Shortcut {
    /// The shortcut of an action name (`Shortcut::action`).
    #[cfg_attr(not(any(test, target_os = "macos")), allow(dead_code))]
    pub fn from_action(action: &str) -> Option<Shortcut> {
        if let Some(n) = action.strip_prefix("workspace:") {
            return match n.parse::<u8>() {
                Ok(n @ 1..=9) => Some(Shortcut::Workspace(n)),
                _ => None,
            };
        }
        menu_shortcuts()
            .into_iter()
            .map(|(shortcut, _)| shortcut)
            .find(|shortcut| shortcut.action() == action)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ShortcutPayload {
    pub action: String,
}

/// Maps a key press to a shortcut. `key` is the GDK key name (`r`, `Tab`,
/// `ISO_Left_Tab`, `plus`, `KP_Add`, `F5`, `Left`...). Other shortcuts with
/// Alt than Alt+Left/Right are left to the page.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn shortcut_for(key: &str, ctrl: bool, shift: bool, alt: bool) -> Option<Shortcut> {
    if alt {
        return match key {
            "Left" if !ctrl && !shift => Some(Shortcut::Back),
            "Right" if !ctrl && !shift => Some(Shortcut::Forward),
            _ => None,
        };
    }
    if !ctrl {
        return match key {
            "F5" => Some(Shortcut::Reload),
            // Dedicated keys of some keyboards.
            "Back" => Some(Shortcut::Back),
            "Forward" => Some(Shortcut::Forward),
            _ => None,
        };
    }
    let digit = key.strip_prefix("KP_").unwrap_or(key);
    if let Ok(n @ 1..=9) = digit.parse::<u8>() {
        return Some(Shortcut::Workspace(n));
    }
    match key {
        "Tab" if shift => Some(Shortcut::PreviousService),
        "ISO_Left_Tab" => Some(Shortcut::PreviousService),
        "Tab" | "Page_Down" => Some(Shortcut::NextService),
        "Page_Up" => Some(Shortcut::PreviousService),
        "r" | "R" | "F5" => Some(Shortcut::Reload),
        "f" | "F" => Some(Shortcut::Find),
        "k" | "K" => Some(Shortcut::QuickSwitch),
        "j" | "J" => Some(Shortcut::Assistant),
        "plus" | "equal" | "KP_Add" => Some(Shortcut::ZoomIn),
        "minus" | "underscore" | "KP_Subtract" => Some(Shortcut::ZoomOut),
        "0" | "KP_0" => Some(Shortcut::ZoomReset),
        _ => None,
    }
}

/// The key name `shortcut_for` expects for a Windows virtual-key code.
#[cfg_attr(not(any(test, target_os = "windows")), allow(dead_code))]
pub fn windows_key_name(vk: u32) -> Option<&'static str> {
    const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    const PAD_DIGITS: [&str; 10] = [
        "KP_0", "KP_1", "KP_2", "KP_3", "KP_4", "KP_5", "KP_6", "KP_7", "KP_8", "KP_9",
    ];
    Some(match vk {
        0x30..=0x39 => DIGITS[(vk - 0x30) as usize],
        0x60..=0x69 => PAD_DIGITS[(vk - 0x60) as usize],
        0x09 => "Tab",
        0x21 => "Page_Up",
        0x22 => "Page_Down",
        0x25 => "Left",
        0x27 => "Right",
        0x46 => "f",
        0x4A => "j",
        0x4B => "k",
        0x52 => "r",
        0x74 => "F5",
        0x6B => "KP_Add",
        0x6D => "KP_Subtract",
        0xBB => "plus",
        0xBD => "minus",
        0xA6 => "Back",
        0xA7 => "Forward",
        _ => return None,
    })
}

/// Every action name, for the contract test against the UI.
#[cfg(test)]
pub fn all_actions() -> Vec<String> {
    let mut actions: Vec<String> = (1..=9).map(|n| Shortcut::Workspace(n).action()).collect();
    actions.extend(
        [
            Shortcut::NextService,
            Shortcut::PreviousService,
            Shortcut::Reload,
            Shortcut::Find,
            Shortcut::ZoomIn,
            Shortcut::ZoomOut,
            Shortcut::ZoomReset,
            Shortcut::Back,
            Shortcut::Forward,
            Shortcut::QuickSwitch,
            Shortcut::Assistant,
        ]
        .map(Shortcut::action),
    );
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctrl(key: &str) -> Option<Shortcut> {
        shortcut_for(key, true, false, false)
    }

    #[test]
    fn ctrl_digits_select_workspaces() {
        for n in 1..=9u8 {
            assert_eq!(ctrl(&n.to_string()), Some(Shortcut::Workspace(n)));
        }
        assert_eq!(ctrl("KP_3"), Some(Shortcut::Workspace(3)));
        assert_eq!(ctrl("0"), Some(Shortcut::ZoomReset));
        assert_eq!(shortcut_for("1", false, false, false), None);
    }

    #[test]
    fn ctrl_tab_cycles_services() {
        assert_eq!(ctrl("Tab"), Some(Shortcut::NextService));
        assert_eq!(ctrl("Page_Down"), Some(Shortcut::NextService));
        assert_eq!(ctrl("Page_Up"), Some(Shortcut::PreviousService));
        assert_eq!(ctrl("ISO_Left_Tab"), Some(Shortcut::PreviousService));
        assert_eq!(
            shortcut_for("Tab", true, true, false),
            Some(Shortcut::PreviousService)
        );
        assert_eq!(shortcut_for("Tab", false, false, false), None);
    }

    #[test]
    fn reload_find_and_zoom() {
        assert_eq!(ctrl("r"), Some(Shortcut::Reload));
        assert_eq!(shortcut_for("R", true, true, false), Some(Shortcut::Reload));
        assert_eq!(
            shortcut_for("F5", false, false, false),
            Some(Shortcut::Reload)
        );
        assert_eq!(ctrl("f"), Some(Shortcut::Find));
        assert_eq!(ctrl("k"), Some(Shortcut::QuickSwitch));
        assert_eq!(ctrl("J"), Some(Shortcut::Assistant));
        assert_eq!(ctrl("plus"), Some(Shortcut::ZoomIn));
        assert_eq!(ctrl("equal"), Some(Shortcut::ZoomIn));
        assert_eq!(ctrl("KP_Add"), Some(Shortcut::ZoomIn));
        assert_eq!(ctrl("minus"), Some(Shortcut::ZoomOut));
        assert_eq!(ctrl("KP_Subtract"), Some(Shortcut::ZoomOut));
    }

    #[test]
    fn alt_arrows_go_back_and_forward() {
        assert_eq!(
            shortcut_for("Left", false, false, true),
            Some(Shortcut::Back)
        );
        assert_eq!(
            shortcut_for("Right", false, false, true),
            Some(Shortcut::Forward)
        );
        assert_eq!(
            shortcut_for("Back", false, false, false),
            Some(Shortcut::Back)
        );
        // Ctrl+Alt+Left (workspace switching in some desktops) and plain arrows stay.
        assert_eq!(shortcut_for("Left", true, false, true), None);
        assert_eq!(shortcut_for("Left", false, false, false), None);
        assert_eq!(shortcut_for("Up", false, false, true), None);
    }

    #[test]
    fn leaves_other_keys_to_the_page() {
        assert_eq!(ctrl("c"), None);
        assert_eq!(ctrl("v"), None);
        assert_eq!(shortcut_for("r", false, false, false), None);
        assert_eq!(shortcut_for("f", true, false, true), None);
        assert_eq!(shortcut_for("F5", false, false, true), None);
    }

    #[test]
    fn action_names_are_stable() {
        assert_eq!(Shortcut::Workspace(2).action(), "workspace:2");
        assert_eq!(Shortcut::ZoomReset.action(), "zoom-reset");
        assert_eq!(all_actions().len(), 20);
    }

    #[test]
    fn maps_windows_virtual_keys() {
        let shortcut = |vk, ctrl, shift, alt| {
            windows_key_name(vk).and_then(|key| shortcut_for(key, ctrl, shift, alt))
        };
        assert_eq!(
            shortcut(0x33, true, false, false),
            Some(Shortcut::Workspace(3))
        );
        assert_eq!(
            shortcut(0x63, true, false, false),
            Some(Shortcut::Workspace(3))
        );
        assert_eq!(
            shortcut(0x09, true, true, false),
            Some(Shortcut::PreviousService)
        );
        assert_eq!(
            shortcut(0x22, true, false, false),
            Some(Shortcut::NextService)
        );
        assert_eq!(
            shortcut(0x4B, true, false, false),
            Some(Shortcut::QuickSwitch)
        );
        assert_eq!(shortcut(0xBB, true, false, false), Some(Shortcut::ZoomIn));
        assert_eq!(shortcut(0x25, false, false, true), Some(Shortcut::Back));
        assert_eq!(shortcut(0x74, false, false, false), Some(Shortcut::Reload));
        // Letters without Ctrl belong to the page.
        assert_eq!(shortcut(0x52, false, false, false), None);
        assert_eq!(windows_key_name(0x41), None);
    }

    #[test]
    fn the_menu_covers_every_action() {
        let menu = menu_shortcuts();
        assert_eq!(menu.len(), all_actions().len());
        for action in all_actions() {
            let shortcut = Shortcut::from_action(&action).expect(&action);
            assert_eq!(shortcut.action(), action);
            assert!(menu.iter().any(|(s, _)| *s == shortcut));
        }
        assert_eq!(Shortcut::from_action("workspace:0"), None);
        assert_eq!(Shortcut::from_action("nothing"), None);
    }
}
