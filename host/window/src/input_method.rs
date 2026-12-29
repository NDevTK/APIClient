//! What the system's input method has the person write, and a dead key where there is no such method, as Chrome 159's pages hear of it: a key that
//! the method takes is a keydown of `Process`, and before it what the method does with the text. Read of X11 with ibus by XIM beside Chrome on
//! the same method, and of what winit says of Windows and macOS.
//!
//! Residual. Not covered: a word that was written and that the method is to take back, for which it asks for the text around the caret: TSF on
//! Windows does, which Chrome speaks, and IMM32, which winit speaks, does not. The next diff builds: ITextStoreACP. Absence shows as: a
//! Japanese word that the key of conversion does not turn back into its signs.
//! Residual. Not covered: on X11 a text under way that follows one just written without the method having begun anew, which winit keeps to
//! itself. The next diff builds: this crate's own X11 input. Absence shows as: what the person composes is not seen until it is written, and
//! no compositionupdate says so.
//! Residual. Not covered: which key it was that a method of macOS took, which winit does not say. The next diff builds: the key of the event that
//! interpretKeyEvents was given. Absence shows as: no keydown before a composition there.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::{Composes, Key};

/// What the method says, as winit has it: a text under way with where the method is in it, in bytes of UTF-8, or one that it writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Preedit(String, Option<(usize, usize)>),
    Commit(String),
}

/// What a key makes where no method took it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Makes {
    /// What it enters is its text, if anything.
    Text,
    /// A dead key, which waits for the one behind it.
    #[cfg(any(test, not(windows)))]
    Dead(char),
    /// A sign, which with the dead key before it makes no letter.
    #[cfg(any(test, target_os = "linux"))]
    Sign(char),
}

/// How long what one key leads to takes to come: libX11 hands it over one event after another, in turns of the loop up to 2 ms apart.
const TOGETHER: Duration = Duration::from_millis(3);

/// How long a key may be with the method that says nothing of it. One that says so later has the page hear of the key two times.
const SILENT: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct InputMethod {
    /// The shell has a text under way.
    is_under_way: bool,
    /// The keys that the keyboard said and nobody else did yet, as they are where the method leaves them, with when that was.
    raws: VecDeque<Key>,
    last_raw: Option<Instant>,
    said: Vec<Said>,
    /// When the first of these came.
    since: Option<Instant>,
    dead: Option<char>,
}

fn composes(what: Composes) -> Key {
    Key {
        pressed: true,
        composes: Some(what),
        ..Key::default()
    }
}

/// What the page hears of a key that the method took: the press of one that has no name of its own.
fn taken(key: &Key) -> Key {
    match key.pressed {
        true => Key {
            key: "Process".to_owned(),
            key_code: 229,
            text: String::new(),
            ..key.clone()
        },
        false => key.clone(),
    }
}

/// A text under way: winit has a part of it where the method is at that, or the place of the caret, or neither where that is hidden.
fn under_way(text: &str, at: Option<(usize, usize)>) -> Composes {
    let unit = |byte: usize| {
        text[..text.floor_char_boundary(byte)]
            .encode_utf16()
            .count() as u32
    };
    let end = unit(text.len());
    let (from, to) = at.map_or((end, end), |(from, to)| (unit(from), unit(to)));
    let is_part = from < to;
    // AppKit says what is selected in it, and IMM32 the clause that is converted, where the caret is before that.
    let selected = match is_part && cfg!(target_os = "macos") {
        true => [from, to],
        false => [from; 2],
    };
    Composes::Text {
        text: text.to_owned(),
        selected,
        now: if is_part { [from, to] } else { [0; 2] },
    }
}

impl InputMethod {
    /// The keyboard has this key go down or up, before a method sees it.
    #[cfg(any(test, target_os = "linux"))]
    pub fn is_pressed(&mut self, key: Key, now: Instant) {
        self.raws.push_back(key);
        self.last_raw = Some(now);
    }

    /// The method leaves this key, or there is none. What the shell is to hear.
    pub fn leaves(&mut self, key: Key, makes: Makes) -> Vec<Key> {
        let mut all = self.answers();
        let is_it = |of: &Key| (&of.code, of.pressed) == (&key.code, key.pressed);
        if let Some(at) = self.raws.iter().position(is_it) {
            all.extend(self.raws.drain(..=at).take(at).map(|of| taken(&of)));
        }
        if !key.pressed || key.is_modifier() {
            all.push(key);
            return all;
        }
        match (self.dead.take(), makes) {
            #[cfg(any(test, not(windows)))]
            (None, Makes::Dead(sign)) => {
                self.dead = Some(sign);
                all.push(taken(&key));
                all.push(self.has_under_way(sign.into(), None));
            }
            (None, _) => all.push(key),
            (Some(dead), makes) => {
                all.push(taken(&key));
                let is_text = !key.text.is_empty() && !key.text.contains(char::is_control);
                all.push(self.writes(match makes {
                    _ if is_text => key.text,
                    #[cfg(any(test, target_os = "linux"))]
                    Makes::Sign(sign) => format!("{dead}{sign}"),
                    _ => dead.into(),
                }));
            }
        }
        all
    }

