//! The solver panel's text filter: the words the person types, each of which a row has to hold somewhere in what it says
//! or in what the engine calls it, whichever tab lists it.

use apiclient_window::Key;

use crate::text_edit::TextEdit;

/// The words of a filter's text; none passes every row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words(Vec<String>);

impl Words {
    pub fn of(text: &str) -> Words {
        Words(text.split_whitespace().map(str::to_lowercase).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether `text`, in lower case, holds every word.
    pub fn pass(&self, text: &str) -> bool {
        self.0.iter().all(|w| text.contains(w))
    }
}

/// The filter's text and, while the person types it, their edit of it, which filters as it is typed.
#[derive(Debug, Default)]
pub struct TextFilter {
    text: String,
    pub editing: Option<TextEdit>,
}

impl TextFilter {
    pub fn text(&self) -> &str {
        self.editing.as_ref().map_or(&self.text, |e| &e.text)
    }

    pub fn words(&self) -> Words {
        Words::of(self.text())
    }

    pub fn edit(&mut self) {
        if self.editing.is_none() {
            self.editing = Some(TextEdit::of(&self.text));
        }
    }

    pub fn clear(&mut self) {
        *self = TextFilter::default();
    }

    /// The typed text stands and takes no more keys.
    pub fn leave(&mut self) {
        if let Some(e) = self.editing.take() {
            self.text = e.text;
        }
    }

    /// The person's press of `k` while the filter is typed: Enter and Tab leave it, and Escape clears it.
    pub fn key(&mut self, k: &Key) {
        let Some(e) = &mut self.editing else {
            return;
        };
        if e.key(k) {
            return;
        }
        match k.key.as_str() {
            "Escape" => self.clear(),
            "Enter" | "Tab" => self.leave(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_is_held() {
        let w = Words::of("  POST  users ");
        assert!(w.pass("post /api/admin/users"));
        assert!(!w.pass("get /api/admin/users"));
        assert!(Words::of(" ").is_empty() && Words::of("").pass(""));
    }
}
