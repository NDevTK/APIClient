//! A line of text a person edits with the keyboard, in a surface the zone draws: the omnibox and the solver panel's fields.

use apiclient_window::Key;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextEdit {
    pub text: String,
    /// The caret's position, in chars.
    pub caret: usize,
}

impl TextEdit {
    /// An edit of `text` with the caret at its end.
    pub fn of(text: &str) -> TextEdit {
        TextEdit {
            text: text.to_owned(),
            caret: text.chars().count(),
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

    /// The pressed key `k` taken by the edit; whether it was one the edit has a use for.
    pub fn key(&mut self, k: &Key) -> bool {
        let n = self.text.chars().count();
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
