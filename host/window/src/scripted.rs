//! A window with no screen, for a test: `run`'s place taken at the `Shell` boundary by a script of what a person does, who may do no more.
//! Only who starts the process names a script: one act a line, but for blank lines and those that begin with `#`:
//!   wait <milliseconds> | drawn          drawn: until the page is in the window as it is now, with its images and frames
//!   resize <width> <height>              the window's inner area, in pixels
//!   move <x> <y>                         the pointer, in window pixels
//!   press | release [secondary | auxiliary]   a button of the pointer, the primary one where none is named
//!   wheel <dx> <dy>                      turned by that many CSS pixels, rightwards and down
//!   key <key> <code> <keyCode> [text]    pressed and released, in UI Events' terms, `\r` for the text of Enter and `\s` for a space
//!   down | up <key> <code> <keyCode> [text]   one half of that; a Shift, Control, Alt or Meta that is down is so for each later act
//!   look <x> <y> <width> <height>        from now on, state each change of the picture there
//!   picture <file>                       the window as it is now, kept as a binary PPM
//!   clipboard | copied <text>            from now on, the system's in place of its own | another program puts this there
//!   close                                as the window's close button asks
//! The window stands after the last line until the host closes it. On stderr stands each cursor that the
//! pointer takes (`[window] @CURSOR`), and each painting that changed the pixels looked at (`[window] @CHANGED <how many> of <how many>`).

use std::collections::VecDeque;
use std::io::BufRead;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use crate::clipboard;
use crate::{Button, Cursor, CursorIcon, Display, Input, Key, Modifiers, Rect, Shell, Wake, Waker};

#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Wait(Duration),
    Drawn,
    Resize(f64, f64),
    Input(Input),
    Look(Look),
    Picture(String),
    Clipboard,
    Copied(String),
    Close,
}

/// The part of the window whose changes are stated, and the pixels it last had: x, y, width and height.
#[doc(hidden)]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look([usize; 4], Vec<u32>);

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

/// The acts of `script`, or the line that is none.
fn parse(script: &str) -> Result<Vec<Act>, String> {
    let mut acts = Vec::new();
    for line in script.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let f: Vec<&str> = line.split_whitespace().collect();
        let n = |k: usize| f[k].parse::<u32>().map_err(|_| line.to_owned());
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
            ("wait", 2) => acts.push(Act::Wait(Duration::from_millis(n(1)?.into()))),
            ("resize", 3) if n(1)? > 0 && n(2)? > 0 => {
                acts.push(Act::Resize(n(1)?.into(), n(2)?.into()));
            }
            ("move", 3) => acts.push(Act::Input(Input::PointerMoved {
                x: n(1)?.into(),
                y: n(2)?.into(),
                modifiers: Modifiers::default(),
            })),
            ("drawn", 1) => acts.push(Act::Drawn),
            ("press", 1 | 2) => acts.push(button(true)?),
            ("leave", 1) => acts.push(Act::Input(Input::Left)),
            ("wheel", 3) => {
                let d = |k: usize| f[k].parse::<i32>().map_err(|_| line.to_owned());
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
            ("look", 5) => {
                let mut at = [0; 4];
                for (k, v) in at.iter_mut().enumerate() {
                    *v = n(k + 1)? as usize;
                }
                acts.push(Act::Look(Look(at, Vec::new())));
            }
            ("picture", 2) => acts.push(Act::Picture(f[1].to_owned())),
            ("copied", 2) => acts.push(Act::Copied(f[1].to_owned())),
            ("clipboard", 1) => acts.push(Act::Clipboard),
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
        Input::Left => {}
        Input::Key(key) => key.modifiers = *down,
    }
    input
}

/// The display of a window with that inner area, alone on a monitor of its size, at one device pixel per CSS pixel.
fn display(width: f64, height: f64) -> Display {
    let all = Rect {
        x: 0.0,
        y: 0.0,
        width,
        height,
    };
    Display {
        inner: all,
        outer: all,
        monitor: all,
        work_area: all,
        scale_factor: 1.0,
        depth: 24,
    }
}

/// The window the script opens on where nothing says another size, before any `resize`.
const OPENED: [u32; 2] = [1400, 900];

/// What the loop is handed: a wake of another thread, the acts of the script's next line, or a line that is no act.
#[doc(hidden)]
pub enum Told {
    Wake(Wake),
    Acts(Vec<Act>),
    NoAct(String),
}

