//! The frame of a window on X11 that the shell draws, where Chrome 159 draws its own as well (`GetCustomFramePrefDefault` and
//! `X11Window::CanSetDecorationInsets`): the window manager moves and sizes a window that a client has it take the pointer for, does not tile, and knows
//! `_GTK_FRAME_EXTENTS`, by which a window is larger than it says for the shadow around it. Elsewhere the manager frames the window.
//!
//! winit has the larger window. Everything between it and the shell goes through here: sizes, places, the pointer and the picture.
//!
//! Residual. Not covered: a session without a compositing manager, where Chrome frames a window with a border of 4 pixels and no shadow, and one whose
//! compositing manager ends while the window stands. The next diff builds: that border, by the owner of `_NET_WM_CM_S<screen>` as it changes. Absence
//! shows as: the manager's own title above the tab strip, and black around the window.

use std::sync::OnceLock;

use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{CursorIcon, ResizeDirection, Window};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::shape::{self, ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ClipOrdering, ConnectionExt as _, EventMask, PropMode, Rectangle,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::Part;
use crate::rim::{HOLD, Shape, edge, room};

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        UTF8_STRING,
        _GTK_FRAME_EXTENTS,
        _GTK_SHOW_WINDOW_MENU,
        _NET_SUPPORTED,
        _NET_SUPPORTING_WM_CHECK,
        _NET_SYSTEM_TRAY_OPCODE,
        _NET_WM_MOVERESIZE,
        _NET_WM_NAME,
        _NET_WM_OPAQUE_REGION,
    }
}

type Refused = Box<dyn std::error::Error>;

static IS_SHELLS: OnceLock<bool> = OnceLock::new();

/// Whether the shell draws the frames of this session, which X11 has. Asked before its first window.
pub fn follow() {
    let is = asks().unwrap_or_else(|why| {
        eprintln!("[window] nobody says who frames the windows: {why}");
        false
    });
    let is_first = IS_SHELLS.set(is).is_ok();
    debug_assert!(is_first, "a process has one event loop");
}

/// The same after `follow`. No other session has it so.
pub fn is_shells() -> bool {
    IS_SHELLS.get().is_some_and(|is| *is)
}

fn asks() -> Result<bool, Refused> {
    let (c, screen) = x11rb::connect(None)?;
    let atoms = Atoms::new(&c)?.reply()?;
    let root = c.setup().roots[screen].root;
    let all = c.get_property(false, root, atoms._NET_SUPPORTED, AtomEnum::ATOM, 0, 4096)?;
    let all: Vec<u32> = all.reply()?.value32().into_iter().flatten().collect();
    let has = |atom| all.contains(&atom);
    let (check, kind) = (atoms._NET_SUPPORTING_WM_CHECK, AtomEnum::WINDOW);
    let manager = c.get_property(false, root, check, kind, 0, 1)?.reply()?;
    let Some(manager) = manager.value32().and_then(|mut of| of.next()) else {
        return Ok(false);
    };
    let (name, kind) = (atoms._NET_WM_NAME, atoms.UTF8_STRING);
    let name = c
        .get_property(false, manager, name, kind, 0, 256)?
        .reply()?;
    let name = String::from_utf8_lossy(&name.value).into_owned();
    let selection = format!("_NET_WM_CM_S{screen}");
    let selection = c.intern_atom(false, selection.as_bytes())?.reply()?.atom;
    let has_compositor = c.get_selection_owner(selection)?.reply()?.owner != x11rb::NONE;
    // Xfwm4 before 4.17 keeps the shadow's room as it enlarges a window, and is known by a thing that it stated.
    let is_old = name == "Xfwm4" && has(atoms._NET_SYSTEM_TRAY_OPCODE);
    Ok(is_stacking(&name)
        && has(atoms._NET_WM_MOVERESIZE)
        && has(atoms._GTK_FRAME_EXTENTS)
        && has_compositor
        && !is_old)
}

/// `GuessWindowManager` and `IsWmTiling`: one of those that lay windows over each other. An unknown one is none.
fn is_stacking(name: &str) -> bool {
    const ALL: [&str; 14] = [
        "Blackbox",
        "Compiz",
        "compiz",
        "e16",
        "Enlightenment",
        "Fluxbox",
        "KWin",
        "matchbox",
        "Metacity",
        "Mutter (Muffin)",
        "GNOME Shell",
        "Mutter",
        "Openbox",
        "Xfwm4",
    ];
    ALL.contains(&name) || name.starts_with("IceWM")
}

