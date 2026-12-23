//! Conversions from `winit` input types to the types Servo expects.

use servo::{
    Code, Cursor, Key, KeyState, Location, Modifiers, MouseButton, MouseButtonAction, NamedKey,
};
use winit::event::{ElementState, MouseButton as WinitMouseButton};
use winit::keyboard::{
    Key as WinitKey, KeyCode as WinitKeyCode, KeyLocation as WinitKeyLocation,
    ModifiersState as WinitModifiersState, NamedKey as WinitNamedKey,
};
use winit::window::CursorIcon;

pub fn convert_modifiers(modifiers: WinitModifiersState) -> Modifiers {
    let mut result = Modifiers::empty();
    if modifiers.shift_key() {
        result |= Modifiers::SHIFT;
    }
    if modifiers.control_key() {
        result |= Modifiers::CONTROL;
    }
    if modifiers.alt_key() {
        result |= Modifiers::ALT;
    }
    if modifiers.super_key() {
        result |= Modifiers::META;
    }
    result
}

pub fn convert_key_state(state: ElementState) -> KeyState {
    match state {
        ElementState::Pressed => KeyState::Down,
        ElementState::Released => KeyState::Up,
    }
}

pub fn convert_location(location: WinitKeyLocation) -> Location {
    match location {
        WinitKeyLocation::Standard => Location::Standard,
        WinitKeyLocation::Left => Location::Left,
        WinitKeyLocation::Right => Location::Right,
        WinitKeyLocation::Numpad => Location::Numpad,
    }
}

pub fn convert_key(key: WinitKey) -> Option<Key> {
    match key {
        WinitKey::Character(text) => Some(Key::Character(text.to_string())),
        // The space bar produces a character key on the web platform, but
        // winit reports it as a named key.
        WinitKey::Named(WinitNamedKey::Space) => Some(Key::Character(" ".to_string())),
        WinitKey::Named(named) => convert_named_key(named).map(Key::Named),
        _ => None,
    }
}

