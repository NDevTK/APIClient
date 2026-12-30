//! The platform layer's windowing: the host's native windows, their presentation of CPU pixels and the person's input to them.
//!
//! One event loop has all of them (event_loop.rs). It owns the thread that calls `run`, which on macOS must be the process's first thread.
//! The zone's other threads open a window by `Windows` and reach it only through its `Waker`, which asks its shell to take what they handed
//! it.
//!
//! Residual. Not covered: who does not see the window: nothing tells the system what stands in it, neither the browser's own parts nor a page's. The next
//! diff builds: the tree of ARIA's roles and names from the renderer's boxes and from the shell, handed to AT-SPI, UI Automation and NSAccessibility.
//! Absence shows as: a screen reader that says the title of the window and nothing else.

pub mod clipboard;
mod drag_over;
#[cfg(target_os = "linux")]
mod drop_forms;
mod event_loop;
mod input_method;
#[cfg(not(windows))]
mod keys;
mod message_box;
#[cfg(target_os = "macos")]
mod pointer_place;
#[cfg(target_os = "linux")]
mod rim;
mod scheme;
mod scripted;
#[cfg(target_os = "linux")]
mod wayland;
#[cfg(target_os = "linux")]
mod wayland_rim;
#[cfg(windows)]
mod windows_drags;
#[cfg(windows)]
mod windows_drops;
#[cfg(windows)]
mod windows_frame;
#[cfg(windows)]
mod windows_keys;
#[cfg(target_os = "linux")]
mod x11_drags;
#[cfg(target_os = "linux")]
mod x11_drops;
#[cfg(target_os = "linux")]
mod x11_frame;
#[cfg(target_os = "linux")]
mod x11_key_code;
#[cfg(target_os = "linux")]
mod xdnd;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

pub use drag_over::{Carried, effect};
pub use event_loop::run;
pub use message_box::tells;
pub use scripted::{Behind, run_scripted};
pub use winit::window::CursorIcon;

/// A window of the loop, from 1 on in the order that they were asked for.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Number(u32);

/// How a window opens.
pub struct Spec {
    pub title: String,
    /// Where it stands with its frame, in logical pixels. None: where the primary monitor begins.
    pub at: Option<(f64, f64)>,
    /// How large it is inside of that. None: it is maximised.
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
    pub frame: Frame,
    /// The person has their system dark (mediaqueries-5 §11.5).
    pub is_dark: bool,
}

/// Who draws a window's frame: its title and its buttons, and what the person moves it by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Frame {
    #[default]
    System,
    /// The shell, within the inner area, which tells `Waker::frames` what the person does there. `is_large`: maximised.
    Shell { is_large: bool, buttons: Buttons },
}

/// How the buttons of a frame look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buttons {
    Own,
    /// As those of Windows, whose signs have round corners from Windows 11 on.
    Windows {
        is_round: bool,
    },
}

/// A part of a frame that the shell draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramePart {
    Minimises,
    Enlarges,
    Closes,
    /// What the window is taken by.
    Grip,
}

/// The parts of it, in window pixels (left, top, right, bottom), the last one uppermost, with none for a place that is the shell's own.
pub type FrameLaid = Vec<([i32; 4], Option<FramePart>)>;

/// What the person does to a window by its frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Frames {
    /// The pointer, a button of which is down, takes the window along from now on.
    Moves,
    Minimises,
    /// It is maximised, or as large again as it was before that.
    Enlarges,
    /// The system's menu for it opens there, in window pixels.
    Menu(f64, f64),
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
    /// The window has the keys from now on.
    Came,
    /// Another window has them.
    Left,
    /// The person has this over the window, dragged out of another program, or nothing any more. The pointer moves meanwhile as ever.
    Carries(Option<Box<Carried>>),
    /// What `Waker::drags` said is over another program now, which would do this with it, of `effect` or 0 where that is not known, or over none any
    /// more. Behind the last of these the button goes up, once that program has it.
    Outside(Option<u32>),
    /// They let go of it where the pointer is.
    Falls,
    /// The person leaves the machine, whose screen locks or which goes to sleep.
    ///
    /// Residual. Not covered: Linux and macOS, and a sleep that begins before this was heard. The next diff builds: `Lock` and `PrepareForSleep` of
    /// logind over the system's bus, with its delay for the second, and NSWorkspace's notes. Absence shows as: a site behind a password that is open
    /// still behind a lid that was closed there.
    Away,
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
    /// It is no key, but what an input method does, in its place among the keys, to whatever has those.
    pub composes: Option<Composes>,
}

