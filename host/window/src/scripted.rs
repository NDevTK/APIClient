//! Windows with no screen, for a test: `run` at the `Shell` boundary by what a person does, by a script that only who starts the process names. A line is an act:
//!   window <number> | resize <width> <height>   what follows is for the one opened as that, from 1, once it is there | its inner area, in pixels
//!   fills <width> <height> <ms> | wait <ms>   one that gets the whole screen is so large, and takes so long to and from that | nothing
//!   move <x> <y> | carries [<form> <data>]... | fall   the pointer, in window pixels, be it outside with a button held | has these from outside, or none | lets go
//!   outside [nothing | copy | link | move]   what the page has dragged is over another program that would do this, or over none any more
//!   press | release [secondary | auxiliary]   a button of the pointer, the primary one where none is named
//!   wheel <dx> <dy>                      turned by that many CSS pixels, rightwards and down
//!   key <key> <code> <keyCode> [text]    pressed and released, in UI Events' terms, `\r` for the text of Enter and `\s` for a space
//!   down | up <key> <code> <keyCode> [text]   one half of that; a Shift, Control, Alt or Meta that is down is so for each later act
//!   composes <text> | writes <text> | composed   an input method has that under way | writes it | leaves what it has as it stands
//!   look <x> <y> <width> <height> | changed   from now on, state each change of the picture there | until one came: `@CAME <ms>` from the `look` on
//!   picture <file>                       the window as it is now, kept as a binary PPM
//!   clipboard | copied <text> | unframed   from now on, the system's in place of its own | another program puts this there | no frame is the system's
//!   dark | light                         the system is so from now on, which it is not before
//!   permits <origin> <name> granted | denied | prompt | away   what they allow that site from now on | the screen locks, or the machine sleeps
//!   drawn | says <word> | close   until the page is there as it is now, with images and frames | `@SAYS <word>` on stderr, behind all above | its close button

use std::collections::{BTreeMap, VecDeque};
use std::io::BufRead;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use crate::clipboard::{self, Markup};
use crate::{
    Button, Buttons, Carried, Composes, Cursor, CursorIcon, Display, Frame, Frames, Input, Key,
    Modifiers, Number, Rect, Shell, Told, Wake, Windows, effect,
};

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Window(Number),
    Wait(Duration),
    Drawn,
    Resize(f64, f64),
    Fills(Filled),
    Input(Input),
    Look(Look),
    Changed,
    Picture(String),
    Clipboard,
    Unframed,
    Copied(String),
    Says(String),
    Permits([String; 3]),
    Dark(bool),
    Close,
}

/// How large a window becomes that gets the whole screen, or as large as it is, and how long it takes to and from that.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Filled(Option<(f64, f64)>, Duration);

/// The part of the window whose changes are stated: x, y, width and height, and the pixels it last had.
#[derive(Clone, Debug, Default, PartialEq)]
struct Look([usize; 4], Vec<u32>);

/// The window's pixels, which stay from one paint to the next as they do in a window that a system shows.
#[derive(Default)]
struct Pixels {
    size: (u32, u32),
    all: Vec<u32>,
}

impl Pixels {
    fn painted<S: Shell>(&mut self, shell: &mut S, (width, height): (f64, f64)) -> &[u32] {
        let size = (width as u32, height as u32);
        let has_last = self.size == size;
        if !has_last {
            self.size = size;
            self.all = vec![0; size.0 as usize * size.1 as usize];
        }
        shell.paint(&mut self.all, size.0, size.1, has_last);
        &self.all
    }
}

fn composes(what: Composes) -> Act {
    Act::Input(Input::Key(Key {
        pressed: true,
        composes: Some(what),
        ..Key::default()
    }))
}