    /// The method says this, of which `takes` has the shell hear once all that belongs together is there.
    pub fn says(&mut self, said: Said, now: Instant) {
        self.said.push(said);
        self.since.get_or_insert(now);
    }

    /// When `takes` has something at the latest.
    pub fn due(&self) -> Option<Instant> {
        let raw = self.last_raw.filter(|_| !self.raws.is_empty());
        let said = self.since.map(|since| since + TOGETHER);
        said.into_iter().chain(raw.map(|raw| raw + SILENT)).min()
    }

    /// What the shell is to hear by now.
    pub fn takes(&mut self, now: Instant) -> Vec<Key> {
        let mut all = Vec::new();
        if self.since.is_some_and(|since| since + TOGETHER <= now) {
            all = self.answers();
        }
        if self.last_raw.is_some_and(|raw| raw + SILENT <= now) {
            all.extend(self.raws.drain(..).map(|of| taken(&of)));
        }
        all
    }

    /// Something else ends what is under way, before which the shell is to hear this. The method is to begin anew where there is any.
    pub fn ends(&mut self) -> Vec<Key> {
        let mut all = self.answers();
        let was = self.is_under_way;
        self.forgets();
        if was {
            all.push(composes(Composes::Ends));
        }
        all
    }

    /// The shell has nothing under way any more.
    pub fn forgets(&mut self) {
        *self = InputMethod::default();
    }

    fn has_under_way(&mut self, text: String, at: Option<(usize, usize)>) -> Key {
        self.is_under_way = !text.is_empty();
        composes(under_way(&text, at))
    }

    fn writes(&mut self, text: String) -> Key {
        self.is_under_way = false;
        composes(Composes::Writes(text))
    }