fn convert_named_key(named: WinitNamedKey) -> Option<NamedKey> {
    Some(match named {
        // Modifiers and locks.
        WinitNamedKey::Alt => NamedKey::Alt,
        WinitNamedKey::AltGraph => NamedKey::AltGraph,
        WinitNamedKey::CapsLock => NamedKey::CapsLock,
        WinitNamedKey::Control => NamedKey::Control,
        WinitNamedKey::Fn => NamedKey::Fn,
        WinitNamedKey::FnLock => NamedKey::FnLock,
        WinitNamedKey::Hyper => NamedKey::Meta,
        WinitNamedKey::Meta => NamedKey::Meta,
        WinitNamedKey::NumLock => NamedKey::NumLock,
        WinitNamedKey::ScrollLock => NamedKey::ScrollLock,
        WinitNamedKey::Shift => NamedKey::Shift,
        WinitNamedKey::Super => NamedKey::Meta,
        WinitNamedKey::Symbol => NamedKey::Symbol,
        WinitNamedKey::SymbolLock => NamedKey::SymbolLock,

        // Navigation and editing.
        WinitNamedKey::ArrowDown => NamedKey::ArrowDown,
        WinitNamedKey::ArrowLeft => NamedKey::ArrowLeft,
        WinitNamedKey::ArrowRight => NamedKey::ArrowRight,
        WinitNamedKey::ArrowUp => NamedKey::ArrowUp,
        WinitNamedKey::Backspace => NamedKey::Backspace,
        WinitNamedKey::Clear => NamedKey::Clear,
        WinitNamedKey::ContextMenu => NamedKey::ContextMenu,
        WinitNamedKey::Delete => NamedKey::Delete,
        WinitNamedKey::End => NamedKey::End,
        WinitNamedKey::Enter => NamedKey::Enter,
        WinitNamedKey::Escape => NamedKey::Escape,
        WinitNamedKey::Help => NamedKey::Help,
        WinitNamedKey::Home => NamedKey::Home,
        WinitNamedKey::Insert => NamedKey::Insert,
        WinitNamedKey::PageDown => NamedKey::PageDown,
        WinitNamedKey::PageUp => NamedKey::PageUp,
        WinitNamedKey::Pause => NamedKey::Pause,
        WinitNamedKey::PrintScreen => NamedKey::PrintScreen,
        WinitNamedKey::Tab => NamedKey::Tab,

        // Function keys.
        WinitNamedKey::F1 => NamedKey::F1,
        WinitNamedKey::F2 => NamedKey::F2,
        WinitNamedKey::F3 => NamedKey::F3,
        WinitNamedKey::F4 => NamedKey::F4,
        WinitNamedKey::F5 => NamedKey::F5,
        WinitNamedKey::F6 => NamedKey::F6,
        WinitNamedKey::F7 => NamedKey::F7,
        WinitNamedKey::F8 => NamedKey::F8,
        WinitNamedKey::F9 => NamedKey::F9,
        WinitNamedKey::F10 => NamedKey::F10,
        WinitNamedKey::F11 => NamedKey::F11,
        WinitNamedKey::F12 => NamedKey::F12,

        // Media keys.
        WinitNamedKey::AudioVolumeDown => NamedKey::AudioVolumeDown,
        WinitNamedKey::AudioVolumeMute => NamedKey::AudioVolumeMute,
        WinitNamedKey::AudioVolumeUp => NamedKey::AudioVolumeUp,
        WinitNamedKey::MediaPlayPause => NamedKey::MediaPlayPause,
        WinitNamedKey::MediaStop => NamedKey::MediaStop,
        WinitNamedKey::MediaTrackNext => NamedKey::MediaTrackNext,
        WinitNamedKey::MediaTrackPrevious => NamedKey::MediaTrackPrevious,

        // Browser keys.
        WinitNamedKey::BrowserBack => NamedKey::BrowserBack,
        WinitNamedKey::BrowserFavorites => NamedKey::BrowserFavorites,
        WinitNamedKey::BrowserForward => NamedKey::BrowserForward,
        WinitNamedKey::BrowserHome => NamedKey::BrowserHome,
        WinitNamedKey::BrowserRefresh => NamedKey::BrowserRefresh,
        WinitNamedKey::BrowserSearch => NamedKey::BrowserSearch,
        WinitNamedKey::BrowserStop => NamedKey::BrowserStop,

        _ => return None,
    })
}