/// The acts of `script`, or the line that is none.
fn parse(script: &str) -> Result<Vec<Act>, String> {
    let mut acts = Vec::new();
    for line in script.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split_whitespace().collect();
        let n = |k: usize| f[k].parse::<u32>().map_err(|_| line.to_owned());
        let d = |k: usize| f[k].parse::<i32>().map_err(|_| line.to_owned());
        let button = |pressed| {
            let button = match f.get(1).copied() {
                None => Button::Primary,
                Some("secondary") => Button::Secondary,
                Some("auxiliary") => Button::Auxiliary,
                Some(_) => return Err(line.to_owned()),
            };
            Ok(Act::Input(Input::PointerButton {
                button,
                pressed,
                modifiers: Modifiers::default(),
            }))
        };
        match (f[0], f.len()) {
            ("window", 2) if n(1)? > 0 => acts.push(Act::Window(Number(n(1)?))),
            ("wait", 2) => acts.push(Act::Wait(Duration::from_millis(n(1)?.into()))),
            ("resize", 3) if n(1)? > 0 && n(2)? > 0 => {
                acts.push(Act::Resize(n(1)?.into(), n(2)?.into()));
            }
            ("fills", 4) if n(1)? > 0 && n(2)? > 0 => {
                let size = (n(1)?.into(), n(2)?.into());
                acts.push(Act::Fills(Filled(
                    Some(size),
                    Duration::from_millis(n(3)?.into()),
                )));
            }
            ("move", 3) => acts.push(Act::Input(Input::PointerMoved {
                x: d(1)?.into(),
                y: d(2)?.into(),
                modifiers: Modifiers::default(),
            })),
            ("dark" | "light", 1) => acts.push(Act::Dark(f[0] == "dark")),
            ("drawn", 1) => acts.push(Act::Drawn),
            ("press", 1 | 2) => acts.push(button(true)?),
            ("leave", 1) => acts.push(Act::Input(Input::Left)),
            ("carries", count) if count % 2 == 1 => {
                let mut carried = Carried {
                    allowed: effect::EVERY,
                    ..Carried::default()
                };
                for pair in f[1..].as_chunks::<2>().0 {
                    let text = pair[1].replace("\\s", " ");
                    match pair[0] {
                        "file" => carried.files.push(text.into()),
                        "text" => carried.contents.text = Some(text),
                        "html" => carried.contents.html = Some(Markup { text, part: None }),
                        "link" => carried.address = Some(text),
                        _ => return Err(line.to_owned()),
                    }
                }
                let carried = (count > 1).then(|| Box::new(carried));
                acts.push(Act::Input(Input::Carries(carried)));
            }
            ("away", 1) => acts.push(Act::Input(Input::Away)),
            ("fall", 1) => acts.push(Act::Input(Input::Falls)),
            ("outside", 1 | 2) => {
                let does = match f.get(1).copied() {
                    None => None,
                    Some("nothing") => Some(0),
                    Some("copy") => Some(effect::COPY),
                    Some("link") => Some(effect::LINK),
                    Some("move") => Some(effect::MOVE),
                    Some(_) => return Err(line.to_owned()),
                };
                acts.push(Act::Input(Input::Outside(does)));
            }
            ("wheel", 3) => {
                acts.push(Act::Input(Input::Wheel {
                    delta: (d(1)?.into(), d(2)?.into()),
                    modifiers: Modifiers::default(),
                }));
            }
            ("release", 1 | 2) => acts.push(button(false)?),
            (kind @ ("key" | "down" | "up"), 4 | 5) => {
                let text = |of: &str| of.replace("\\r", "\r").replace("\\s", " ");
                let key = |pressed: bool| Key {
                    pressed,
                    key: text(f[1]),
                    code: f[2].to_owned(),
                    location: 0,
                    repeat: false,
                    modifiers: Modifiers::default(),
                    key_code: 0,
                    text: text(f.get(4).filter(|_| pressed).unwrap_or(&"")),
                    composes: None,
                };
                let halves: &[bool] = match kind {
                    "key" => &[true, false],
                    "down" => &[true],
                    _ => &[false],
                };
                for &pressed in halves {
                    acts.push(Act::Input(Input::Key(Key {
                        key_code: n(3)?,
                        ..key(pressed)
                    })));
                }
            }
            ("composes" | "writes", 2) => acts.push(composes(match f[0] {
                "writes" => Composes::Writes(f[1].to_owned()),
                _ => Composes::Text {
                    selected: [f[1].encode_utf16().count() as u32; 2],
                    text: f[1].to_owned(),
                    now: [0; 2],
                },
            })),
            ("composed", 1) => acts.push(composes(Composes::Ends)),
            ("look", 5) => {
                let mut at = [0; 4];
                for (k, v) in at.iter_mut().enumerate() {
                    *v = n(k + 1)? as usize;
                }
                acts.push(Act::Look(Look(at, Vec::new())));
            }
            ("changed", 1) => acts.push(Act::Changed),
            ("picture", 2) => acts.push(Act::Picture(f[1].to_owned())),
            ("copied", 2) => acts.push(Act::Copied(f[1].to_owned())),
            ("says", 2) => acts.push(Act::Says(f[1].to_owned())),
            ("permits", 4) if matches!(f[3], "granted" | "denied" | "prompt") => {
                acts.push(Act::Permits([1, 2, 3].map(|k| f[k].to_owned())));
            }
            ("clipboard", 1) => acts.push(Act::Clipboard),
            ("unframed", 1) => acts.push(Act::Unframed),
            ("close", 1) => acts.push(Act::Close),
            _ => return Err(line.to_owned()),
        }
    }
    Ok(acts)
}

