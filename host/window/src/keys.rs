//! The person's keys as UI Events states them, from winit's events and, on X11, the server's keymap.
//!
//! Every difference of a member from what winit gives is Chrome 159.0.8154.112's under X11, measured with the keys sent by
//! XTEST to a US and a German layout.
//!
//! Named residual. Not covered: the control character a press with Control held carries (Chromium's KeyEvent::GetText),
//! whose keypress Chrome fires where no editing command took the keydown. Next diff: that character here, once a field of the page
//! enters no text of it. Absence shows as Ctrl+Enter firing no keypress of charCode 10.

use winit::event::{ElementState, KeyEvent};
#[cfg(target_os = "linux")]
use winit::keyboard::NativeKey;
use winit::keyboard::{
    Key as LogicalKey, KeyCode, KeyLocation, ModifiersState, NamedKey, PhysicalKey,
};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
#[cfg(target_os = "linux")]
use winit::platform::scancode::PhysicalKeyExtScancode;

use crate::input_method::Makes;
#[cfg(target_os = "linux")]
use crate::x11_key_code::{Keymap, Levels, sign};
use crate::{Key, Modifiers};

/// A lock's state, which its press turns on and the release of its next press off (X11's XKB locks).
#[derive(Clone, Copy, Default)]
struct Lock {
    on: bool,
    ending: bool,
}

impl Lock {
    fn key(&mut self, pressed: bool) {
        match (pressed, self.on) {
            (true, on) => (self.on, self.ending) = (true, on),
            (false, _) if self.ending => *self = Lock::default(),
            (false, _) => {}
        }
    }
}

/// The keyboard as the last event left it.
pub struct Keys {
    /// The modifiers winit follows.
    held: ModifiersState,
    alt_graph: bool,
    caps: Lock,
    num: Lock,
    /// The dead key held, which its release does not name.
    dead: Option<PhysicalKey>,
    #[cfg(target_os = "linux")]
    keymap: Option<Keymap>,
}

impl Keys {
    pub fn new() -> Keys {
        let mut keys = Keys {
            held: ModifiersState::empty(),
            alt_graph: false,
            caps: Lock::default(),
            num: Lock::default(),
            dead: None,
            #[cfg(target_os = "linux")]
            keymap: Keymap::open(),
        };
        keys.focused();
        keys
    }

    /// The window has the keyboard: the locks may have changed while it had not, and no key is held in it.
    pub fn focused(&mut self) {
        (self.alt_graph, self.dead) = (false, None);
        #[cfg(target_os = "linux")]
        if let Some((caps, num, _)) = self.keymap.as_ref().and_then(Keymap::state) {
            let lock = |on| Lock { on, ending: false };
            (self.caps, self.num) = (lock(caps), lock(num));
        }
    }

    pub fn held(&mut self, held: ModifiersState) {
        self.held = held;
    }

    /// The modifiers of an input that is no key.
    pub fn modifiers(&self) -> Modifiers {
        Modifiers {
            shift: self.held.shift_key(),
            control: self.held.control_key(),
            alt: self.held.alt_key(),
            meta: self.held.super_key(),
            alt_graph: self.alt_graph,
            caps_lock: self.caps.on,
            num_lock: self.num.on,
        }
    }

    pub fn key(&mut self, event: &KeyEvent) -> Key {
        let pressed = event.state == ElementState::Pressed;
        let mut key = key_value(&event.logical_key);
        if pressed && key == "Dead" {
            self.dead = Some(event.physical_key);
        } else if !pressed && self.dead == Some(event.physical_key) {
            self.dead = None;
            "Dead".clone_into(&mut key);
        }
        let mut modifiers = self.modifiers();
        // One that ended what the dead key before it began is a dead key still, which winit's own table does not say of its release.
        #[cfg(target_os = "linux")]
        if !pressed
            && key == "Unidentified"
            && let Some(of) = self.raw(event.physical_key, pressed)
            && of.key == "Dead"
        {
            key = of.key;
        }
        // The press of Shift, Control or Alt has its own modifier and its release has not; any other key's event has what was
        // held and on before it.
        match key.as_str() {
            "Shift" => modifiers.shift = pressed,
            "Control" => modifiers.control = pressed,
            "Alt" => modifiers.alt = pressed,
            "AltGraph" => self.alt_graph = pressed,
            "CapsLock" => self.caps.key(pressed),
            "NumLock" => self.num.key(pressed),
            _ => {}
        }
        let code = match event.physical_key {
            PhysicalKey::Code(c) => code_value(c),
            PhysicalKey::Unidentified(_) => "Unidentified".to_owned(),
        };
        // A press with Control, Alt or Meta held enters nothing, but Option of macOS writes signs, and neither does one of a control character but
        // Enter's.
        let is_text =
            !modifiers.control && !modifiers.meta && (!modifiers.alt || cfg!(target_os = "macos"));
        let text = match &event.text {
            Some(t) if pressed && is_text => {
                if t.as_str() == "\r" || !t.chars().any(char::is_control) {
                    t.to_string()
                } else {
                    String::new()
                }
            }
            _ => String::new(),
        };
        Key {
            pressed,
            key,
            key_code: self.key_code(event, &code, &modifiers),
            location: location(&code, event.location),
            code,
            repeat: event.repeat,
            modifiers,
            text,
            composes: None,
        }
    }

