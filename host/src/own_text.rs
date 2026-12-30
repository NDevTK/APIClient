//! The texts that the browser's own faces cannot draw (`lettering::draws`): each is an element of a document in a renderer process that has nothing
//! else, since the host reads no font of the machine (docs/spec/host.md). The window lays the picture of it into what it draws itself.
//!
//! That picture is multiplied onto what the zone drew, within the place that the text has: whoever has the renderer can darken that place and
//! cover nothing, and a sign with colours keeps them, as in Chrome's titles. In a dark window it is a picture on black that is screened, by which that
//! place can be made lighter alone. So each surface with such a text on it has to be light in a light window and dark in a dark one.
//!
//! What pages wrote and what the person writes are in two processes: nothing of a page is at the picture of what they write. Each is there as
//! long as it has a text, or a line that the person writes in is open. Where the letters stand is the renderer's word, which `Line::of` checks,
//! and what a text is stays with the zone.

use std::sync::Arc;

use apiclient_messages::picture::{self as told, LETTERS, LINES};
use apiclient_sandbox::pump::Pump;
use raster::image::Pixels;
use raster::path::Rect;
use unicode::bidi::strong;

use crate::edit_line::{Field, Shape, Side};
use crate::lettering::{Color, Sheet, Type, draws};
use crate::own_page::{OwnPage, Plain, Stands, Written};
use crate::page_view::{PageView, Picture, Place, Sees};
use crate::screen::INK;
use crate::solving::{PageId, Solving};
use crate::text_edit::TextEdit;

const DOCUMENT: &str = include_str!("own_text/text.html");

/// How long a side of the document may be, in pixels.
const LONGEST: u32 = 1 << 14;

/// Writer words a text has, by which one of the processes draws it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Writer {
    /// Or who named a file.
    Page,
    Person,
}

pub const ALL: [Writer; 2] = [Writer::Page, Writer::Person];

/// What becomes of a text that is longer than its room.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fits {
    /// It ends with a sign for the rest.
    Cut,
    /// It goes on in the next line, of which there are so many at most.
    Lines(u32),
    /// It goes on, and is written in: where its letters are is asked for.
    Written,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Text {
    pub text: String,
    /// How large its letters are, how high a line is, and how wide it may be, in pixels.
    pub size: f32,
    pub high: u32,
    pub room: u32,
    pub ink: Color,
    /// It is on what is dark, and drawn on black.
    pub is_dark: bool,
    pub fits: Fits,
    /// It goes from the left whatever its letters are: UAX #9 HL1, as Chrome has its omnibox.
    pub is_address: bool,
}

/// The texts that one of the processes is to draw from now on, by their numbers.
#[derive(Clone, PartialEq, Debug)]
pub struct Asked {
    pub whose: Writer,
    pub texts: Vec<(u32, Text)>,
    /// Whether it stays without any, since the person may write one next.
    pub stays: bool,
}

/// One that is drawn.
#[derive(Clone, PartialEq, Debug)]
pub struct Line {
    number: u32,
    pub size: [u32; 2],
    picture: Arc<Pixels>,
    /// Of one that is written in each of its chars, or none where the renderer said what cannot be.
    letters: Option<Vec<Side>>,
}

impl Text {
    /// One line that is cut where its room ends, of which no more is asked for than may be seen.
    fn cut(
        (own, is_dark): (Type, bool),
        [high, room]: [f32; 2],
        (text, ink): (&str, Color),
    ) -> Text {
        Text {
            text: text.chars().take(LETTERS).collect(),
            size: own.size,
            high: high.round() as u32,
            room: room as u32,
            ink,
            is_dark,
            fits: Fits::Cut,
            is_address: false,
        }
    }

    fn is_rtl(&self) -> bool {
        let first = || self.text.chars().find_map(|c| strong(c.into()));
        !self.is_address && first() == Some(true)
    }

    fn wide(&self) -> u32 {
        let letters = self.text.chars().count() as f32 * self.size;
        match self.fits {
            // Few letters are wider than they are high.
            Fits::Written => ((letters * 1.5).ceil() as u32).clamp(self.room, LONGEST),
            _ => self.room,
        }
    }