/// The input with the modifier keys that are down, which a modifier key's own press or release changes first.
fn modified(mut input: Input, down: &mut Modifiers) -> Input {
    if let Input::Key(key) = &input {
        match &key.key[..] {
            "Shift" => down.shift = key.pressed,
            "Control" => down.control = key.pressed,
            "Alt" => down.alt = key.pressed,
            "Meta" => down.meta = key.pressed,
            _ => {}
        }
    }
    match &mut input {
        Input::PointerMoved { modifiers, .. }
        | Input::PointerLeft { modifiers }
        | Input::PointerButton { modifiers, .. } => *modifiers = *down,
        Input::Wheel { delta, modifiers } => {
            (*delta, *modifiers) = (crate::way_of(*delta, *down), *down);
        }
        Input::Came
        | Input::Left
        | Input::Carries(_)
        | Input::Outside(_)
        | Input::Falls
        | Input::Away => {}
        Input::Key(key) => key.modifiers = *down,
    }
    input
}

/// How large the first window is where nothing says another size, before any `resize`.
const OPENED: [u32; 2] = [1400, 900];

/// How long the last acts of a script may still take whose writer is gone, and after what time a window that stands is asked to close once more.
const LEFT: Duration = Duration::from_secs(30);
const AGAIN: Duration = Duration::from_secs(1);

/// What the loop is handed: the acts of the script's next line, a line that is no act, or a wake of another thread.
enum Hears<S> {
    Acts(Vec<Act>),
    NoAct(String),
    /// The script has ended, and nobody who wrote it is there.
    Ends,
    Wake(Wake<S>),
}

struct Open<S> {
    shell: S,
    number: Number,
    /// Its place on the screen, and its size, all of which is its inside.
    bounds: Rect,
    frame: Frame,
    is_dark: bool,
    pixels: Pixels,
    look: Look,
    /// When the script began to look there, and how long it took from then to the first change.
    looks: Instant,
    came: Option<Duration>,
    pointer: Cursor,
    /// The askings for the whole screen, or to give it back, that the window is still to follow, each with its moment.
    fills: VecDeque<(Instant, bool)>,
    /// How large it was before it had the whole screen.
    before: Option<(f64, f64)>,
}

impl<S: Shell> Open<S> {
    /// Tells who wrote the script on stderr, behind `[window]` for the first and `[window <number>]` for another: that it is there with its place
    /// and size (`@OPENED <x> <y> <width> <height>`, not of the first), where it is moved to (`@STANDS` and the same), that it is brought to the
    /// front (`@RAISED`) and that it is gone (`@CLOSED`); each cursor that the pointer takes (`@CURSOR`); what its shell has the
    /// system do that has no frame for it (`@FRAMES <what>`); and each painting that changed the pixels looked at (`@CHANGED <how many> of <how many>`).
    fn says(&self, what: &str) {
        match self.number.0 {
            1 => eprintln!("[window] {what}"),
            number => eprintln!("[window {number}] {what}"),
        }
    }

