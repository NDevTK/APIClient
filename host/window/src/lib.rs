//! The platform layer's windowing: the host's one native window, its presentation of CPU pixels and the
//! person's input to it, over winit (the event loop and the window on every OS) and softbuffer (a CPU
//! buffer presented to that window). Nothing outside this crate names an OS windowing call.
//!
//! The event loop owns the thread that calls `run`, which on macOS must be the process's first thread. The
//! zone's other threads reach it only through a `Waker`, which asks the shell to take what they handed it.

pub mod clipboard;
mod keys;
mod scripted;
#[cfg(target_os = "linux")]
mod x11_key_code;

use std::num::NonZeroU32;
use std::rc::Rc;

use keys::Keys;
pub use scripted::run_scripted;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::monitor::MonitorHandle;
pub use winit::window::CursorIcon;
use winit::window::{CustomCursor, Fullscreen, Window, WindowId};

/// The window the host opens on the primary monitor.
pub struct Spec {
    pub title: String,
    /// Its inner area in logical pixels. None: it is maximised.
    pub size: Option<[u32; 2]>,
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

/// The modifier keys held and the locks on as an input arrived (UI Events §3.5.3 KeyboardEvent's modifier keys).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    pub meta: bool,
    pub alt_graph: bool,
    pub caps_lock: bool,
    pub num_lock: bool,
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
    /// Another window has the keys from now on.
    Left,
}

/// A key the person pressed or released, in the terms UI Events §3.5.1 Interface KeyboardEvent states it.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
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

/// What the pointer looks like.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cursor {
    /// One of CSS UI §5.1.1.1 Predefined Cursors, named as it names them.
    Named(CursorIcon),
    /// That section's `none`.
    Hidden,
    Image(std::sync::Arc<CursorImage>),
}

/// A cursor image in window pixels, as non-premultiplied RGBA, with the pixel that points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CursorImage {
    pub width: u16,
    pub height: u16,
    pub hot: (u16, u16),
    pub rgba: Vec<u8>,
}

/// A part of the window, in its pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Part {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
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
    /// The window's pixels, `width` by `height` `0x00RRGGBB` words, row-major. `has_last`: they are what this gave them last. Answers which
    /// parts are others now.
    fn paint(&mut self, target: &mut [u32], width: u32, height: u32, has_last: bool) -> Vec<Part>;
    /// What the pointer looks like where it is.
    fn cursor(&self) -> Cursor;
    /// Whether the page before the person is there as it was when this was asked first, with all that is in it: its pictures are decoded and
    /// drawn. It is asked again until that is so. Before its first picture a press reaches no page.
    fn is_whole(&mut self) -> bool;
    /// The person asked to close the window; it stays open, and the loop ends once `Waker::close` closes it.
    fn closed(&mut self);
}

/// What another thread hands the event loop.
#[doc(hidden)]
pub enum Wake {
    /// The shell has something to take (`Shell::woken`).
    Shell,
    /// The window comes to the person's front.
    Raise,
    /// The window has the whole screen, or as much as it had before.
    FillsScreen(bool),
    /// The zone began to end: the window closes and the loop ends, as a browser closes its windows when it quits.
    Close,
}

/// Wakes the event loop from any thread: the shell's `woken` runs on the loop's thread.
#[derive(Clone)]
pub enum Waker {
    #[doc(hidden)]
    Platform(EventLoopProxy<Wake>),
    /// The loop of a window with no screen (scripted.rs).
    #[doc(hidden)]
    Scripted(std::sync::mpsc::Sender<scripted::Told>),
}

impl Waker {
    fn send(&self, wake: Wake) -> bool {
        match self {
            Waker::Platform(p) => p.send_event(wake).is_ok(),
            Waker::Scripted(s) => s.send(scripted::Told::Wake(wake)).is_ok(),
        }
    }

    /// False once the loop has ended, when nothing is woken.
    pub fn wake(&self) -> bool {
        self.send(Wake::Shell)
    }

    /// Brings the window to the person's front, out of the taskbar where they put it there, as Chrome's
    /// BrowserWindow::Activate does. Named residual. Not covered: Wayland, whose compositor raises a window only for
    /// an activation token, which the process the person started holds. Next diff hands XDG_ACTIVATION_TOKEN over
    /// with that process's start and activates the surface with it. Absence shows as the window staying behind.
    pub fn raise(&self) -> bool {
        self.send(Wake::Raise)
    }

    /// Gives the window the whole screen that it is on, or as much as it had before that.
    pub fn fills_screen(&self, is_full: bool) -> bool {
        self.send(Wake::FillsScreen(is_full))
    }

