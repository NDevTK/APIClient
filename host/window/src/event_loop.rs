//! The loop of the system's events, over winit (the loop and the windows on every OS) and softbuffer (a CPU buffer presented to a window).
//! Nothing outside this crate names an OS windowing call.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize};
#[cfg(not(windows))]
use winit::event::MouseScrollDelta;
#[cfg(target_os = "linux")]
use winit::event::{DeviceEvent, DeviceId};
use winit::event::{ElementState, Ime, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::monitor::MonitorHandle;
#[cfg(target_os = "macos")]
use winit::platform::macos::ActiveEventLoopExtMacOS;
#[cfg(target_os = "linux")]
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::window::{CustomCursor, Fullscreen, Window, WindowId};

#[cfg(not(target_os = "macos"))]
use crate::Carried;
use crate::drag_over::{self, DragOver};
#[cfg(target_os = "macos")]
use crate::drag_over::{Carried, Does, effect};
use crate::input_method::{InputMethod, Makes, Said};
#[cfg(not(windows))]
use crate::keys::Keys;
#[cfg(target_os = "macos")]
use crate::pointer_place;
#[cfg(not(windows))]
use crate::way_of;
#[cfg(windows)]
use crate::windows_keys::Keys;
#[cfg(target_os = "linux")]
use crate::x11_frame::{Over, X11Frame};
use crate::{
    Button, Buttons, Cursor, CursorIcon, Display, Frame, Frames, Input, Key, Number, Part, Rect,
    Shell, Spec, Told, Wake, Windows, Writes,
};

fn rect(at: PhysicalPosition<i32>, size: PhysicalSize<u32>, scale: f64) -> Rect {
    Rect {
        x: f64::from(at.x) / scale,
        y: f64::from(at.y) / scale,
        width: f64::from(size.width) / scale,
        height: f64::from(size.height) / scale,
    }
}

/// The window in its system's own terms: its number on X11, the address of its surface, or its handle on Windows.
#[cfg(not(target_os = "macos"))]
fn window_number(window: &Window) -> usize {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let handle = window.window_handle().expect("the window is open");
    match handle.as_raw() {
        RawWindowHandle::Xlib(of) => of.window as usize,
        RawWindowHandle::Xcb(of) => of.window.get() as usize,
        RawWindowHandle::Wayland(of) => of.surface.as_ptr() as usize,
        RawWindowHandle::Win32(of) => of.hwnd.get() as usize,
        _ => unreachable!("winit has no other system here"),
    }
}

fn is_x11(_el: &ActiveEventLoop) -> bool {
    #[cfg(target_os = "linux")]
    {
        winit::platform::x11::ActiveEventLoopExtX11::is_x11(_el)
    }
    #[cfg(not(target_os = "linux"))]
    false
}

/// The buttons that the shell has in this session's windows, or none where the system draws their frame.
fn buttons() -> Option<Buttons> {
    #[cfg(target_os = "linux")]
    {
        let is_shells = !crate::wayland_rim::is_framed() || crate::x11_frame::is_shells();
        is_shells.then_some(Buttons::Own)
    }
    #[cfg(windows)]
    {
        Some(crate::windows_frame::buttons())
    }
    #[cfg(target_os = "macos")]
    None
}

/// How far the shell is from the corner of its window, how large it is, and how large the window is for a page, in pixels: a shadow that this crate
/// draws is a part of it, as in Chrome 159, whose `outerWidth` has that. `shell`: the first two where winit's window has the shadow in it.
fn bounds_of(
    window: &Window,
    shell: Option<([i32; 2], PhysicalSize<u32>)>,
) -> ([i32; 2], PhysicalSize<u32>, PhysicalSize<u32>) {
    if let Some((corner, size)) = shell {
        return (corner, size, window.outer_size());
    }
    let size = window.inner_size();
    #[cfg(target_os = "linux")]
    if buttons().is_some() && !window.is_maximized() && window.fullscreen().is_none() {
        let [left, top, right, bottom] = crate::rim::room(window.scale_factor());
        let (across, down) = ((left + right) as u32, (top + bottom) as u32);
        let whole = PhysicalSize::new(size.width + across, size.height + down);
        return ([left, top], size, whole);
    }
    ([0; 2], size, window.outer_size())
}

/// The display `window` is on. Named residual: not covered, the operating system's work area and colour depth,
/// which winit does not report, so the work area is the whole monitor and the depth 24; the next diff reads
/// both per OS in the platform layer (X11's _NET_WORKAREA and the root visual's depth, Win32's
/// SPI_GETWORKAREA, AppKit's visibleFrame); its absence shows as `screen.availHeight` equal to
/// `screen.height` under a taskbar.
///
/// `shell`: as `bounds_of` has it.
fn display_of(
    window: &Window,
    monitor: &MonitorHandle,
    shell: Option<([i32; 2], PhysicalSize<u32>)>,
) -> Display {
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
    let ([left, top], size, whole) = bounds_of(window, shell);
    let inner_at = PhysicalPosition::new(inner_at.x + left, inner_at.y + top);
    let monitor = rect(monitor.position(), monitor.size(), scale);
    Display {
        inner: rect(inner_at, size, scale),
        outer: rect(at, whole, scale),
        monitor,
        work_area: monitor,
        scale_factor: scale,
        depth: 24,
        frame: buttons().map_or(Frame::System, |buttons| Frame::Shell {
            is_large: window.is_maximized(),
            buttons,
        }),
        is_dark: crate::scheme::is_dark(window),
    }
}

struct Open<S> {
    /// Before the window, which it is of.
    #[cfg(windows)]
    _drops: Option<crate::windows_drops::Drops>,
    /// Before the window, which it is around.
    #[cfg(target_os = "linux")]
    rim: Option<crate::wayland_rim::Rim>,
    #[cfg(target_os = "linux")]
    x11: Option<X11Frame>,
    window: Rc<Window>,
    surface: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    shell: S,
    keys: Keys,
    /// The cursor the window has.
    cursor: Cursor,
    method: InputMethod,
    /// Where the method was told that the person writes, while it has the window's keys.
    writes: Option<Writes>,
    has_keys: bool,
    over: DragOver,
    #[cfg(not(target_os = "macos"))]
    out: Out,
    /// X11 has the window, whose keys are said before a method sees them.
    is_x11: bool,
    /// How large it was before it had the whole screen.
    before: Option<PhysicalSize<u32>>,
    /// How many askings for the whole screen, or to give it back, it is still to follow, how large it is by the last, and until when that is waited for.
    fills: Option<(u32, Option<PhysicalSize<u32>>, Instant)>,
}

/// How long a system gets that has the window as large as it likes, or leaves it as it is, and says neither.
const FILLS: Duration = Duration::from_secs(1);

/// What of the shell's own the person drags, as far as other programs may have it. On X11 the shell has the pointer all the while. Elsewhere the system
/// has it from where it first leaves the window on, and says of this window what it says of any that something is dragged over.
#[cfg(not(target_os = "macos"))]
#[derive(Default)]
struct Out {
    /// For the system, until that has it.
    carried: Option<(Box<Carried>, drag_over::Tells)>,
    system: Has,
    #[cfg(target_os = "linux")]
    is_there: bool,
    #[cfg(target_os = "linux")]
    is_outside: bool,
    /// The button went up over another program, which the shell hears once that has it.
    #[cfg(target_os = "linux")]
    let_go: Option<Input>,
}

/// Whether the system has what the shell has dragged, and with it the pointer.
#[cfg(not(target_os = "macos"))]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Has {
    #[default]
    Nothing,
    /// It is over another program, or over nothing.
    Outside,
    /// It is back over the window that it is of.
    Back,
}