    /// What the key makes for the one behind it. Windows has the letter of both come with that one, and macOS's method has them.
    pub fn makes(event: &KeyEvent) -> Makes {
        match &event.logical_key {
            LogicalKey::Dead(Some(sign)) if cfg!(target_os = "linux") => Makes::Dead(*sign),
            #[cfg(target_os = "linux")]
            LogicalKey::Unidentified(NativeKey::Xkb(keysym)) => {
                sign(*keysym).map_or(Makes::Text, Makes::Sign)
            }
            _ => Makes::Text,
        }
    }

    /// The same of a key that X11 says before an input method has seen it.
    #[cfg(target_os = "linux")]
    pub fn raw(&mut self, physical: PhysicalKey, pressed: bool) -> Option<Key> {
        let modifiers = self.modifiers();
        let levels = Levels {
            shift: modifiers.shift,
            alt_graph: modifiers.alt_graph,
            num_lock: modifiers.num_lock,
        };
        let PhysicalKey::Code(code) = physical else {
            return None;
        };
        let (scancode, code) = (physical.to_scancode()?, code_value(code));
        let keymap = self.keymap.as_mut()?;
        Some(Key {
            pressed,
            key: keymap.name(scancode, levels)?,
            key_code: keymap.key_code(scancode, levels)?,
            location: location(&code, KeyLocation::Standard),
            code,
            modifiers,
            ..Key::default()
        })
    }

    /// Whether X11 has an input method. The library that winit asks makes one of its own otherwise, which composes no dead keys here.
    #[cfg(target_os = "linux")]
    pub fn has_method(&self) -> bool {
        self.keymap.as_ref().is_some_and(Keymap::has_method)
    }

