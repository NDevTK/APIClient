//! The platform layer's windowing: the host's one native window, its presentation of CPU pixels and the
//! person's input to it, over winit (the event loop and the window on every OS) and softbuffer (a CPU
//! buffer presented to that window). Nothing outside this crate names an OS windowing call.
//!
//! The event loop owns the thread that calls `run`, which on macOS must be the process's first thread. The
//! zone's other threads reach it only through a `Waker`, which asks the shell to take what they handed it.

use std::num::NonZeroU32;
use std::rc::Rc;

use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::monitor::MonitorHandle;
use winit::window::{Window, WindowId};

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
    },
    PointerLeft,
    PointerButton {
        button: Button,
        pressed: bool,
        modifiers: Modifiers,
    },
    /// Text the person typed, as the platform's input method composed it.
    Text(String),
    /// A key with no text, by its UI Events `KeyboardEvent.key` value (`Enter`, `Backspace`, `ArrowLeft`).
    Key {
        key: String,
        pressed: bool,
    },
}

/// What the zone's UI does with the window. Every method runs on the event loop's thread.
pub trait Shell {
    /// Input the person gave the window.
    fn input(&mut self, input: Input);
    /// A `Waker` was woken: another thread handed the shell something. Answers whether to repaint.
    fn woken(&mut self) -> bool;
    /// The window opened on `display`, before any other call but `woken`.
    fn opened(&mut self, display: Display);
    /// The window was resized or moved, or its scale factor changed: the display it is now on.
    fn resized(&mut self, display: Display);
    /// The window's pixels, `width` by `height` `0x00RRGGBB` words, row-major.
    fn paint(&mut self, target: &mut [u32], width: u32, height: u32);
    /// The person closed the window; the loop ends after this.
    fn closed(&mut self);
}

/// What another thread hands the event loop.
enum Wake {
    /// The shell has something to take (`Shell::woken`).
    Shell,
    /// The zone ended: the window closes and the loop ends, as a browser closes its windows when it quits.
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
                el.exit();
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
            },
            WindowEvent::CursorLeft { .. } => Input::PointerLeft,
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
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                match (&event.text, &event.logical_key) {
                    (Some(t), _) if pressed && !t.chars().any(char::is_control) => {
                        Input::Text(t.to_string())
                    }
                    (_, winit::keyboard::Key::Named(n)) => match named_key(*n) {
                        Some(key) => Input::Key {
                            key: key.to_owned(),
                            pressed,
                        },
                        None => return,
                    },
                    _ => return,
                }
            }
            _ => return,
        };
        self.shell.input(input);
        if let Some(o) = &self.open {
            o.window.request_redraw();
        }
    }
}

/// The UI Events `key` value of a named key this host acts on.
fn named_key(n: winit::keyboard::NamedKey) -> Option<&'static str> {
    use winit::keyboard::NamedKey as K;
    Some(match n {
        K::Enter => "Enter",
        K::Backspace => "Backspace",
        K::Delete => "Delete",
        K::Escape => "Escape",
        K::Tab => "Tab",
        K::ArrowLeft => "ArrowLeft",
        K::ArrowRight => "ArrowRight",
        K::ArrowUp => "ArrowUp",
        K::ArrowDown => "ArrowDown",
        K::Home => "Home",
        K::End => "End",
        K::F12 => "F12",
        _ => return None,
    })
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