    fn says_bounds(&self, what: &str) {
        let Rect {
            x,
            y,
            width,
            height,
        } = self.bounds;
        self.says(&format!("{what} {x} {y} {width} {height}"));
    }

    /// Follows such askings, as far as their moment came.
    fn follows(&mut self, filled: Option<(f64, f64)>, screen: (f64, f64)) {
        while let Some((_, is_full)) = self.fills.pop_front_if(|(at, _)| *at <= Instant::now()) {
            let own = self.size();
            let size = match is_full {
                true => filled.inspect(|_| _ = self.before.get_or_insert(own)),
                false => self.before.take(),
            };
            if let Some(size) = size.filter(|size| *size != own) {
                (self.bounds.width, self.bounds.height) = size;
                self.shell.resized(self.display(screen));
            }
            self.shell.followed();
            self.paints();
        }
    }

    /// Its display, at one device pixel per CSS pixel. The first has all of the screen.
    fn display(&self, screen: (f64, f64)) -> Display {
        let monitor = Rect {
            x: 0.0,
            y: 0.0,
            width: screen.0,
            height: screen.1,
        };
        Display {
            inner: self.bounds,
            outer: self.bounds,
            monitor,
            work_area: monitor,
            scale_factor: 1.0,
            depth: 24,
            frame: self.frame,
            is_dark: self.is_dark,
        }
    }

    fn size(&self) -> (f64, f64) {
        (self.bounds.width, self.bounds.height)
    }

    fn dresses(&mut self) {
        let now = self.shell.cursor();
        if now != self.pointer {
            self.says(&format!("@CURSOR {}", described(&now)));
            self.pointer = now;
        }
    }

    /// The shell paints, its pixels shown to nobody, and what changed where the script looks is stated.
    fn paints(&mut self) {
        let size = self.size();
        let (w, h) = (size.0 as usize, size.1 as usize);
        let all = self.pixels.painted(&mut self.shell, size);
        let Look([x, y, over, down], held) = &mut self.look;
        let rows = (*y..(*y + *down).min(h)).map(|row| row * w);
        let seen: Vec<u32> = rows
            .flat_map(|row| {
                all[row + (*x).min(w)..row + (*x + *over).min(w)]
                    .iter()
                    .copied()
            })
            .collect();
        let changed = match held.len() == seen.len() {
            true => held.iter().zip(&seen).filter(|(a, b)| a != b).count(),
            false => 0,
        };
        let count = seen.len();
        *held = seen;
        if changed > 0 {
            self.came.get_or_insert(self.looks.elapsed());
            self.says(&format!("@CHANGED {changed} of {count}"));
        }
    }
}

/// The windows that the script has, and which of them its acts are for.
struct Screen<S> {
    windows: BTreeMap<Number, Open<S>>,
    front: Number,
    /// How large the first window is, or was.
    size: (f64, f64),
    filled: Filled,
    /// The last that was opened.
    last: Number,
    /// The modifier keys that are down.
    down: Modifiers,
    is_dark: bool,
}

