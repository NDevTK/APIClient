//! css-grid-2 §7 Defining the Grid and §8 Placing Grid Items: what the style of a grid container and of an item says, in lists of its own.

use crate::style::{Align, Aligned, Float, Length, aligned, has, is_alone, length, word, words};
use renderer_content::store::Store;
use renderer_css::grammar::Grammar;
use renderer_css::numeric::Unit;
use renderer_css::style::{Computed, Style};
use renderer_css::value::{Item, Values};
use renderer_css::value_text::behind;
use std::sync::Arc;

/// One of the two sizing functions of a track.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Breadth {
    Of(Length),
    Flex(Float),
    Auto,
    MinContent,
    MaxContent,
}

/// §7.2.1 Track Sizes.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Track {
    pub least: Breadth,
    pub most: Breadth,
    /// The argument of `fit-content()`.
    pub fit: Option<Length>,
}

impl Track {
    pub const AUTO: Track = Track {
        least: Breadth::Auto,
        most: Breadth::Auto,
        fit: None,
    };
}

pub type Name = Arc<str>;

/// §7.2.3 `repeat()`: tracks that stand there so many times, and the names of the lines before each and behind the last one.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Run {
    pub times: Times,
    pub tracks: Vec<Track>,
    pub names: Vec<Vec<Name>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Times {
    Of(u32),
    /// `auto-fill`.
    Fill,
    /// `auto-fit`: those that nothing is in are none.
    Fit,
}

/// §7.3 Named Areas: how many cells there are across and down, and of each area its name and its lines, first those across.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub struct Areas {
    pub count: [u32; 2],
    pub named: Vec<(Name, [[u32; 2]; 2])>,
}

/// The style of a grid container. Of two, the first is that of the columns.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Grid {
    pub template: [Vec<Run>; 2],
    pub auto: [Vec<Track>; 2],
    pub areas: Areas,
    /// §7.7 `grid-auto-flow`.
    pub by_column: bool,
    pub is_dense: bool,
    /// `justify-content` and `align-content`, and then `justify-items` and `align-items`.
    pub content: [Aligned; 2],
    pub items: [Aligned; 2],
    pub gaps: [Length; 2],
    /// Which of them are `normal`: in a subgrid those of the grid around it.
    pub is_gap_normal: [bool; 2],
    /// §7.2.5: along an axis that asks to be a part of the grid around it the names of its lines, each before a track of no size.
    pub subgrid: [Option<Vec<Run>>; 2],
    /// A containment has it be no part of another: css-contain-2 §3.3, and as in Chrome 159 that of painting and any container for sizes.
    pub is_apart: bool,
}

/// §8.3 Line-based Placement.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub enum GridLine {
    #[default]
    Auto,
    /// A name alone: that of an area, or of a line.
    Named(Name),
    At(i32, Option<Name>),
    Span(u32, Option<Name>),
}

/// The start and the end of an item along each axis.
pub type Lines = [[GridLine; 2]; 2];

/// §5.3 has a grid end somewhere: as in Chrome 159 no line is further off.
pub const MOST: i32 = 10_000_000;

fn name(store: &Store, item: &Item) -> Option<Name> {
    match item {
        Item::Ident(name) => Some(store.text(*name).to_string().into()),
        // A word that is a keyword elsewhere is a name here.
        Item::Keyword(word) => Some(Grammar::get().keywords.name(*word).into()),
        _ => None,
    }
}

/// The items of a list one after the other, each with those that are in it.
fn parts(items: &[Item]) -> Vec<&[Item]> {
    let (mut parts, mut at) = (Vec::new(), 0);
    while at < items.len() {
        let end = behind(items, at);
        parts.push(&items[at..end]);
        at = end;
    }
    parts
}

fn breadth(values: &Values, items: &[Item]) -> Breadth {
    let own = Computed::of(Values {
        items: items.to_vec(),
        ..values.clone()
    });
    if let Some((number, Unit::Fr)) = own.number() {
        return Breadth::Flex(Float::of(number));
    }
    match words(&own).first().copied() {
        Some("min-content") => Breadth::MinContent,
        Some("max-content") => Breadth::MaxContent,
        Some("auto") => Breadth::Auto,
        _ => length(&own).map_or(Breadth::Auto, Breadth::Of),
    }
}

