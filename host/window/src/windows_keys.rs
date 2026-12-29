//! The person's keys and wheel on Windows, as Chromium 159.0.8154.112 makes them of the system's messages (ui/events/win/events_win_utils.cc,
//! ui/events/keycodes/platform_key_map_win.cc, ui/base/ime/win/input_method_win_base.cc and ui/events/blink/web_input_event_builders_win.cc): a
//! key is named by the table of its layout, and has with it the characters that Windows made of it, a dead key before it among them.
//! winit's procedure hears of neither, and the loop has them here (`waiting`) before the next event of the window.
//!
//! Residual. Not covered: the control character that a press with Control held has. The next diff builds: its text here, once no field of the page
//! writes one. Absence shows as: Ctrl+Enter fires no keypress of charCode 10.
//! Residual. Not covered: a wheel whose notch is a page (WHEEL_PAGESCROLL). The next diff builds: a unit with `Input::Wheel`'s delta. Absence
//! shows as: such a notch scrolls three lines.

use std::cell::RefCell;
use std::collections::BTreeMap;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, HKL, ToUnicodeEx, VK_CAPITAL, VK_CONTROL, VK_F4, VK_LWIN,
    VK_MENU, VK_NUMLOCK, VK_RMENU, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, GetMessageTime, KF_EXTENDED, KF_REPEAT, MSG, PM_REMOVE, PeekMessageW,
    SPI_GETWHEELSCROLLCHARS, SPI_GETWHEELSCROLLLINES, SystemParametersInfoW, WHEEL_DELTA, WM_CHAR,
    WM_DEADCHAR, WM_KEYDOWN, WM_KEYUP, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_SYSCHAR, WM_SYSDEADCHAR,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use winit::window::Window;

use crate::{Composes, Input, Key, Modifiers, way_of};

/// What a key of the layout is that has no name of its own.
#[derive(Clone, Copy)]
enum Sign {
    Of(char),
    Dead,
}

/// The modifiers that a layout has other signs by. AltGr is Control and Alt.
const SHIFT: u8 = 1;
const CONTROL: u8 = 2;
const ALT: u8 = 4;
const CAPS: u8 = 8;
const ALT_GRAPH: u8 = CONTROL | ALT;

#[derive(Default)]
struct Layout {
    /// GetKeyboardLayout's, or 0 before the first.
    of: isize,
    signs: BTreeMap<(u16, u8), Sign>,
    has_alt_graph: bool,
}

#[derive(Default)]
struct Heard {
    layout: Layout,
    /// By the windows' handles.
    waiting: BTreeMap<isize, Vec<Input>>,
    /// The first half of a character whose other half comes with the next key.
    half: Option<u16>,
    /// When the wheel last turned across.
    across: Option<i32>,
}

thread_local! {
    static HEARD: RefCell<Heard> = RefCell::default();
}

/// What the person did in the window since it was last asked.
pub(crate) fn waiting(window: &Window) -> Vec<Input> {
    let hwnd = crate::windows_frame::handle(window) as isize;
    HEARD.with_borrow_mut(|all| all.waiting.remove(&hwnd).unwrap_or_default())
}

/// The keyboard, whose state the system has as it was at the message that the thread took last.
pub(crate) struct Keys;

impl Keys {
    pub fn new() -> Keys {
        Keys
    }

    pub fn modifiers(&self) -> Modifiers {
        layout(|of| modifiers_by(of.has_alt_graph))
    }
}

/// `GetModifiersFromKeyState`.
fn modifiers_by(has_alt_graph: bool) -> Modifiers {
    // SAFETY: numbers.
    let state = |key: u16| unsafe { GetKeyState(i32::from(key)) };
    let (is_down, is_on) = (|key| state(key) < 0, |key| state(key) & 1 != 0);
    let alt_graph = has_alt_graph && is_down(VK_RMENU);
    Modifiers {
        shift: is_down(VK_SHIFT),
        control: !alt_graph && is_down(VK_CONTROL),
        alt: !alt_graph && is_down(VK_MENU),
        meta: is_down(VK_LWIN) || is_down(VK_RWIN),
        alt_graph,
        caps_lock: is_on(VK_CAPITAL),
        num_lock: is_on(VK_NUMLOCK),
    }
}

