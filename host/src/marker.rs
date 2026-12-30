//! Markers: a few words on a colour that the person gives an exact origin (HTML §7.1.1 Origins), kept in the profile until they take them away. The
//! browser draws one right before the address of a page of that origin, by the zone's record of the document, in the same frame as the address, and
//! on the page's tab its colour. No page hears of one, and the process that draws letters which the browser's own faces lack is the one of the
//! person's own words (own_text.rs).
//!
//! Residual. Not covered: the other places where the browser names an origin, which are the questions of pages and the solver panel. The next diffs build:
//! the marker in page_dialog.rs beside the title, and in the panel's rows from `MarkerStore::of`. Absence shows as: an origin there without the
//! marker that its address has.

use std::collections::BTreeMap;
use std::path::PathBuf;

use apiclient_sandbox::os_crypt::{Keys, NoKey};
use apiclient_seal::profile_files::{Standing, StoreFile, With};
use raster::path::{Area, Rect};

use crate::lettering::{Color, Sheet};
use crate::permission_store::PermittedOrigin;
use crate::screen::{FAINT, INK, PAPER, Parts};
use crate::text_edit::TextEdit;

/// The colours, by the names that the file has: the ground of the words, and what is drawn on a page's tab and around them.
const COLOURS: [(&str, Color, Color); 8] = [
    (
        "blue",
        Color(0x00d2_e3fc, 0x0028_4777),
        Color(0x001a_73e8, 0x008a_b4f8),
    ),
    (
        "red",
        Color(0x00fa_d2cf, 0x0070_302a),
        Color(0x00d9_3025, 0x00f2_8b82),
    ),
    (
        "yellow",
        Color(0x00fe_efc3, 0x005f_4a12),
        Color(0x00f2_9900, 0x00fd_d663),
    ),
    (
        "green",
        Color(0x00ce_ead6, 0x0025_5232),
        Color(0x001e_8e3e, 0x0081_c995),
    ),
    (
        "pink",
        Color(0x00fd_cfe8, 0x0070_2a55),
        Color(0x00d0_1884, 0x00ff_8bcb),
    ),
    (
        "purple",
        Color(0x00e9_d2fd, 0x0052_357a),
        Color(0x0093_34e6, 0x00c5_8af9),
    ),
    (
        "cyan",
        Color(0x00cb_f0f8, 0x0018_5259),
        Color(0x0007_8387, 0x0078_d9ec),
    ),
    (
        "grey",
        Color(0x00da_dce0, 0x004a_4d51),
        Color(0x005f_6368, 0x00da_dce0),
    ),
];

/// The most characters that one has.
const LONGEST: usize = 40;

/// One of `COLOURS` by its place.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Colour(usize);

impl Colour {
    pub fn all() -> impl Iterator<Item = Colour> {
        (0..COLOURS.len()).map(Colour)
    }

    pub fn ground(self) -> Color {
        COLOURS[self.0].1
    }

