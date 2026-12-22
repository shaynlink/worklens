//! Keyboard shortcut router & `KittyKeyboardProtocol` translator from AppKit `NSEvent`.

use aurora_core::keyboard::Key as AuroraKey;
use aurora_core::{KeyEventType, KittyKeyboardProtocol, Modifiers};
use objc2_app_kit::{NSEvent, NSEventModifierFlags};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TerminalShortcutAction {
    TogglePalette,
    ToggleQuickSelect,
    ToggleSearch,
    ToggleReplay,
    ToggleToolbelt,
    SplitRight,
    SplitDown,
    ToggleZoom,
    SetLayoutSplits,
    SetLayoutFat,
    SetLayoutTall,
    SetLayoutGrid,
    NewTab,
    CloseCurrent,
    ClearBuffer,
    CopySelection,
    PasteClipboard,
    ToggleHelp,
}

#[must_use]
pub fn classify_shortcut(event: &NSEvent) -> Option<TerminalShortcutAction> {
    let flags = event.modifierFlags();
    let cmd = flags.contains(NSEventModifierFlags::Command);
    let shift = flags.contains(NSEventModifierFlags::Shift);
    let opt = flags.contains(NSEventModifierFlags::Option);
    let code = event.keyCode();

    if code == 0x7A {
        return Some(TerminalShortcutAction::ToggleHelp);
    }
    if !cmd {
        return None;
    }

    let chars = event
        .charactersIgnoringModifiers()
        .map(|s| s.to_string())
        .unwrap_or_default()
        .to_ascii_lowercase();

    if opt {
        return match chars.as_str() {
            "r" => Some(TerminalShortcutAction::ToggleReplay),
            "1" => Some(TerminalShortcutAction::SetLayoutSplits),
            "2" => Some(TerminalShortcutAction::SetLayoutFat),
            "3" => Some(TerminalShortcutAction::SetLayoutTall),
            "4" => Some(TerminalShortcutAction::SetLayoutGrid),
            _ => None,
        };
    }

    if shift && code == 0x31 {
        return Some(TerminalShortcutAction::ToggleQuickSelect);
    }
    if shift && code == 0x24 {
        return Some(TerminalShortcutAction::ToggleZoom);
    }

    match (chars.as_str(), shift) {
        ("p", false) => Some(TerminalShortcutAction::TogglePalette),
        ("f", false) => Some(TerminalShortcutAction::ToggleSearch),
        (".", _) => Some(TerminalShortcutAction::ToggleToolbelt),
        ("d", false) => Some(TerminalShortcutAction::SplitRight),
        ("d", true) => Some(TerminalShortcutAction::SplitDown),
        ("t", false) => Some(TerminalShortcutAction::NewTab),
        ("w", false) => Some(TerminalShortcutAction::CloseCurrent),
        ("k", false) => Some(TerminalShortcutAction::ClearBuffer),
        ("c", false) => Some(TerminalShortcutAction::CopySelection),
        ("v", false) => Some(TerminalShortcutAction::PasteClipboard),
        ("/", _) | ("?", _) => Some(TerminalShortcutAction::ToggleHelp),
        _ => None,
    }
}

#[must_use]
pub fn encode_nsevent(protocol: &KittyKeyboardProtocol, event: &NSEvent) -> Option<Vec<u8>> {
    let flags = event.modifierFlags();
    let mut mods = Modifiers::empty();
    if flags.contains(NSEventModifierFlags::Shift) {
        mods |= Modifiers::SHIFT;
    }
    if flags.contains(NSEventModifierFlags::Option) {
        mods |= Modifiers::ALT;
    }
    if flags.contains(NSEventModifierFlags::Control) {
        mods |= Modifiers::CTRL;
    }
    if flags.contains(NSEventModifierFlags::Command) {
        mods |= Modifiers::SUPER;
    }

    let key = match event.keyCode() {
        0x24 | 0x4C => AuroraKey::Enter,
        0x30 => AuroraKey::Tab,
        0x33 => AuroraKey::Backspace,
        0x35 => AuroraKey::Escape,
        0x75 => AuroraKey::Delete,
        0x7B => AuroraKey::Left,
        0x7C => AuroraKey::Right,
        0x7D => AuroraKey::Down,
        0x7E => AuroraKey::Up,
        0x74 => AuroraKey::PageUp,
        0x79 => AuroraKey::PageDown,
        0x73 => AuroraKey::Home,
        0x77 => AuroraKey::End,
        0x7A => AuroraKey::F(1),
        0x78 => AuroraKey::F(2),
        0x63 => AuroraKey::F(3),
        0x76 => AuroraKey::F(4),
        0x60 => AuroraKey::F(5),
        0x61 => AuroraKey::F(6),
        0x62 => AuroraKey::F(7),
        0x64 => AuroraKey::F(8),
        0x65 => AuroraKey::F(9),
        0x6D => AuroraKey::F(10),
        0x67 => AuroraKey::F(11),
        0x6F => AuroraKey::F(12),
        _ => {
            if !mods.contains(Modifiers::CTRL)
                && !mods.contains(Modifiers::ALT)
                && let Some(raw) = event.characters()
            {
                let s = raw.to_string();
                if !s.is_empty() {
                    return Some(s.into_bytes());
                }
            }
            let ch = event
                .charactersIgnoringModifiers()
                .and_then(|s| s.to_string().chars().next())?;
            AuroraKey::Char(ch)
        }
    };

    Some(protocol.encode_key(&key, mods, KeyEventType::KeyDown))
}