    /// Closes the window and ends its loop, whose `run` then returns; the shell's `closed` is not called, since
    /// the person did not close it. False once the loop has ended.
    pub fn close(&self) -> bool {
        self.send(Wake::Close)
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
    keys: Keys,
    /// The cursor the window has.
    cursor: Cursor,
}

impl<S: Shell> App<S> {
    /// The pointer looks as the shell says it does now.
    fn dress(&mut self, el: &ActiveEventLoop) {
        let Some(o) = &self.open else { return };
        let now = self.shell.cursor();
        if now == self.cursor {
            return;
        }
        o.window.set_cursor_visible(now != Cursor::Hidden);
        match &now {
            Cursor::Named(icon) => o.window.set_cursor(*icon),
            Cursor::Hidden => {}
            Cursor::Image(i) => {
                let (x, y) = i.hot;
                let drawn = CustomCursor::from_rgba(i.rgba.clone(), i.width, i.height, x, y)
                    .unwrap_or_else(|e| panic!("a cursor image that is none was shown: {e}"));
                o.window.set_cursor(el.create_custom_cursor(drawn));
            }
        }
        self.cursor = now;
    }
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
            .with_position(monitor.position());
        let attrs = match self.spec.size {
            Some([width, height]) => attrs.with_inner_size(LogicalSize::new(width, height)),
            None => attrs.with_inner_size(monitor.size()).with_maximized(true),
        };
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
                self.dress(el);
            }
            Wake::Raise => {
                if let Some(o) = &self.open {
                    o.window.set_minimized(false);
                    o.window.focus_window();
                }
            }
            Wake::FillsScreen(is_full) => {
                if let Some(o) = &self.open {
                    let full = is_full.then_some(Fullscreen::Borderless(None));
                    o.window.set_fullscreen(full);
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
                let has_last = buf.age() == 1;
                let parts = self.shell.paint(&mut buf, w.get(), h.get(), has_last);
                let damage = |of: &Part| {
                    Some(softbuffer::Rect {
                        x: of.left,
                        y: of.top,
                        width: NonZeroU32::new(of.width)?,
                        height: NonZeroU32::new(of.height)?,
                    })
                };
                let damage: Vec<_> = parts.iter().filter_map(damage).collect();
                buf.present_with_damage(&damage)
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
                modifiers: self.keys.modifiers(),
            },
            WindowEvent::CursorLeft { .. } => Input::PointerLeft {
                modifiers: self.keys.modifiers(),
            },
            WindowEvent::Focused(true) => {
                self.keys.focused();
                return;
            }
            WindowEvent::Focused(false) => Input::Left,
            WindowEvent::ModifiersChanged(m) => {
                self.keys.held(m.state());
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
                    modifiers: self.keys.modifiers(),
                }
            }
            // Named residual. Not covered: an X11 pointer that reports its wheel as buttons 4 to 7 and has no scroll
            // valuator (a remote desktop, some virtual machines), whose notch winit hands over once for the button's
            // press and again for its release as two events that do not differ. Next diff builds: this crate's own X11
            // input, which reads the press alone. Absence shows as: such a pointer scrolls twice as far as in Chrome.
            WindowEvent::MouseWheel { delta, .. } => {
                let modifiers = self.keys.modifiers();
                let is_wheel = matches!(delta, MouseScrollDelta::LineDelta(..));
                let delta = wheel_delta(delta, o.window.scale_factor());
                if delta == (0.0, 0.0) {
                    return;
                }
                let delta = if is_wheel {
                    way_of(delta, modifiers)
                } else {
                    delta
                };
                Input::Wheel { delta, modifiers }
            }
            WindowEvent::KeyboardInput { event, .. } => Input::Key(self.keys.key(&event)),
            _ => return,
        };
        let repaint = self.shell.input(input);
        if let Some(o) = &self.open
            && repaint
        {
            o.window.request_redraw();
        }
        self.dress(el);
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

/// Which way a turn of a wheel goes: with Shift across, as Chromium's `MakeWebMouseWheelEventFromUiEvent` has it. AppKit does this itself.
fn way_of((x, y): (f64, f64), modifiers: Modifiers) -> (f64, f64) {
    let is_across = modifiers.shift && x == 0.0 && !cfg!(target_os = "macos");
    if is_across { (y, x) } else { (x, y) }
}

/// Opens the window `spec` names and runs its event loop on this thread until the person closes it. `make`
/// is given the loop's `Waker` and answers the shell.
pub fn run<S: Shell>(spec: Spec, make: impl FnOnce(Waker) -> S) {
    let el = EventLoop::<Wake>::with_user_event()
        .build()
        .unwrap_or_else(|e| panic!("the platform refused the host an event loop: {e}"));
    let shell = make(Waker::Platform(el.create_proxy()));
    let mut app = App {
        spec,
        shell,
        open: None,
        keys: Keys::new(),
        cursor: Cursor::Named(CursorIcon::Default),
    };
    el.run_app(&mut app)
        .unwrap_or_else(|e| panic!("the window's event loop failed: {e}"));
}