    fn tall(&self) -> u32 {
        match self.fits {
            Fits::Lines(most) => self.high.saturating_mul(most),
            _ => self.high,
        }
    }

    fn markup(&self, number: u32) -> String {
        let (element, class, most) = match self.fits {
            Fits::Cut => ("div", "cut", 1),
            Fits::Lines(most) => ("div", "lines", most),
            Fits::Written => ("pre", "written", 1),
        };
        let Text { size, high, .. } = self;
        let ink = self.ink.seen(self.is_dark);
        let ground = if self.is_dark { "#000" } else { "#fff" };
        let (wide, direction) = (self.wide(), if self.is_rtl() { "rtl" } else { "ltr" });
        format!(
            "<{element} id={number} class={class} dir={direction} style='font-size:{size}px;line-height:{high}px;max-width:{wide}px;\
             max-height:{}px;-webkit-line-clamp:{most};color:#{ink:06x};background:{ground}'>{}</{element}>",
            self.tall(),
            Plain(&self.text)
        )
    }
}

/// How large the document of these is.
fn size_of(texts: &[(u32, Text)]) -> [u32; 2] {
    let wide = texts.iter().map(|(_, of)| of.wide()).max();
    let high = texts.iter().map(|(_, of)| of.tall());
    let high = high.fold(0, u32::saturating_add);
    [wide.unwrap_or(0), high].map(|side| side.clamp(1, LONGEST))
}

impl Line {
    /// What a renderer says of a text, with its part of the picture. It is no larger than the text may be. `letters`: what it says of them.
    fn of(of: &told::Line, letters: &[told::Letter], text: &Text, picture: &Picture) -> Line {
        let side = |from: u32, to: u32, most: u32| to.saturating_sub(from).min(most);
        let size = [
            side(of.at.left, of.at.right, text.wide()),
            side(of.at.top, of.at.bottom, text.tall()),
        ];
        let ground = if text.is_dark { 0 } else { 0x00FF_FFFF };
        let mut pixels = vec![ground; size[0] as usize * size[1] as usize];
        if !pixels.is_empty() {
            let mut view = PageView::default();
            view.show(Some(picture.clone()));
            let [width, height] = size;
            view.place(Place {
                left: 0,
                top: 0,
                width,
                height,
            });
            view.shows_from([of.at.left, of.at.top]);
            view.paint(&mut pixels, width, false);
        }
        let pixel = |color: u32| {
            let [_, r, g, b] = color.to_be_bytes();
            [r, g, b, 255]
        };
        let whole = size.map(|side| side as i32);
        let letters = match text.fits {
            Fits::Written => sides(letters, text, size[0]),
            _ => None,
        };
        Line {
            number: of.number,
            size,
            picture: Arc::new(Pixels::multiplied(
                whole,
                pixels.into_iter().map(pixel).collect(),
            )),
            letters,
        }
    }

    /// Lays it on a sheet, from the pixel that is nearest to there on.
    pub fn draw(&self, sheet: &mut Sheet, at: [f32; 2]) {
        sheet.picture(&self.picture, at.map(f32::round));
    }
}

/// One place for each char, all of them within the line.
fn sides(letters: &[told::Letter], text: &Text, width: u32) -> Option<Vec<Side>> {
    let ends = 0.0..=width as f32 + 1.0;
    let own = letters.iter().map(|of| Side {
        left: of.left.0,
        right: of.right.0,
        is_rtl: of.is_rtl,
    });
    let all: Vec<Side> = own.collect();
    let is_in = |of: &Side| ends.contains(&of.left) && ends.contains(&of.right);
    let is_one = |of: &Side| is_in(of) && of.left <= of.right;
    (all.len() == text.text.chars().count() && all.iter().all(is_one)).then_some(all)
}