struct App<S> {
    #[cfg(not(target_os = "macos"))]
    tells: drag_over::Tells,
    windows: BTreeMap<Number, Open<S>>,
    /// Those that were asked for before the system let the program have any.
    early: Vec<(Number, Spec, S)>,
    is_up: bool,
}

/// The button that drags goes up, which the system had.
#[cfg(not(target_os = "macos"))]
fn let_go(modifiers: crate::Modifiers) -> Input {
    Input::PointerButton {
        button: Button::Primary,
        pressed: false,
        modifiers,
    }
}

/// What the desktop knows this program's windows by.
#[cfg(target_os = "linux")]
const APP: &str = "apiclient";

impl<S: Shell> Open<S> {
    fn new(el: &ActiveEventLoop, spec: Spec, mut shell: S) -> Open<S> {
        let monitor = el
            .primary_monitor()
            .or_else(|| el.available_monitors().next())
            .expect("the platform reports no monitor to open a window on");
        let attributes = Window::default_attributes()
            .with_title(spec.title)
            .with_decorations(cfg!(windows) || buttons().is_none());
        // WM_CLASS under X11 and the application id under Wayland, by which testing/ci/package/menu/apiclient.desktop has their name and icon.
        #[cfg(target_os = "linux")]
        let attributes = WindowAttributesExtWayland::with_name(attributes, APP, APP);
        // The program's own, which host/build.rs puts into it.
        #[cfg(windows)]
        let attributes = {
            use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
            let icon =
                |side| winit::window::Icon::from_resource(1, Some(PhysicalSize::new(side, side)));
            attributes
                .with_window_icon(icon(16).ok())
                .with_taskbar_icon(icon(32).ok())
        };
        let attributes = match spec.at {
            Some((x, y)) => attributes.with_position(LogicalPosition::new(x, y)),
            None => attributes.with_position(monitor.position()),
        };
        // Maximised it has the monitor's size, for a platform with no window manager to maximise it.
        let attributes = match spec.size {
            Some([width, height]) => attributes.with_inner_size(LogicalSize::new(width, height)),
            None => attributes
                .with_inner_size(monitor.size())
                .with_maximized(!cfg!(windows)),
        };
        // It is shown once its frame is the shell's.
        #[cfg(windows)]
        let attributes = {
            use winit::platform::windows::WindowAttributesExtWindows;
            attributes.with_visible(false).with_drag_and_drop(false)
        };
        // With its shadow, which is let through.
        #[cfg(target_os = "linux")]
        let attributes = match crate::x11_frame::is_shells() {
            true => {
                let scale = monitor.scale_factor();
                let [left, top, right, bottom] = crate::rim::room(scale);
                let of = attributes.with_visible(false).with_transparent(true);
                match spec.size {
                    Some([width, height]) => {
                        let size = LogicalSize::new(width, height).to_physical::<u32>(scale);
                        let (across, down) = ((left + right) as u32, (top + bottom) as u32);
                        let (width, height) = (size.width + across, size.height + down);
                        of.with_inner_size(PhysicalSize::new(width, height))
                    }
                    None => of,
                }
            }
            false => attributes,
        };
        let window = Rc::new(
            el.create_window(attributes)
                .unwrap_or_else(|e| panic!("the platform refused a window: {e}")),
        );
        #[cfg(windows)]
        {
            crate::windows_frame::take(&window);
            match spec.size {
                Some([width, height]) => {
                    let size = LogicalSize::new(width, height);
                    let size = size.to_physical(window.scale_factor());
                    crate::windows_frame::fits(&window, [size.width, size.height]);
                }
                None => window.set_maximized(true),
            }
            window.set_visible(true);
        }
        #[cfg(target_os = "linux")]
        let x11 = X11Frame::of(&window).map(|mut of| {
            of.fits(
                window.inner_size(),
                window.scale_factor(),
                spec.size.is_none(),
            );
            window.set_visible(true);
            of
        });
        #[cfg(target_os = "linux")]
        let own = x11.as_ref();
        #[cfg(target_os = "linux")]
        let own = own.map(|of| (of.corner(), of.inner(window.inner_size())));
        #[cfg(not(target_os = "linux"))]
        let own = None;
        let on = window.current_monitor().unwrap_or(monitor);
        shell.opened(display_of(&window, &on, own));
        let context = softbuffer::Context::new(window.clone())
            .unwrap_or_else(|e| panic!("the platform refused a presentation context: {e}"));
        let surface = softbuffer::Surface::new(&context, window.clone())
            .unwrap_or_else(|e| panic!("the platform refused the window's surface: {e}"));
        // What the shell was handed before.
        shell.woken();
        #[cfg(target_os = "linux")]
        if is_x11(el) {
            crate::x11_drops::takes(window_number(&window) as u32);
        }
        Open {
            #[cfg(windows)]
            _drops: crate::windows_drops::Drops::on(window_number(&window)),
            #[cfg(target_os = "linux")]
            rim: None,
            #[cfg(target_os = "linux")]
            x11,
            window,
            surface,
            shell,
            keys: Keys::new(),
            cursor: Cursor::Named(CursorIcon::Default),
            method: InputMethod::default(),
            writes: None,
            has_keys: false,
            over: DragOver::default(),
            #[cfg(not(target_os = "macos"))]
            out: Out::default(),
            is_x11: is_x11(el),
            before: None,
            fills: None,
        }
    }