/// What the pointer is over.
pub enum Over {
    /// The shell, at this place of its own.
    Shell(PhysicalPosition<f64>),
    /// The rim, and whether it came there just now.
    Rim(bool),
}

/// What is around one window.
pub struct X11Frame {
    c: RustConnection,
    root: u32,
    window: u32,
    atoms: Atoms,
    /// How much larger the window is than the shell at the left, above, at the right and below, in its pixels. Nothing where it fills the screen or
    /// all of what the manager gives.
    margin: [i32; 4],
    /// The size that the manager was told these for.
    told: Option<([i32; 4], PhysicalSize<u32>)>,
    /// The size, the scale and the state that the shadow is of.
    rim: Option<([i32; 2], f64, bool)>,
    /// Each part of it by its place from the shell's corner: those around the shell, and those below its round corners.
    sides: Vec<([i32; 4], Vec<u32>)>,
    corners: Vec<([i32; 4], Vec<u32>)>,
    /// What the shell drew last.
    picture: Vec<u32>,
    held: Option<ResizeDirection>,
    is_over_rim: bool,
    /// How many buttons went down over the shell and are down.
    down: u32,
    /// The place of a menu that opens as the last button is up: until then the pointer is this program's.
    menu: Option<(f64, f64)>,
}

impl X11Frame {
    /// That of a window that is not shown yet, or none where the manager frames it.
    pub fn of(window: &Window) -> Option<X11Frame> {
        if !is_shells() {
            return None;
        }
        // winit answers this by the server, which has the window from then on for other connections too.
        window.inner_size();
        let id = match window.window_handle().ok()?.as_raw() {
            RawWindowHandle::Xlib(of) => u32::try_from(of.window).expect("X11 has ids of 29 bits"),
            RawWindowHandle::Xcb(of) => of.window.get(),
            _ => return None,
        };
        let (c, screen) = x11rb::connect(None).ok()?;
        let atoms = Atoms::new(&c).ok()?.reply().ok()?;
        let root = c.setup().roots[screen].root;
        Some(X11Frame {
            c,
            root,
            window: id,
            atoms,
            margin: [0; 4],
            told: None,
            rim: None,
            sides: Vec::new(),
            corners: Vec::new(),
            picture: Vec::new(),
            held: None,
            is_over_rim: false,
            down: 0,
            menu: None,
        })
    }

    /// How much of a window so large is the shell's.
    pub fn inner(&self, size: PhysicalSize<u32>) -> PhysicalSize<u32> {
        let [left, top, right, bottom] = self.margin;
        let less = |all: u32, sides: i32| all.saturating_sub(sides as u32).max(1);
        PhysicalSize::new(
            less(size.width, left + right),
            less(size.height, top + bottom),
        )
    }

    /// The upper left corner of the shell in the window, or how far that is before it.
    pub fn corner(&self) -> [i32; 2] {
        [self.margin[0], self.margin[1]]
    }

    /// Goes with the window's size and its state, of which the manager hears.
    pub fn fits(&mut self, size: PhysicalSize<u32>, scale: f64, is_large: bool) {
        self.margin = if is_large { [0; 4] } else { room(scale) };
        if self.told == Some((self.margin, size)) {
            return;
        }
        self.told = Some((self.margin, size));
        if let Err(why) = self.tells(size, scale) {
            eprintln!("[window] the window's shadow is not stated: {why}");
        }
    }

