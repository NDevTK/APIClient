//! What is around a window that no compositor frames (Mutter has no `zxdg_decoration_manager_v1`, so each GNOME desktop): its shadow, in whose inner
//! part the pointer takes hold of the window's edges, as Chrome has both. The shell draws the rest of a frame inside of the window.
//!
//! It is four subsurfaces beside the window's own surface, which winit has and tells the compositor the bounds of. The crates are those that winit
//! has locked, as in wayland_selection.rs, and go with it.
//!
//! Residual. Not covered: round corners, for which the window's own surface has to let something through, and a window that stands beside another
//! in a half of the screen, of which winit says nothing. The next diff builds: the window's surface and its `xdg_toplevel` in this crate.
//! Absence shows as: square corners, and a shadow over the window in the other half.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::fd::AsFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use wayland_client::backend::ObjectId;
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_pointer, wl_region, wl_registry, wl_seat, wl_shm, wl_shm_pool,
    wl_subcompositor, wl_subsurface, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_cursor::CursorTheme;
use wayland_protocols::xdg::shell::client::xdg_toplevel::{ResizeEdge, XdgToplevel};
use winit::platform::wayland::WindowExtWayland;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{CursorIcon, Window};

/// How far the shadow goes at the left, above, at the right and below, in logical pixels, as `GetRestoredFrameBorderInsetsLinux` of Chrome 159
/// has it for the values below.
const ROOM: [i32; 4] = [16, 10, 16, 32];

/// How far from the window its edges are taken hold of, and how far from a corner two at once (`kResizeBorder` and `kResizeAreaCornerSize`).
const HOLD: i32 = 10;
const CORNER: f64 = 16.0;

/// The line around the window, and of each of the two shadows how far it is down, the standard deviation of its blur, and how dark it is:
/// `ShadowValue::MakeMdShadowValues` at an elevation of 16 for the window with the keys and of 2 for another, through `BlurRadiusToSigma`.
const LINE: f32 = 0.15;
const DARK: [f32; 2] = [0.24, 0.12];
const WITH_KEYS: [[f32; 2]; 2] = [[16.0, 9.74], [0.0, 5.12]];
const WITHOUT: [[f32; 2]; 2] = [[2.0, 1.65], [0.0, 1.08]];

struct Session {
    /// The compositor frames the windows.
    is_framed: bool,
    rims: Option<Rims>,
}

struct Rims {
    connection: Connection,
    queue: QueueHandle<Listener>,
    compositor: wl_compositor::WlCompositor,
    parts: wl_subcompositor::WlSubcompositor,
    shm: wl_shm::WlShm,
    dir: PathBuf,
}

static SESSION: OnceLock<Session> = OnceLock::new();

/// Whether the system frames the windows of this session.
pub fn is_framed() -> bool {
    SESSION.get().is_none_or(|of| of.is_framed)
}