impl Key {
    /// It is one of those that change what the others are.
    pub fn is_modifier(&self) -> bool {
        matches!(
            &self.key[..],
            "Shift" | "Control" | "Alt" | "AltGraph" | "Meta" | "CapsLock" | "NumLock"
        )
    }
}

/// What an input method does with the text that the person writes. Places are in units of UTF-16.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Composes {
    /// The text is under way in place of the one before, or none any more. This of it is selected, and the method is at `now`, or at nothing.
    Text {
        text: String,
        selected: [u32; 2],
        now: [u32; 2],
    },
    /// It is written in place of the one under way.
    Writes(String),
    /// The one under way is written as it stands.
    Ends,
}

/// Where the next text goes that the person writes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Writes {
    pub at: Part,
    /// Another number is another field, or one that left what was under way: the method begins anew.
    pub number: u64,
    /// No method hears of it, and a dead key makes a letter with the one behind it all the same.
    pub is_secret: bool,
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

/// What the zone's UI does with a window. Every method runs on the event loop's thread.
pub trait Shell {
    /// Input the person gave the window. Answers whether to repaint.
    fn input(&mut self, input: Input) -> bool;
    /// A `Waker` was woken: another thread handed the shell something. Answers whether to repaint.
    fn woken(&mut self) -> bool;
    /// The window opened on `display`, before any other call but `woken`.
    fn opened(&mut self, display: Display);
    /// The window was resized or moved, its scale factor changed or the system became dark or light: the display as it is now.
    fn resized(&mut self, display: Display);
    /// The window is as `Waker::fills_screen` asked, which `resized` said before where it has another size: once for each such asking.
    fn followed(&mut self) {}
    /// The window's pixels, `width` by `height` `0x00RRGGBB` words, row-major. `has_last`: they are what this gave them last. Answers which
    /// parts are others now.
    fn paint(&mut self, target: &mut [u32], width: u32, height: u32, has_last: bool) -> Vec<Part>;
    /// The parts of the frame that it drew last, for a system that asks for them and does itself what the person does there.
    fn frame_laid(&self) -> FrameLaid {
        FrameLaid::new()
    }
    /// Such a system says which of its buttons the pointer is on now, and whether that is held down.
    fn frame_pointed(&mut self, _at: Option<(FramePart, bool)>) {}
    /// What the pointer looks like where it is.
    fn cursor(&self) -> Cursor;
    /// What would become of that which `Input::Carries` said, were it let go where the pointer is: one of `effect`, or 0.
    fn drag_does(&self) -> u32 {
        0
    }
    /// Where the person writes, or none where nothing takes a text or it is a secret, of which no input method hears.
    fn writes_at(&self) -> Option<Writes> {
        None
    }
    /// Whether the page before the person is there as it was when this was asked first, with all that is in it: its pictures are decoded and
    /// drawn. It is asked again until that is so. Before its first picture a press reaches no page.
    fn is_whole(&mut self) -> bool;
    /// The person allows a site this, by its origin, the name of a permission and one of `granted`, `denied` and `prompt`. Only a script says so: a
    /// person answers a question or takes that back in the window.
    fn permits(&mut self, _said: [&str; 3]) {}
    /// The person asked to close the window, which stays open until `Waker::close` closes it.
    fn closed(&mut self);
}

/// What another thread hands the event loop.
enum Wake<S> {
    Opens(Number, Spec, S),
    Tells(Number, Told),
    /// The system is dark or light now.
    #[cfg(target_os = "linux")]
    Turned,
    /// What the person drags over a window.
    #[cfg(not(target_os = "macos"))]
    Over(drag_over::Said),
}