pub fn convert_code(code: WinitKeyCode) -> Code {
    match code {
        // winit calls the Windows/Command key "Super", the web platform calls
        // the resulting key code "Meta".
        WinitKeyCode::SuperLeft => Code::MetaLeft,
        WinitKeyCode::SuperRight => Code::MetaRight,
        WinitKeyCode::Meta => Code::MetaLeft,

        // Writing keys.
        WinitKeyCode::Backquote => Code::Backquote,
        WinitKeyCode::Backslash => Code::Backslash,
        WinitKeyCode::BracketLeft => Code::BracketLeft,
        WinitKeyCode::BracketRight => Code::BracketRight,
        WinitKeyCode::Comma => Code::Comma,
        WinitKeyCode::Digit0 => Code::Digit0,
        WinitKeyCode::Digit1 => Code::Digit1,
        WinitKeyCode::Digit2 => Code::Digit2,
        WinitKeyCode::Digit3 => Code::Digit3,
        WinitKeyCode::Digit4 => Code::Digit4,
        WinitKeyCode::Digit5 => Code::Digit5,
        WinitKeyCode::Digit6 => Code::Digit6,
        WinitKeyCode::Digit7 => Code::Digit7,
        WinitKeyCode::Digit8 => Code::Digit8,
        WinitKeyCode::Digit9 => Code::Digit9,
        WinitKeyCode::Equal => Code::Equal,
        WinitKeyCode::IntlBackslash => Code::IntlBackslash,
        WinitKeyCode::IntlRo => Code::IntlRo,
        WinitKeyCode::IntlYen => Code::IntlYen,
        WinitKeyCode::KeyA => Code::KeyA,
        WinitKeyCode::KeyB => Code::KeyB,
        WinitKeyCode::KeyC => Code::KeyC,
        WinitKeyCode::KeyD => Code::KeyD,
        WinitKeyCode::KeyE => Code::KeyE,
        WinitKeyCode::KeyF => Code::KeyF,
        WinitKeyCode::KeyG => Code::KeyG,
        WinitKeyCode::KeyH => Code::KeyH,
        WinitKeyCode::KeyI => Code::KeyI,
        WinitKeyCode::KeyJ => Code::KeyJ,
        WinitKeyCode::KeyK => Code::KeyK,
        WinitKeyCode::KeyL => Code::KeyL,
        WinitKeyCode::KeyM => Code::KeyM,
        WinitKeyCode::KeyN => Code::KeyN,
        WinitKeyCode::KeyO => Code::KeyO,
        WinitKeyCode::KeyP => Code::KeyP,
        WinitKeyCode::KeyQ => Code::KeyQ,
        WinitKeyCode::KeyR => Code::KeyR,
        WinitKeyCode::KeyS => Code::KeyS,
        WinitKeyCode::KeyT => Code::KeyT,
        WinitKeyCode::KeyU => Code::KeyU,
        WinitKeyCode::KeyV => Code::KeyV,
        WinitKeyCode::KeyW => Code::KeyW,
        WinitKeyCode::KeyX => Code::KeyX,
        WinitKeyCode::KeyY => Code::KeyY,
        WinitKeyCode::KeyZ => Code::KeyZ,
        WinitKeyCode::Minus => Code::Minus,
        WinitKeyCode::Period => Code::Period,
        WinitKeyCode::Quote => Code::Quote,
        WinitKeyCode::Semicolon => Code::Semicolon,
        WinitKeyCode::Slash => Code::Slash,

        // Modifiers and editing.
        WinitKeyCode::AltLeft => Code::AltLeft,
        WinitKeyCode::AltRight => Code::AltRight,
        WinitKeyCode::Backspace => Code::Backspace,
        WinitKeyCode::CapsLock => Code::CapsLock,
        WinitKeyCode::ContextMenu => Code::ContextMenu,
        WinitKeyCode::ControlLeft => Code::ControlLeft,
        WinitKeyCode::ControlRight => Code::ControlRight,
        WinitKeyCode::Enter => Code::Enter,
        WinitKeyCode::ShiftLeft => Code::ShiftLeft,
        WinitKeyCode::ShiftRight => Code::ShiftRight,
        WinitKeyCode::Space => Code::Space,
        WinitKeyCode::Tab => Code::Tab,

        // Navigation.
        WinitKeyCode::ArrowDown => Code::ArrowDown,
        WinitKeyCode::ArrowLeft => Code::ArrowLeft,
        WinitKeyCode::ArrowRight => Code::ArrowRight,
        WinitKeyCode::ArrowUp => Code::ArrowUp,
        WinitKeyCode::Delete => Code::Delete,
        WinitKeyCode::End => Code::End,
        WinitKeyCode::Home => Code::Home,
        WinitKeyCode::Insert => Code::Insert,
        WinitKeyCode::PageDown => Code::PageDown,
        WinitKeyCode::PageUp => Code::PageUp,

        // Numpad.
        WinitKeyCode::NumLock => Code::NumLock,
        WinitKeyCode::Numpad0 => Code::Numpad0,
        WinitKeyCode::Numpad1 => Code::Numpad1,
        WinitKeyCode::Numpad2 => Code::Numpad2,
        WinitKeyCode::Numpad3 => Code::Numpad3,
        WinitKeyCode::Numpad4 => Code::Numpad4,
        WinitKeyCode::Numpad5 => Code::Numpad5,
        WinitKeyCode::Numpad6 => Code::Numpad6,
        WinitKeyCode::Numpad7 => Code::Numpad7,
        WinitKeyCode::Numpad8 => Code::Numpad8,
        WinitKeyCode::Numpad9 => Code::Numpad9,
        WinitKeyCode::NumpadAdd => Code::NumpadAdd,
        WinitKeyCode::NumpadComma => Code::NumpadComma,
        WinitKeyCode::NumpadDecimal => Code::NumpadDecimal,
        WinitKeyCode::NumpadDivide => Code::NumpadDivide,
        WinitKeyCode::NumpadEnter => Code::NumpadEnter,
        WinitKeyCode::NumpadEqual => Code::NumpadEqual,
        WinitKeyCode::NumpadMultiply => Code::NumpadMultiply,
        WinitKeyCode::NumpadSubtract => Code::NumpadSubtract,

        // System and function keys.
        WinitKeyCode::Escape => Code::Escape,
        WinitKeyCode::Pause => Code::Pause,
        WinitKeyCode::PrintScreen => Code::PrintScreen,
        WinitKeyCode::ScrollLock => Code::ScrollLock,

        WinitKeyCode::F1 => Code::F1,
        WinitKeyCode::F2 => Code::F2,
        WinitKeyCode::F3 => Code::F3,
        WinitKeyCode::F4 => Code::F4,
        WinitKeyCode::F5 => Code::F5,
        WinitKeyCode::F6 => Code::F6,
        WinitKeyCode::F7 => Code::F7,
        WinitKeyCode::F8 => Code::F8,
        WinitKeyCode::F9 => Code::F9,
        WinitKeyCode::F10 => Code::F10,
        WinitKeyCode::F11 => Code::F11,
        WinitKeyCode::F12 => Code::F12,

        _ => Code::Unidentified,
    }
}

