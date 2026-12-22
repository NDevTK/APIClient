//! The platform layer's windowing: the host's one native window, its presentation of CPU pixels and the
//! person's input to it, over winit (the event loop and the window on every OS) and softbuffer (a CPU
//! buffer presented to that window). Nothing outside this crate names an OS windowing call.
//!
//! The event loop owns the thread that calls `run`, which on macOS must be the process's first thread. The
//! zone's other threads reach it only through a `Waker`, which asks the shell to take what they handed it.

pub mod clipboard;

use std::num::NonZeroU32;
use std::rc::Rc;

use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::keyboard::{Key as LogicalKey, KeyCode, KeyLocation, NamedKey, PhysicalKey};
use winit::monitor::MonitorHandle;
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{CursorIcon, Window, WindowId};

/// The window the host opens, maximised on the primary monitor.
pub struct Spec {
    pub title: String,
}

/// A rectangle in logical pixels (CSS pixels at a zoom of 1), its origin at the top left, in the coordinate
/// space the platform places monitors and windows in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    fn of(at: PhysicalPosition<i32>, size: PhysicalSize<u32>, scale: f64) -> Rect {
        Rect {
            x: f64::from(at.x) / scale,
            y: f64::from(at.y) / scale,
            width: f64::from(size.width) / scale,
            height: f64::from(size.height) / scale,
        }
    }
}

/// The display the window opened on, as the platform reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    /// The window's inner area, where the shell paints.
    pub inner: Rect,
    /// The window with its frame: CSSOM View's client window.
    pub outer: Rect,
    /// The monitor the window is on, and the part of it the operating system leaves to windows.
    pub monitor: Rect,
    pub work_area: Rect,
    /// Device pixels per logical pixel on that monitor.
    pub scale_factor: f64,
    /// Bits of colour per pixel, alpha excluded.
    pub depth: u32,
}

/// The display `window` is on. Named residual: not covered, the operating system's work area and colour depth,
/// which winit does not report, so the work area is the whole monitor and the depth 24; the next diff reads
/// both per OS in the platform layer (X11's _NET_WORKAREA and the root visual's depth, Win32's
/// SPI_GETWORKAREA, AppKit's visibleFrame); its absence shows as `screen.availHeight` equal to
/// `screen.height` under a taskbar.
fn display_of(window: &Window, monitor: &MonitorHandle) -> Display {
    let scale = window.scale_factor();
    debug_assert!(
        scale > 0.0,
        "the platform reported a scale factor of {scale}"
    );
    // A platform that keeps window positions from clients (Wayland) places the window at the origin, as
    // Chromium reports it there.
    let at = window
        .outer_position()
        .unwrap_or(PhysicalPosition::new(0, 0));
    let inner_at = window.inner_position().unwrap_or(at);
    let monitor = Rect::of(monitor.position(), monitor.size(), scale);
    Display {
        inner: Rect::of(inner_at, window.inner_size(), scale),
        outer: Rect::of(at, window.outer_size(), scale),
        monitor,
        work_area: monitor,
        scale_factor: scale,
        depth: 24,
    }
}

/// A pointer button, in the order UI Events §5.2.1.1 numbers `MouseEvent.button`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Primary,
    Auxiliary,
    Secondary,
    Back,
    Forward,
}

/// The modifier keys held as an input arrived (UI Events §3.4 modifier keys `Shift`, `Control`, `Alt`, `Meta`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
}

/// The person's input to the window, in window pixels from its inner area's top left corner.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    PointerMoved {
        x: f64,
        y: f64,
        modifiers: Modifiers,
    },
    PointerLeft {
        modifiers: Modifiers,
    },
    PointerButton {
        button: Button,
        pressed: bool,
        modifiers: Modifiers,
    },
    /// The person turned the wheel, or moved two fingers over a touchpad, by `delta` CSS pixels as WheelEvent's
    /// deltas state it: positive rightwards and downwards.
    Wheel {
        delta: (f64, f64),
        modifiers: Modifiers,
    },
    Key(Key),
}

/// A key the person pressed or released, in the terms UI Events §3.5.1 Interface KeyboardEvent states it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub pressed: bool,
    /// The key value (UI Events KeyboardEvent key Values), with the modifiers applied.
    pub key: String,
    /// The code value (UI Events KeyboardEvent code Values) of the physical key.
    pub code: String,
    /// UI Events §3.5.2 Keyboard Event Key Location's constant.
    pub location: u32,
    pub repeat: bool,
    pub modifiers: Modifiers,
    /// UI Events §7.3.1 How to determine keyCode for keydown and keyup events.
    pub key_code: u32,
    /// The text the press enters, as Chrome's key handling hands it on: "" for a release and for a press that
    /// enters none.
    pub text: String,
}

/// The pointer's looks, named as CSS UI §5.1.1 Styling the Cursor: the cursor property names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cursor {
    Default,
    /// `col-resize`.
    ColumnResize,
}