/// What the window has of them.
#[derive(Default)]
pub struct OwnTexts {
    of: [Drawn; 2],
    /// The lines that the person writes in as they were drawn last, for while what they changed is not.
    lines: Vec<(Field, TextEdit, Shape)>,
    /// The end of what the person wrote last that a renderer drew.
    wrote: String,
    /// The person writes in another window, and no line of this one shows a caret, what is selected or a ring.
    pub is_behind: bool,
    /// What the window is drawn on is dark.
    pub is_dark: bool,
}

#[derive(Default)]
struct Drawn {
    /// The texts of the pass over the window that is under way, and those of the two before it that had others.
    now: Vec<(u32, Text)>,
    asked: Vec<(u32, Text)>,
    before: Vec<(u32, Text)>,
    /// Whether a line is open that the person writes in, now and as the zone knows.
    is_open: bool,
    was_open: bool,
    last: u32,
    all: Vec<Line>,
    view: PageView,
    /// Its process ended, and the faces of the browser draw what they can.
    is_gone: bool,
}

/// What there is of a text for now.
pub enum Found {
    There(Line),
    /// It is drawn soon.
    Comes,
    Never,
}

impl OwnTexts {
    /// The window is laid out anew.
    pub fn is_laid(&mut self) {
        for of in &mut self.of {
            of.now.clear();
            of.is_open = false;
        }
    }

    /// What each process is told once it was, where that is something else.
    pub fn asks(&mut self) -> Vec<Asked> {
        if self.of[Writer::Person as usize].is_open && !self.wrote.is_empty() {
            self.begins();
        }
        let mut all = Vec::new();
        for (whose, of) in ALL.into_iter().zip(&mut self.of) {
            if of.now == of.asked && of.is_open == of.was_open {
                continue;
            }
            of.was_open = of.is_open;
            if of.now != of.asked {
                of.before = std::mem::replace(&mut of.asked, of.now.clone());
                of.is_gone = false;
            }
            all.push(Asked {
                whose,
                texts: of.asked.clone(),
                stays: of.is_open,
            });
        }
        if self.of.iter().all(|of| !of.is_open) {
            self.lines.clear();
        }
        all
    }

    /// Another picture of one of the documents, or none of one whose process ended. What of it is seen.
    pub fn show(&mut self, whose: Writer, picture: Option<Picture>) -> Option<Sees> {
        let own = &mut self.of[whose as usize];
        own.is_gone = picture.is_none();
        own.all.clear();
        if let Some(picture) = &picture {
            let text = |number: u32| {
                let mut known = own.asked.iter().chain(&own.before);
                known.find(|(of, _)| *of == number)
            };
            let mut letters = &picture.frame.letters[..];
            let all = picture.frame.lines.iter();
            let all = all.filter_map(|of| {
                let count = (of.letters as usize).min(letters.len());
                let (its, rest) = letters.split_at(count);
                letters = rest;
                Some(Line::of(of, its, &text(of.number)?.1, picture))
            });
            own.all = all.collect();
        }
        own.view.show(picture);
        let [width, height] = size_of(&own.asked);
        own.view.place(Place {
            left: 0,
            top: 0,
            width,
            height,
        });
        own.view.sees()
    }

    /// Has a text be drawn.
    pub fn find(&mut self, whose: Writer, text: Text) -> Found {
        let own = &mut self.of[whose as usize];
        let mut known = own.now.iter().chain(&own.asked).chain(&own.before);
        let known = known.find(|(_, of)| *of == text).map(|(number, _)| *number);
        let number = known.unwrap_or_else(|| {
            own.last += 1;
            own.last
        });
        if own.now.iter().all(|(of, _)| *of != number) {
            if own.now.len() == LINES {
                return Found::Never;
            }
            own.now.push((number, text));
        }
        match own.all.iter().find(|of| of.number == number) {
            Some(line) => Found::There(line.clone()),
            None if own.is_gone => Found::Never,
            None => Found::Comes,
        }
    }

