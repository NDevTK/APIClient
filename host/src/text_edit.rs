//! A line of text a person edits with the keyboard, in a surface the zone draws: the omnibox and the solver panel's fields.

use apiclient_window::clipboard::{self, Contents, Selection};
use apiclient_window::{Composes, Key};

/// A change of the text: what stood at a place and what stands there since, and what was selected before.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Change {
    at: usize,
    took: String,
    gave: String,
    was: [usize; 2],
}

/// A text, its caret and its mark.
type Before = Box<(String, usize, usize)>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextEdit {
    pub text: String,
    /// The caret's position, in chars.
    pub caret: usize,
    /// The other end of what is selected: where the caret is, if that is nothing.
    mark: usize,
    /// What can be undone, the last one last, and what was undone since.
    done: Vec<Change>,
    undone: Vec<Change>,
    /// The person types, and what they enter now is one change with what was before.
    is_typing: bool,
    /// What an input method has under way, from which char to which, with the text, the caret and the mark as they were before.
    composed: Option<([usize; 2], Before)>,
    /// What the button that is down selected first, by words where it was pressed twice.
    held: Option<([usize; 2], bool)>,
}

/// What of the pointer's a field hears, whose place is that of a char of its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Points {
    /// With Shift, what is selected goes to there from where it began.
    Press {
        at: usize,
        clicks: u32,
        is_shift: bool,
    },
    Drag {
        at: usize,
    },
    Release,
}

fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl TextEdit {
    /// An edit of `text` with the caret at its end.
    pub fn of(text: &str) -> TextEdit {
        let count = text.chars().count();
        TextEdit {
            text: text.to_owned(),
            caret: count,
            mark: count,
            ..TextEdit::default()
        }
    }

    /// An edit of `text` with the caret before it.
    pub fn from_start(text: &str) -> TextEdit {
        TextEdit {
            text: text.to_owned(),
            ..TextEdit::default()
        }
    }

    /// An edit of `text` with all of it selected.
    pub fn of_all(text: &str) -> TextEdit {
        TextEdit {
            mark: 0,
            ..TextEdit::of(text)
        }
    }

    /// The same edit of a text whose chars are all this one.
    pub fn hidden(&self, by: char) -> TextEdit {
        TextEdit {
            text: self.text.chars().map(|_| by).collect(),
            caret: self.caret,
            mark: self.mark,
            ..TextEdit::default()
        }
    }

    /// The byte offset of char `c`.
    fn at(&self, c: usize) -> usize {
        self.text
            .char_indices()
            .nth(c)
            .map_or(self.text.len(), |(i, _)| i)
    }

    fn count(&self) -> usize {
        self.text.chars().count()
    }

    /// The text before the caret and after it.
    pub fn halves(&self) -> (&str, &str) {
        self.text.split_at(self.at(self.caret))
    }

    /// What is selected, from which char to which.
    pub fn selected(&self) -> [usize; 2] {
        [self.caret.min(self.mark), self.caret.max(self.mark)]
    }

    pub fn has_selected(&self) -> bool {
        self.caret != self.mark
    }

    /// What an input method has under way, from which char to which.
    pub fn under_way(&self) -> Option<[usize; 2]> {
        self.composed.as_ref().map(|(under, _)| *under)
    }

    /// Takes what an input method does. A text under way is no change that can be undone, and one that is written is.
    fn composes(&mut self, what: &Composes) {
        let before = self.composed.take();
        let own = || (self.text.clone(), self.caret, self.mark);
        let before = match (before, what) {
            (None, Composes::Ends) => return,
            (Some((under, before)), Composes::Ends) => {
                let [from, to] = under.map(|c| self.at(c));
                let written = self.text[from..to].to_owned();
                (self.text, self.caret, self.mark) = *before;
                return self.enters(&written);
            }
            (before, _) => before.map_or_else(|| Box::new(own()), |of| of.1),
        };
        (self.text, self.caret, self.mark) = (*before).clone();
        match what {
            Composes::Text { text, selected, .. } if !text.is_empty() => {
                let [from, to] = self.selected();
                let [start, end] = [from, to].map(|c| self.at(c));
                self.text.replace_range(start..end, text);
                let char_at = |unit: u32| {
                    let mut units = 0;
                    let is_before = |c: &char| {
                        units += c.len_utf16() as u32;
                        units <= unit
                    };
                    from + text.chars().take_while(is_before).count()
                };
                [self.mark, self.caret] = selected.map(char_at);
                self.composed = Some(([from, from + text.chars().count()], before));
            }
            Composes::Writes(text) => self.enters(text),
            _ => self.enters(""),
        }
    }

    /// The text before what is selected, that, and what is behind it.
    pub fn parts(&self) -> [&str; 3] {
        let [from, to] = self.selected().map(|c| self.at(c));
        [&self.text[..from], &self.text[from..to], &self.text[to..]]
    }

    pub fn selects_all(&mut self) {
        (self.mark, self.caret) = (0, self.count());
    }

    /// Has a text with the caret behind so many of its chars and the rest selected, as what is proposed for what the person typed. What they
    /// typed can be undone, and the proposal is no change of theirs.
    pub fn proposes(&mut self, text: &str) {
        debug_assert!(text.starts_with(&self.text[..]), "it goes on as they typed");
        debug_assert!(self.caret == self.count(), "they are at its end");
        self.text = text.to_owned();
        self.mark = self.count();
    }

    /// Takes back what `proposes` had them see.
    pub fn withdraws(&mut self) {
        let end = self.at(self.caret);
        self.text.truncate(end);
        self.mark = self.caret;
    }

    /// Has these chars be another text, with the caret behind it.
    fn changes(&mut self, [from, to]: [usize; 2], new: &str) {
        let was = [self.mark, self.caret];
        let (start, end) = (self.at(from), self.at(to));
        let took = self.text[start..end].to_owned();
        if took.is_empty() && new.is_empty() {
            return;
        }
        self.text.replace_range(start..end, new);
        self.caret = from + new.chars().count();
        self.mark = self.caret;
        self.undone.clear();
        let last = self.done.last_mut().filter(|of| {
            self.is_typing && took.is_empty() && of.at + of.gave.chars().count() == from
        });
        match last {
            Some(last) => last.gave.push_str(new),
            None => self.done.push(Change {
                at: from,
                took,
                gave: new.to_owned(),
                was,
            }),
        }
    }

    /// Enters a text where the caret is, or in place of what is selected.
    pub fn enters(&mut self, text: &str) {
        self.changes(self.selected(), text);
    }

    fn undoes(&mut self) {
        let Some(last) = self.done.pop() else {
            return;
        };
        let [from, to] = [last.at, last.at + last.gave.chars().count()].map(|c| self.at(c));
        self.text.replace_range(from..to, &last.took);
        [self.mark, self.caret] = last.was;
        self.undone.push(last);
    }

    fn redoes(&mut self) {
        let Some(next) = self.undone.pop() else {
            return;
        };
        let [from, to] = [next.at, next.at + next.took.chars().count()].map(|c| self.at(c));
        self.text.replace_range(from..to, &next.gave);
        self.caret = next.at + next.gave.chars().count();
        self.mark = self.caret;
        self.done.push(next);
    }

    /// Whether each char is one of a word. A dot or an apostrophe between two letters is: UAX #29 WB6 and WB7.
    fn letters(&self) -> Vec<bool> {
        let all: Vec<char> = self.text.chars().collect();
        let is = |at: Option<usize>| at.and_then(|at| all.get(at)).is_some_and(|c| is_letter(*c));
        let of = |at: usize| {
            let joins = matches!(all[at], '.' | '\'' | '\u{2019}');
            is(Some(at)) || joins && is(at.checked_sub(1)) && is(Some(at + 1))
        };
        (0..all.len()).map(of).collect()
    }

    /// The word around a char, or what stands between two.
    fn word(&self, at: usize) -> [usize; 2] {
        let all = self.letters();
        let Some(own) = all.get(at.min(all.len().saturating_sub(1))) else {
            return [0; 2];
        };
        let at = at.min(all.len() - 1);
        let from = all[..at].iter().rposition(|of| of != own);
        let to = all[at..].iter().position(|of| of != own);
        [
            from.map_or(0, |from| from + 1),
            to.map_or(all.len(), |to| at + to),
        ]
    }

    /// Where the word before a place begins.
    fn back(&self, at: usize) -> usize {
        let all = self.letters();
        let last = all[..at].iter().rposition(|of| *of);
        let gap = last.and_then(|last| all[..last].iter().rposition(|of| !of));
        last.map_or(0, |_| gap.map_or(0, |gap| gap + 1))
    }

    /// Where the word behind a place ends, or on Windows the next one begins.
    fn on(&self, at: usize) -> usize {
        let all = self.letters();
        let next = |from: usize, is: bool| {
            let found = all[from..].iter().position(|of| *of == is);
            found.map_or(all.len(), |by| from + by)
        };
        match cfg!(windows) {
            true => next(next(at, false), true),
            false => next(next(at, true), false),
        }
    }

    /// The command of a letter that is pressed with Control: all of it is selected, or what is selected goes to the clipboard, or a change is
    /// undone or done again. Whether it is one of these. A paste comes as a key that enters its text.
    fn command(&mut self, key: &str, is_shift: bool) -> bool {
        match key {
            "a" => self.selects_all(),
            "c" | "x" if self.has_selected() => {
                let on = Selection::Clipboard;
                let is_there = clipboard::write(on, Contents::of_text(self.parts()[1])).is_ok();
                // Where the system has it not, what was selected stays.
                if is_there && key == "x" {
                    self.enters("");
                }
            }
            "z" if is_shift => self.redoes(),
            "z" => self.undoes(),
            "y" => self.redoes(),
            _ => return false,
        }
        true
    }

    /// The pressed key `k` taken by the edit; whether it was one the edit has a use for.
    pub fn key(&mut self, k: &Key) -> bool {
        // One that a method took comes before what that does, and leaves what is under way as a modifier does.
        if k.composes.is_none() && (k.key == "Process" || k.is_modifier()) {
            return false;
        }
        self.composes(k.composes.as_ref().unwrap_or(&Composes::Ends));
        k.composes.is_some() || self.takes(k, bound(k, cfg!(target_os = "macos")))
    }

    fn takes(&mut self, k: &Key, (key, reach): (&str, Reach)) -> bool {
        let is_typing = std::mem::take(&mut self.is_typing);
        let is_shift = k.modifiers.shift;
        let (count, [from, to]) = (self.count(), self.selected());
        let back = match reach {
            Reach::Char => self.caret.saturating_sub(1),
            Reach::Word => self.back(self.caret),
            Reach::Line => 0,
        };
        let on = match reach {
            Reach::Char => (self.caret + 1).min(count),
            Reach::Word => self.on(self.caret),
            Reach::Line => count,
        };
        let is_plain = !is_shift && reach == Reach::Char && from != to;
        let place = match key {
            "ArrowLeft" if is_plain => from,
            "ArrowRight" if is_plain => to,
            "ArrowLeft" => back,
            "ArrowRight" => on,
            "Home" => 0,
            "End" => count,
            "Backspace" | "Delete" if from != to => {
                self.enters("");
                return true;
            }
            "Backspace" => {
                self.changes([back, self.caret], "");
                return true;
            }
            "Delete" => {
                self.changes([self.caret, on], "");
                return true;
            }
            "Enter" | "Escape" | "Tab" => return false,
            key if reach != Reach::Char => {
                return self.command(&key.to_ascii_lowercase(), is_shift);
            }
            _ if !k.text.is_empty() => {
                self.is_typing = is_typing;
                self.enters(&k.text);
                self.is_typing = true;
                return true;
            }
            _ => return false,
        };
        self.caret = place;
        if !is_shift {
            self.mark = place;
        }
        true
    }

    /// What the pointer does in it.
    pub fn points(&mut self, points: Points) {
        self.composes(&Composes::Ends);
        self.is_typing = false;
        // The text may be another than the one that the window showed.
        let count = self.count();
        let points = match points {
            Points::Press {
                at,
                clicks,
                is_shift,
            } => Points::Press {
                at: at.min(count),
                clicks,
                is_shift,
            },
            Points::Drag { at } => Points::Drag { at: at.min(count) },
            Points::Release => points,
        };
        match points {
            Points::Press { at, is_shift, .. } if is_shift => {
                self.caret = at;
                self.held = Some(([self.mark; 2], false));
            }
            Points::Press { at, clicks, .. } => {
                let own = match clicks {
                    1 => [at; 2],
                    2 => self.word(at),
                    _ => [0, self.count()],
                };
                [self.mark, self.caret] = own;
                self.held = Some((own, clicks == 2));
            }
            Points::Drag { at } => {
                let Some(([from, to], by_words)) = self.held else {
                    return;
                };
                let own = match by_words {
                    true => self.word(at),
                    false => [at; 2],
                };
                (self.mark, self.caret) = match at < from {
                    true => (to, own[0].min(from)),
                    false => (from, own[1].max(to)),
                };
            }
            Points::Release => self.held = None,
        }
    }
}

