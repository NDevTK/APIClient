//! css-viewport-1 §6 The zoom property: the style that a box is laid out and painted by where its lengths are not those that it computes.
//! A document's own zoom is one as well, by which layout has the pixels of the screen for its unit, so that a line ends at one of these.
//!
//! Residual. Not covered: the lengths of a `clipPath`, a `mask` and a `filter` that an element outside of their drawing names, and a line in a
//! `foreignObject`, which is a pixel of the drawing. The next diff builds: the first with the zoom of the element that names them. Absence
//! shows as: a shadow of a `feDropShadow` that is as near to a box at any zoom.

use crate::grammar::Grammar;
use crate::numeric::Unit;
use crate::properties::LONGHANDS;
use crate::style::{COUNT, Computed, Row, Style, places};
use crate::svg_path;
use crate::value::{Item, Values};
use renderer_base::Text;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

/// The copy of a style or of a row that is made for its zoom, once for all that have it. A copy of what holds it has none yet.
#[derive(Debug)]
pub struct Copy<T>(Mutex<Option<(u64, Weak<T>)>>);

impl<T> Default for Copy<T> {
    fn default() -> Copy<T> {
        Copy(Mutex::new(None))
    }
}

impl<T> Clone for Copy<T> {
    fn clone(&self) -> Copy<T> {
        Copy::default()
    }
}

impl<T> Copy<T> {
    /// That for this zoom, which `make` makes where there is none. A row on elements of several zooms has that which was asked for last.
    fn get(&self, zoom: f64, make: impl FnOnce() -> T) -> Arc<T> {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let of = |(own, copy): &(u64, Weak<T>)| (*own == zoom.to_bits()).then(|| copy.upgrade());
        if let Some(copy) = kept.as_ref().and_then(of).flatten() {
            return copy;
        }
        let made = Arc::new(make());
        *kept = Some((zoom.to_bits(), Arc::downgrade(&made)));
        made
    }
}

impl Style {
    /// The style that its box is laid out and painted by: each length times its zoom.
    pub fn laid(self: &Arc<Style>) -> Arc<Style> {
        if self.zoom == 1.0 {
            return self.clone();
        }
        debug_assert!(self.own.is_none(), "a length is zoomed once");
        let zoom = self.zoom;
        self.copy.get(zoom, || Style {
            rows: std::array::from_fn(|row| zoomed_row(&self.rows[row], row, zoom)),
            own: Some(self.clone()),
            ..(**self).clone()
        })
    }

    /// The style that a script is told of and that others are made from, of which this one may be a copy for a box.
    pub fn computed(self: &Arc<Style>) -> &Arc<Style> {
        self.own.as_ref().unwrap_or(self)
    }
}

fn zoomed_row(from: &Arc<Row>, row: usize, zoom: f64) -> Arc<Row> {
    let is_length = |item: &Item| match item {
        Item::Numeric(Unit::Px, _, digits) => *digits != 0,
        Item::Wide(Unit::Px, _) | Item::String(_) => true,
        // `matrix()` has lengths that are numbers.
        Item::Function(..) => true,
        _ => false,
    };
    if !from.iter().any(|value| value.items().iter().any(is_length)) {
        return from.clone();
    }
    from.copy.get(zoom, || {
        let names = names(row).iter();
        let values = from.iter().zip(names);
        Row::from(
            values
                .map(|(value, name)| zoomed(name, value, zoom))
                .collect::<Vec<Computed>>(),
        )
    })
}

/// The longhands of a row in their order there.
fn names(row: usize) -> &'static [&'static str] {
    static NAMES: OnceLock<[Vec<&'static str>; COUNT]> = OnceLock::new();
    let all = NAMES.get_or_init(|| {
        let mut all: [Vec<&'static str>; COUNT] = Default::default();
        for (one, (row, place)) in LONGHANDS.iter().zip(places()) {
            let row = &mut all[usize::from(*row)];
            assert_eq!(row.len(), usize::from(*place), "they lie in their order");
            row.push(one.name);
        }
        all
    });
    &all[row]
}

fn zoomed(name: &str, value: &Computed, zoom: f64) -> Computed {
    let from = value.values();
    let mut to = Values {
        items: Vec::with_capacity(value.items().len()),
        wide: from.wide.clone(),
        texts: from.texts.clone(),
    };
    // In single floats, by which what is a whole number of pixels on the screen is one.
    let times = |length: f64| f64::from((length * zoom) as f32);
    let is_path = matches!(name, "clip-path" | "offset-path" | "shape-outside");
    for item in value.items() {
        let item = match from.number(*item) {
            Some((length, Unit::Px)) => to.numeric(times(length), Unit::Px),
            _ => match item {
                Item::String(at) if is_path => {
                    let path = path(&from.texts[*at as usize], zoom);
                    path.map_or(*item, |path| Item::String(to.text(path)))
                }
                item => *item,
            },
        };
        to.items.push(item);
    }
    if name == "transform" {
        matrices(&mut to, zoom);
    }
    Computed::of(to)
}

fn path(text: &Text, zoom: f64) -> Option<Text> {
    let units: Vec<u16> = text.units().collect();
    let mut segments = svg_path::parse(&units)?;
    for segment in &mut segments {
        let is_arc = segment.command.eq_ignore_ascii_case(&b'a');
        for (at, argument) in segment.arguments.iter_mut().enumerate() {
            // The turn of an arc and its flags are no lengths.
            if !(is_arc && (2..5).contains(&at)) {
                *argument *= zoom as f32;
            }
        }
    }
    Some(Text::from(svg_path::write(&segments).as_str()))
}

/// css-transforms-2 §7.1: where a matrix shifts is a length, and what it divides by has one below it.
fn matrices(of: &mut Values, zoom: f64) {
    let names = &Grammar::get().keywords;
    let mut at = 0;
    while let Some(Item::Function(name, len)) = of.items.get(at).copied() {
        let (shifts, divides): (&[usize], &[usize]) = match names.name(name) {
            "matrix" => (&[4, 5], &[]),
            "matrix3d" => (&[12, 13, 14], &[3, 7, 11]),
            _ => (&[], &[]),
        };
        let is_number = |item: &Item| matches!(item, Item::Numeric(..) | Item::Wide(..));
        let places: Vec<usize> = (at + 1..=at + len as usize)
            .filter(|at| is_number(&of.items[*at]))
            .collect();
        let each = shifts.iter().map(|at| (*at, zoom));
        for (argument, by) in each.chain(divides.iter().map(|at| (*at, 1.0 / zoom))) {
            let place = places[argument];
            let (number, unit) = of.number(of.items[place]).expect("it is one");
            of.items[place] = of.numeric(number * by, unit);
        }
        at += 1 + len as usize;
    }
}