    /// The part of the window that the shell has, where that is not all of what its system says.
    fn shells(&self) -> Option<([i32; 2], PhysicalSize<u32>)> {
        #[cfg(target_os = "linux")]
        if let Some(of) = &self.x11 {
            return Some((of.corner(), of.inner(self.window.inner_size())));
        }
        None
    }

    /// Has the input method be where the person writes, and begin anew where that is something else.
    fn settles(&mut self) {
        let now = self.shell.writes_at().filter(|_| self.has_keys);
        if now == self.writes {
            return;
        }
        let number = |of: Option<Writes>| of.map(|of| of.number);
        if number(now) != number(self.writes) {
            // What it had under way is the page's by now, or is gone.
            self.forgets();
            self.window.set_ime_allowed(false);
            if now.is_some_and(|of| self.has_method(of)) {
                self.window.set_ime_allowed(true);
            }
        }
        self.writes = now;
        if let Some(Writes { at, .. }) = now {
            // XIM knows a point, below which the candidates stand.
            let top = if self.is_x11 {
                at.top + at.height
            } else {
                at.top
            };
            let [left, above] = self
                .shells()
                .map_or([0; 2], |of| of.0.map(|side| side as u32));
            self.window.set_ime_cursor_area(
                PhysicalPosition::new(at.left + left, top + above),
                PhysicalSize::new(at.width, at.height),
            );
        }
    }