    /// Draws a text in one line in a place, by the browser's own faces if they have it. Where it ends.
    pub fn says(
        &mut self,
        (sheet, own): (&mut Sheet, Type),
        whose: Writer,
        within: Rect,
        (text, ink): (&str, Color),
    ) -> f32 {
        let room = (within.right - within.left).max(0.0);
        if !draws(text) && room >= 1.0 {
            let high = within.bottom - within.top;
            let found = self.find(
                whose,
                Text::cut((own, self.is_dark), [high, room], (text, ink)),
            );
            match found {
                Found::There(line) => {
                    line.draw(sheet, [within.left, within.top]);
                    return within.left + line.size[0] as f32;
                }
                Found::Comes => return within.left,
                Found::Never => {}
            }
        }
        let text = own.cut(text, room);
        let baseline = own.baseline(within.top, within.bottom);
        sheet.text(own, [within.left, baseline], &text, ink)
    }

    /// How wide `says` draws a text in a place so high and wide, or none as long as a renderer did not say it.
    pub fn wide(
        &mut self,
        own: Type,
        whose: Writer,
        [high, room]: [f32; 2],
        (text, ink): (&str, Color),
    ) -> Option<f32> {
        if draws(text) {
            return Some(own.width(text).min(room));
        }
        match self.find(
            whose,
            Text::cut((own, self.is_dark), [high, room], (text, ink)),
        ) {
            Found::There(line) => Some(line.size[0] as f32),
            Found::Comes => None,
            Found::Never => Some(own.width(text).min(room)),
        }
    }

    /// Has a text of several lines be drawn.
    pub fn lines(
        &mut self,
        own: Type,
        whose: Writer,
        (text, ink): (&str, Color),
        [high, room]: [f32; 2],
        most: usize,
    ) -> Found {
        let most = u32::try_from(most).unwrap_or(u32::MAX).max(1);
        self.find(
            whose,
            Text {
                text: text.chars().take(most as usize * LETTERS).collect(),
                size: own.size,
                high: high.round() as u32,
                room: room.max(1.0) as u32,
                ink,
                is_dark: self.is_dark,
                fits: Fits::Lines(most),
                is_address: false,
            },
        )
    }

    /// Has what draws the person's words be there before it is needed, with the font of the script that they wrote last, or of the one that most
    /// input methods write: by a line that nobody sees.
    pub fn begins(&mut self) {
        if !self.of[Writer::Person as usize].now.is_empty() {
            return;
        }
        let text = match &self.wrote[..] {
            "" => "\u{4E2D}".to_owned(),
            wrote => wrote.to_owned(),
        };
        let text = Text {
            text,
            size: 14.0,
            high: 30,
            room: 200,
            ink: INK,
            is_dark: self.is_dark,
            fits: Fits::Cut,
            is_address: false,
        };
        _ = self.find(Writer::Person, text);
    }

    /// Whether each text that the window has is drawn, or will not be.
    pub fn is_whole(&self) -> bool {
        self.of.iter().all(|of| {
            let is_there = |number: &u32| of.all.iter().any(|line| line.number == *number);
            of.is_gone || of.asked.iter().all(|(number, _)| is_there(number))
        })
    }

    /// The person may write in a line of these from now on.
    pub fn is_open(&mut self, whose: Writer) {
        self.of[whose as usize].is_open = true;
    }

    /// Where the letters of a text are that is written in, if that is known: by the browser's own faces, or by a renderer.
    pub fn shape(&mut self, own: Type, whose: Writer, text: Text) -> Option<Shape> {
        let is_longer = text.text.chars().nth(LETTERS).is_some();
        if draws(&text.text) || is_longer {
            return Some(Shape::plain(own, &text.text));
        }
        let (plain, is_rtl) = (text.text.clone(), text.is_rtl());
        if whose == Writer::Person {
            let end = plain.chars().rev().filter(|c| !draws(&c.to_string()));
            self.wrote = end.take(4).collect();
        }
        match self.find(whose, text) {
            Found::There(line) => Some(Shape {
                sides: line.letters.clone(),
                width: line.size[0] as f32,
                is_rtl,
                picture: Some(line),
            }),
            Found::Comes => None,
            Found::Never => Some(Shape::plain(own, &plain)),
        }
    }

    /// The line of this field as it was drawn last.
    pub fn last(&self, field: Field) -> Option<(TextEdit, Shape)> {
        let own = self.lines.iter().find(|(of, ..)| *of == field);
        own.map(|(_, edit, shape)| (edit.clone(), shape.clone()))
    }