impl<S: Shell> Screen<S> {
    /// A wake. Whether the last window closed by it.
    fn wakes(&mut self, wake: Wake<S>) -> bool {
        let (number, told) = match wake {
            Wake::Opens(number, spec, shell) => {
                self.last = self.last.max(number);
                let size = spec.size.map(|size| size.map(f64::from));
                if number.0 == 1 {
                    self.size = size.map_or(self.size, <(f64, f64)>::from);
                }
                let (x, y) = spec.at.unwrap_or_default();
                let (width, height) = size.map_or(self.size, <(f64, f64)>::from);
                let bounds = Rect {
                    x,
                    y,
                    width,
                    height,
                };
                let mut open = Open {
                    shell,
                    number,
                    bounds,
                    frame: Frame::default(),
                    is_dark: self.is_dark,
                    pixels: Pixels::default(),
                    look: Look::default(),
                    looks: Instant::now(),
                    came: None,
                    pointer: Cursor::Named(CursorIcon::Default),
                    fills: VecDeque::new(),
                    before: None,
                };
                if number.0 != 1 {
                    open.says_bounds("@OPENED");
                }
                open.shell.opened(open.display(self.size));
                open.shell.woken();
                open.paints();
                self.windows.insert(number, open);
                return false;
            }
            Wake::Tells(number, told) => (number, told),
            #[cfg(not(target_os = "macos"))]
            Wake::Over(_) => unreachable!("no session has these windows"),
            #[cfg(target_os = "linux")]
            Wake::Turned => unreachable!("its system is dark by the script"),
        };
        let Some(open) = self.windows.get_mut(&number) else {
            return false;
        };
        match told {
            Told::Shell => {
                if open.shell.woken() {
                    open.paints();
                }
                open.dresses();
            }
            Told::Raise => open.says("@RAISED"),
            // It has no frame.
            Told::Named(_) => {}
            Told::Drags(of) => {
                let of = of.map(|of| {
                    let html = of.contents.html.map(|html| html.text);
                    [
                        of.address,
                        of.contents.text,
                        html,
                        Some(of.allowed.to_string()),
                    ]
                });
                open.says(&format!("@DRAGS {of:?}"));
            }
            Told::FillsScreen(is_full) => {
                open.fills
                    .push_back((Instant::now() + self.filled.1, is_full));
            }
            Told::Stands(bounds) => {
                open.bounds = bounds;
                open.says_bounds("@STANDS");
                open.shell.resized(open.display(self.size));
                open.paints();
            }
            Told::Frames(does) => {
                open.says(&match does {
                    Frames::Moves => "@FRAMES moves".to_owned(),
                    Frames::Minimises => "@FRAMES minimises".to_owned(),
                    Frames::Enlarges => "@FRAMES enlarges".to_owned(),
                    Frames::Menu(x, y) => format!("@FRAMES menu {x} {y}"),
                });
                if let (Frames::Enlarges, Frame::Shell { is_large, .. }) = (does, &mut open.frame) {
                    *is_large = !*is_large;
                    open.shell.resized(open.display(self.size));
                    open.paints();
                }
            }
            Told::Close => {
                if number.0 != 1 {
                    open.says("@CLOSED");
                }
                self.windows.remove(&number);
                return self.windows.is_empty();
            }
        }
        false
    }

    /// An act, but for what the loop itself does.
    fn does(&mut self, act: Act) {
        if let Act::Window(number) = act {
            if number != self.front {
                let was = std::mem::replace(&mut self.front, number);
                self.has_keys(was, Input::Left);
                self.has_keys(number, Input::Came);
            }
            return;
        }
        if let Act::Dark(is_dark) = act {
            self.is_dark = is_dark;
            let screen = self.size;
            for open in self.windows.values_mut() {
                open.is_dark = is_dark;
                open.shell.resized(open.display(screen));
                open.paints();
            }
            return;
        }
        let act = match act {
            Act::Input(input) => Act::Input(modified(input, &mut self.down)),
            act => act,
        };
        let Some(open) = self.windows.get_mut(&self.front) else {
            return;
        };
        let repaint = match act {
            Act::Window(_)
            | Act::Dark(_)
            | Act::Wait(_)
            | Act::Fills(_)
            | Act::Clipboard
            | Act::Copied(_)
            | Act::Says(_) => {
                unreachable!("they are for no window")
            }
            Act::Changed => {
                let came = open.came.expect("it waited for that");
                open.says(&format!("@CAME {}", came.as_millis()));
                false
            }
            Act::Drawn => false,
            Act::Unframed => {
                open.frame = Frame::Shell {
                    is_large: false,
                    buttons: Buttons::Own,
                };
                open.shell.resized(open.display(self.size));
                true
            }
            Act::Resize(width, height) => {
                (open.bounds.width, open.bounds.height) = (width, height);
                if self.front.0 == 1 {
                    self.size = (width, height);
                }
                open.shell.resized(open.display(self.size));
                true
            }
            Act::Input(input) => open.shell.input(input),
            Act::Look(at) => {
                (open.look, open.looks, open.came) = (at, Instant::now(), None);
                true
            }
            Act::Picture(file) => {
                let size = open.size();
                keep(open.pixels.painted(&mut open.shell, size), size, &file);
                false
            }
            Act::Permits([origin, name, state]) => {
                open.shell.permits([&origin, &name, &state]);
                false
            }
            Act::Close => {
                open.shell.closed();
                false
            }
        };
        if repaint {
            open.paints();
        }
        open.dresses();
    }