fn track(values: &Values, items: &[Item]) -> Track {
    let keywords = &Grammar::get().keywords;
    let (called, inner) = match items {
        [Item::Function(word, _), inner @ ..] => (keywords.name(*word), inner),
        _ => ("", items),
    };
    match called {
        "minmax" => {
            let mut both = inner.split(|item| *item == Item::Comma);
            let mut of = || breadth(values, both.next().unwrap_or_default());
            let (least, most) = (of(), of());
            let fit = None;
            Track { least, most, fit }
        }
        "fit-content" => match breadth(values, inner) {
            Breadth::Of(length) => Track {
                fit: Some(length),
                ..Track::AUTO
            },
            _ => Track::AUTO,
        },
        _ => match breadth(values, items) {
            Breadth::Flex(factor) => Track {
                most: Breadth::Flex(factor),
                ..Track::AUTO
            },
            own => Track {
                least: own.clone(),
                most: own,
                fit: None,
            },
        },
    }
}

impl Run {
    fn new(times: Times) -> Run {
        Run {
            times,
            tracks: Vec::new(),
            names: vec![Vec::new()],
        }
    }

    /// A part of a list that is no `repeat()`: a track, or the names of the line that comes next.
    fn put(&mut self, store: &Store, values: &Values, part: &[Item]) {
        if let [Item::Names(_), inner @ ..] = part {
            let last = self.names.last_mut();
            let last = last.expect("there is a line behind the last track");
            last.extend(inner.iter().filter_map(|item| name(store, item)));
        } else {
            self.tracks.push(track(values, part));
            self.names.push(Vec::new());
        }
    }
}

/// How often a `repeat()` repeats, and the list that it does.
fn repeat<'v>(values: &Values, inner: &'v [Item]) -> (Times, &'v [Item]) {
    let comma = inner.iter().position(|item| *item == Item::Comma);
    let (count, rest) = inner.split_at(comma.expect("a count and a list"));
    let times = match count {
        [Item::Keyword(word)] if Grammar::get().keywords.name(*word) == "auto-fit" => Times::Fit,
        [Item::Keyword(_)] => Times::Fill,
        [count, ..] => {
            let count = values.number(*count).map_or(1.0, |(count, _)| count);
            Times::Of(count.clamp(1.0, f64::from(MOST)) as u32)
        }
        [] => Times::Of(1),
    };
    (times, &rest[1..])
}

/// §7.2.5 the `<line-name-list>` behind `subgrid`, or none where the value is another.
fn line_names(store: &Store, value: &Computed) -> Option<Vec<Run>> {
    let all = parts(value.items());
    let Some(([Item::Keyword(word)], all)) = all.split_first() else {
        return None;
    };
    if Grammar::get().keywords.name(*word) != "subgrid" {
        return None;
    }
    let line = |part: &[Item]| -> Vec<Name> {
        let own = part.iter().filter_map(|item| name(store, item));
        own.collect()
    };
    let of = |times: Times, mut names: Vec<Vec<Name>>| {
        let tracks = vec![Track::AUTO; names.len()];
        names.push(Vec::new());
        Run {
            times,
            tracks,
            names,
        }
    };
    let runs = all.iter().map(|part| match part {
        [Item::Function(..), inner @ ..] => {
            let (times, inner) = repeat(value.values(), inner);
            of(times, parts(inner).into_iter().map(line).collect())
        }
        part => of(Times::Of(1), vec![line(part)]),
    });
    Some(runs.collect())
}

/// §7.2: the parts of a `<track-list>` between its repetitions, and those, in none of which is another.
fn template(store: &Store, value: &Computed) -> Vec<Run> {
    let mut runs = Vec::new();
    if words(value).first() == Some(&"none") && value.items().len() == 1 {
        return runs;
    }
    let (values, all) = (value.values(), parts(value.items()));
    let mut run = Run::new(Times::Of(1));
    for part in all {
        match part {
            [Item::Function(word, _), inner @ ..]
                if Grammar::get().keywords.name(*word) == "repeat" =>
            {
                let (times, inner) = repeat(values, inner);
                let mut own = Run::new(times);
                for part in parts(inner) {
                    own.put(store, values, part);
                }
                runs.push(std::mem::replace(&mut run, Run::new(Times::Of(1))));
                runs.push(own);
            }
            part => run.put(store, values, part),
        }
    }
    runs.push(run);
    runs.retain(|run| !run.tracks.is_empty() || run.names.iter().any(|names| !names.is_empty()));
    runs
}