/// The layout that the thread has now.
fn layout<T>(does: impl FnOnce(&Layout) -> T) -> T {
    // SAFETY: this thread's.
    let now = unsafe { GetKeyboardLayout(0) };
    HEARD.with_borrow_mut(|all| {
        if all.layout.of != now as isize {
            all.layout = Layout::read(now);
        }
        does(&all.layout)
    })
}

impl Layout {
    /// `PlatformKeyMap::UpdateLayout`, but that a dead key under way stays.
    fn read(of: HKL) -> Layout {
        const LEAVES_THE_STATE: u32 = 4;
        let (mut signs, mut has_alt_graph) = (BTreeMap::new(), false);
        for how in 0..=SHIFT | ALT_GRAPH | CAPS {
            let mut keys = [0u8; 256];
            for (modifier, key, state) in [
                (SHIFT, VK_SHIFT, 0x80),
                (CONTROL, VK_CONTROL, 0x80),
                (ALT, VK_MENU, 0x80),
                (CAPS, VK_CAPITAL, 1),
            ] {
                if how & modifier != 0 {
                    keys[usize::from(key)] = state;
                }
            }
            for key in 0..=0xff_u16 {
                let mut made = [0u16; 5];
                let (size, flags) = (made.len() as i32, LEAVES_THE_STATE);
                // SAFETY: the states of all keys, and room for as many units as it states.
                let count = unsafe {
                    let (keys, made) = (keys.as_ptr(), made.as_mut_ptr());
                    ToUnicodeEx(u32::from(key), 0, keys, made, size, flags, of)
                };
                let sign = match (count, char::from_u32(u32::from(made[0]))) {
                    (-1, _) => Sign::Dead,
                    (1, Some(sign)) if sign >= ' ' => Sign::Of(sign),
                    _ => continue,
                };
                has_alt_graph |= matches!(sign, Sign::Of(_)) && how & ALT_GRAPH == ALT_GRAPH;
                signs.insert((key, how), sign);
            }
        }
        Layout {
            of: of as isize,
            signs,
            has_alt_graph,
        }
    }

    /// `PlatformKeyMap::DomKeyFromKeyboardCode`: a sign that is there with Control and Alt is one of AltGr.
    fn name(&self, key: u16, is_extended: bool, held: &mut Modifiers) -> String {
        if key == VK_MENU && self.has_alt_graph && is_extended {
            return "AltGraph".to_owned();
        }
        if let Some(name) = by_language(key, self.of as u16 & 0x3ff).or_else(|| name(key)) {
            return name.to_owned();
        }
        let bit = |is: bool, bit: u8| if is { bit } else { 0 };
        let how = bit(held.shift, SHIFT)
            | bit(held.control, CONTROL)
            | bit(held.alt, ALT)
            | bit(held.caps_lock, CAPS)
            | bit(held.alt_graph, ALT_GRAPH);
        let found = [how, how & (SHIFT | CAPS), 0]
            .into_iter()
            .find_map(|how| Some((how, self.signs.get(&(key, how))?)));
        let Some((how, sign)) = found else {
            return "Unidentified".to_owned();
        };
        if how & ALT_GRAPH == ALT_GRAPH {
            // `ReplaceControlAndAltWithAltGraph`.
            (held.control, held.alt, held.alt_graph) = (false, false, true);
        }
        match sign {
            Sign::Of(sign) => sign.to_string(),
            Sign::Dead => "Dead".to_owned(),
        }
    }
}

/// `LanguageSpecificOemKeyboardCodeToDomKey`.
fn by_language(key: u16, language: u16) -> Option<&'static str> {
    const KOREAN: u16 = 0x12;
    const JAPANESE: u16 = 0x11;
    Some(match (language, key) {
        (KOREAN, 0x15) => "HangulMode",
        (KOREAN, 0x19) => "HanjaMode",
        (JAPANESE, 0x15 | 0xf6) => "KanaMode",
        (JAPANESE, 0x19) => "KanjiMode",
        (JAPANESE, 0xf0) => "Alphanumeric",
        (JAPANESE, 0xf1) => "Katakana",
        (JAPANESE, 0xf2) => "Hiragana",
        (JAPANESE, 0xf3) => "Hankaku",
        (JAPANESE, 0xf4) => "Zenkaku",
        (JAPANESE, 0xf5) => "Romaji",
        _ => return None,
    })
}