/// How far a key goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Reach {
    Char,
    /// Or, for a letter, that it is a command.
    Word,
    Line,
}

/// What a key is in a line. macOS has keys of its own, which are said by those of the other systems, as the renderer's editing::key_bindings
/// says them for what a page has.
///
/// Residual. Not covered: Ctrl+K and Ctrl+Y of macOS. The next diff builds: a kill ring. Absence shows as: they do nothing in the address bar.
fn bound(k: &Key, on_macos: bool) -> (&str, Reach) {
    let (held, key) = (&k.modifiers, &k.key[..]);
    if !on_macos {
        return match (held.control, held.meta) {
            (true, _) => (key, Reach::Word),
            (false, true) => ("", Reach::Char),
            (false, false) => (key, Reach::Char),
        };
    }
    match (held.meta, held.alt, held.control) {
        (true, false, false) => match key {
            "ArrowLeft" | "ArrowRight" | "Backspace" => (key, Reach::Line),
            _ => (key, Reach::Word),
        },
        (false, true, false) => match key {
            "ArrowLeft" | "ArrowRight" | "Backspace" | "Delete" => (key, Reach::Word),
            _ => (key, Reach::Char),
        },
        (false, false, true) => {
            let same = match key {
                "a" => "Home",
                "e" => "End",
                "f" => "ArrowRight",
                "b" => "ArrowLeft",
                "d" => "Delete",
                "h" => "Backspace",
                "Enter" | "Backspace" | "Delete" => key,
                _ => "",
            };
            (same, Reach::Char)
        }
        (false, false, false) => (key, Reach::Char),
        _ => ("", Reach::Char),
    }
}