/// What the zone's UI does with the window. Every method runs on the event loop's thread.
pub trait Shell {
    /// Input the person gave the window. Answers whether to repaint.
    fn input(&mut self, input: Input) -> bool;
    /// A `Waker` was woken: another thread handed the shell something. Answers whether to repaint.
    fn woken(&mut self) -> bool;
    /// The window opened on `display`, before any other call but `woken`.
    fn opened(&mut self, display: Display);
    /// The window was resized or moved, or its scale factor changed: the display it is now on.
    fn resized(&mut self, display: Display);
    /// The window's pixels, `width` by `height` `0x00RRGGBB` words, row-major.
    fn paint(&mut self, target: &mut [u32], width: u32, height: u32);
    /// What the pointer looks like where it is.
    fn cursor(&self) -> Cursor;
    /// The person asked to close the window; it stays open, and the loop ends once `Waker::close` closes it.
    fn closed(&mut self);
}

/// What another thread hands the event loop.
enum Wake {
    /// The shell has something to take (`Shell::woken`).
    Shell,
    /// The window comes to the person's front.
    Raise,
    /// The zone began to end: the window closes and the loop ends, as a browser closes its windows when it quits.
    Close,
}

/// Wakes the event loop from any thread: the shell's `woken` runs on the loop's thread.
#[derive(Clone)]
pub struct Waker(EventLoopProxy<Wake>);

impl Waker {
    /// False once the loop has ended, when nothing is woken.
    pub fn wake(&self) -> bool {
        self.0.send_event(Wake::Shell).is_ok()
    }

    /// Brings the window to the person's front, out of the taskbar where they put it there, as Chrome's
    /// BrowserWindow::Activate does. Named residual. Not covered: Wayland, whose compositor raises a window only for
    /// an activation token, which the process the person started holds. Next diff hands XDG_ACTIVATION_TOKEN over
    /// with that process's start and activates the surface with it. Absence shows as the window staying behind.
    pub fn raise(&self) -> bool {
        self.0.send_event(Wake::Raise).is_ok()
    }

    /// Closes the window and ends its loop, whose `run` then returns; the shell's `closed` is not called, since
    /// the person did not close it. False once the loop has ended.
    pub fn close(&self) -> bool {
        self.0.send_event(Wake::Close).is_ok()
    }
}

struct Open {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
}

struct App<S: Shell> {
    spec: Spec,
    shell: S,
    open: Option<Open>,
    /// The modifier keys the platform last stated held.
    modifiers: Modifiers,
}