/// `kNonPrintableKeyMap`, by WinUser.h's VK_* values.
fn name(key: u16) -> Option<&'static str> {
    const FUNCTIONS: [&str; 24] = [
        "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "F13", "F14",
        "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "F24",
    ];
    Some(match key {
        0x03 => "Cancel",
        0x08 => "Backspace",
        0x09 => "Tab",
        0x0c | 0xfe => "Clear",
        0x0d => "Enter",
        0x10 | 0xa0 | 0xa1 => "Shift",
        0x11 | 0xa2 | 0xa3 => "Control",
        0x12 | 0xa4 | 0xa5 => "Alt",
        0x13 => "Pause",
        0x14 => "CapsLock",
        0x17 => "JunjaMode",
        0x18 => "FinalMode",
        0x1b => "Escape",
        0x1c => "Convert",
        0x1d => "NonConvert",
        0x1e => "Accept",
        0x1f => "ModeChange",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "ArrowLeft",
        0x26 => "ArrowUp",
        0x27 => "ArrowRight",
        0x28 => "ArrowDown",
        0x29 => "Select",
        0x2a => "Print",
        0x2b => "Execute",
        0x2c => "PrintScreen",
        0x2d => "Insert",
        0x2e => "Delete",
        0x2f => "Help",
        0x5b | 0x5c => "Meta",
        0x5d => "ContextMenu",
        0x5f => "Standby",
        0x70..=0x87 => FUNCTIONS[usize::from(key - 0x70)],
        0x90 => "NumLock",
        0x91 => "ScrollLock",
        0xa6 => "BrowserBack",
        0xa7 => "BrowserForward",
        0xa8 => "BrowserRefresh",
        0xa9 => "BrowserStop",
        0xaa => "BrowserSearch",
        0xab => "BrowserFavorites",
        0xac => "BrowserHome",
        0xad => "AudioVolumeMute",
        0xae => "AudioVolumeDown",
        0xaf => "AudioVolumeUp",
        0xb0 => "MediaTrackNext",
        0xb1 => "MediaTrackPrevious",
        0xb2 => "MediaStop",
        0xb3 => "MediaPlayPause",
        0xb4 => "LaunchMail",
        0xb5 => "LaunchMediaPlayer",
        0xb6 => "LaunchApplication1",
        0xb7 => "LaunchApplication2",
        0xe1 => "AltGraph",
        0xe5 => "Process",
        0xf6 => "Attn",
        0xf7 => "CrSel",
        0xf8 => "ExSel",
        0xf9 => "EraseEof",
        0xfa => "Play",
        0xfb => "ZoomToggle",
        _ => return None,
    })
}

/// The codes of the keys without a byte before their scan code, from 1 on, and none for one that has no name (ui/events/keycodes/dom/dom_code_data.inc).
#[rustfmt::skip]
const CODES: [&str; 0x7e] = [
    "Escape", "Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0", "Minus", "Equal", "Backspace", "Tab",
    "KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP", "BracketLeft", "BracketRight", "Enter", "ControlLeft", "KeyA", "KeyS",
    "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "Semicolon", "Quote", "Backquote", "ShiftLeft", "Backslash", "KeyZ", "KeyX", "KeyC", "KeyV",
    "KeyB", "KeyN", "KeyM", "Comma", "Period", "Slash", "ShiftRight", "NumpadMultiply", "AltLeft", "Space", "CapsLock", "F1", "F2", "F3", "F4", "F5",
    "F6", "F7", "F8", "F9", "F10", "Pause", "ScrollLock", "Numpad7", "Numpad8", "Numpad9", "NumpadSubtract", "Numpad4", "Numpad5", "Numpad6", "NumpadAdd", "Numpad1",
    "Numpad2", "Numpad3", "Numpad0", "NumpadDecimal", "PrintScreen", "", "IntlBackslash", "F11", "F12", "NumpadEqual", "", "", "", "", "", "",
    "", "", "", "", "F13", "F14", "F15", "F16", "F17", "F18", "F19", "F20", "F21", "F22", "F23", "",
    "KanaMode", "Lang2", "Lang1", "IntlRo", "", "", "F24", "Lang4", "Lang3", "Convert", "", "NonConvert", "", "IntlYen", "NumpadComma",
];