    /// Whether the window has all that `drawn` waits for, or is gone. One that is not there yet has not.
    fn is_whole(&mut self) -> bool {
        match self.windows.get_mut(&self.front) {
            Some(open) => open.shell.is_whole(),
            None => self.front <= self.last,
        }
    }

    /// Whether what the script looks at has changed since, or the window is gone.
    fn has_changed(&self) -> bool {
        match self.windows.get(&self.front) {
            Some(open) => open.came.is_some(),
            None => self.front <= self.last,
        }
    }

    /// Has each follow what it was asked for by now, and says when the next is to.
    fn follows(&mut self) -> Option<Instant> {
        let (size, filled) = (self.size, self.filled.0);
        let all = self.windows.values_mut();
        all.filter_map(|open| {
            open.follows(filled, size);
            open.fills.front().map(|of| of.0)
        })
        .min()
    }

    /// The close button of each.
    fn closes(&mut self) {
        self.windows
            .values_mut()
            .for_each(|open| open.shell.closed());
    }

    fn has_keys(&mut self, number: Number, input: Input) {
        if let Some(open) = self.windows.get_mut(&number)
            && open.shell.input(input)
        {
            open.paints();
        }
    }
}

/// What becomes of the windows behind the last line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Behind {
    /// They stand until the host closes them.
    Stand,
    /// Nobody is there any more who writes: each is asked to close, and then again.
    Close,
}