pub fn follow(connection: &Connection) {
    let Ok((globals, mut queue)) = registry_queue_init::<Listener>(connection) else {
        return;
    };
    let handle = queue.handle();
    let has = |name: &str| {
        globals
            .contents()
            .with_list(|all| all.iter().any(|of| of.interface == name))
    };
    let is_framed = has("zxdg_decoration_manager_v1");
    let bind = || -> Result<(Rims, wl_seat::WlSeat), Box<dyn std::error::Error>> {
        let rims = Rims {
            connection: connection.clone(),
            queue: handle.clone(),
            compositor: globals.bind(&handle, 4..=4, ())?,
            parts: globals.bind(&handle, 1..=1, ())?,
            shm: globals.bind(&handle, 1..=1, ())?,
            dir: std::env::var_os("XDG_RUNTIME_DIR")
                .ok_or("no XDG_RUNTIME_DIR")?
                .into(),
        };
        Ok((rims, globals.bind(&handle, 3..=3, ())?))
    };
    let rims = match is_framed {
        true => None,
        false => bind()
            .map_err(|why| eprintln!("[window] the windows have no shadow: {why}"))
            .ok(),
    };
    let rims = rims.map(|(rims, seat)| {
        let mut listener = Listener {
            seat,
            pointer: None,
            sign: rims.compositor.create_surface(&handle, None),
            theme: Theme::of(connection, &rims.shm),
            over: None,
        };
        let thread = std::thread::Builder::new().name("window rims".to_owned());
        // It ends with the connection.
        let of = move || while queue.blocking_dispatch(&mut listener).is_ok() {};
        if let Err(why) = thread.spawn(of) {
            eprintln!("[window] the windows' edges have no thread: {why}");
        }
        rims
    });
    let is_first = SESSION.set(Session { is_framed, rims }).is_ok();
    debug_assert!(is_first, "a process has one event loop");
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

const SIDES: [Side; 4] = [Side::Left, Side::Top, Side::Right, Side::Bottom];

impl Side {
    /// Where its part is, from the window's upper left corner: left, top, width and height, in logical pixels.
    fn part(self, [width, height]: [i32; 2]) -> [i32; 4] {
        let [left, top, right, bottom] = ROOM;
        match self {
            Side::Left => [-left, 0, left, height],
            Side::Right => [width, 0, right, height],
            Side::Top => [-left, -top, left + width + right, top],
            Side::Bottom => [-left, height, left + width + right, bottom],
        }
    }

    /// The same of what the pointer takes hold of.
    fn hold(self, [width, height]: [i32; 2]) -> [i32; 4] {
        match self {
            Side::Left => [-HOLD, 0, HOLD, height],
            Side::Right => [width, 0, HOLD, height],
            Side::Top => [-HOLD, -HOLD, width + 2 * HOLD, HOLD],
            Side::Bottom => [-HOLD, height, width + 2 * HOLD, HOLD],
        }
    }

    /// Which edges are held at this place of its part.
    fn edge(self, at: [f64; 2], size: [i32; 2]) -> (ResizeEdge, CursorIcon) {
        let [left, top, ..] = self.part(size);
        let near = |at: f64, of: i32| [at < CORNER, at >= f64::from(of) - CORNER];
        let [is_left, is_right] = near(at[0] + f64::from(left), size[0]);
        let [is_top, is_bottom] = near(at[1] + f64::from(top), size[1]);
        match self {
            Side::Left if is_top => (ResizeEdge::TopLeft, CursorIcon::NwResize),
            Side::Left if is_bottom => (ResizeEdge::BottomLeft, CursorIcon::SwResize),
            Side::Left => (ResizeEdge::Left, CursorIcon::WResize),
            Side::Right if is_top => (ResizeEdge::TopRight, CursorIcon::NeResize),
            Side::Right if is_bottom => (ResizeEdge::BottomRight, CursorIcon::SeResize),
            Side::Right => (ResizeEdge::Right, CursorIcon::EResize),
            Side::Top if is_left => (ResizeEdge::TopLeft, CursorIcon::NwResize),
            Side::Top if is_right => (ResizeEdge::TopRight, CursorIcon::NeResize),
            Side::Top => (ResizeEdge::Top, CursorIcon::NResize),
            Side::Bottom if is_left => (ResizeEdge::BottomLeft, CursorIcon::SwResize),
            Side::Bottom if is_right => (ResizeEdge::BottomRight, CursorIcon::SeResize),
            Side::Bottom => (ResizeEdge::Bottom, CursorIcon::SResize),
        }
    }
}

/// What the surface of a part is of. That of the pointer has none.
struct Of {
    window: XdgToplevel,
    side: Side,
    size: Mutex<[i32; 2]>,
}

struct Part {
    surface: wl_surface::WlSurface,
    place: wl_subsurface::WlSubsurface,
    of: Arc<Of>,
}

/// The rim of a window, which is to be dropped before that.
pub struct Rim {
    parts: Vec<Part>,
    /// The size, scale and state that it was drawn for.
    drawn: Option<([u32; 2], u32, bool)>,
}

impl Rim {
    /// None where the compositor frames the window, or where it has no such surfaces.
    pub fn of(window: &Window) -> Option<Rim> {
        let rims = SESSION.get()?.rims.as_ref()?;
        let Ok(RawWindowHandle::Wayland(raw)) = window.window_handle().map(|of| of.as_raw()) else {
            return None;
        };
        let toplevel = window.xdg_toplevel()?;
        // SAFETY: both are winit's, of this connection and of these interfaces, and live as long as its window, which the rim does not outlive.
        let (surface, toplevel) = unsafe {
            let surface = wl_surface::WlSurface::interface();
            (
                ObjectId::from_ptr(surface, raw.surface.as_ptr().cast()).ok()?,
                ObjectId::from_ptr(XdgToplevel::interface(), toplevel.as_ptr().cast()).ok()?,
            )
        };
        let parent = wl_surface::WlSurface::from_id(&rims.connection, surface).ok()?;
        let window = XdgToplevel::from_id(&rims.connection, toplevel).ok()?;
        let part = |side| {
            let of = Arc::new(Of {
                window: window.clone(),
                side,
                size: Mutex::default(),
            });
            let surface = rims
                .compositor
                .create_surface(&rims.queue, Some(Arc::clone(&of)));
            // What is done to it shows with the next picture of the window.
            let place = rims
                .parts
                .get_subsurface(&surface, &parent, &rims.queue, ());
            Part { surface, place, of }
        };
        Some(Rim {
            parts: SIDES.map(part).into(),
            drawn: None,
        })
    }

    /// Goes around a window so large, in logical pixels, from its next picture on.
    pub fn fits(&mut self, size: [u32; 2], scale: f64, has_keys: bool) {
        let scale = scale.ceil() as u32;
        let now = Some((size, scale, has_keys));
        let rims = SESSION.get().and_then(|of| of.rims.as_ref());
        let Some(rims) = rims.filter(|_| self.drawn != now) else {
            return;
        };
        self.drawn = now;
        let size = size.map(|side| i32::try_from(side).expect("a window's side"));
        let scale = i32::try_from(scale).expect("a screen's scale");
        let kinds = if has_keys { WITH_KEYS } else { WITHOUT };
        let all: Vec<_> = SIDES
            .iter()
            .map(|side| shadow(side.part(size), size, scale, kinds))
            .collect();
        let bytes: Vec<u8> = all
            .iter()
            .flatten()
            .flat_map(|pixel| pixel.to_ne_bytes())
            .collect();
        let file = match rims.file(&bytes) {
            Ok(file) => file,
            Err(why) => return eprintln!("[window] no memory for a shadow: {why}"),
        };
        let length = i32::try_from(bytes.len()).expect("four strips of a window");
        let pool = rims.shm.create_pool(file.as_fd(), length, &rims.queue, ());
        let mut from = 0;
        for part in &self.parts {
            let [left, top, width, height] = part.of.side.part(size);
            *lock(&part.of.size) = size;
            let (across, down) = (width * scale, height * scale);
            let format = wl_shm::Format::Argb8888;
            let buffer =
                pool.create_buffer(from, across, down, across * 4, format, &rims.queue, ());
            from += across * down * 4;
            part.surface.attach(Some(&buffer), 0, 0);
            part.surface.set_buffer_scale(scale);
            part.surface.damage_buffer(0, 0, across, down);
            let hold = part.of.side.hold(size);
            let region = rims.compositor.create_region(&rims.queue, ());
            region.add(hold[0] - left, hold[1] - top, hold[2], hold[3]);
            part.surface.set_input_region(Some(&region));
            region.destroy();
            part.place.set_position(left, top);
            part.surface.commit();
        }
        pool.destroy();
    }
}

impl Drop for Rim {
    fn drop(&mut self) {
        for part in &self.parts {
            part.place.destroy();
            part.surface.destroy();
        }
    }
}

impl Rims {
    /// A file without a name that has these bytes, which the compositor maps.
    fn file(&self, bytes: &[u8]) -> std::io::Result<File> {
        /// `O_TMPFILE` of Linux, which has `O_DIRECTORY` in it.
        const UNNAMED: i32 = 0o20_000_000
            | if cfg!(target_arch = "aarch64") {
                0o40_000
            } else {
                0o200_000
            };
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(UNNAMED)
            .open(&self.dir)?;
        file.write_all(bytes)?;
        Ok(file)
    }
}

/// The pixels of a part, which is so far from the corner of a window of that size: black, by its alpha.
fn shadow(
    [left, top, width, height]: [i32; 4],
    size: [i32; 2],
    scale: i32,
    kinds: [[f32; 2]; 2],
) -> Vec<u32> {
    let step = 1.0 / scale as f32;
    // How much of a blurred side lies over each place along it.
    let covers = |from: i32, count: i32, side: i32, [down, blur]: [f32; 2]| -> Vec<f32> {
        let place = |k: i32| from as f32 + (k as f32 + 0.5) * step - down;
        let cover = |k| blurred(place(k) / blur) - blurred((place(k) - side as f32) / blur);
        (0..count * scale).map(cover).collect()
    };
    let kinds = kinds.map(|[down, blur]| {
        (
            covers(left, width, size[0], [0.0, blur]),
            covers(top, height, size[1], [down, blur]),
        )
    });
    let is_line = |from: i32, k: i32, side: i32| {
        let at = from * scale + k;
        (-1..=side * scale).contains(&at)
    };
    let mut pixels = Vec::with_capacity((width * scale * height * scale) as usize);
    for y in 0..height * scale {
        for x in 0..width * scale {
            let is_line = is_line(left, x, size[0]) && is_line(top, y, size[1]);
            let mut lets = if is_line { 1.0 - LINE } else { 1.0 };
            for ((across, down), dark) in kinds.iter().zip(DARK) {
                lets *= 1.0 - dark * across[x as usize] * down[y as usize];
            }
            pixels.push((((1.0 - lets) * 255.0).round() as u32) << 24);
        }
    }
    pixels
}

/// How much of an edge at 0 that is blurred by a standard deviation of 1 is before this place. Three box blurs stand for the Gaussian, as in Skia:
/// a box twice as wide as the deviation each.
fn blurred(at: f32) -> f32 {
    let from = at / 2.0 + 1.5;
    let cube = |of: f32| of * of * of;
    match from {
        ..0.0 => 0.0,
        ..1.0 => cube(from) / 6.0,
        ..2.0 => {
            let more = from - 1.0;
            1.0 / 6.0 + more / 2.0 + more * more / 2.0 - cube(more) / 3.0
        }
        ..3.0 => 1.0 - cube(3.0 - from) / 6.0,
        _ => 1.0,
    }
}

fn lock<T>(of: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The pointers of the person's theme.
struct Theme(Option<CursorTheme>);

impl Theme {
    fn of(connection: &Connection, shm: &wl_shm::WlShm) -> Theme {
        /// The size where XCURSOR_SIZE names none.
        const SIZE: u32 = 24;
        Theme(CursorTheme::load(connection, shm.clone(), SIZE).ok())
    }
}

struct Listener {
    seat: wl_seat::WlSeat,
    pointer: Option<wl_pointer::WlPointer>,
    /// What the pointer looks like.
    sign: wl_surface::WlSurface,
    theme: Theme,
    /// The part that the pointer is over, the serial with which it came there, and the edge that it is at.
    over: Option<(Arc<Of>, u32, Option<ResizeEdge>)>,
}

impl Listener {
    fn is_at(&mut self, pointer: &wl_pointer::WlPointer, at: [f64; 2]) {
        let Some((of, serial, was)) = &mut self.over else {
            return;
        };
        let (edge, looks) = of.side.edge(at, *lock(&of.size));
        if was.replace(edge) == Some(edge) {
            return;
        }
        let Some(theme) = &mut self.theme.0 else {
            return;
        };
        let names = std::iter::once(&looks.name())
            .chain(looks.alt_names())
            .copied()
            .collect::<Vec<_>>();
        let name = names
            .into_iter()
            .find(|name| theme.get_cursor(name).is_some());
        let Some(cursor) = name.and_then(|name| theme.get_cursor(name)) else {
            return;
        };
        let image = &cursor[0];
        let ((x, y), (width, height)) = (image.hotspot(), image.dimensions());
        self.sign.attach(Some(image), 0, 0);
        self.sign.damage_buffer(0, 0, width as i32, height as i32);
        self.sign.commit();
        pointer.set_cursor(*serial, Some(&self.sign), x as i32, y as i32);
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Listener {
    fn event(
        own: &mut Listener,
        pointer: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        (): &(),
        connection: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        /// `BTN_LEFT` of Linux's input-event-codes.h.
        const PRIMARY: u32 = 0x110;
        match event {
            // Another surface than one of these is winit's.
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                own.over = surface
                    .data::<Option<Arc<Of>>>()
                    .and_then(|of| Some((of.clone()?, serial, None)));
                own.is_at(pointer, [surface_x, surface_y]);
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => own.is_at(pointer, [surface_x, surface_y]),
            wl_pointer::Event::Leave { .. } => own.over = None,
            wl_pointer::Event::Button {
                serial,
                button: PRIMARY,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } => {
                if let Some((of, _, Some(edge))) = &own.over {
                    of.window.resize(&own.seat, serial, *edge);
                }
            }
            _ => return,
        }
        // The connection's end ends the thread.
        let _ = connection.flush();
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Listener {
    fn event(
        own: &mut Listener,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        queue: &QueueHandle<Listener>,
    ) {
        let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(has),
        } = event
        else {
            return;
        };
        match has.contains(wl_seat::Capability::Pointer) {
            true if own.pointer.is_none() => own.pointer = Some(seat.get_pointer(queue, ())),
            false => own.pointer.take().iter().for_each(|of| of.release()),
            true => {}
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Listener {
    fn event(
        _: &mut Listener,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for Listener {
    fn event(
        _: &mut Listener,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
        if let wl_buffer::Event::Release = event {
            buffer.destroy();
        }
    }
}

impl Dispatch<wl_surface::WlSurface, Option<Arc<Of>>> for Listener {
    /// On which screens it is.
    fn event(
        _: &mut Listener,
        _: &wl_surface::WlSurface,
        _: wl_surface::Event,
        _: &Option<Arc<Of>>,
        _: &Connection,
        _: &QueueHandle<Listener>,
    ) {
    }
}

delegate_noop!(Listener: wl_compositor::WlCompositor);
delegate_noop!(Listener: wl_subcompositor::WlSubcompositor);
delegate_noop!(Listener: wl_subsurface::WlSubsurface);
delegate_noop!(Listener: wl_region::WlRegion);
delegate_noop!(Listener: wl_shm_pool::WlShmPool);
delegate_noop!(Listener: ignore wl_shm::WlShm);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edge_is_held_beside_the_window_and_two_near_a_corner() {
        let edge = |side: Side, at| side.edge(at, [300, 200]).0;
        assert_eq!(edge(Side::Left, [8.0, 100.0]), ResizeEdge::Left);
        assert_eq!(edge(Side::Left, [8.0, 15.0]), ResizeEdge::TopLeft);
        assert_eq!(edge(Side::Left, [8.0, 184.0]), ResizeEdge::BottomLeft);
        // The parts above and below begin at the left end of the shadow.
        assert_eq!(edge(Side::Top, [31.0, 5.0]), ResizeEdge::TopLeft);
        assert_eq!(edge(Side::Top, [32.0, 5.0]), ResizeEdge::Top);
        assert_eq!(edge(Side::Bottom, [300.0, 5.0]), ResizeEdge::BottomRight);
        assert_eq!(edge(Side::Right, [5.0, 199.0]), ResizeEdge::BottomRight);
    }

    #[test]
    fn a_shadow_has_a_line_and_ends() {
        let size = [300, 200];
        let of = |side: Side| shadow(side.part(size), size, 1, WITH_KEYS);
        let left = of(Side::Left);
        assert_eq!(left.len(), 16 * 200);
        let row: Vec<u32> = left[100 * 16..][..16].iter().map(|of| of >> 24).collect();
        assert!(row.is_sorted(), "{row:?}");
        assert!(row[15] > row[14] + 20, "the line: {row:?}");
        // Below it is darker than above.
        let (above, below) = (of(Side::Top), of(Side::Bottom));
        assert!(above[9 * 332 + 166] < below[166]);
        assert_eq!(blurred(0.0), 0.5);
        assert_eq!([blurred(-3.0), blurred(3.0)], [0.0, 1.0]);
    }
}