pub fn convert_mouse_button(button: WinitMouseButton) -> MouseButton {
    match button {
        WinitMouseButton::Left => MouseButton::Primary,
        WinitMouseButton::Right => MouseButton::Secondary,
        WinitMouseButton::Middle => MouseButton::Auxiliary,
        WinitMouseButton::Back => MouseButton::Back,
        WinitMouseButton::Forward => MouseButton::Forward,
        WinitMouseButton::Other(button) => MouseButton::Other(button),
    }
}

pub fn convert_mouse_button_action(state: ElementState) -> MouseButtonAction {
    match state {
        ElementState::Pressed => MouseButtonAction::Down,
        ElementState::Released => MouseButtonAction::Up,
    }
}

pub fn convert_cursor(cursor: Cursor) -> CursorIcon {
    match cursor {
        Cursor::None | Cursor::Default => CursorIcon::Default,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::ContextMenu => CursorIcon::ContextMenu,
        Cursor::Help => CursorIcon::Help,
        Cursor::Progress => CursorIcon::Progress,
        Cursor::Wait => CursorIcon::Wait,
        Cursor::Cell => CursorIcon::Cell,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::Text => CursorIcon::Text,
        Cursor::VerticalText => CursorIcon::VerticalText,
        Cursor::Alias => CursorIcon::Alias,
        Cursor::Copy => CursorIcon::Copy,
        Cursor::Move => CursorIcon::Move,
        Cursor::NoDrop => CursorIcon::NoDrop,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::EResize => CursorIcon::EResize,
        Cursor::NResize => CursorIcon::NResize,
        Cursor::NeResize => CursorIcon::NeResize,
        Cursor::NwResize => CursorIcon::NwResize,
        Cursor::SResize => CursorIcon::SResize,
        Cursor::SeResize => CursorIcon::SeResize,
        Cursor::SwResize => CursorIcon::SwResize,
        Cursor::WResize => CursorIcon::WResize,
        Cursor::EwResize => CursorIcon::EwResize,
        Cursor::NsResize => CursorIcon::NsResize,
        Cursor::NeswResize => CursorIcon::NeswResize,
        Cursor::NwseResize => CursorIcon::NwseResize,
        Cursor::ColResize => CursorIcon::ColResize,
        Cursor::RowResize => CursorIcon::RowResize,
        Cursor::AllScroll => CursorIcon::AllScroll,
        Cursor::ZoomIn => CursorIcon::ZoomIn,
        Cursor::ZoomOut => CursorIcon::ZoomOut,
    }
}