/// The code of a key by its scan code, or nothing where it has none, as one that another program sends.
fn code(scan: u8, is_extended: bool) -> &'static str {
    if !is_extended {
        let at = usize::from(scan).checked_sub(1);
        return at.and_then(|at| CODES.get(at)).copied().unwrap_or("");
    }
    match scan {
        0x08 => "Undo",
        0x0a => "Paste",
        0x10 => "MediaTrackPrevious",
        0x17 => "Cut",
        0x18 => "Copy",
        0x19 => "MediaTrackNext",
        0x1c => "NumpadEnter",
        0x1d => "ControlRight",
        0x20 => "AudioVolumeMute",
        0x21 => "LaunchApp2",
        0x22 => "MediaPlayPause",
        0x24 => "MediaStop",
        0x2c => "Eject",
        0x2e => "AudioVolumeDown",
        0x30 => "AudioVolumeUp",
        0x32 => "BrowserHome",
        0x35 => "NumpadDivide",
        0x37 => "PrintScreen",
        0x38 => "AltRight",
        0x3b => "Help",
        0x45 => "NumLock",
        0x46 => "Pause",
        0x47 => "Home",
        0x48 => "ArrowUp",
        0x49 => "PageUp",
        0x4b => "ArrowLeft",
        0x4d => "ArrowRight",
        0x4f => "End",
        0x50 => "ArrowDown",
        0x51 => "PageDown",
        0x52 => "Insert",
        0x53 => "Delete",
        0x5b => "MetaLeft",
        0x5c => "MetaRight",
        0x5d => "ContextMenu",
        0x5e => "Power",
        0x5f => "Sleep",
        0x63 => "WakeUp",
        0x65 => "BrowserSearch",
        0x66 => "BrowserFavorites",
        0x67 => "BrowserRefresh",
        0x68 => "BrowserStop",
        0x69 => "BrowserForward",
        0x6a => "BrowserBack",
        0x6b => "LaunchApp1",
        0x6c => "LaunchMail",
        0x6d => "MediaSelect",
        0xf1 => "Lang2",
        0xf2 => "Lang1",
        _ => "",
    }
}

/// UI Events §3.5.2 Keyboard Event Key Location's constant.
fn location(code: &str) -> u32 {
    match code {
        "ShiftLeft" | "ControlLeft" | "AltLeft" | "MetaLeft" => 1,
        "ShiftRight" | "ControlRight" | "AltRight" | "MetaRight" => 2,
        _ if code.starts_with("Numpad") => 3,
        _ => 0,
    }
}

/// The units that the system made of the key whose message this is, which stand next in the queue. A dead key alone made none.
fn made(hwnd: HWND) -> Vec<u16> {
    let mut all = Vec::new();
    for (first, last) in [(WM_CHAR, WM_DEADCHAR), (WM_SYSCHAR, WM_SYSDEADCHAR)] {
        let mut of = MSG::default();
        // SAFETY: a window of this thread and room for a message.
        while unsafe { PeekMessageW(&mut of, hwnd, first, last, PM_REMOVE) } != 0 {
            if of.message == first {
                all.push(of.wParam as u16);
            }
        }
    }
    all
}

/// The text of these units and of the half before them.
fn text(units: &[u16]) -> String {
    let mut all: Vec<u16> = HEARD
        .with_borrow_mut(|of| of.half.take())
        .into_iter()
        .collect();
    all.extend(units);
    if let Some(half) = all.pop_if(|last| (0xd800..0xdc00).contains(last)) {
        HEARD.with_borrow_mut(|of| of.half = Some(half));
    }
    String::from_utf16_lossy(&all)
}