    fn tells(&self, size: PhysicalSize<u32>, scale: f64) -> Result<(), Refused> {
        let ([left, top, right, bottom], own) = (self.margin, self.inner(size));
        let (atoms, window) = (&self.atoms, self.window);
        let cardinal = AtomEnum::CARDINAL;
        let is_shape = self.c.extension_information(shape::X11_EXTENSION_NAME)?;
        if self.margin == [0; 4] {
            self.c.delete_property(window, atoms._GTK_FRAME_EXTENTS)?;
            if is_shape.is_some() {
                let kind = SK::INPUT;
                self.c
                    .shape_mask(SO::SET, kind, window, 0, 0, x11rb::NONE)?;
            }
        } else {
            let sides = [left, right, top, bottom].map(|side| side as u32);
            let (all, of) = (PropMode::REPLACE, atoms._GTK_FRAME_EXTENTS);
            self.c
                .change_property32(all, window, of, cardinal, &sides)?;
            let hold = (f64::from(HOLD) * scale).round() as i32;
            let area = Rectangle {
                x: (left - hold) as i16,
                y: (top - hold) as i16,
                width: (own.width as i32 + 2 * hold) as u16,
                height: (own.height as i32 + 2 * hold) as u16,
            };
            if is_shape.is_some() {
                let (kind, order) = (SK::INPUT, ClipOrdering::YX_BANDED);
                self.c
                    .shape_rectangles(SO::SET, kind, order, window, 0, 0, &[area])?;
            }
        }
        // All but the squares that the round corners are in.
        let round = radius(scale).min(own.height as i32) as u32;
        let round = if self.margin == [0; 4] { 0 } else { round };
        let (x, y, width) = (left as u32, top as u32, own.width);
        let above = [x + round, y, width.saturating_sub(2 * round), round];
        let below = [x, y + round, width, own.height - round];
        let solid: Vec<u32> = [above, below].concat();
        let (all, of) = (PropMode::REPLACE, atoms._NET_WM_OPAQUE_REGION);
        self.c
            .change_property32(all, window, of, cardinal, &solid)?;
        // winit's connection shows the window next.
        self.c.sync()?;
        Ok(())
    }

    /// The pointer is at a place of the window.
    pub fn moves(&mut self, window: &Window, at: PhysicalPosition<f64>) -> Over {
        let own = [0, 1].map(|k| [at.x, at.y][k] - f64::from(self.margin[k]));
        let scale = window.scale_factor();
        let size = self.inner(window.inner_size());
        let size = [size.width, size.height].map(|side| f64::from(side) / scale);
        let held = edge(own.map(|at| at / scale), size);
        self.held = held.filter(|_| self.down == 0 && self.margin != [0; 4]);
        let was = std::mem::replace(&mut self.is_over_rim, self.held.is_some());
        match self.held {
            Some(edge) => {
                window.set_cursor(CursorIcon::from(edge));
                Over::Rim(!was)
            }
            None => Over::Shell(PhysicalPosition::new(own[0], own[1])),
        }
    }

    /// Whether a button is the rim's, by which the manager sizes the window.
    pub fn presses(&mut self, window: &Window, state: ElementState, button: MouseButton) -> bool {
        match (state, self.held) {
            (ElementState::Pressed, Some(edge)) => {
                if button == MouseButton::Left {
                    // One that is asked and cannot does nothing.
                    let _ = window.drag_resize_window(edge);
                }
                return true;
            }
            (ElementState::Pressed, None) => self.down += 1,
            (ElementState::Released, _) if self.down == 0 => return true,
            (ElementState::Released, _) => {
                self.down -= 1;
                if self.down == 0
                    && let Some(at) = self.menu.take()
                    && let Err(why) = self.opens_menu(window, at)
                {
                    eprintln!("[window] the window has no menu: {why}");
                }
            }
        }
        false
    }

    /// The manager has the pointer from now on, and the buttons that are down.
    pub fn is_taken(&mut self) {
        self.down = 0;
    }

    /// The manager's menu of the window is to open at this place of the shell.
    pub fn has_menu(&mut self, at: (f64, f64)) {
        self.menu = Some(at);
    }

    fn opens_menu(&self, window: &Window, at: (f64, f64)) -> Result<(), Refused> {
        let from = window.inner_position()?;
        let x = from.x + self.margin[0] + at.0 as i32;
        let y = from.y + self.margin[1] + at.1 as i32;
        let (kind, own) = (self.atoms._GTK_SHOW_WINDOW_MENU, self.window);
        let what = ClientMessageEvent::new(32, own, kind, [0, x as u32, y as u32, 0, 0]);
        let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        self.c.send_event(false, self.root, mask, what)?;
        self.c.flush()?;
        Ok(())
    }