    /// What the method said, in the order that it meant it. libX11 hands a text that is written over behind the one that is under way after it,
    /// and winit has one of nothing before each that is written.
    fn answers(&mut self) -> Vec<Key> {
        self.since = None;
        let said = std::mem::take(&mut self.said);
        let mut all = Vec::new();
        if said.is_empty() {
            return all;
        }
        // They are of the key that was pressed first.
        if let Some(at) = self.raws.iter().position(|of| of.pressed) {
            all.extend(self.raws.drain(..=at).map(|of| taken(&of)));
        }
        let mut last = None;
        for (at, one) in said.iter().enumerate() {
            match one {
                Said::Preedit(text, at) => last = Some((text, *at)),
                Said::Commit(text) => {
                    let is_empty =
                        |of: &Said| matches!(of, Said::Preedit(text, _) if text.is_empty());
                    let own = said[..at].last().is_some_and(is_empty);
                    let before = said[..at].iter().rev().skip(usize::from(own));
                    let next = before.map(|of| match of {
                        Said::Preedit(text, at) if !text.is_empty() => Some((text, *at)),
                        _ => None,
                    });
                    last = next
                        .take(1)
                        .flatten()
                        .next()
                        .filter(|_| cfg!(target_os = "linux"));
                    all.push(self.writes(text.clone()));
                }
            }
        }
        if let Some((text, at)) = last
            && (self.is_under_way || !text.is_empty())
        {
            all.push(self.has_under_way(text.clone(), at));
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: &str, name: &str, text: &str, pressed: bool) -> Key {
        Key {
            pressed,
            key: name.to_owned(),
            code: code.to_owned(),
            text: text.to_owned(),
            key_code: 1,
            ..Key::default()
        }
    }

    /// One a line, as a page would have it.
    fn said(all: Vec<Key>) -> Vec<String> {
        let one = |key: Key| match key.composes {
            Some(Composes::Text {
                text,
                selected: [from, to],
                now,
            }) => format!("{text} {from}-{to} {now:?}"),
            Some(Composes::Writes(text)) => format!("writes {text}"),
            Some(Composes::Ends) => "ends".to_owned(),
            None if key.pressed => format!("{} {}", key.key, key.code),
            None => format!("up {}", key.key),
        };
        all.into_iter().map(one).collect()
    }

    /// What one was heard to say for each key, and when it is all there.
    fn hears(of: &mut InputMethod, all: &[Said]) -> Vec<String> {
        let now = Instant::now();
        all.iter().for_each(|one| of.says(one.clone(), now));
        said(of.takes(now + TOGETHER))
    }

    fn under(text: &str) -> Said {
        Said::Preedit(text.to_owned(), Some((text.len(), text.len())))
    }

    #[test]
    fn a_key_that_the_method_takes_is_before_what_it_does() {
        let (mut of, now) = (InputMethod::default(), Instant::now());
        of.is_pressed(key("KeyN", "n", "", true), now);
        assert_eq!(
            hears(&mut of, &[under("嗯")]),
            ["Process KeyN", "嗯 1-1 [0, 0]"]
        );
        assert!(of.is_under_way);
        of.is_pressed(key("KeyN", "n", "", false), now);
        assert_eq!(said(of.takes(now + TOGETHER)), [""; 0]);
        assert_eq!(of.due(), Some(now + SILENT));
        assert_eq!(said(of.takes(now + SILENT)), ["up n"]);
        // An arrow in the window of the candidates, of which nothing was said yet, is taken for the key of what comes.
        of.is_pressed(key("ArrowDown", "ArrowDown", "", true), now);
        of.is_pressed(key("ArrowDown", "ArrowDown", "", false), now);
        of.is_pressed(key("Space", " ", "", true), now);
        let wrote = [
            Said::Preedit(String::new(), None),
            Said::Commit("你".to_owned()),
        ];
        let all = hears(&mut of, &wrote);
        assert_eq!(all, ["Process ArrowDown", "writes 你"]);
        assert!(!of.is_under_way && of.due().is_some());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn what_is_written_comes_behind_what_is_under_way_after_it() {
        let mut of = InputMethod::default();
        of.is_pressed(key("KeyH", "h", "", true), Instant::now());
        let nothing = Said::Preedit(String::new(), None);
        let all = [under("h"), nothing, Said::Commit("你".to_owned())];
        let heard = ["Process KeyH", "writes 你", "h 1-1 [0, 0]"];
        assert_eq!(hears(&mut of, &all), heard);
        assert!(of.is_under_way);
        assert_eq!(said(of.ends()), ["ends"]);
        assert_eq!(said(of.ends()), [""; 0]);
    }

    #[test]
    fn a_key_that_it_leaves_is_as_without_one() {
        let (mut of, now) = (InputMethod::default(), Instant::now());
        for pressed in [true, false] {
            of.is_pressed(key("KeyA", "a", "", pressed), now);
        }
        let left = of.leaves(key("KeyA", "a", "a", true), Makes::Text);
        assert_eq!(said(left), ["a KeyA"]);
        let left = of.leaves(key("KeyA", "a", "", false), Makes::Text);
        assert_eq!(said(left), ["up a"]);
        assert_eq!(of.due(), None);
        // What it says of nothing is nothing.
        assert_eq!(hears(&mut of, &[under("")]), [""; 0]);
        // A clause that is converted, and one of two units each.
        let part = Said::Preedit("か🙂な".to_owned(), Some((3, 7)));
        let from = if cfg!(target_os = "macos") {
            "1-3"
        } else {
            "1-1"
        };
        assert_eq!(hears(&mut of, &[part]), [format!("か🙂な {from} [1, 3]")]);
    }

    /// As Chrome 159 has a German layout on X11 without a method.
    #[test]
    fn a_dead_key_waits_for_the_next() {
        let mut of = InputMethod::default();
        let mut both = |second: Key, makes| {
            let dead = key("Backquote", "Dead", "", true);
            let first = said(of.leaves(dead, Makes::Dead('^')));
            assert_eq!(first, ["Process Backquote", "^ 1-1 [0, 0]"]);
            let up = key("Backquote", "Dead", "", false);
            assert_eq!(said(of.leaves(up, Makes::Text)), ["up Dead"]);
            let shift = key("ShiftLeft", "Shift", "", true);
            assert_eq!(said(of.leaves(shift, Makes::Text)), ["Shift ShiftLeft"]);
            said(of.leaves(second, makes))
        };
        let own = |code: &str, name: &str, text: &str| key(code, name, text, true);
        let e = both(own("KeyE", "ê", "ê"), Makes::Text);
        assert_eq!(e, ["Process KeyE", "writes ê"]);
        let x = both(own("KeyX", "Unidentified", ""), Makes::Sign('x'));
        assert_eq!(x, ["Process KeyX", "writes ^x"]);
        let escape = both(own("Escape", "Escape", ""), Makes::Text);
        assert_eq!(escape, ["Process Escape", "writes ^"]);
        let enter = both(own("Enter", "Enter", "\r"), Makes::Text);
        assert_eq!(enter, ["Process Enter", "writes ^"]);
    }
}