impl<S: Shell> ApplicationHandler<Wake> for App<S> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        let monitor = el
            .primary_monitor()
            .or_else(|| el.available_monitors().next())
            .expect("the platform reports no monitor to open the host's window on");
        // Maximised; the size and position are the monitor's for a platform with no window manager to maximise it.
        let attrs = Window::default_attributes()
            .with_title(self.spec.title.clone())
            .with_position(monitor.position())
            .with_inner_size(monitor.size())
            .with_maximized(true);
        let window = Rc::new(
            el.create_window(attrs)
                .unwrap_or_else(|e| panic!("the platform refused the host's window: {e}")),
        );
        let on = window.current_monitor().unwrap_or(monitor);
        self.shell.opened(display_of(&window, &on));
        let context = softbuffer::Context::new(window.clone())
            .unwrap_or_else(|e| panic!("the platform refused a presentation context: {e}"));
        let surface = softbuffer::Surface::new(&context, window.clone())
            .unwrap_or_else(|e| panic!("the platform refused the window's surface: {e}"));
        self.open = Some(Open { window, surface });
    }

    fn user_event(&mut self, el: &ActiveEventLoop, wake: Wake) {
        match wake {
            Wake::Shell => {
                if self.shell.woken()
                    && let Some(o) = &self.open
                {
                    o.window.request_redraw();
                }
            }
            Wake::Raise => {
                if let Some(o) = &self.open {
                    o.window.set_minimized(false);
                    o.window.focus_window();
                }
            }
            Wake::Close => {
                self.open = None;
                el.exit();
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(o) = &mut self.open else { return };
        let input = match event {
            WindowEvent::CloseRequested => {
                self.shell.closed();
                return;
            }
            WindowEvent::RedrawRequested => {
                let size = o.window.inner_size();
                let (Some(w), Some(h)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                else {
                    return;
                };
                o.surface
                    .resize(w, h)
                    .unwrap_or_else(|e| panic!("the window's surface did not resize: {e}"));
                let mut buf = o
                    .surface
                    .buffer_mut()
                    .unwrap_or_else(|e| panic!("the window's surface lent no buffer: {e}"));
                self.shell.paint(&mut buf, w.get(), h.get());
                buf.present()
                    .unwrap_or_else(|e| panic!("the window's buffer was not presented: {e}"));
                return;
            }
            WindowEvent::Resized(_)
            | WindowEvent::Moved(_)
            | WindowEvent::ScaleFactorChanged { .. } => {
                let on = o.window.current_monitor().or_else(|| el.primary_monitor());
                // A window on no monitor the platform reports shows nothing to state.
                if let Some(on) = on {
                    self.shell.resized(display_of(&o.window, &on));
                }
                o.window.request_redraw();
                return;
            }
            WindowEvent::CursorMoved { position, .. } => Input::PointerMoved {
                x: position.x,
                y: position.y,
                modifiers: self.modifiers,
            },
            WindowEvent::CursorLeft { .. } => Input::PointerLeft {
                modifiers: self.modifiers,
            },
            WindowEvent::ModifiersChanged(m) => {
                let s = m.state();
                self.modifiers = Modifiers {
                    shift: s.shift_key(),
                    control: s.control_key(),
                    alt: s.alt_key(),
                    meta: s.super_key(),
                };
                return;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let button = match button {
                    MouseButton::Left => Button::Primary,
                    MouseButton::Middle => Button::Auxiliary,
                    MouseButton::Right => Button::Secondary,
                    MouseButton::Back => Button::Back,
                    MouseButton::Forward => Button::Forward,
                    MouseButton::Other(_) => return,
                };
                Input::PointerButton {
                    button,
                    pressed: state == ElementState::Pressed,
                    modifiers: self.modifiers,
                }
            }
            // Named residual. Not covered: an X11 pointer that reports its wheel as buttons 4 to 7 and has no scroll
            // valuator (a remote desktop, some virtual machines), whose notch winit hands over once for the button's
            // press and again for its release as two events that do not differ. Next diff builds: this crate's own X11
            // input, which reads the press alone. Absence shows as: such a pointer scrolls twice as far as in Chrome.
            WindowEvent::MouseWheel { delta, .. } => {
                let delta = wheel_delta(delta, o.window.scale_factor());
                if delta == (0.0, 0.0) {
                    return;
                }
                Input::Wheel {
                    delta,
                    modifiers: self.modifiers,
                }
            }
            WindowEvent::KeyboardInput { event, .. } => Input::Key(key_of(&event, self.modifiers)),
            _ => return,
        };
        let repaint = self.shell.input(input);
        if let Some(o) = &self.open {
            o.window.set_cursor(match self.shell.cursor() {
                Cursor::Default => CursorIcon::Default,
                Cursor::ColumnResize => CursorIcon::ColResize,
            });
            if repaint {
                o.window.request_redraw();
            }
        }
    }
}

/// The CSS pixels one notch of a wheel turns by. Chrome 159.0.8154.112 on Linux: 120, whatever the page.
/// Named residual. Not covered: Windows and macOS, whose notch is the person's setting (SPI_GETWHEELSCROLLLINES, and
/// AppKit's line height). Next diff reads both per OS in the platform layer. Absence shows as a page scrolling by
/// another distance a notch than Chrome beside it.
const WHEEL_NOTCH: f64 = 120.0;

/// winit's wheel movement, positive towards the content's start, as WheelEvent's deltas.
fn wheel_delta(delta: MouseScrollDelta, scale: f64) -> (f64, f64) {
    let (x, y) = match delta {
        MouseScrollDelta::LineDelta(x, y) => {
            (f64::from(x) * WHEEL_NOTCH, f64::from(y) * WHEEL_NOTCH)
        }
        MouseScrollDelta::PixelDelta(p) => (p.x / scale, p.y / scale),
    };
    // 0.0 - x, so a still axis is 0 and never -0.
    (0.0 - x, 0.0 - y)
}

/// The person's key as UI Events states it.
fn key_of(event: &winit::event::KeyEvent, modifiers: Modifiers) -> Key {
    let pressed = event.state == ElementState::Pressed;
    // Chrome 155 under X11, keys through XTEST: keypress (so text) for printable keys and Enter, none for
    // Backspace, Tab, Escape or Delete, nor for a press with Control held (ctrl+a).
    let text = match &event.text {
        Some(t) if pressed && !modifiers.control && !modifiers.meta => {
            if t.as_str() == "\r" || !t.chars().any(char::is_control) {
                t.to_string()
            } else {
                String::new()
            }
        }
        _ => String::new(),
    };
    let code = match event.physical_key {
        PhysicalKey::Code(c) => code_value(c),
        PhysicalKey::Unidentified(_) => "Unidentified".to_owned(),
    };
    Key {
        pressed,
        key: key_value(&event.logical_key),
        key_code: legacy_key_code(&event.key_without_modifiers(), &code),
        code,
        location: match event.location {
            KeyLocation::Standard => 0,
            KeyLocation::Left => 1,
            KeyLocation::Right => 2,
            KeyLocation::Numpad => 3,
        },
        repeat: event.repeat,
        modifiers,
        text,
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

/// Opens the window `spec` names and runs its event loop on this thread until the person closes it. `make`
/// is given the loop's `Waker` and answers the shell.
pub fn run<S: Shell>(spec: Spec, make: impl FnOnce(Waker) -> S) {
    let el = EventLoop::<Wake>::with_user_event()
        .build()
        .unwrap_or_else(|e| panic!("the platform refused the host an event loop: {e}"));
    let shell = make(Waker(el.create_proxy()));
    let mut app = App {
        spec,
        shell,
        open: None,
        modifiers: Modifiers::default(),
    };
    el.run_app(&mut app)
        .unwrap_or_else(|e| panic!("the window's event loop failed: {e}"));
}
