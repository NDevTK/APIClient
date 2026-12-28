//! The loop of the system's events, over winit (the loop and the windows on every OS) and softbuffer (a CPU buffer presented to a window).
//! Nothing outside this crate names an OS windowing call.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy};
use winit::monitor::MonitorHandle;
#[cfg(target_os = "macos")]
use winit::platform::macos::ActiveEventLoopExtMacOS;
use winit::window::{CustomCursor, Fullscreen, Window, WindowId};

use crate::keys::Keys;
use crate::{
    Button, Cursor, CursorIcon, Display, Input, Number, Part, Rect, Shell, Spec, Told, Wake,
    Windows, way_of,
};

fn rect(at: PhysicalPosition<i32>, size: PhysicalSize<u32>, scale: f64) -> Rect {
    Rect {
        x: f64::from(at.x) / scale,
        y: f64::from(at.y) / scale,
        width: f64::from(size.width) / scale,
        height: f64::from(size.height) / scale,
    }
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
    let monitor = rect(monitor.position(), monitor.size(), scale);
    Display {
        inner: rect(inner_at, window.inner_size(), scale),
        outer: rect(at, window.outer_size(), scale),
        monitor,
        work_area: monitor,
        scale_factor: scale,
        depth: 24,
    }
}

struct Open<S> {
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    shell: S,
    keys: Keys,
    /// The cursor the window has.
    cursor: Cursor,
}

struct App<S> {
    windows: BTreeMap<Number, Open<S>>,
    /// Those that were asked for before the system let the program have any.
    early: Vec<(Number, Spec, S)>,
    is_up: bool,
}

impl<S: Shell> Open<S> {
    fn new(el: &ActiveEventLoop, spec: Spec, mut shell: S) -> Open<S> {
        let monitor = el
            .primary_monitor()
            .or_else(|| el.available_monitors().next())
            .expect("the platform reports no monitor to open a window on");
        let attributes = Window::default_attributes().with_title(spec.title);
        let attributes = match spec.at {
            Some((x, y)) => attributes.with_position(LogicalPosition::new(x, y)),
            None => attributes.with_position(monitor.position()),
        };
        // Maximised it has the monitor's size, for a platform with no window manager to maximise it.
        let attributes = match spec.size {
            Some([width, height]) => attributes.with_inner_size(LogicalSize::new(width, height)),
            None => attributes
                .with_inner_size(monitor.size())
                .with_maximized(true),
        };
        let window = Rc::new(
            el.create_window(attributes)
                .unwrap_or_else(|e| panic!("the platform refused a window: {e}")),
        );
        let on = window.current_monitor().unwrap_or(monitor);
        shell.opened(display_of(&window, &on));
        let context = softbuffer::Context::new(window.clone())
            .unwrap_or_else(|e| panic!("the platform refused a presentation context: {e}"));
        let surface = softbuffer::Surface::new(&context, window.clone())
            .unwrap_or_else(|e| panic!("the platform refused the window's surface: {e}"));
        // What the shell was handed before.
        shell.woken();
        Open {
            window,
            surface,
            shell,
            keys: Keys::new(),
            cursor: Cursor::Named(CursorIcon::Default),
        }
    }

    /// The pointer looks as the shell says it does now.
    fn dress(&mut self, el: &ActiveEventLoop) {
        let now = self.shell.cursor();
        if now == self.cursor {
            return;
        }
        self.window.set_cursor_visible(now != Cursor::Hidden);
        match &now {
            Cursor::Named(icon) => self.window.set_cursor(*icon),
            Cursor::Hidden => {}
            Cursor::Image(i) => {
                let (x, y) = i.hot;
                let drawn = CustomCursor::from_rgba(i.rgba.clone(), i.width, i.height, x, y)
                    .unwrap_or_else(|e| panic!("a cursor image that is none was shown: {e}"));
                self.window.set_cursor(el.create_custom_cursor(drawn));
            }
        }
        self.cursor = now;
    }

