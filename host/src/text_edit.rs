//! A line of text a person edits with the keyboard, in a surface the zone draws: the omnibox and the solver panel's fields.

use apiclient_window::Key;
use apiclient_window::clipboard::{self, Contents, Selection};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextEdit {
    pub text: String,
    /// The caret's position, in chars.
    pub caret: usize,
    /// Whether the whole text is selected, which the next key replaces, deletes or lets go of.
    pub all: bool,
}

impl TextEdit {
    /// An edit of `text` with the caret at its end.
    pub fn of(text: &str) -> TextEdit {
        TextEdit {
            text: text.to_owned(),
            caret: text.chars().count(),
            all: false,
        }
    }

    /// An edit of `text` with all of it selected.
    pub fn of_all(text: &str) -> TextEdit {
        TextEdit {
            all: !text.is_empty(),
            ..TextEdit::of(text)
        }
    }

    /// The byte offset of char `c`.
    fn at(&self, c: usize) -> usize {
        self.text
            .char_indices()
            .nth(c)
            .map_or(self.text.len(), |(i, _)| i)
    }

    /// The text before the caret and after it.
    pub fn halves(&self) -> (&str, &str) {
        self.text.split_at(self.at(self.caret))
    }

    /// The command of a key that is pressed with Control: all of it is chosen, or what is chosen goes to the clipboard. Whether it is one of
    /// these. A paste comes as a key that enters its text.
    fn command(&mut self, key: &str) -> bool {
        match key {
            "a" => self.all = !self.text.is_empty(),
            "c" | "x" if self.all => {
                let on = Selection::Clipboard;
                // Where the system has it not, what was chosen stays.
                if clipboard::write(on, Contents::of_text(&*self.text)).is_ok() && key == "x" {
                    *self = TextEdit::default();
                }
            }
            _ => return false,
        }
        true
    }

    /// The pressed key `k` taken by the edit; whether it was one the edit has a use for.
    pub fn key(&mut self, k: &Key) -> bool {
        if k.modifiers.control || k.modifiers.meta {
            return self.command(&k.key.to_ascii_lowercase());
        }
        let mut n = self.text.chars().count();
        let selected = std::mem::take(&mut self.all);
        if selected {
            match k.key.as_str() {
                "Backspace" | "Delete" => {
                    *self = TextEdit::default();
                    return true;
                }
                "ArrowLeft" => {
                    self.caret = 0;
                    return true;
                }
                "ArrowRight" => {
                    self.caret = n;
                    return true;
                }
                "Home" | "End" => {}
                "Enter" | "Escape" | "Tab" => {
                    self.all = true;
                    return false;
                }
                _ if !k.text.is_empty() => {
                    *self = TextEdit::default();
                    n = 0;
                }
                _ => {
                    self.all = true;
                    return false;
                }
            }
        }
        match k.key.as_str() {
            "Backspace" if self.caret > 0 => {
                self.caret -= 1;
                self.text.remove(self.at(self.caret));
            }
            "Delete" if self.caret < n => {
                self.text.remove(self.at(self.caret));
            }
            "ArrowLeft" => self.caret = self.caret.saturating_sub(1),
            "ArrowRight" => self.caret = (self.caret + 1).min(n),
            "Home" => self.caret = 0,
            "End" => self.caret = n,
            "Enter" | "Escape" | "Tab" => return false,
            _ if !k.text.is_empty() => {
                self.text.insert_str(self.at(self.caret), &k.text);
                self.caret += k.text.chars().count();
            }
            _ => return false,
        }
        true
    }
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
        }
    }

    /// What a key does to a text that is all selected.
    #[test]
    fn a_selected_text_goes_with_the_first_key() {
        let after = |k: &str, text: &str| {
            let mut e = TextEdit::of_all("abc");
            e.key(&key(k, text));
            (e.text, e.caret, e.all)
        };
        assert_eq!(after("x", "x"), ("x".to_owned(), 1, false));
        assert_eq!(after("Backspace", ""), (String::new(), 0, false));
        assert_eq!(after("ArrowLeft", ""), ("abc".to_owned(), 0, false));
        assert_eq!(after("End", ""), ("abc".to_owned(), 3, false));
        assert_eq!(after("Shift", ""), ("abc".to_owned(), 3, true));
        assert!(!TextEdit::of_all("").all, "nothing to select");
    }
}