/// What a key is by its message, and what is written behind its release: the character whose number was typed with Alt held.
fn keyed(hwnd: HWND, what: u32, key: u16, l: LPARAM) -> Vec<Input> {
    let is_down = matches!(what, WM_KEYDOWN | WM_SYSKEYDOWN);
    let text = text(&made(hwnd));
    let flags = (l >> 16) as u32;
    let is_extended = flags & KF_EXTENDED != 0;
    let code = code(flags as u8, is_extended);
    let (mut name, held) = layout(|of| {
        let mut held = modifiers_by(of.has_alt_graph);
        (of.name(key, is_extended, &mut held), held)
    });
    let is_one = text.chars().count() == 1 && !text.contains(|of: char| of.is_ascii_control());
    if is_one {
        name.clone_from(&text);
    }
    // One of control characters alone enters nothing but Enter's.
    let is_text = !(held.control || held.alt || held.meta)
        && (text == "\r" || text.contains(|of: char| !of.is_control()));
    let writes = (!is_down && is_text).then(|| Composes::Writes(text.clone()));
    let own = Key {
        pressed: is_down,
        key: name,
        code: code.to_owned(),
        location: location(code),
        repeat: what == WM_KEYDOWN && flags & KF_REPEAT != 0,
        modifiers: held,
        key_code: u32::from(key),
        text: if is_down && is_text {
            text
        } else {
            String::new()
        },
        composes: None,
    };
    let writes = writes.map(written);
    [own].into_iter().chain(writes).map(Input::Key).collect()
}

fn written(what: Composes) -> Key {
    Key {
        pressed: true,
        composes: Some(what),
        ..Key::default()
    }
}

/// WinUser.h's.
const WHEEL_PAGESCROLL: u32 = u32::MAX;

/// How far a wheel turns by such a part of its notches, in CSS pixels: a hundred for three lines, and three where the person set nothing else.
fn turned(turns: i16, setting: u32) -> f64 {
    let mut lines = 3_u32;
    // SAFETY: room for the number that either setting is.
    unsafe { SystemParametersInfoW(setting, 0, (&raw mut lines).cast(), 0) };
    if lines == WHEEL_PAGESCROLL {
        lines = 3;
    }
    f64::from(f32::from(turns) / WHEEL_DELTA as f32 * lines as f32 * (100.0 / 3.0))
}

fn wheeled(what: u32, w: WPARAM) -> Input {
    // SAFETY: nothing is asked for but a number.
    let now = unsafe { GetMessageTime() };
    // Some drivers say a turn across once more as one along (HWNDMessageHandler::HandleMouseEventInternal).
    let is_across = HEARD.with_borrow_mut(|of| {
        if what == WM_MOUSEHWHEEL {
            of.across = Some(now);
        }
        of.across == Some(now)
    });
    let turns = (w >> 16) as u16 as i16;
    // 0.0 - x, so a still wheel is 0 and never -0.
    let delta = match is_across {
        true => (turned(turns, SPI_GETWHEELSCROLLCHARS), 0.0),
        false => (0.0, 0.0 - turned(turns, SPI_GETWHEELSCROLLLINES)),
    };
    let modifiers = Keys.modifiers();
    Input::Wheel {
        delta: way_of(delta, modifiers),
        modifiers,
    }
}

/// What the window's procedure answers to a message of the keys or of the wheel, and none to another.
pub(crate) fn hears(hwnd: HWND, what: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    // SAFETY: what the procedure was given.
    let passes = || unsafe { DefWindowProcW(hwnd, what, w, l) };
    let inputs = match what {
        // The system closes the window by it, and no page hears of it.
        WM_SYSKEYDOWN if w == usize::from(VK_F4) => return Some(passes()),
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => keyed(hwnd, what, w as u16, l),
        // A character without a key, as another program sends one.
        WM_CHAR => {
            let text = text(&[w as u16]);
            let is_text = text.contains(|of: char| !of.is_control());
            let key = is_text.then(|| written(Composes::Writes(text)));
            key.map(Input::Key).into_iter().collect()
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => vec![wheeled(what, w)],
        _ => return None,
    };
    inputs.into_iter().for_each(|input| hears_of(hwnd, input));
    Some(match what {
        WM_SYSKEYDOWN => passes(),
        _ => 0,
    })
}

/// The window has this behind what waits for it.
pub(crate) fn hears_of(hwnd: HWND, input: Input) {
    HEARD.with_borrow_mut(|all| all.waiting.entry(hwnd as isize).or_default().push(input));
}

/// The window is gone.
pub(crate) fn forgets(hwnd: HWND) {
    HEARD.with_borrow_mut(|all| all.waiting.remove(&(hwnd as isize)));
}