/// Whether a line has its own use for a key that is also one of the browser's: on macOS Command with an arrow goes to an end of the line, and
/// back or forward where no line has the keys.
pub fn is_of_line(k: &Key) -> bool {
    let is_arrow = matches!(&k.key[..], "ArrowLeft" | "ArrowRight");
    let held = &k.modifiers;
    cfg!(target_os = "macos") && is_arrow && held.meta && !held.alt && !held.control
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_window::Modifiers;

    fn key(key: &str, text: &str) -> Key {
        Key {
            pressed: true,
            key: key.to_owned(),
            code: String::new(),
            location: 0,
            repeat: false,
            modifiers: Modifiers::default(),
            key_code: 0,
            text: text.to_owned(),
            composes: None,
        }
    }

    /// A key with those of `held` down: `c` for Control and `s` for Shift.
    fn with(held: &str, name: &str) -> Key {
        let mut key = key(name, "");
        (key.modifiers.control, key.modifiers.shift) = (held.contains('c'), held.contains('s'));
        key
    }

    /// Its text with `|` where the caret is and `[` at the other end of what is selected.
    fn seen(of: &TextEdit) -> String {
        let mut all: Vec<char> = of.text.chars().collect();
        let [from, to] = of.selected();
        let caret_first = of.has_selected() && of.caret == from;
        all.insert(to, if caret_first { '[' } else { '|' });
        if of.has_selected() {
            all.insert(from, if caret_first { '|' } else { '[' });
        }
        all.into_iter().collect()
    }

    /// What a key does to a text that is all selected.
    #[test]
    fn a_selected_text_goes_with_the_first_key() {
        let after = |k: &str, text: &str| {
            let mut e = TextEdit::of_all("abc");
            e.key(&key(k, text));
            seen(&e)
        };
        assert_eq!(after("x", "x"), "x|");
        assert_eq!(after("Backspace", ""), "|");
        assert_eq!(after("ArrowLeft", ""), "|abc");
        assert_eq!(after("End", ""), "abc|");
        assert_eq!(after("Shift", ""), "[abc|");
        assert!(!TextEdit::of_all("").has_selected(), "nothing to select");
    }

    #[test]
    fn keys_go_by_words_and_select() {
        let mut e = TextEdit::of("https://a.test/one two");
        let mut does = |held: &str, name: &str| {
            e.key(&with(held, name));
            seen(&e)
        };
        assert_eq!(does("c", "ArrowLeft"), "https://a.test/one |two");
        assert_eq!(does("cs", "ArrowLeft"), "https://a.test/|one [two");
        assert_eq!(does("s", "ArrowRight"), "https://a.test/o|ne [two");
        assert_eq!(does("", "ArrowLeft"), "https://a.test/o|ne two");
        assert_eq!(does("c", "Backspace"), "https://a.test/|ne two");
        assert_eq!(does("c", "ArrowLeft"), "https://|a.test/ne two");
        assert_eq!(does("s", "Home"), "|https://[a.test/ne two");
        assert_eq!(does("", "Delete"), "|a.test/ne two");
        assert_eq!(does("c", "z"), "|https://[a.test/ne two");
        assert_eq!(does("c", "z"), "https://a.test/o|ne two");
        assert_eq!(does("cs", "z"), "https://a.test/|ne two");
    }

    /// `m` is Command and `o` Option.
    #[test]
    fn keys_of_macos_do_what_they_do_there() {
        let mut e = TextEdit::of("one two three");
        let mut does = |held: &str, name: &str| {
            let mut key = with(held, name);
            (key.modifiers.meta, key.modifiers.alt) = (held.contains('m'), held.contains('o'));
            e.takes(&key, bound(&key, true));
            seen(&e)
        };
        assert_eq!(does("o", "ArrowLeft"), "one two |three");
        assert_eq!(does("mo", "ArrowLeft"), "one two |three");
        assert_eq!(does("ms", "ArrowLeft"), "|one two [three");
        assert_eq!(does("m", "ArrowRight"), "one two three|");
        assert_eq!(does("c", "a"), "|one two three");
        assert_eq!(does("c", "f"), "o|ne two three");
        assert_eq!(does("c", "z"), "o|ne two three");
        assert_eq!(does("m", "ArrowRight"), "one two three|");
        assert_eq!(does("o", "Backspace"), "one two |");
        assert_eq!(does("m", "Backspace"), "|");
        assert_eq!(does("m", "z"), "one two |");
        assert_eq!(does("ms", "z"), "|");
        assert_eq!(does("m", "z"), "one two |");
        assert_eq!(does("m", "a"), "[one two |");
    }

    #[test]
    fn what_is_typed_in_one_go_is_undone_in_one() {
        let mut e = TextEdit::of("a");
        for c in ["b", "c"] {
            e.key(&key(c, c));
        }
        e.key(&with("", "ArrowLeft"));
        e.key(&key("d", "d"));
        assert_eq!(seen(&e), "abd|c");
        e.key(&with("c", "z"));
        assert_eq!(seen(&e), "ab|c");
        e.key(&with("c", "z"));
        assert_eq!(seen(&e), "a|");
        e.key(&with("c", "z"));
        assert_eq!(seen(&e), "a|");
        e.key(&with("c", "y"));
        assert_eq!(seen(&e), "abc|");
    }

    #[test]
    fn the_pointer_selects_chars_and_words() {
        let mut e = TextEdit::of("one two three");
        let mut does = |points: &[Points]| {
            points.iter().for_each(|of| e.points(*of));
            seen(&e)
        };
        let press = |at, clicks, is_shift| Points::Press {
            at,
            clicks,
            is_shift,
        };
        assert_eq!(does(&[press(5, 1, false)]), "one t|wo three");
        assert_eq!(does(&[Points::Drag { at: 2 }]), "on|e t[wo three");
        assert_eq!(
            does(&[Points::Release, Points::Drag { at: 9 }]),
            "on|e t[wo three"
        );
        assert_eq!(does(&[press(5, 2, false)]), "one [two| three");
        assert_eq!(does(&[Points::Drag { at: 1 }]), "|one two[ three");
        assert_eq!(does(&[Points::Drag { at: 10 }]), "one [two three|");
        assert_eq!(does(&[press(5, 3, false)]), "[one two three|");
        assert_eq!(
            does(&[press(4, 1, false), press(7, 1, true)]),
            "one [two| three"
        );
    }

    #[test]
    fn a_text_under_way_is_no_change_until_it_is_written() {
        let composes = |of: Composes| Key {
            composes: Some(of),
            ..key("", "")
        };
        let under = |text: &str, at: u32| {
            composes(Composes::Text {
                text: text.to_owned(),
                selected: [at; 2],
                now: [0; 2],
            })
        };
        let mut e = TextEdit::of("abc");
        e.caret = 2;
        e.mark = 1;
        assert!(e.key(&under("に🙂", 3)));
        assert_eq!(
            (&e.text[..], e.caret, e.has_selected()),
            ("aに🙂c", 3, false)
        );
        assert_eq!(e.under_way(), Some([1, 3]));
        for name in ["Process", "Shift"] {
            assert!(!e.key(&key(name, "")));
        }
        e.key(&under("日", 0));
        assert_eq!((&e.text[..], e.caret), ("a日c", 1));
        // Nothing is left of it, and what was selected is gone.
        let mut gone = e.clone();
        gone.key(&under("", 0));
        assert_eq!((&gone.text[..], gone.under_way()), ("ac", None));
        gone.key(&with("c", "z"));
        assert_eq!(gone.text, "abc");
        e.key(&composes(Composes::Writes("日本".to_owned())));
        assert_eq!((&e.text[..], e.caret, e.under_way()), ("a日本c", 3, None));
        e.key(&with("c", "z"));
        assert_eq!((&e.text[..], e.selected()), ("abc", [1, 2]));
        // Something else ends it as it stands.
        e.key(&under("x", 1));
        e.key(&key("Home", ""));
        assert_eq!((&e.text[..], e.caret, e.under_way()), ("axc", 0, None));
        e.key(&with("c", "z"));
        assert_eq!(e.text, "abc");
    }
}