/// `run` with `script` in a platform's place. Each line's acts are made as the line arrives, so a writer that watches what
/// its last act led to makes the next one then.
pub fn run_scripted<S: Shell>(
    script: impl BufRead + Send + 'static,
    size: Option<[u32; 2]>,
    make: impl FnOnce(Waker) -> S,
) {
    clipboard::is_apart(true);
    let (tx, told) = channel();
    let mut shell = make(Waker::Scripted(tx.clone()));
    std::thread::spawn(move || {
        for line in script.lines() {
            let line = line.expect("the window's script is unreadable");
            // The loop ends with the window, which the script may outlast.
            let _ = tx.send(match parse(&line) {
                Ok(acts) => Told::Acts(acts),
                Err(line) => Told::NoAct(line),
            });
        }
    });
    let mut size = <(f64, f64)>::from(size.unwrap_or(OPENED).map(f64::from));
    let mut look = Look::default();
    let mut pixels = Pixels::default();
    let mut down = Modifiers::default();
    shell.opened(display(size.0, size.1));
    paint((&mut shell, &mut pixels), size, &mut look);
    let mut acts = VecDeque::new();
    let mut until = None;
    let mut pointer = Cursor::Named(CursorIcon::Default);
    loop {
        let now = shell.cursor();
        if now != pointer {
            eprintln!("[window] @CURSOR {}", described(&now));
            pointer = now;
        }
        if until.is_none_or(|t| Instant::now() >= t) {
            until = None;
            let is_there = |act: &mut Act| *act != Act::Drawn || shell.is_whole();
            if let Some(act) = acts.pop_front_if(is_there) {
                let repaint = match act {
                    Act::Drawn => false,
                    Act::Wait(d) => {
                        until = Some(Instant::now() + d);
                        false
                    }
                    Act::Resize(width, height) => {
                        size = (width, height);
                        shell.resized(display(width, height));
                        true
                    }
                    Act::Input(input) => shell.input(modified(input, &mut down)),
                    Act::Look(at) => {
                        look = at;
                        true
                    }
                    Act::Clipboard => {
                        clipboard::is_apart(false);
                        false
                    }
                    Act::Copied(text) => {
                        let contents = clipboard::Contents::of_text(text);
                        let on = clipboard::Selection::Clipboard;
                        clipboard::write(on, contents).expect("it is short");
                        false
                    }
                    Act::Picture(file) => {
                        keep(pixels.painted(&mut shell, size), size, &file);
                        false
                    }
                    Act::Close => {
                        shell.closed();
                        false
                    }
                };
                if repaint {
                    paint((&mut shell, &mut pixels), size, &mut look);
                }
                continue;
            }
        }
        let next = match until {
            None => told.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(t) => told.recv_timeout(t.saturating_duration_since(Instant::now())),
        };
        match next {
            Ok(Told::Acts(more)) => acts.extend(more),
            Ok(Told::NoAct(line)) => {
                panic!("the window's script holds a line that is no act: {line:?}")
            }
            Ok(Told::Wake(Wake::Shell)) => {
                if shell.woken() {
                    paint((&mut shell, &mut pixels), size, &mut look);
                }
            }
            // Its screen is as large as it is.
            Ok(Told::Wake(Wake::Raise | Wake::FillsScreen(_))) | Err(RecvTimeoutError::Timeout) => {
            }
            Ok(Told::Wake(Wake::Close)) | Err(RecvTimeoutError::Disconnected) => return,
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

/// The shell painted, its pixels shown to nobody, and what changed where the script looks.
fn paint<S: Shell>(
    (shell, pixels): (&mut S, &mut Pixels),
    size: (f64, f64),
    Look(at, held): &mut Look,
) {
    let (w, h) = (size.0 as usize, size.1 as usize);
    let all = pixels.painted(shell, size);
    let [x, y, over, down] = *at;
    let rows = (y..(y + down).min(h)).map(|row| row * w);
    let seen: Vec<u32> = rows
        .flat_map(|row| all[row + x.min(w)..row + (x + over).min(w)].iter().copied())
        .collect();
    if held.len() == seen.len() {
        let changed = held.iter().zip(&seen).filter(|(a, b)| a != b).count();
        if changed > 0 {
            eprintln!("[window] @CHANGED {changed} of {}", seen.len());
        }
    }
    *held = seen;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Part;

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
        run_scripted(script.as_bytes(), None, |w| Seen(Vec::new(), Some(w)));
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
        ] {
            assert_eq!(parse(bad), Err(bad.to_owned()));
        }
    }
}
