//! The titles of pages in a script that the toolbar's own faces lack, or that goes from the right: a document of a line for each, which the
//! window lays on its tab (docs/spec/host.md), since the host reads no font of the machine.

use apiclient_sandbox::pump::Pump;
use unicode::bidi::strong;

use crate::own_page::{OwnPage, Plain, Written};
use crate::solving::{Root, Solving};

const DOCUMENT: &str = include_str!("title_page/title.html");

pub struct TitlePage {
    pub own: OwnPage,
    /// The lines as they were given last, and those that wait until that was drawn.
    given: Vec<String>,
    late: Option<Vec<String>>,
    /// The documents that had such a title last.
    of: Vec<Root>,
}

/// One of them.
pub struct Line {
    pub title: String,
    /// It is that of the tab before the person, whose ground is another.
    pub is_front: bool,
    pub of: Option<Root>,
}

impl Default for TitlePage {
    fn default() -> TitlePage {
        TitlePage {
            own: OwnPage::of(Written {
                name: "title",
                address: "https://title.invalid/",
                document: DOCUMENT,
            }),
            given: Vec::new(),
            late: None,
            of: Vec::new(),
        }
    }
}

impl TitlePage {
    /// Its process ended.
    pub fn ended(&mut self) {
        self.own.ended();
        self.given.clear();
    }

    /// No title of these, which are those of all tabs, needs it. Its process stays while one that had such a title is there, and else it
    /// ends. Whether it did.
    pub fn is_idle(&mut self, solving: &mut Solving, pages: &[Root]) -> bool {
        if self.of.iter().any(|of| pages.contains(of)) {
            return false;
        }
        (self.of, self.late) = (Vec::new(), None);
        self.given.clear();
        self.own.leaves(solving)
    }

    /// Has it show these titles in letters of this size, one below the other, each in so many pixels, both of the screen. Whether it can.
    pub fn show(
        &mut self,
        (pump, solving): (&Pump, &mut Solving),
        lines: &[Line],
        letters: f32,
        [wide, high]: [u32; 2],
    ) -> bool {
        let whole = high.saturating_mul(u32::try_from(lines.len()).unwrap_or(u32::MAX));
        if !self.own.stands((pump, solving), ([wide, whole], 1.0)) {
            return false;
        }
        self.of = lines.iter().filter_map(|of| of.of).collect();
        let all: Vec<String> = lines.iter().map(|of| line(of, letters, high)).collect();
        self.late = (all != self.given).then_some(all);
        self.goes_on(solving);
        true
    }

    /// Gives it the title that waits, once it is through with the one before.
    pub fn goes_on(&mut self, solving: &mut Solving) {
        if self.late.is_some() && self.own.is_ready(solving) {
            self.given = self.late.take().expect("it waits");
            self.own.fill(solving, vec![("", self.given.clone())], "");
        }
    }
}

/// UAX #9 P2 and P3: a text has the direction of its first strong character.
fn line(of: &Line, letters: f32, height: u32) -> String {
    let title = &of.title;
    let class = if of.is_front { "" } else { " class=behind" };
    let first = title.chars().find_map(|c| strong(c.into()));
    let direction = if first == Some(true) { "rtl" } else { "ltr" };
    format!(
        "<div{class} dir={direction} style='font-size:{letters}px;line-height:{height}px'>{}</div>",
        Plain(title)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_is_text_in_its_own_direction() {
        let of = |title: &str| {
            let title = title.to_owned();
            let own = Line {
                title,
                is_front: true,
                of: None,
            };
            line(&own, 12.5, 30)
        };
        assert_eq!(
            of("3 <\u{645}>"),
            "<div dir=rtl style='font-size:12.5px;line-height:30px'>3 &lt;\u{645}&gt;</div>"
        );
        assert!(of("\u{4e2d} \u{645}").starts_with("<div dir=ltr "));
    }
}