/// What it hands a window.
enum Told {
    /// The shell has something to take (`Shell::woken`).
    Shell,
    Raise,
    FillsScreen(bool),
    Stands(Rect),
    Frames(Frames),
    Named(String),
    Drags(Option<Box<Carried>>),
    Close,
}

/// The event loop as other threads have it, which ends with the last of its windows.
pub struct Windows<S> {
    tell: Arc<dyn Fn(Wake<S>) -> bool + Send + Sync>,
    count: Arc<AtomicU32>,
}

impl<S> Clone for Windows<S> {
    fn clone(&self) -> Windows<S> {
        Windows {
            tell: self.tell.clone(),
            count: self.count.clone(),
        }
    }
}

impl<S: Shell + 'static> Windows<S> {
    fn new(tell: impl Fn(Wake<S>) -> bool + Send + Sync + 'static) -> Windows<S> {
        Windows {
            tell: Arc::new(tell),
            count: Arc::default(),
        }
    }

    /// Opens a window, in front of the others. `make` is given its `Waker` and answers its shell. Nothing opens once the loop has ended.
    pub fn open(&self, spec: Spec, make: impl FnOnce(Waker) -> S) {
        let number = Number(self.count.fetch_add(1, Ordering::Relaxed) + 1);
        let tell = self.tell.clone();
        let shell = make(Waker {
            tell: Arc::new(move |told| tell(Wake::Tells(number, told))),
        });
        (self.tell)(Wake::Opens(number, spec, shell));
    }
}

/// Wakes the event loop from any thread, for one of its windows, whose shell's `woken` runs on the loop's thread. What is told a window that
/// has closed is nothing, and each answers whether there is a loop.
#[derive(Clone)]
pub struct Waker {
    tell: Arc<dyn Fn(Told) -> bool + Send + Sync>,
}

impl Waker {
    pub fn wake(&self) -> bool {
        (self.tell)(Told::Shell)
    }

    /// Brings the window to the person's front, out of the taskbar where they put it there, as Chrome's
    /// BrowserWindow::Activate does. Named residual. Not covered: Wayland, whose compositor raises a window only for
    /// an activation token, which the process the person started holds. Next diff hands XDG_ACTIVATION_TOKEN over
    /// with that process's start and activates the surface with it. Absence shows as the window staying behind.
    pub fn raise(&self) -> bool {
        (self.tell)(Told::Raise)
    }

    /// Gives the window the whole screen that it is on, or as much as it had before that.
    pub fn fills_screen(&self, is_full: bool) -> bool {
        (self.tell)(Told::FillsScreen(is_full))
    }

    /// Has the window, with its frame, stand there and be so large, as far as the system lets it.
    pub fn stands(&self, bounds: Rect) -> bool {
        (self.tell)(Told::Stands(bounds))
    }

    /// Does what the person asks of a frame that the shell draws (`Frame::Shell`), while their input for it is the last one.
    pub fn frames(&self, does: Frames) -> bool {
        (self.tell)(Told::Frames(does))
    }

    /// Gives it a title, by which the system's list of windows has it.
    pub fn names(&self, title: &str) -> bool {
        (self.tell)(Told::Named(title.to_owned()))
    }

    /// The person drags this out of the shell from here on, with the button that is down, or nothing any more: other programs may have it.
    pub fn drags(&self, of: Option<Carried>) -> bool {
        (self.tell)(Told::Drags(of.map(Box::new)))
    }

    /// Closes the window; the shell's `closed` is not called, since the person did not close it. The loop ends with the last of them, and its
    /// `run` returns.
    pub fn close(&self) -> bool {
        (self.tell)(Told::Close)
    }
}

/// Which way a turn of a wheel goes: with Shift across, as Chromium's `MakeWebMouseWheelEventFromUiEvent` has it. AppKit does this itself.
fn way_of((x, y): (f64, f64), modifiers: Modifiers) -> (f64, f64) {
    let is_across = modifiers.shift && x == 0.0 && !cfg!(target_os = "macos");
    if is_across { (y, x) } else { (x, y) }
}