    /// Has the shell draw its part of the window's picture, and draws the rest. `has_last`: the picture is the one before. Answers what is another now.
    pub fn draws(
        &mut self,
        picture: &mut [u32],
        size: PhysicalSize<u32>,
        (scale, has_keys, has_last): (f64, bool, bool),
        paint: impl FnOnce(&mut [u32], u32, u32, bool) -> Vec<Part>,
    ) -> Vec<Part> {
        const SOLID: u32 = 0xff00_0000;
        let (own, stride) = (self.inner(size), size.width as usize);
        let whole = |size: PhysicalSize<u32>| Part {
            left: 0,
            top: 0,
            width: size.width,
            height: size.height,
        };
        if self.margin == [0; 4] {
            let parts = paint(picture, own.width, own.height, has_last);
            let drawn = if has_last { &parts[..] } else { &[whole(own)] };
            for of in drawn {
                for row in rows(of, stride) {
                    picture[row].iter_mut().for_each(|pixel| *pixel |= SOLID);
                }
            }
            return parts;
        }
        let count = own.width as usize * own.height as usize;
        let knows = self.picture.len() == count;
        self.picture.resize(count, 0);
        let mut parts = paint(&mut self.picture, own.width, own.height, knows && has_last);
        let is_rimmed = self.is_rimmed(own, (scale, has_keys));
        let has_last = has_last && is_rimmed;
        if !has_last {
            parts = vec![whole(own)];
        }
        let [left, top] = self.corner().map(|side| side as u32);
        for part in &mut parts {
            let from = rows(part, own.width as usize);
            (part.left, part.top) = (part.left + left, part.top + top);
            for (to, from) in rows(part, stride).zip(from) {
                let pixels = picture[to].iter_mut().zip(&self.picture[from]);
                pixels.for_each(|(to, from)| *to = from | SOLID);
            }
        }
        self.is_round(picture, own, stride);
        if has_last {
            return parts;
        }
        for ([left, top, width, _], pixels) in &self.sides {
            let from = (left + self.margin[0]) as usize;
            for (y, row) in pixels.chunks_exact(*width as usize).enumerate() {
                let at = ((top + self.margin[1]) as usize + y) * stride + from;
                picture[at..][..row.len()].copy_from_slice(row);
            }
        }
        vec![whole(size)]
    }

    /// Lets what is below through at the shell's upper corners.
    fn is_round(&self, picture: &mut [u32], own: PhysicalSize<u32>, stride: usize) {
        for ([left, top, width, height], below) in &self.corners {
            let shape = shape(own, *height);
            for (k, below) in below.iter().enumerate() {
                let (x, y) = (left + k as i32 % width, top + k as i32 / width);
                let [cover, _] = shape.covers([x, y]);
                let pixel = self.picture[y as usize * own.width as usize + x as usize];
                let byte = |from: u32| (((pixel >> from) & 0xff) as f32 * cover).round() as u32;
                let alpha = 255.0 * cover + (below >> 24) as f32 * (1.0 - cover);
                let at = [x + self.margin[0], y + self.margin[1]].map(|at| at as usize);
                picture[at[1] * stride + at[0]] =
                    (alpha.round() as u32) << 24 | byte(16) << 16 | byte(8) << 8 | byte(0);
            }
        }
    }

    /// Whether the shadow is the one before.
    fn is_rimmed(&mut self, own: PhysicalSize<u32>, (scale, has_keys): (f64, bool)) -> bool {
        let size = [own.width as i32, own.height as i32];
        let now = Some((size, scale, has_keys));
        if self.rim == now {
            return true;
        }
        self.rim = now;
        let ([left, top, right, bottom], [width, height]) = (self.margin, size);
        let across = left + width + right;
        let radius = radius(scale);
        let shape = shape(own, radius);
        let shadow = |part| (part, shape.shadow(part, scale as f32, has_keys));
        self.sides = [
            [-left, -top, across, top],
            [-left, 0, left, height],
            [width, 0, right, height],
            [-left, height, across, bottom],
        ]
        .map(shadow)
        .into();
        let is_wide = width >= 2 * radius && height >= radius;
        let corners = [0, width - radius].map(|left| [left, 0, radius, radius]);
        self.corners = corners
            .into_iter()
            .filter(|_| is_wide)
            .map(shadow)
            .collect();
        false
    }
}

/// How round the upper corners are, in logical pixels, as Chrome 159's under Mutter.
const RADIUS: f64 = 8.0;

fn radius(scale: f64) -> i32 {
    (RADIUS * scale).round() as i32
}

fn shape(own: PhysicalSize<u32>, radius: i32) -> Shape {
    Shape {
        size: [own.width as i32, own.height as i32],
        radius,
    }
}

/// The places of a part's rows in a picture whose rows are so long.
fn rows(of: &Part, stride: usize) -> impl Iterator<Item = std::ops::Range<usize>> + use<> {
    let (left, width) = (of.left as usize, of.width as usize);
    let (top, height) = (of.top as usize, of.height as usize);
    (top..top + height).map(move |y| {
        let from = y * stride + left;
        from..from + width
    })
}