    pub fn keeps(&mut self, field: Field, edit: &TextEdit, shape: &Shape) {
        self.lines.retain(|(of, ..)| *of != field);
        self.lines.push((field, edit.clone(), shape.clone()));
    }
}

/// The document of one of the processes, as the zone has it.
pub struct TextPage {
    pub own: OwnPage,
    texts: Vec<(u32, Text)>,
    stays: bool,
    /// What it holds is not that yet.
    is_late: bool,
}

impl TextPage {
    pub fn of(whose: Writer) -> TextPage {
        let (name, address) = match whose {
            Writer::Page => ("text", "https://text.invalid/"),
            Writer::Person => ("line", "https://line.invalid/"),
        };
        TextPage {
            own: OwnPage::of(Written {
                name,
                address,
                document: DOCUMENT,
            }),
            texts: Vec::new(),
            stays: false,
            is_late: false,
        }
    }

    pub fn is_its(&self, page: PageId) -> bool {
        self.own.page() == Some(page)
    }

    pub fn asks(&mut self, Asked { texts, stays, .. }: Asked) {
        if texts != self.texts {
            self.own.is_asked();
            (self.texts, self.is_late) = (texts, true);
        }
        self.stays = stays;
    }

    /// Its process ended. Whether another one does what it did.
    pub fn ended(&mut self) -> bool {
        self.own.ended();
        self.is_late = true;
        !self.own.is_gone()
    }