    fn has_method(&self, of: Writes) -> bool {
        #[cfg(target_os = "linux")]
        if self.is_x11 && !of.is_secret {
            return self.keys.has_method();
        }
        !of.is_secret
    }

    /// Nothing is under way any more, nor a dead key that winit has.
    fn forgets(&mut self) {
        self.method.forgets();
        self.window.reset_dead_keys();
    }

    /// Something other than the method ends what it has under way.
    fn ends(&mut self) {
        let ends = self.method.ends();
        if !ends.is_empty() {
            self.window.reset_dead_keys();
            self.window.set_ime_allowed(false);
            self.window
                .set_ime_allowed(self.writes.is_some_and(|of| self.has_method(of)));
        }
        self.keyed(ends);
    }

    fn keyed(&mut self, keys: Vec<Key>) {
        for key in keys {
            if self.shell.input(Input::Key(key)) {
                self.window.request_redraw();
            }
        }
    }

    /// The pointer looks as the shell says it does now.
    fn dress(&mut self, el: &ActiveEventLoop) {
        if self.over.is_there() {
            drag_over::says(self.shell.drag_does());
        }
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
                self.settles();
            }
            Told::Raise => {
                self.window.set_minimized(false);
                self.window.focus_window();
            }
            Told::FillsScreen(is_full) => {
                let full = is_full.then_some(Fullscreen::Borderless(None));
                // winit takes a window for a small one that something other than its menu had back, and then leaves its style as it is.
                #[cfg(windows)]
                if self.window.is_minimized() == Some(false) {
                    self.window.set_minimized(false);
                }
                let own = self.window.inner_size();
                self.window.set_fullscreen(full);
                let size = match is_full {
                    true => {
                        self.before.get_or_insert(own);
                        let on = self.window.current_monitor();
                        on.map(|on| on.size())
                    }
                    false => self.before.take(),
                };
                let count = self.fills.map_or(0, |of| of.0);
                self.fills = Some((count + 1, size, Instant::now() + FILLS));
                self.follows(el);
            }
            Told::Stands(bounds) => {
                // What is around it is no part of the size that winit's window takes.
                let scale = self.window.scale_factor();
                let (_, _, outer) = bounds_of(&self.window, self.shells());
                let inner = self.window.inner_size();
                let frame = |outer: u32, inner: u32| f64::from(outer.saturating_sub(inner)) / scale;
                let across = frame(outer.width, inner.width);
                let down = frame(outer.height, inner.height);
                let size = LogicalSize::new(bounds.width - across, bounds.height - down);
                self.window
                    .set_outer_position(LogicalPosition::new(bounds.x, bounds.y));
                #[cfg(windows)]
                {
                    let size = size.to_physical(scale);
                    crate::windows_frame::fits(&self.window, [size.width, size.height]);
                }
                // Where the system takes it at once there is no event for it.
                #[cfg(not(windows))]
                if self.window.request_inner_size(size).is_some() {
                    self.is_resized(el);
                }
            }
            Told::Frames(Frames::Minimises) => self.window.set_minimized(true),
            Told::Frames(Frames::Enlarges) => {
                self.window.set_maximized(!self.window.is_maximized());
            }
            // A system that has no such thing does nothing for either.
            Told::Frames(Frames::Moves) => {
                #[cfg(target_os = "linux")]
                if let Some(of) = &mut self.x11 {
                    of.is_taken();
                }
                _ = self.window.drag_window();
            }
            #[cfg(target_os = "linux")]
            Told::Frames(Frames::Menu(x, y)) if self.x11.is_some() => {
                self.x11.as_mut().expect("just seen").has_menu((x, y));
            }
            Told::Frames(Frames::Menu(x, y)) => {
                self.window.show_window_menu(PhysicalPosition::new(x, y));
            }
            Told::Named(title) => self.window.set_title(&title),
            #[cfg(not(target_os = "macos"))]
            Told::Drags(_) => unreachable!("who has the windows hands it over"),
            // Residual. Not covered: a drag to another program on macOS. The next diff builds: `beginDraggingSessionWithItems` of the view. Absence shows
            // as: a link of a page that cannot be dropped on the desktop there.
            #[cfg(target_os = "macos")]
            Told::Drags(_) => {}
            Told::Close => unreachable!("who has the windows closes them"),
        }
    }

    /// Whether the window is as it was asked last by `Waker::fills_screen`, which some systems say by no more than its size.
    fn has_followed(&self, size: Option<PhysicalSize<u32>>) -> bool {
        // Windows has it so before the call returns.
        cfg!(windows)
            || size.is_none_or(|size| size == self.window.inner_size())
            || cfg!(target_os = "linux")
                && !self.is_x11
                && self.window.fullscreen().is_some() == self.before.is_some()
    }

    fn follows(&mut self, el: &ActiveEventLoop) {
        let is_done = |of: &mut (u32, Option<PhysicalSize<u32>>, Instant)| {
            self.has_followed(of.1) || of.2 <= Instant::now()
        };
        let mut fills = self.fills;
        if let Some((count, ..)) = fills.take_if(is_done) {
            self.fills = None;
            self.is_resized(el);
            (0..count).for_each(|_| self.shell.followed());
        }
    }

    fn is_resized(&mut self, el: &ActiveEventLoop) {
        let on = self.window.current_monitor();
        // A window on no monitor the platform reports shows nothing to state.
        if let Some(on) = on.or_else(|| el.primary_monitor()) {
            #[cfg(target_os = "linux")]
            if let Some(of) = &mut self.x11 {
                let is_large = self.window.is_maximized() || self.window.fullscreen().is_some();
                of.fits(
                    self.window.inner_size(),
                    self.window.scale_factor(),
                    is_large,
                );
            }
            self.shell
                .resized(display_of(&self.window, &on, self.shells()));
        }
        self.window.request_redraw();
    }

    /// What is around it goes with its size and its state, and shows with its next picture.
    #[cfg(target_os = "linux")]
    fn is_rimmed(&mut self) {
        if self.window.is_maximized() || self.window.fullscreen().is_some() {
            self.rim = None;
            return;
        }
        let rim = std::mem::take(&mut self.rim);
        self.rim = rim.or_else(|| crate::wayland_rim::Rim::of(&self.window));
        if let Some(rim) = &mut self.rim {
            let scale = self.window.scale_factor();
            let size = self.window.inner_size().to_logical(scale);
            rim.fits([size.width, size.height], scale, self.has_keys);
        }
    }

    /// The keys came to the window or left it, by which its shadow is another.
    fn is_other(&self) {
        if buttons().is_some() {
            self.window.request_redraw();
        }
    }

    fn draws(&mut self) {
        #[cfg(target_os = "linux")]
        self.is_rimmed();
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
        #[cfg(windows)]
        self.shell
            .frame_pointed(crate::windows_frame::pointed(&self.window));
        #[cfg(target_os = "linux")]
        let parts = match &mut self.x11 {
            Some(of) => {
                let how = (self.window.scale_factor(), self.has_keys, has_last);
                let shell = &mut self.shell;
                of.draws(&mut buf, size, how, |picture, w, h, has_last| {
                    shell.paint(picture, w, h, has_last)
                })
            }
            None => self.shell.paint(&mut buf, w.get(), h.get(), has_last),
        };
        #[cfg(not(target_os = "linux"))]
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
        #[cfg(windows)]
        crate::windows_frame::has(&self.window, self.shell.frame_laid());
    }

    /// The system says something of what is dragged over the window.
    #[cfg(not(target_os = "macos"))]
    fn is_over(&mut self, el: &ActiveEventLoop, does: drag_over::Does) {
        use drag_over::Does;

        match does {
            #[cfg(target_os = "linux")]
            Does::Outside(of) => {
                let is_out = self.out.is_there || self.out.system == Has::Outside;
                if is_out {
                    self.out.is_outside = self.out.is_there && of.is_some();
                    self.does(el, Input::Outside(of));
                }
                return;
            }
            Does::Took(effect) => return self.has_taken(el, effect),
            _ => {}
        }

        let [left, top] = self.shells().map_or([0.0; 2], |of| of.0.map(f64::from));
        // Wayland has it in logical pixels.
        let is_logical = cfg!(target_os = "linux") && !self.is_x11;
        let scale = match is_logical {
            true => self.window.scale_factor(),
            false => 1.0,
        };
        self.over.hears(match does {
            Does::Moves(x, y) => Does::Moves(x * scale - left, y * scale - top),
            does => does,
        });
    }

    /// What the person has over the window out of another program goes on.
    fn carries(&mut self, el: &ActiveEventLoop, now: Instant) {
        let modifiers = self.keys.modifiers();
        #[cfg(target_os = "macos")]
        let place = || pointer_place::of(&self.window);
        #[cfg(not(target_os = "macos"))]
        let place = || None;
        let inputs = self.over.goes_on(now, modifiers, place);
        if inputs.is_empty() {
            return;
        }
        for input in inputs {
            #[cfg(not(target_os = "macos"))]
            let input = self.is_own(input);
            self.does(el, input);
        }
    }

    /// What the system says of a drag over the window that it is of, as the shell has it of the pointer while it has that.
    #[cfg(not(target_os = "macos"))]
    fn is_own(&mut self, input: Input) -> Input {
        if self.out.system == Has::Nothing {
            return input;
        }
        let (system, input) = match input {
            Input::Carries(Some(_)) => (Has::Back, Input::Outside(None)),
            Input::Carries(None) => (Has::Outside, Input::Outside(Some(0))),
            Input::Falls => (Has::Nothing, let_go(self.keys.modifiers())),
            input => return input,
        };
        self.out.system = system;
        input
    }

    /// What the shell had dragged is over: another program did this with it, if the window that it is of has it not.
    #[cfg(not(target_os = "macos"))]
    fn has_taken(&mut self, el: &ActiveEventLoop, effect: u32) {
        self.carries(el, Instant::now());
        let release = match std::mem::take(&mut self.out.system) {
            #[cfg(target_os = "linux")]
            Has::Nothing => {
                self.out.is_outside = false;
                self.out.let_go.take()
            }
            #[cfg(windows)]
            Has::Nothing => None,
            Has::Outside | Has::Back => Some(let_go(self.keys.modifiers())),
        };
        if let Some(release) = release {
            self.does(el, Input::Outside(Some(effect)));
            self.does(el, release);
        }
    }

    /// The pointer went out of the window with what the shell has dragged: the system has both from here on, where it takes them.
    #[cfg(not(target_os = "macos"))]
    fn goes_out(&mut self, el: &ActiveEventLoop, (x, y): (f64, f64)) {
        let size = self.window.inner_size();
        let is_in = |at: f64, size: u32| (0.0..f64::from(size)).contains(&at);
        if is_in(x, size.width) && is_in(y, size.height) {
            return;
        }
        let Some((carried, tells)) = self.out.carried.take() else {
            return;
        };
        let window = window_number(&self.window);
        #[cfg(target_os = "linux")]
        let has = {
            // Its link tells the same loop.
            drop(tells);
            crate::clipboard::wayland_link().is_some_and(|link| link.drags(window, &carried))
        };
        #[cfg(windows)]
        let has = crate::windows_drags::begins(window, *carried, tells);
        if has {
            self.out.system = Has::Outside;
            self.does(el, Input::Outside(Some(0)));
        }
    }

    /// What the person did with the keys, before anything that came behind it.
    #[cfg(windows)]
    fn hears_keys(&mut self, el: &ActiveEventLoop) {
        for input in crate::windows_keys::waiting(&self.window) {
            self.does(el, input);
        }
    }

    /// A key goes by way of what the input method has under way.
    fn does(&mut self, el: &ActiveEventLoop, input: Input) {
        match input {
            Input::Key(key) if key.composes.is_none() => {
                let keys = self.method.leaves(key, Makes::Text);
                self.keyed(keys);
            }
            input => {
                if self.shell.input(input) {
                    self.window.request_redraw();
                }
            }
        }
        self.dress(el);
        self.settles();
    }

    fn hears(&mut self, el: &ActiveEventLoop, event: WindowEvent) {
        #[cfg(windows)]
        self.hears_keys(el);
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
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::ThemeChanged(_) => {
                self.is_resized(el);
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                #[cfg(target_os = "linux")]
                let position = match self.x11.as_mut().map(|of| of.moves(&self.window, position)) {
                    None => position,
                    Some(Over::Shell(position)) => position,
                    Some(Over::Rim(has_come)) => {
                        // What the pointer looks like is the rim's as long as it is there.
                        self.cursor = Cursor::Hidden;
                        if has_come {
                            let modifiers = self.keys.modifiers();
                            if self.shell.input(Input::PointerLeft { modifiers }) {
                                self.window.request_redraw();
                            }
                        }
                        return;
                    }
                };
                Input::PointerMoved {
                    x: position.x,
                    y: position.y,
                    modifiers: self.keys.modifiers(),
                }
            }
            WindowEvent::CursorLeft { .. } => Input::PointerLeft {
                modifiers: self.keys.modifiers(),
            },
            WindowEvent::Focused(true) => {
                #[cfg(not(windows))]
                self.keys.focused();
                self.has_keys = true;
                self.is_other();
                Input::Came
            }
            WindowEvent::Focused(false) => {
                // The page itself ends what is under way, behind the events of its focus.
                self.has_keys = false;
                self.is_other();
                self.forgets();
                Input::Left
            }
            WindowEvent::Ime(of) => {
                let said = match of {
                    Ime::Preedit(text, at) => Said::Preedit(text, at),
                    Ime::Commit(text) => Said::Commit(text),
                    Ime::Enabled | Ime::Disabled => return,
                };
                if self.writes.is_some() {
                    self.method.says(said, Instant::now());
                }
                return;
            }
            #[cfg(not(windows))]
            WindowEvent::ModifiersChanged(m) => {
                self.keys.held(m.state());
                return;
            }
            WindowEvent::MouseInput { state, button, .. } => {
                #[cfg(target_os = "linux")]
                if let Some(of) = &mut self.x11
                    && of.presses(&self.window, state, button)
                {
                    return;
                }
                let button = match button {
                    MouseButton::Left => Button::Primary,
                    MouseButton::Middle => Button::Auxiliary,
                    MouseButton::Right => Button::Secondary,
                    MouseButton::Back => Button::Back,
                    MouseButton::Forward => Button::Forward,
                    MouseButton::Other(_) => return,
                };
                if state == ElementState::Pressed {
                    self.ends();
                }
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
            #[cfg(not(windows))]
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
            // Those that winit makes up as the window gets the keys or loses them are no acts of the person.
            #[cfg(not(windows))]
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                let key = self.keys.key(&event);
                // Where nobody writes a dead key is a key as another.
                let makes = match self.writes {
                    Some(_) => Keys::makes(&event),
                    None => Makes::Text,
                };
                let keys = self.method.leaves(key, makes);
                self.keyed(keys);
                self.dress(el);
                self.settles();
                return;
            }
            #[cfg(target_os = "macos")]
            WindowEvent::HoveredFile(path) => {
                return self.over.hears(Does::Comes(Carried {
                    files: vec![path],
                    allowed: effect::EVERY,
                    ..Carried::default()
                }));
            }
            #[cfg(target_os = "macos")]
            WindowEvent::HoveredFileCancelled => return self.over.hears(Does::Leaves),
            #[cfg(target_os = "macos")]
            WindowEvent::DroppedFile(_) => return self.over.hears(Does::Falls),
            _ => return,
        };
        #[cfg(not(target_os = "macos"))]
        if self.keeps(&input) {
            return;
        }
        #[cfg(not(target_os = "macos"))]
        let place = match input {
            Input::PointerMoved { x, y, .. } => Some((x, y)),
            _ => None,
        };
        self.does(el, input);
        #[cfg(not(target_os = "macos"))]
        if let Some(at) = place {
            self.goes_out(el, at);
        }
    }

    /// Whether the shell does not hear that now, since the system has the pointer, or another program is to have what is dragged.
    #[cfg(not(target_os = "macos"))]
    fn keeps(&mut self, input: &Input) -> bool {
        let is_pointers = matches!(
            input,
            Input::PointerMoved { .. } | Input::PointerLeft { .. } | Input::PointerButton { .. }
        );
        #[cfg(target_os = "linux")]
        {
            let is_up = matches!(
                input,
                Input::PointerButton {
                    button: Button::Primary,
                    pressed: false,
                    ..
                }
            );
            if is_up && self.out.is_outside && crate::x11_drags::lets_go() {
                self.out.let_go = Some(input.clone());
            }
            if self.out.let_go.is_some() {
                return is_pointers;
            }
        }
        self.out.system != Has::Nothing && is_pointers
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
            #[cfg(not(target_os = "macos"))]
            Wake::Tells(number, Told::Drags(of)) => {
                let Some(open) = self.windows.get_mut(&number) else {
                    return;
                };
                #[cfg(target_os = "linux")]
                if open.is_x11 {
                    open.out.is_there = of.is_some();
                    match of {
                        Some(of) => {
                            let window = window_number(&open.window) as u32;
                            crate::x11_drags::begins(window, *of, self.tells.clone());
                        }
                        None => crate::x11_drags::gives_up(),
                    }
                    return;
                }
                open.out.carried = of.map(|of| (of, self.tells.clone()));
            }
            Wake::Tells(number, told) => {
                if let Some(open) = self.windows.get_mut(&number) {
                    open.told(el, told);
                }
            }
            #[cfg(target_os = "linux")]
            Wake::Turned => self.windows.values_mut().for_each(|of| of.is_resized(el)),
            #[cfg(not(target_os = "macos"))]
            Wake::Over(said) => {
                let is_its = |of: &Open<S>| window_number(&of.window) == said.window;
                // What one window has dragged is nothing to another: see x11_drags.rs.
                let mut all = self.windows.values();
                let is_anothers = all.any(|of| of.out.system != Has::Nothing && !is_its(of));
                let mut its = self.windows.values_mut().filter(|of| is_its(of));
                if let Some(open) = its.next().filter(|_| !is_anothers) {
                    open.is_over(el, said.does);
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        let DeviceEvent::Key(raw) = event else {
            return;
        };
        let open = self.windows.values_mut().find(|of| of.has_keys);
        let Some(open) =
            open.filter(|of| of.is_x11 && of.writes.is_some_and(|at| of.has_method(at)))
        else {
            return;
        };
        let is_pressed = raw.state == ElementState::Pressed;
        if let Some(key) = open.keys.raw(raw.physical_key, is_pressed) {
            open.method.is_pressed(key, Instant::now());
        }
    }

    /// What the methods said and no other event followed.
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now();
        for open in self.windows.values_mut() {
            #[cfg(windows)]
            open.hears_keys(el);
            let keys = open.method.takes(now);
            if !keys.is_empty() {
                open.keyed(keys);
                open.settles();
            }
            open.carries(el, now);
            open.follows(el);
        }
        let all = self.windows.values();
        let due = all.flat_map(|of| [of.method.due(), of.over.due(), of.fills.map(|of| of.2)]);
        let due = due.flatten().min();
        el.set_control_flow(due.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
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
    #[cfg(not(target_os = "macos"))]
    let over: drag_over::Tells = {
        let proxy = Mutex::new(el.create_proxy());
        Arc::new(move |said| {
            let proxy = proxy.lock().unwrap_or_else(PoisonError::into_inner);
            // Where the loop is over nobody has anything over it.
            let _ = proxy.send_event(Wake::Over(said));
        })
    };
    #[cfg(not(target_os = "macos"))]
    let tells = over.clone();
    #[cfg(windows)]
    crate::windows_drops::follow(over);
    #[cfg(target_os = "linux")]
    if winit::platform::x11::EventLoopExtX11::is_x11(&el) {
        crate::x11_frame::follow();
        crate::x11_drops::follow(over);
    } else {
        crate::wayland::follow(el.owned_display_handle(), over);
    }
    #[cfg(target_os = "linux")]
    {
        let proxy = Mutex::new(el.create_proxy());
        crate::scheme::follow(move || {
            let proxy = proxy.lock().unwrap_or_else(PoisonError::into_inner);
            // Where the loop is over there is no window to be dark.
            let _ = proxy.send_event(Wake::Turned);
        });
    }
    // Not each system's may be asked by two threads at once.
    let proxy: Mutex<EventLoopProxy<Wake<S>>> = Mutex::new(el.create_proxy());
    begin(Windows::new(move |wake| {
        let proxy = proxy.lock().unwrap_or_else(PoisonError::into_inner);
        proxy.send_event(wake).is_ok()
    }));
    let mut app = App {
        #[cfg(not(target_os = "macos"))]
        tells,
        windows: BTreeMap::new(),
        early: Vec::new(),
        is_up: false,
    };
    el.run_app(&mut app)
        .unwrap_or_else(|e| panic!("the windows' event loop failed: {e}"));
}

/// The CSS pixels one notch of a wheel turns by. Chrome 159.0.8154.112 on Linux: 120, whatever the page.
/// Residual. Not covered: macOS, whose notch is AppKit's line height. The next diff builds: that read there. Absence shows as: a page scrolls
/// by another distance a notch than Chrome beside it.
#[cfg(not(windows))]
const WHEEL_NOTCH: f64 = 120.0;

/// winit's wheel movement, positive towards the content's start, as WheelEvent's deltas.
#[cfg(not(windows))]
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
