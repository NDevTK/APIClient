//! The title of a page in a script that the toolbar's own faces lack, or that goes from the right: a document of one line that stands on
//! the tab (docs/spec/host.md), since the host reads no font of the machine.

use apiclient_sandbox::pump::Pump;
use unicode::bidi::strong;

use crate::own_page::{OwnPage, Plain, Written};
use crate::solving::{PageId, Solving};

const DOCUMENT: &str = include_str!("title_page/title.html");

pub struct TitlePage {
    pub own: OwnPage,
    /// The line as it was given last, and one that waits until that was drawn.
    given: String,
    late: Option<String>,
    /// The page that had such a title last.
    of: Option<PageId>,
}

impl Default for TitlePage {
    fn default() -> TitlePage {
        TitlePage {
            own: OwnPage::of(Written {
                name: "title",
                address: "https://title.invalid/",
                document: DOCUMENT,
            }),
            given: String::new(),
            late: None,
            of: None,
        }
    }
}

impl TitlePage {
    /// Its process ended.
    pub fn ended(&mut self) {
        self.own.ended();
        self.given.clear();
    }

    /// A title of this page needs none of it. Its process stays for the next one of the page that it was started for, and else it ends.
    /// Whether it did.
    pub fn is_idle(&mut self, solving: &mut Solving, page: Option<PageId>) -> bool {
        if page == self.of {
            return false;
        }
        (self.of, self.late) = (None, None);
        self.given.clear();
        self.own.leaves(solving)
    }

    /// Has it show a title of this page in letters of this size, in an area of so many pixels. Whether it can.
    pub fn show(
        &mut self,
        (pump, solving): (&Pump, &mut Solving),
        (page, title): (Option<PageId>, &str),
        letters: f32,
        size: [u32; 2],
    ) -> bool {
        if !self.own.stands((pump, solving), size) {
            return false;
        }
        self.of = page;
        let line = line(title, letters, size[1]);
        self.late = (line != self.given).then_some(line);
        self.goes_on(solving);
        true
    }

    /// Gives it the title that waits, once it is through with the one before.
    pub fn goes_on(&mut self, solving: &mut Solving) {
        if self.late.is_some() && self.own.is_ready(solving) {
            self.given = self.late.take().expect("it waits");
            self.own.fill(solving, &self.given, "");
        }
    }
}

/// UAX #9 P2 and P3: a text has the direction of its first strong character.
fn line(title: &str, letters: f32, height: u32) -> String {
    let first = title.chars().find_map(|c| strong(c.into()));
    let direction = if first == Some(true) { "rtl" } else { "ltr" };
    format!(
        "<div dir={direction} style='font-size:{letters}px;line-height:{height}px'>{}</div>",
        Plain(title)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_text_in_its_own_direction() {
        let of = |title| line(title, 12.5, 30);
        assert_eq!(
            of("3 <\u{645}>"),
            "<div dir=rtl style='font-size:12.5px;line-height:30px'>3 &lt;\u{645}&gt;</div>"
        );
        assert!(of("\u{4e2d} \u{645}").starts_with("<div dir=ltr "));
    }
}