fn areas(value: &Computed) -> Areas {
    let rows = value.items().iter().filter_map(|item| match item {
        Item::String(at) => Some(value.values().texts[*at as usize].to_string()),
        _ => None,
    });
    let mut areas = Areas::default();
    for (row, text) in rows.enumerate() {
        let row = row as u32;
        let is_space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}');
        // Dots end a name as white space does.
        let mut cells: Vec<String> = Vec::new();
        let mut last = ' ';
        for c in text.chars() {
            let kind = |c: char| {
                if is_space(c) {
                    0
                } else {
                    1 + i32::from(c == '.')
                }
            };
            if kind(c) != 0 && kind(c) != kind(last) {
                cells.push(String::new());
            }
            if kind(c) != 0 {
                cells.last_mut().expect("it was begun").push(c);
            }
            last = c;
        }
        areas.count = [areas.count[0].max(cells.len() as u32), row + 1];
        for (column, cell) in cells
            .iter()
            .enumerate()
            .filter(|(_, cell)| !cell.starts_with('.'))
        {
            let column = column as u32;
            match areas.named.iter_mut().find(|(name, _)| **name == **cell) {
                Some((_, [across, down])) => {
                    across[1] = across[1].max(column + 1);
                    down[1] = row + 1;
                }
                None => {
                    let own = [[column, column + 1], [row, row + 1]];
                    areas.named.push((cell.as_str().into(), own));
                }
            }
        }
    }
    areas
}

const TEMPLATES: [&str; 2] = ["grid-template-columns", "grid-template-rows"];

impl Grid {
    pub fn of(store: &Store, style: &Style) -> Grid {
        let normal = (Align::Normal, false);
        let align = |name: &str| aligned(style, name).unwrap_or(normal);
        let flow = words(style.named("grid-auto-flow"));
        let subgrid = TEMPLATES.map(|name| line_names(store, style.named(name)));
        let auto = |name: &str| {
            let value = style.named(name);
            let own = parts(value.items()).into_iter();
            own.map(|part| track(value.values(), part)).collect()
        };
        Grid {
            template: [0, 1].map(|axis: usize| match subgrid[axis] {
                Some(_) => Vec::new(),
                None => template(store, style.named(TEMPLATES[axis])),
            }),
            auto: ["grid-auto-columns", "grid-auto-rows"].map(auto),
            areas: areas(style.named("grid-template-areas")),
            by_column: flow.contains(&"column"),
            is_dense: flow.contains(&"dense"),
            content: ["justify-content", "align-content"].map(align),
            items: ["justify-items", "align-items"].map(align),
            gaps: ["column-gap", "row-gap"]
                .map(|name| length(style.named(name)).unwrap_or(Length::ZERO)),
            is_gap_normal: ["column-gap", "row-gap"].map(|name| word(style, name) == "normal"),
            subgrid,
            is_apart: is_alone(style)
                || has(style, "contain", &["paint"])
                || has(style, "container-type", &["inline-size", "size"]),
        }
    }

    /// Whether a size along an axis is a share of the grid's own.
    pub fn asks(&self, axis: usize) -> bool {
        let asks = |breadth: &Breadth| matches!(breadth, Breadth::Of(length) if length.asks());
        let tracks = self.template[axis].iter().flat_map(|run| &run.tracks);
        self.gaps[axis].asks()
            || tracks.chain(&self.auto[axis]).any(|track| {
                asks(&track.least)
                    || asks(&track.most)
                    || track.fit.as_ref().is_some_and(Length::asks)
            })
    }
}

fn grid_line(store: &Store, value: &Computed) -> GridLine {
    let mut named = None;
    let mut number = None;
    let mut spans = false;
    for item in value.items() {
        match item {
            Item::Numeric(..) | Item::Wide(..) => {
                let of = value.values().number(*item).map(|(number, _)| number);
                number = of.map(|of| of.clamp(-f64::from(MOST), f64::from(MOST)) as i32);
            }
            Item::Keyword(word) => match Grammar::get().keywords.name(*word) {
                "auto" if value.items().len() == 1 => return GridLine::Auto,
                "span" => spans = true,
                _ => named = name(store, item),
            },
            item => named = name(store, item).or(named),
        }
    }
    match (spans, number, named) {
        (true, number, named) => GridLine::Span(number.unwrap_or(1).max(1) as u32, named),
        (false, Some(number), named) => GridLine::At(number, named),
        (false, None, Some(named)) => GridLine::Named(named),
        (false, None, None) => GridLine::Auto,
    }
}

/// `grid-column-start` and the three beside it.
pub fn lines(store: &Store, style: &Style) -> Lines {
    ["column", "row"].map(|axis| {
        ["start", "end"].map(|side| grid_line(store, style.named(&format!("grid-{axis}-{side}"))))
    })
}