/// `run` with `script` in a platform's place, the clipboard one of its own. The windows are on a screen as large as the first, which has all of it.
/// What is for one that has closed is passed over.
///
/// Each line's acts are made as the line arrives, so a writer that watches what
/// its last act led to makes the next one then.
pub fn run_scripted<S: Shell + Send + 'static>(
    (script, behind): (impl BufRead + Send + 'static, Behind),
    begin: impl FnOnce(Windows<S>),
) {
    clipboard::is_apart(true);
    let (tx, told) = channel();
    let wakes = tx.clone();
    begin(Windows::new(move |wake| {
        wakes.send(Hears::Wake(wake)).is_ok()
    }));
    std::thread::spawn(move || {
        for line in script.lines() {
            let line = line.expect("the window's script is unreadable");
            // The loop ends with the windows, which the script may outlast.
            let _ = tx.send(match parse(&line) {
                Ok(acts) => Hears::Acts(acts),
                Err(line) => Hears::NoAct(line),
            });
        }
        if behind == Behind::Close {
            let _ = tx.send(Hears::Ends);
        }
    });
    let mut screen = Screen {
        windows: BTreeMap::new(),
        front: Number(1),
        size: OPENED.map(f64::from).into(),
        filled: Filled::default(),
        last: Number(0),
        down: Modifiers::default(),
        is_dark: false,
    };
    let mut acts = VecDeque::new();
    let mut until: Option<Instant> = None;
    let mut closes: Option<Instant> = None;
    loop {
        if until.is_some_and(|t| Instant::now() >= t) {
            until = None;
        }
        if acts.is_empty() && until.is_none() {
            closes = closes.map(|_| Instant::now());
        }
        if closes.is_some_and(|t| Instant::now() >= t) {
            acts.clear();
            screen.closes();
            closes = Some(Instant::now() + AGAIN);
            // What that led to is heard first.
            until = closes;
        }
        let is_there = match acts.front() {
            Some(Act::Window(number)) => *number <= screen.last,
            Some(Act::Drawn) => screen.is_whole(),
            Some(Act::Changed) => screen.has_changed(),
            _ => screen.front <= screen.last,
        };
        if until.is_none()
            && is_there
            && let Some(act) = acts.pop_front()
        {
            match act {
                Act::Fills(filled) => screen.filled = filled,
                Act::Wait(d) => until = Some(Instant::now() + d),
                Act::Clipboard => clipboard::is_apart(false),
                Act::Says(word) => eprintln!("[window] @SAYS {word}"),
                Act::Copied(text) => {
                    let contents = clipboard::Contents::of_text(text);
                    clipboard::write(clipboard::Selection::Clipboard, contents)
                        .expect("it is short");
                }
                act => screen.does(act),
            }
            continue;
        }
        let next = until.into_iter().chain(closes).chain(screen.follows());
        let next = match next.min() {
            None => told.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(t) => told.recv_timeout(t.saturating_duration_since(Instant::now())),
        };
        match next {
            Ok(Hears::Acts(more)) => acts.extend(more),
            Ok(Hears::Ends) => closes = Some(Instant::now() + LEFT),
            Ok(Hears::NoAct(line)) => {
                panic!("the window's script holds a line that is no act: {line:?}")
            }
            Ok(Hears::Wake(wake)) => {
                if screen.wakes(wake) {
                    return;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn described(cursor: &Cursor) -> String {
    match cursor {
        Cursor::Named(icon) => icon.name().to_owned(),
        Cursor::Hidden => "hidden".to_owned(),
        Cursor::Image(i) => format!("image {}x{} at {},{}", i.width, i.height, i.hot.0, i.hot.1),
    }
}

/// A picture as a file of the PPM format that is not text.
fn keep(pixels: &[u32], (width, height): (f64, f64), file: &str) {
    let mut bytes = format!("P6 {width} {height} 255\n").into_bytes();
    bytes.extend(
        pixels
            .iter()
            .flat_map(|p| [p >> 16, p >> 8, *p].map(|c| c as u8)),
    );
    std::fs::write(file, bytes).unwrap_or_else(|e| panic!("the picture {file} is not kept: {e}"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Part, Spec, Waker};
    use std::sync::mpsc::Sender;

    #[derive(Default)]
    struct Seen(Vec<String>, Option<Waker>);

    impl Shell for Seen {
        fn input(&mut self, input: Input) -> bool {
            self.0.push(match input {
                Input::Key(k) if k.modifiers.shift => format!("shift {:?} {}", k.text, k.pressed),
                Input::Key(k) => format!("key {} {} {}", k.key, k.key_code, k.pressed),
                Input::PointerMoved { x, y, .. } => format!("move {x} {y}"),
                Input::PointerButton {
                    button, pressed, ..
                } => format!("{button:?} {pressed}"),
                Input::Wheel { delta, .. } => format!("wheel {} {}", delta.0, delta.1),
                _ => "another".to_owned(),
            });
            false
        }
        fn woken(&mut self) -> bool {
            false
        }
        fn opened(&mut self, d: Display) {
            self.0.push(format!("opened {}", d.inner.width));
        }
        fn resized(&mut self, d: Display) {
            self.0
                .push(format!("resized {}x{}", d.inner.width, d.inner.height));
        }
        fn paint(&mut self, target: &mut [u32], width: u32, height: u32, _: bool) -> Vec<Part> {
            assert_eq!(target.len(), (width * height) as usize);
            Vec::new()
        }
        fn cursor(&self) -> Cursor {
            Cursor::Named(crate::CursorIcon::Default)
        }
        fn is_whole(&mut self) -> bool {
            self.0.len() > 1
        }
        fn closed(&mut self) {
            self.0.push("closed".to_owned());
            assert_eq!(
                self.0,
                [
                    "opened 1400",
                    "key F12 123 true",
                    "key F12 123 false",
                    "resized 800x600",
                    "move 5 6",
                    "Primary true",
                    "Primary false",
                    "Secondary true",
                    "wheel 0 -120",
                    "shift \"\" true",
                    "shift \" \" true",
                    "shift \"\" false",
                    "key Shift 16 false",
                    "closed"
                ]
            );
            self.1.take().expect("the loop's waker").close();
        }
    }

    #[test]
    fn a_scripts_acts_reach_the_shell_in_order() {
        let script = "# the panel\nkey F12 F12 123\ndrawn\n\nresize 800 600\nmove 5 6\npress\nrelease\npress secondary\nwheel 0 -120\ndown Shift ShiftLeft 16\nkey \\s Space 32 \\s\nup Shift ShiftLeft 16\nwait 1\nclose\n";
        // It returns, so the shell's close reached it: the script's last act was seen.
        run_scripted((script.as_bytes(), Behind::Stand), |windows| {
            windows.open(spec(None, None), |w| Seen(Vec::new(), Some(w)));
        });
    }

    /// One whose writer is gone ends all the same, be it that an act waits for a window which nobody opens.
    #[test]
    fn a_script_without_a_writer_closes_its_windows() {
        for script in ["move 7 0\n", "", "wait 100\n"] {
            let ((to, said), begun) = (channel(), Instant::now());
            run_scripted((script.as_bytes(), Behind::Close), |windows| {
                let all = windows.clone();
                windows.open(spec(None, None), |own| Says {
                    name: "a",
                    to,
                    own,
                    windows: all,
                });
            });
            assert!(said.iter().count() > 0);
            assert!(begun.elapsed() < LEFT, "nothing is left to wait for");
        }
    }

    fn spec(at: Option<(f64, f64)>, size: Option<[u32; 2]>) -> Spec {
        Spec {
            title: String::new(),
            at,
            size,
        }
    }

    /// One that says to `to` what it hears, behind its name, and opens another where the pointer comes to 7. The close button closes it.
    struct Says {
        name: &'static str,
        to: Sender<String>,
        own: Waker,
        windows: Windows<Says>,
    }

    impl Shell for Says {
        fn input(&mut self, input: Input) -> bool {
            let _ = self.to.send(match input {
                Input::Key(k) => format!("{} key {} {}", self.name, k.key, k.pressed),
                Input::PointerMoved { x: 7.0, .. } => {
                    let (windows, to) = (self.windows.clone(), self.to.clone());
                    let spec = spec(Some((5.0, 6.0)), Some([30, 20]));
                    self.windows.open(spec, |own| Says {
                        name: "b",
                        to,
                        own,
                        windows,
                    });
                    return false;
                }
                other => format!("{} {other:?}", self.name),
            });
            false
        }
        fn woken(&mut self) -> bool {
            false
        }
        fn opened(&mut self, d: Display) {
            let of = d.outer;
            let _ = self.to.send(format!(
                "{} {} {} {}",
                self.name, of.x, of.width, d.monitor.width
            ));
        }
        fn resized(&mut self, d: Display) {
            self.opened(d);
        }
        fn paint(&mut self, _: &mut [u32], _: u32, _: u32, _: bool) -> Vec<Part> {
            Vec::new()
        }
        fn cursor(&self) -> Cursor {
            Cursor::Named(crate::CursorIcon::Default)
        }
        fn is_whole(&mut self) -> bool {
            true
        }
        fn closed(&mut self) {
            self.own.close();
        }
    }

    /// Acts go to the window that the script names, also where that is not open yet, and the loop goes on until the last one closes.
    #[test]
    fn a_script_has_several_windows() {
        let script = "move 7 0\nwindow 2\nkey a KeyA 65\nresize 40 9\nwindow 1\nclose\nwait 50\nkey b KeyB 66\nwindow 2\nkey c KeyC 67\nclose\n";
        let (to, said) = channel();
        run_scripted((script.as_bytes(), Behind::Stand), |windows| {
            let all = windows.clone();
            windows.open(spec(None, None), |own| Says {
                name: "a",
                to,
                own,
                windows: all,
            });
        });
        let said: Vec<String> = said.iter().collect();
        assert_eq!(
            said,
            [
                "a 0 1400 1400",
                "b 5 30 1400",
                "a Left",
                "b Came",
                "b key a true",
                "b key a false",
                "b 5 40 1400",
                "b Left",
                "a Came",
                "b Came",
                "b key c true",
                "b key c false",
            ]
        );
    }

    #[test]
    fn a_line_that_is_no_act_is_refused() {
        for bad in [
            "wait",
            "wait soon",
            "resize 0 5",
            "key F12",
            "press hard",
            "down Shift",
            "wheel 5",
            "look 1 2 3",
            "dance",
            "window",
            "window 0",
        ] {
            assert_eq!(parse(bad), Err(bad.to_owned()));
        }
    }
}