    /// What another thread tells it, but that it closes.
    fn told(&mut self, el: &ActiveEventLoop, told: Told) {
        match told {
            Told::Shell => {
                if self.shell.woken() {
                    self.window.request_redraw();
                }
                self.dress(el);
            }
            Told::Raise => {
                self.window.set_minimized(false);
                self.window.focus_window();
            }
            Told::FillsScreen(is_full) => {
                let full = is_full.then_some(Fullscreen::Borderless(None));
                self.window.set_fullscreen(full);
            }
            Told::Stands(bounds) => {
                // What the system frames it with is no part of the size that it takes.
                let scale = self.window.scale_factor();
                let (outer, inner) = (self.window.outer_size(), self.window.inner_size());
                let frame = |outer: u32, inner: u32| f64::from(outer.saturating_sub(inner)) / scale;
                let across = frame(outer.width, inner.width);
                let down = frame(outer.height, inner.height);
                let size = LogicalSize::new(bounds.width - across, bounds.height - down);
                self.window
                    .set_outer_position(LogicalPosition::new(bounds.x, bounds.y));
                // Where the system takes it at once there is no event for it.
                if self.window.request_inner_size(size).is_some() {
                    self.is_resized(el);
                }
            }
            Told::Named(title) => self.window.set_title(&title),
            Told::Close => unreachable!("who has the windows closes them"),
        }
    }

    fn is_resized(&mut self, el: &ActiveEventLoop) {
        let on = self.window.current_monitor();
        // A window on no monitor the platform reports shows nothing to state.
        if let Some(on) = on.or_else(|| el.primary_monitor()) {
            self.shell.resized(display_of(&self.window, &on));
        }
        self.window.request_redraw();
    }

    fn draws(&mut self) {
        let size = self.window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        self.surface
            .resize(w, h)
            .unwrap_or_else(|e| panic!("the window's surface did not resize: {e}"));
        let mut buf = self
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
    }

    fn hears(&mut self, el: &ActiveEventLoop, event: WindowEvent) {
        let input = match event {
            WindowEvent::CloseRequested => {
                self.shell.closed();
                return;
            }
            WindowEvent::RedrawRequested => {
                self.draws();
                return;
            }
            WindowEvent::Resized(_)
            | WindowEvent::Moved(_)
            | WindowEvent::ScaleFactorChanged { .. } => {
                self.is_resized(el);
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
                Input::Came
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
                let delta = wheel_delta(delta, self.window.scale_factor());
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
        if self.shell.input(input) {
            self.window.request_redraw();
        }
        self.dress(el);
    }
}

impl<S: Shell> App<S> {
    fn opens(&mut self, el: &ActiveEventLoop, (number, spec, shell): (Number, Spec, S)) {
        self.windows.insert(number, Open::new(el, spec, shell));
    }
}

impl<S: Shell + 'static> ApplicationHandler<Wake<S>> for App<S> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        // Each window has the tabs that the host gives it, and no window is a tab of another.
        #[cfg(target_os = "macos")]
        el.set_allows_automatic_window_tabbing(false);
        self.is_up = true;
        for new in std::mem::take(&mut self.early) {
            self.opens(el, new);
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, wake: Wake<S>) {
        match wake {
            Wake::Opens(number, spec, shell) if !self.is_up => {
                self.early.push((number, spec, shell));
            }
            Wake::Opens(number, spec, shell) => self.opens(el, (number, spec, shell)),
            Wake::Tells(number, Told::Close) => {
                self.early.retain(|of| of.0 != number);
                self.windows.remove(&number);
                if self.windows.is_empty() && self.early.is_empty() {
                    el.exit();
                }
            }
            Wake::Tells(number, told) => {
                if let Some(open) = self.windows.get_mut(&number) {
                    open.told(el, told);
                }
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let open = self.windows.values_mut().find(|of| of.window.id() == id);
        if let Some(open) = open {
            open.hears(el, event);
        }
    }
}

/// Runs the event loop on this thread until the last of its windows closed. `begin` opens the first of them, or has another thread do so.
pub fn run<S: Shell + Send + 'static>(begin: impl FnOnce(Windows<S>)) {
    let el = EventLoop::<Wake<S>>::with_user_event()
        .build()
        .unwrap_or_else(|e| panic!("the platform refused the host an event loop: {e}"));
    // Not each system's may be asked by two threads at once.
    let proxy: Mutex<EventLoopProxy<Wake<S>>> = Mutex::new(el.create_proxy());
    begin(Windows::new(move |wake| {
        let proxy = proxy.lock().unwrap_or_else(PoisonError::into_inner);
        proxy.send_event(wake).is_ok()
    }));
    let mut app = App {
        windows: BTreeMap::new(),
        early: Vec::new(),
        is_up: false,
    };
    el.run_app(&mut app)
        .unwrap_or_else(|e| panic!("the windows' event loop failed: {e}"));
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