    pub fn strong(self) -> Color {
        COLOURS[self.0].2
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Marker {
    pub text: String,
    pub colour: Colour,
}

impl Marker {
    /// None for a text that has nothing to be seen.
    fn new(text: &str, colour: Colour) -> Option<Marker> {
        let text = text.replace(char::is_control, " ");
        let words: Vec<&str> = text.split_whitespace().collect();
        let text: String = words.join(" ").chars().take(LONGEST).collect();
        (!text.is_empty()).then_some(Marker { text, colour })
    }
}

const MAGIC: &str = "apiclient-markers/1";

/// Those of the profile, in one file (apiclient_seal::profile_files), a line for each.
pub struct MarkerStore {
    file: StoreFile,
    all: BTreeMap<PermittedOrigin, Marker>,
}

impl MarkerStore {
    /// Those kept at `path`, which need not exist yet.
    pub fn at(path: PathBuf, with: With<'_>) -> MarkerStore {
        let one = |line: &str| {
            let fields: Vec<&str> = line.split('\t').collect();
            let [origin, colour, text] = fields[..] else {
                return None;
            };
            let colour = COLOURS.iter().position(|(name, ..)| *name == colour)?;
            let marker = Marker::new(text, Colour(colour)).filter(|of| of.text == text)?;
            Some((PermittedOrigin::read(origin)?, marker))
        };
        let reads = |text: &str| {
            let mut lines = text.lines();
            lines.next().filter(|first| *first == MAGIC)?;
            lines.map(one).collect::<Option<_>>()
        };
        let (file, all) = StoreFile::open(path, with, reads);
        MarkerStore {
            file,
            all: all.unwrap_or_default(),
        }
    }

    pub fn all(&self) -> impl Iterator<Item = (&PermittedOrigin, &Marker)> {
        self.all.iter()
    }

    /// No origin has one any more.
    pub fn clears(&mut self, keys: &Result<Keys, NoKey>) {
        self.all.clear();
        self.file.clears(keys);
    }

    pub fn standing(&self) -> Standing {
        self.file.standing()
    }

    pub fn of(&self, origin: &PermittedOrigin) -> Option<&Marker> {
        self.all.get(origin)
    }

    /// The person has written this for an origin, or nothing, by which it has none any more.
    pub fn marks(&mut self, origin: PermittedOrigin, marker: Option<Marker>) {
        let is_same = self.all.get(&origin) == marker.as_ref();
        match marker {
            Some(marker) => _ = self.all.insert(origin, marker),
            None => _ = self.all.remove(&origin),
        }
        if !is_same {
            self.keep();
        }
    }

    fn keep(&self) {
        let mut text = format!("{MAGIC}\n");
        for (origin, of) in &self.all {
            let (colour, ..) = COLOURS[of.colour.0];
            text += &format!("{origin}\t{colour}\t{}\n", of.text);
        }
        self.file.is(text);
    }
}

/// One that the person writes, for the origin of the page that they had before them as they began.
pub struct Marking {
    pub origin: PermittedOrigin,
    pub field: TextEdit,
    colour: Colour,
}

impl Marking {
    pub fn of(store: &MarkerStore, origin: PermittedOrigin) -> Marking {
        let was = store.of(&origin);
        Marking {
            field: TextEdit::of_all(was.map_or("", |of| &of.text)),
            colour: was.map(|of| of.colour).unwrap_or_default(),
            origin,
        }
    }

    pub fn has(&mut self, colour: Colour) {
        self.colour = colour;
    }

    pub fn ends(self, store: &mut MarkerStore) {
        store.marks(self.origin, Marker::new(&self.field.text, self.colour));
    }
}

/// What the window shows of it before the address.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Shown {
    /// The page has an origin, which has no marker.
    None,
    Has(Marker),
    Written(TextEdit, Colour),
}

impl Shown {
    pub fn of(store: &MarkerStore, origin: &PermittedOrigin, marking: Option<&Marking>) -> Shown {
        match (marking, store.of(origin)) {
            (Some(of), _) => Shown::Written(of.field.clone(), of.colour),
            (None, Some(marker)) => Shown::Has(marker.clone()),
            (None, None) => Shown::None,
        }
    }
}

/// The colours to choose from, below the one that is written and over the page.
pub struct Layout {
    sheet: Sheet,
    frame: Rect,
    places: Vec<(Rect, Colour)>,
}

const PAD: f32 = 6.0;
const EACH: f32 = 26.0;

impl Layout {
    /// `below`: where the words are written.
    pub fn of(colour: Colour, below: Rect, window: Parts) -> Layout {
        let by = window.scale as f32;
        let frame = Rect {
            left: below.left,
            top: (below.bottom + 6.0 * by).round(),
            right: (below.left + (2.0 * PAD + COLOURS.len() as f32 * EACH) * by).round(),
            bottom: (below.bottom + (6.0 + 2.0 * PAD + EACH) * by).round(),
        };
        let mut sheet = Sheet::of(window.is_dark);
        sheet.fill_round(frame, [8.0 * by; 2], PAPER);
        sheet.frame_round(frame, 8.0 * by, by, FAINT);
        let mut places = Vec::new();
        for of in Colour::all() {
            let left = frame.left + (PAD + of.0 as f32 * EACH) * by;
            let place = Rect {
                left,
                top: frame.top + PAD * by,
                right: left + EACH * by,
                bottom: frame.bottom - PAD * by,
            };
            places.push((place, of));
            let inner = |by: f32| Rect {
                left: place.left + by,
                top: place.top + by,
                right: place.right - by,
                bottom: place.bottom - by,
            };
            let disc = inner(5.0 * by);
            let radius = (disc.bottom - disc.top) / 2.0;
            sheet.fill_round(disc, [radius; 2], of.strong());
            if of == colour {
                let ring = inner(2.0 * by);
                sheet.frame_round(ring, (ring.bottom - ring.top) / 2.0, 1.5 * by, INK);
            }
        }
        Layout {
            sheet,
            frame,
            places,
        }
    }

    pub fn holds(&self, at: (f64, f64)) -> bool {
        holds(&self.frame, at)
    }

    pub fn at(&self, at: (f64, f64)) -> Option<Colour> {
        let on = self.places.iter().find(|(area, _)| holds(area, at));
        on.map(|(_, colour)| *colour)
    }

    /// Draws it over a window so many pixels wide.
    pub fn paint(&self, target: &mut [u32], width: u32) {
        let height = target.len() as u32 / width.max(1);
        let side = |v: f32, most: u32| (v.round().max(0.0) as u32).min(most) as i32;
        let whole = Area {
            left: side(self.frame.left, width),
            top: side(self.frame.top, height),
            right: side(self.frame.right, width),
            bottom: side(self.frame.bottom, height),
        };
        self.sheet.draw(target, width, whole);
    }
}

fn holds(area: &Rect, (x, y): (f64, f64)) -> bool {
    (f64::from(area.left)..f64::from(area.right)).contains(&x)
        && (f64::from(area.top)..f64::from(area.bottom)).contains(&y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_sessions::Sessions;

    fn origin(text: &str) -> PermittedOrigin {
        PermittedOrigin::read(text).expect("an origin")
    }

    #[test]
    fn what_was_written_is_there_again_for_that_origin_alone() {
        let mut sessions = Sessions::new("markers");
        let mut store = sessions.next(MarkerStore::at);
        let own = origin("https://a.test");
        let write = |store: &mut MarkerStore, text: &str| {
            let mut of = Marking::of(store, own.clone());
            of.field = TextEdit::of(text);
            of.has(Colour(3));
            of.ends(store);
        };
        write(&mut store, " my\tbank \u{202E}1\n");
        let mut store_again = sessions.next(MarkerStore::at);
        let marker = Marker {
            text: "my bank \u{202E}1".to_owned(),
            colour: Colour(3),
        };
        assert_eq!(store_again.of(&own), Some(&marker));
        for other in ["http://a.test", "https://a.test:8443", "https://b.a.test"] {
            assert_eq!(store_again.of(&origin(other)), None, "{other}");
        }
        assert_eq!(Marking::of(&store_again, own.clone()).colour, Colour(3));
        write(&mut store_again, " \u{0}");
        assert_eq!(sessions.next(MarkerStore::at).of(&own), None);
    }
}