    fn key_code(&mut self, event: &KeyEvent, code: &str, modifiers: &Modifiers) -> u32 {
        #[cfg(target_os = "linux")]
        if let (Some(k), Some(scancode)) = (&mut self.keymap, event.physical_key.to_scancode()) {
            let levels = Levels {
                shift: modifiers.shift,
                alt_graph: modifiers.alt_graph,
                num_lock: modifiers.num_lock,
            };
            if let Some(code) = k.key_code(scancode, levels) {
                return code;
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = modifiers;
        legacy_key_code(&event.key_without_modifiers(), code)
    }
}

/// UI Events §3.5.2 Keyboard Event Key Location's constant for the key of `code`: winit gives AltGr's none.
fn location(code: &str, given: KeyLocation) -> u32 {
    match given {
        _ if code == "AltRight" => 2,
        KeyLocation::Standard => 0,
        KeyLocation::Left => 1,
        KeyLocation::Right => 2,
        KeyLocation::Numpad => 3,
    }
}

/// UI Events KeyboardEvent key Values: winit names its keys after them, but for the two winit's NamedKey
/// documentation lists (its Super is the specification's Meta, and Space is identified by its character), and
/// its legacy Meta, which is the specification's legacy Super.
fn key_value(k: &LogicalKey) -> String {
    match k {
        LogicalKey::Character(c) => c.to_string(),
        LogicalKey::Named(NamedKey::Space) => " ".to_owned(),
        LogicalKey::Named(NamedKey::Super) => "Meta".to_owned(),
        LogicalKey::Named(NamedKey::Meta) => "Super".to_owned(),
        LogicalKey::Named(n) => format!("{n:?}"),
        LogicalKey::Dead(_) => "Dead".to_owned(),
        LogicalKey::Unidentified(_) => "Unidentified".to_owned(),
    }
}

/// UI Events KeyboardEvent code Values: winit's KeyCode documentation lists its exceptions, SuperLeft and
/// SuperRight for MetaLeft and MetaRight; its legacy Meta is the specification's legacy Super.
fn code_value(c: KeyCode) -> String {
    match c {
        KeyCode::SuperLeft => "MetaLeft".to_owned(),
        KeyCode::SuperRight => "MetaRight".to_owned(),
        KeyCode::Meta => "Super".to_owned(),
        c => format!("{c:?}"),
    }
}

/// UI Events §7.3.1 How to determine keyCode for keydown and keyup events, over `unmodified`, the key the press
/// gives without modifiers, and the physical key's `code`. Its step 5 conversion table is §7.3.4 Optionally
/// fixed virtual key codes, its step 6 §7.3.3 Fixed virtual key codes, and its step 7 the Windows virtual key
/// code of the remaining keys, which Chromium reports on every platform. Chrome 155 measured: Shift 16, Control
/// 17, Enter 13, Escape 27, ArrowLeft 37, Delete 46, End 35, Space 32, letters their upper case.
fn legacy_key_code(unmodified: &LogicalKey, code: &str) -> u32 {
    if let LogicalKey::Character(s) = unmodified {
        let mut chars = s.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            // Steps 3 and 4.
            if c.is_ascii_digit() || c.is_ascii_uppercase() {
                return c as u32;
            }
            if c.is_ascii_lowercase() {
                return c.to_ascii_uppercase() as u32;
            }
            // Step 5's §7.3.4 table, and Space from step 6's.
            let fixed = match c {
                ';' | ':' => 186,
                '=' | '+' => 187,
                ',' | '<' => 188,
                '-' | '_' => 189,
                '.' | '>' => 190,
                '/' | '?' => 191,
                '`' | '~' => 192,
                '[' | '{' => 219,
                '\\' | '|' => 220,
                ']' | '}' => 221,
                '\'' | '"' => 222,
                ' ' => 32,
                _ => 0,
            };
            if fixed != 0 {
                return fixed;
            }
        }
    }
    if let LogicalKey::Named(n) = unmodified {
        // Step 6's §7.3.3 table.
        let fixed = match n {
            NamedKey::Backspace => 8,
            NamedKey::Tab => 9,
            NamedKey::Enter => 13,
            NamedKey::Shift => 16,
            NamedKey::Control => 17,
            NamedKey::Alt => 18,
            NamedKey::CapsLock => 20,
            NamedKey::Escape => 27,
            NamedKey::Space => 32,
            NamedKey::PageUp => 33,
            NamedKey::PageDown => 34,
            NamedKey::End => 35,
            NamedKey::Home => 36,
            NamedKey::ArrowLeft => 37,
            NamedKey::ArrowUp => 38,
            NamedKey::ArrowRight => 39,
            NamedKey::ArrowDown => 40,
            NamedKey::Delete => 46,
            // The one that a method of Windows took.
            NamedKey::Process => 229,
            _ => 0,
        };
        if fixed != 0 {
            return fixed;
        }
    }
    // Step 7: the Windows virtual key codes (WinUser.h's VK_* values).
    if let Some(n) = code.strip_prefix('F').and_then(|d| d.parse::<u32>().ok())
        && (1..=24).contains(&n)
    {
        return 111 + n;
    }
    match code {
        "Pause" => 19,
        "PrintScreen" => 44,
        "Insert" => 45,
        "MetaLeft" => 91,
        "MetaRight" => 92,
        "ContextMenu" => 93,
        "NumpadMultiply" => 106,
        "NumpadAdd" => 107,
        "NumpadSubtract" => 109,
        "NumpadDecimal" => 110,
        "NumpadDivide" => 111,
        "NumLock" => 144,
        "ScrollLock" => 145,
        // Step 8.
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Chrome 159 says of a lock at each event of two presses of its key.
    #[test]
    fn a_lock_goes_off_with_its_second_release() {
        let mut l = Lock::default();
        let mut seen = Vec::new();
        for pressed in [true, false, true, false] {
            seen.push(l.on);
            l.key(pressed);
        }
        assert_eq!(seen, [false, true, true, true]);
        assert!(!l.on);
    }
}