    /// Has it show what is asked for, once it is through with what it was given before, and go where that is nothing.
    pub fn goes_on(&mut self, (pump, solving): (&Pump, &mut Solving)) {
        if self.texts.is_empty() {
            if !self.stays {
                self.own.leaves(solving);
                self.is_late = false;
            }
            return;
        }
        let stands = Stands {
            size: size_of(&self.texts),
            scale: 1.0,
            // Each of the texts says what it is on.
            is_dark: false,
        };
        if self.is_late && self.own.stands((pump, solving), stands) && self.own.is_ready(solving) {
            let all = self.texts.iter().map(|(number, of)| of.markup(*number));
            self.own.fill(solving, vec![("", all.collect())], "");
            self.is_late = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lettering::plain;
    use crate::page_view::tests::picture;
    use apiclient_messages::List;
    use apiclient_messages::picture::{Area, Letter, Number};

    fn text(of: &str, fits: Fits) -> Text {
        Text {
            text: of.to_owned(),
            size: 14.0,
            high: 30,
            room: 200,
            ink: INK,
            is_dark: false,
            fits,
            is_address: false,
        }
    }

    #[test]
    fn a_text_is_no_markup_and_has_its_own_direction() {
        let cut = text("3 <\u{645}>", Fits::Cut).markup(7);
        assert_eq!(
            cut,
            "<div id=7 class=cut dir=rtl style='font-size:14px;line-height:30px;max-width:200px;max-height:30px;-webkit-line-clamp:1;\
             color:#202124;background:#fff'>3 &lt;\u{645}&gt;</div>"
        );
        let dark = Text {
            is_dark: true,
            ..text("a", Fits::Cut)
        };
        assert!(dark.markup(7).contains(";color:#e3e3e3;background:#000'>"));
        let begins = |of: Text, with: &str| assert!(of.markup(1).starts_with(with), "{with}");
        begins(
            text("\u{4e2d} \u{645}", Fits::Lines(3)),
            "<div id=1 class=lines dir=ltr ",
        );
        let address = Text {
            is_address: true,
            ..text("\u{645}", Fits::Written)
        };
        begins(address, "<pre id=1 class=written dir=ltr ");
    }

    /// The picture of `page_view` with a line that a renderer says of, 300 pixels wide and in the second row of tiles.
    fn said(number: u32, [right, bottom]: [u32; 2], letters: &[[f32; 2]]) -> Picture {
        let mut of = picture(number, 1000, (0, 0), Vec::new());
        let mut frame = (*of.frame).clone();
        let at = Area {
            left: 10,
            top: 300,
            right,
            bottom,
        };
        let line = told::Line {
            number,
            at,
            letters: letters.len() as u32,
        };
        let letters = letters.iter().map(|[left, right]| Letter {
            left: Number(*left),
            right: Number(*right),
            is_rtl: false,
        });
        frame.lines = List::new(vec![line]).expect("one");
        frame.letters = List::new(letters.collect()).expect("a few");
        of.frame = Arc::new(frame);
        of
    }

    #[test]
    fn what_a_renderer_says_of_a_line_is_held_to_the_text() {
        let mut texts = OwnTexts::default();
        let mut line = |ends: [u32; 2], letters: &[[f32; 2]]| {
            texts.is_laid();
            let own = || text("\u{4e2d}\u{645}", Fits::Written);
            _ = texts.find(Writer::Person, own());
            texts.asks();
            texts.show(Writer::Person, Some(said(1, ends, letters)));
            match texts.find(Writer::Person, own()) {
                Found::There(line) => (line.size, line.letters.map(|all| all.len())),
                _ => panic!("it was drawn"),
            }
        };
        let whole = [[0.0, 14.0], [14.0, 28.0]];
        assert_eq!(line([38, 330], &whole), ([28, 30], Some(2)));
        // It is no larger than the text may be, wherever its renderer has it.
        assert_eq!(line([5000, 9000], &whole), ([200, 30], Some(2)));
        assert_eq!(line([0, 0], &whole), ([0, 0], None));
        for wrong in [
            &whole[..1],
            &[whole[0], whole[1], whole[1]],
            &[whole[0], [14.0, 90.0]],
            &[whole[0], [-3.0, 28.0]],
            &[whole[0], [28.0, 14.0]],
            &[whole[0], [f32::NAN, f32::NAN]],
        ] {
            assert_eq!(line([38, 330], wrong), ([28, 30], None), "{wrong:?}");
        }
    }

    #[test]
    fn a_renderer_is_asked_for_what_is_another() {
        let mut texts = OwnTexts::default();
        let mut pass = |of: &[&str], is_open: bool| {
            texts.is_laid();
            for one in of {
                _ = texts.find(Writer::Person, text(one, Fits::Cut));
            }
            if is_open {
                texts.is_open(Writer::Person);
            }
            let asks = texts.asks().into_iter();
            let numbers = |of: Asked| of.texts.into_iter().map(|(number, _)| number);
            let asks = asks.map(|of| (of.stays, numbers(of).collect::<Vec<_>>()));
            asks.collect::<Vec<_>>()
        };
        assert_eq!(pass(&[], false), []);
        assert_eq!(pass(&["a", "b", "a"], false), [(false, vec![1, 2])]);
        assert_eq!(pass(&["a", "b"], false), []);
        assert_eq!(pass(&["b", "c"], true), [(true, vec![2, 3])]);
        assert_eq!(pass(&["a"], true), [(true, vec![1])]);
        assert_eq!(pass(&[], true), [(true, vec![])]);
        assert_eq!(pass(&[], false), [(false, vec![])]);
    }

    /// While a renderer is at work on what the person changed, the line is as it was, and without one it is drawn by the faces of the browser.
    #[test]
    fn a_line_goes_on_without_a_renderer() {
        let mut texts = OwnTexts::default();
        let own = plain(14.0);
        let mut shape = |of: &str| texts.shape(own, Writer::Person, text(of, Fits::Written));
        assert_eq!(shape("ab").map(|of| of.carets().len()), Some(3));
        assert!(shape("a\u{4e2d}").is_none());
        // So long a text has no place for each of its letters.
        let long = "\u{4e2d}".repeat(LETTERS + 1);
        assert_eq!(shape(&long).map(|of| of.carets().len()), Some(LETTERS + 2));
        _ = texts.show(Writer::Person, None);
        let shape = texts.shape(own, Writer::Person, text("a\u{4e2d}", Fits::Written));
        assert!(shape.is_some_and(|of| of.picture.is_none() && of.carets().len() == 3));
    }
}
