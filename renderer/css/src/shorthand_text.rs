//! cssom-1 §6.7.2 "serialize a CSS value" of a shorthand: its text by those of its longhands. What is left out where, and which
//! values no shorthand can say, are Chrome 159's, by asking it.

use crate::declaration::Initials;
use crate::keywords::kw;
use crate::properties::{Fill, Property, Shorthand};
use crate::value::{Item, Values};
use crate::value_text::{behind, write};
use renderer_content::store::Store;

/// The longhands' values in the order of the table's row.
pub struct Longhands<'a> {
    pub store: &'a Store,
    pub values: &'a Values,
    pub shorthand: &'static Shorthand,
    pub items: Vec<&'a [Item]>,
    /// They are computed values, of which Chrome 159 writes other parts than of specified ones.
    pub computed: bool,
}

/// The parts that are there, with a space between.
fn spaced(parts: &[&str]) -> String {
    let parts: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    parts.join(" ")
}

/// Four values as one to four.
fn sides(four: &[String]) -> String {
    let mut count = 4;
    while count > 1 && four[count - 1] == four[if count > 2 { count - 3 } else { 0 }] {
        count -= 1;
    }
    four[..count].join(" ")
}

/// Whether a value is one keyword, and that one.
fn is(items: &[Item], keyword: crate::keywords::Keyword) -> bool {
    *items == [Item::Keyword(keyword)]
}

impl Longhands<'_> {
    fn text_of(&self, items: &[Item]) -> String {
        String::from_utf16_lossy(&write(self.store, self.values, items))
    }

    /// The initial value's text of the longhand at this place of the row.
    fn initial(&self, place: usize) -> String {
        let initials = Initials::get(self.store);
        let property = Property(self.shorthand.longhands()[place]);
        String::from_utf16_lossy(&write(
            self.store,
            &initials.values,
            initials.items(property.0),
        ))
    }

    /// A longhand's text, or nothing where it is what the shorthand resets it to.
    fn own(&self, place: usize) -> String {
        let text = self.text_of(self.items[place]);
        if is(self.items[place], kw::INITIAL) || text == self.initial(place) {
            return String::new();
        }
        text
    }

    fn own_all(&self) -> Vec<String> {
        (0..self.items.len()).map(|place| self.own(place)).collect()
    }

    /// Those that nothing in the shorthand's value can set have to be as it resets them.
    fn is_reset(&self, from: usize) -> bool {
        (from..self.items.len()).all(|place| self.own(place).is_empty())
    }

    /// The text, or none where the shorthand cannot say what its longhands do.
    pub fn text(&self) -> Option<String> {
        let first = self.items[0];
        let wide = |items: &[Item]| matches!(*items, [Item::Keyword(k)] if k < kw::DEFAULT);
        if wide(first) && self.items.iter().all(|items| *items == first) {
            return Some(self.text_of(first));
        }
        let bad = |items: &&[Item]| {
            // `initial` says that the shorthand did not name the longhand, where it leaves such ones so.
            let unnamed = matches!(self.shorthand.fill, Fill::Greedy | Fill::Background)
                && is(items, kw::INITIAL);
            wide(items) && !unnamed || matches!(items[..], [Item::Tokens(_) | Item::Shorthand(..)])
        };
        if self.items.iter().any(bad) {
            return None;
        }
        // Rows of one kind are written once.
        let times = usize::from(self.shorthand.times);
        let size = if times > 1 {
            3.min(self.items.len() / times)
        } else {
            self.items.len()
        };
        let size = if self.shorthand.fill == Fill::Insets {
            4
        } else {
            size
        };
        let texts: Vec<String> = self.items.iter().map(|items| self.text_of(items)).collect();
        if (size..size * times).any(|place| texts[place] != texts[place - size])
            || !self.is_reset(size * times)
        {
            return None;
        }
        let own = self.own_all();
        let own = &own[..size];
        let either = |text: String, other: &str| {
            if text.is_empty() {
                other.to_string()
            } else {
                text
            }
        };
        let texts = &texts[..size];
        if self.computed
            && let Some(text) = self.whole(texts, own)
        {
            return Some(text);
        }
        match self.shorthand.fill {
            Fill::Sides if size == 4 => Some(sides(texts)),
            Fill::Sides => texts
                .iter()
                .all(|text| *text == texts[0])
                .then(|| texts[0].clone()),
            Fill::Pair if texts[0] == texts[1] => Some(texts[0].clone()),
            Fill::Pair => Some(texts.join(" ")),
            Fill::Insets if texts.iter().all(|text| *text == texts[0]) => Some(texts[0].clone()),
            Fill::Insets => Some(format!(
                "{} {} / {} {}",
                texts[0], texts[1], texts[2], texts[3]
            )),
            Fill::Radius => Some(self.radius()),
            Fill::Greedy => self.greedy(texts),
            Fill::Parts => self.parts(texts, own),
            Fill::Layers | Fill::Transition | Fill::Ranges => self.layers(),
            Fill::Background => self.background(),
            Fill::Flex => Some(texts.join(" ")),
            Fill::Font => self.font(texts, own, false),
            Fill::Synthesis => {
                let names = ["weight", "style", "small-caps"];
                let named: Vec<&str> = (0..3)
                    .filter(|i| texts[*i] == "auto")
                    .map(|i| names[i])
                    .collect();
                Some(either(named.join(" "), "none"))
            }
            Fill::Lines => Some(self.lines(texts)),
            Fill::Grid => self.grid(texts, own),
        }
    }

    /// The text of computed values where it says all of them, whatever the initial ones are.
    fn whole(&self, texts: &[String], own: &[String]) -> Option<String> {
        let all: Vec<&str> = texts.iter().map(String::as_str).collect();
        Some(match self.shorthand.name {
            "border" | "border-top" | "border-right" | "border-bottom" | "border-left"
            | "border-block" | "border-inline" | "flex-flow" => spaced(&all),
            "grid" => {
                // The rows are first.
                let mut all = all.clone();
                let at = |name: &str| self.shorthand.longhands.iter().position(|n| *n == name);
                if let (Some(rows), Some(columns)) = (at("grid-auto-rows"), at("grid-auto-columns"))
                    && columns < rows
                {
                    all.swap(rows, columns);
                }
                all.join(" / ")
            }
            "offset" => {
                let [position, path, distance, rotate, anchor] = &all[..] else {
                    return None;
                };
                let position = if *position == "normal" { "" } else { position };
                let text = spaced(&[position, path, distance, rotate]);
                match *anchor {
                    "auto" => text,
                    anchor => format!("{text} / {anchor}"),
                }
            }
            "border-image" | "-webkit-mask-box-image" | "-webkit-border-image" => {
                let [source, slice, width, outset, repeat] = &all[..] else {
                    return None;
                };
                if *source == "none" {
                    return Some("none".into());
                }
                format!("{source} {slice} / {width} / {outset} {repeat}")
            }
            "font" => {
                let place = |name: &str| self.shorthand.longhands.iter().position(|n| *n == name);
                let weight = place("font-weight")?;
                let mut texts = texts.to_vec();
                let mut own = own.to_vec();
                if texts[weight] == "400" {
                    own[weight].clear();
                }
                let stretch = place("font-stretch")?;
                // Only a share that has a keyword is written.
                const SHARES: [(&str, &str); 9] = [
                    ("50%", "ultra-condensed"),
                    ("62.5%", "extra-condensed"),
                    ("75%", "condensed"),
                    ("87.5%", "semi-condensed"),
                    ("100%", ""),
                    ("112.5%", "semi-expanded"),
                    ("125%", "expanded"),
                    ("150%", "extra-expanded"),
                    ("200%", "ultra-expanded"),
                ];
                let share = SHARES.iter().find(|(share, _)| *share == texts[stretch])?;
                own[stretch] = share.1.into();
                texts[stretch] = share.1.into();
                return self.font(&texts, &own, true);
            }
            _ => return None,
        })
    }

    /// Of these all is written that the value named.
    fn greedy(&self, texts: &[String]) -> Option<String> {
        if self.shorthand.name == "-webkit-mask-box-image" && !self.computed {
            return None;
        }
        let named = |i: &usize| !is(self.items[*i], kw::INITIAL);
        let mut named: Vec<usize> = (0..texts.len()).filter(named).collect();
        // Of these two the parts that say nothing are left out, but for one where it is all.
        let rest = match self.shorthand.name {
            "text-decoration" => Some("none"),
            "text-wrap" => Some("wrap"),
            _ => None,
        };
        if let Some(rest) = rest {
            named.retain(|i| !self.own(*i).is_empty());
            if named.is_empty() {
                return Some(rest.into());
            }
        }
        let parts: Vec<&str> = named.iter().map(|i| texts[*i].as_str()).collect();
        Some(spaced(&parts))
    }

    fn parts(&self, texts: &[String], own: &[String]) -> Option<String> {
        let or = |text: String, other: &str| {
            Some(if text.is_empty() {
                other.to_string()
            } else {
                text
            })
        };
        let parts: Vec<&str> = own.iter().map(String::as_str).collect();
        match self.shorthand.name {
            "border" | "border-block" | "border-inline" => {
                let text = spaced(&parts);
                (!text.is_empty()).then_some(text)
            }
            "border-top" | "border-right" | "border-bottom" | "border-left" => {
                let text = spaced(&parts);
                (!text.is_empty()).then_some(text)
            }
            "border-image" => {
                if own[1..].iter().all(String::is_empty) {
                    return Some(texts[0].clone());
                }
                let [source, slice, width, outset, repeat] = texts else {
                    return None;
                };
                Some(format!("{source} {slice} / {width} / {outset} {repeat}"))
            }
            "columns" => {
                let height = if own[2].is_empty() {
                    String::new()
                } else {
                    format!(" / {}", own[2])
                };
                let columns = spaced(&parts[..2]);
                or(columns, "auto").map(|columns| columns + &height)
            }
            "container" => Some(match own[1].as_str() {
                "" => texts[0].clone(),
                kind => format!("{} / {kind}", texts[0]),
            }),
            "font-variant" if texts[0] == "none" => (self.is_reset(1)).then(|| "none".into()),
            "font-variant" => {
                let order = [
                    "ligatures",
                    "caps",
                    "alternates",
                    "numeric",
                    "east-asian",
                    "position",
                    "emoji",
                ];
                let place = |end: &&str| {
                    self.shorthand
                        .longhands
                        .iter()
                        .position(|name| name.ends_with(*end))
                };
                let parts: Vec<&str> = order
                    .iter()
                    .filter_map(place)
                    .map(|place| parts[place])
                    .collect();
                or(spaced(&parts), "normal")
            }
            "flex-flow" => or(spaced(&parts), "row"),
            "position-try" => or(spaced(&[parts[0], &texts[1]]), "none"),
            "offset" => {
                let rest = !own[2].is_empty() || !own[3].is_empty();
                let path = if rest { texts[1].as_str() } else { parts[1] };
                let text = spaced(&[parts[0], path, parts[2], parts[3]]);
                let text = if text.is_empty() {
                    "normal".to_string()
                } else {
                    text
                };
                Some(match parts[4] {
                    "" => text,
                    anchor => format!("{text} / {anchor}"),
                })
            }
            "text-box" => Some(match (texts[0].as_str(), texts[1].as_str()) {
                ("none", "auto") => "normal".into(),
                (trim, "auto") => trim.into(),
                ("trim-both", edge) => edge.into(),
                (trim, edge) => format!("{trim} {edge}"),
            }),
            "white-space" => Some(match (texts[0].as_str(), texts[1].as_str()) {
                ("collapse", "wrap") => "normal".into(),
                ("collapse", "nowrap") => "nowrap".into(),
                ("preserve", "nowrap") => "pre".into(),
                ("preserve", "wrap") => "pre-wrap".into(),
                ("preserve-breaks", "wrap") => "pre-line".into(),
                (collapse, "wrap") => collapse.into(),
                (collapse, mode) => format!("{collapse} {mode}"),
            }),
            _ => or(spaced(&parts), &texts[0]),
        }
    }

    /// The corners' radii across, and behind the slash those down where they are others.
    fn radius(&self) -> String {
        let half = |second: bool| -> Vec<String> {
            let radius = |items: &&[Item]| {
                let first = behind(items, 0);
                let second = second && first < items.len();
                self.text_of(if second {
                    &items[first..]
                } else {
                    &items[..first]
                })
            };
            self.items.iter().map(radius).collect()
        };
        let (across, down) = (half(false), half(true));
        if across == down {
            sides(&across)
        } else {
            format!("{} / {}", sides(&across), sides(&down))
        }
    }

    /// Each longhand's list, a text for each of its values.
    fn lists(&self) -> Vec<Vec<String>> {
        let list = |items: &&[Item]| {
            let (mut parts, mut start, mut at) = (Vec::new(), 0, 0);
            while at < items.len() {
                if items[at] == Item::Comma {
                    parts.push(self.text_of(&items[start..at]));
                    start = at + 1;
                }
                at = behind(items, at);
            }
            parts.push(self.text_of(&items[start..]));
            parts
        };
        self.items.iter().map(list).collect()
    }

    fn layers(&self) -> Option<String> {
        let name = self.shorthand.name;
        let lists = self.lists();
        let count = lists.iter().map(Vec::len).max()?;
        let initial: Vec<String> = (0..lists.len()).map(|place| self.initial(place)).collect();
        let place = |wanted: &str| {
            self.shorthand
                .longhands
                .iter()
                .position(|name| name.ends_with(wanted))
        };
        // Chrome 159 writes lists of other lengths for some of them.
        let uneven = matches!(
            name,
            "animation" | "transition" | "background-position" | "mask-position"
        );
        if !uneven && lists.iter().any(|list| list.len() != count) {
            return None;
        }
        let mut layers = Vec::new();
        for layer in 0..count {
            let at = |place: usize| lists[place].get(layer).map_or("", String::as_str);
            let own = |place: usize| {
                if at(place) == initial[place] {
                    ""
                } else {
                    at(place)
                }
            };
            layers.push(match name {
                "animation" => {
                    // What the shorthand resets alone it cannot say.
                    if !self.is_reset(place("timeline")?) {
                        return None;
                    }
                    let taken = taken_for(at(7));
                    // A time is the duration first, and a word that is a name as well the other first.
                    let is_said = |place| {
                        !self.computed || place == 0 && !own(2).is_empty() || taken == Some(place)
                    };
                    let part = |place| {
                        if is_said(place) {
                            match at(place) {
                                "auto" if self.computed => "0s",
                                text => text,
                            }
                        } else {
                            own(place)
                        }
                    };
                    let parts: Vec<&str> = (0..8).map(part).collect();
                    let text = spaced(&parts);
                    if text.is_empty() { "none".into() } else { text }
                }
                "transition" => {
                    let parts = [
                        "property",
                        "duration",
                        "timing-function",
                        "delay",
                        "behavior",
                    ];
                    let parts: Option<Vec<usize>> = parts.iter().map(|p| place(p)).collect();
                    let parts = parts?;
                    let part = |(i, place): (usize, &usize)| {
                        let is_said = self.computed && i == 1 && !own(parts[3]).is_empty();
                        if is_said { at(*place) } else { own(*place) }
                    };
                    let parts: Vec<&str> = parts.iter().enumerate().map(part).collect();
                    let text = spaced(&parts);
                    if text.is_empty() { "all".into() } else { text }
                }
                "background-position" | "mask-position" => spaced(&[at(0), at(1)]),
                "scroll-timeline" | "view-timeline" => {
                    let rest: Vec<&str> = (1..lists.len()).map(own).collect();
                    spaced(&[at(0), &spaced(&rest)])
                }
                "column-rule" | "row-rule" | "rule" => {
                    let text = spaced(&[own(0), own(1), own(2)]);
                    if text.is_empty() {
                        "medium".into()
                    } else {
                        text
                    }
                }
                "timeline-trigger" => return None,
                // A range, whose end is not written where the start says it.
                _ => {
                    let (start, end) = (at(0), at(1));
                    let named = start
                        .split(' ')
                        .next()
                        .filter(|word| word.starts_with(char::is_alphabetic));
                    if end == named.unwrap_or("normal") {
                        start.into()
                    } else {
                        format!("{start} {end}")
                    }
                }
            });
        }
        Some(layers.join(", "))
    }

    /// css-backgrounds-3 §2.10, and css-masking-1 §7.10 for masks.
    fn background(&self) -> Option<String> {
        let lists = self.lists();
        let of = |wanted: &str| {
            self.shorthand
                .longhands
                .iter()
                .position(|name| name.ends_with(wanted))
        };
        let count = lists[0].len();
        let color = of("background-color");
        let longer =
            |(place, list): (usize, &Vec<String>)| Some(place) != color && list.len() > count;
        if lists.iter().enumerate().any(longer) {
            return None;
        }
        let mut layers = Vec::new();
        for layer in 0..count {
            let at = |wanted: &str| {
                of(wanted)
                    .and_then(|p| lists[p].get(layer))
                    .map_or("", String::as_str)
            };
            let own = |wanted: &str| {
                let is = of(wanted).is_some_and(|p| {
                    let text = at(wanted);
                    text == "initial" || text == self.initial(p)
                });
                if is { "" } else { at(wanted) }
            };
            let size = own("-size");
            let place = spaced(&[at("position-x"), at("position-y")]);
            let place = match size {
                "" if place == "0% 0%" => String::new(),
                "" => place,
                size => format!("{place} / {size}"),
            };
            let (origin, clip) = (at("-origin"), at("-clip"));
            let boxes = if own("-origin").is_empty() && own("-clip").is_empty() {
                String::new()
            } else if origin == clip {
                origin.into()
            } else if clip == "no-clip" && own("-origin").is_empty() {
                clip.into()
            } else {
                spaced(&[origin, clip])
            };
            let color = if layer + 1 == count {
                color.map_or(String::new(), |place| self.own(place))
            } else {
                String::new()
            };
            let parts = [
                own("-image"),
                &place,
                own("-repeat"),
                own("-attachment"),
                &boxes,
                own("-composite"),
                own("-mode"),
                &color,
            ];
            let text = if self.computed && self.shorthand.name == "background" {
                let place = format!(
                    "{} {} / {}",
                    at("position-x"),
                    at("position-y"),
                    at("-size")
                );
                let color = if color.is_empty() && layer + 1 == count {
                    self.text_of(self.items[of("background-color")?])
                } else {
                    color
                };
                let parts = [
                    &color,
                    at("-image"),
                    at("-repeat"),
                    at("-attachment"),
                    &place,
                    origin,
                    clip,
                ];
                spaced(&parts)
            } else {
                spaced(&parts)
            };
            layers.push(if text.is_empty() { "none".into() } else { text });
        }
        // A colour that is `initial` by itself is no part of the shorthand's.
        if color.is_some_and(|place| is(self.items[place], kw::INITIAL)) {
            return None;
        }
        Some(layers.join(", "))
    }

    /// css-fonts-4 §2.7.
    fn font(&self, texts: &[String], own: &[String], is_known: bool) -> Option<String> {
        let place = |wanted: &str| {
            self.shorthand
                .longhands
                .iter()
                .position(|name| *name == wanted)
        };
        let spoken = [
            "font-style",
            "font-variant-caps",
            "font-weight",
            "font-stretch",
            "font-size",
            "line-height",
            "font-family",
        ];
        let places: Option<Vec<usize>> = spoken.iter().map(|name| place(name)).collect();
        let places = places?;
        if (0..texts.len()).any(|i| !places.contains(&i) && !own[i].is_empty()) {
            return None;
        }
        let [style, caps, weight, stretch, size, height, family] = places[..] else {
            return None;
        };
        // A system font's name is the value of all that it sets.
        if texts[size] == texts[family] {
            return Some(texts[size].clone());
        }
        let is_keyword =
            matches!(self.items[stretch], [Item::Keyword(_)]) || own[stretch].is_empty();
        if !is_keyword && !is_known || !["", "small-caps"].contains(&own[caps].as_str()) {
            return None;
        }
        let stretch = if texts[stretch] == "normal" {
            ""
        } else {
            &own[stretch]
        };
        let size = match own[height].as_str() {
            "" => texts[size].clone(),
            height => format!("{} / {height}", texts[size]),
        };
        Some(spaced(&[
            &own[style],
            &own[caps],
            &own[weight],
            stretch,
            &size,
            &texts[family],
        ]))
    }

    fn lines(&self, texts: &[String]) -> String {
        // The line that a side has where it is not written.
        let other = |place: usize| match *self.items[place] {
            [Item::Ident(_)] => texts[place].as_str(),
            _ => "auto",
        };
        let mut count = texts.len();
        if count == 2 {
            count -= usize::from(texts[1] == other(0));
        } else {
            for (place, of) in [(3, 1), (2, 0), (1, 0)] {
                if count == place + 1 && texts[place] == other(of) {
                    count -= 1;
                }
            }
        }
        texts[..count].join(" / ")
    }

    /// css-grid-2 §7.4 and §7.8: a grid of names, or of rows and columns, one of which may be the implicit one.
    fn grid(&self, texts: &[String], own: &[String]) -> Option<String> {
        let (rows, columns, areas) = (&texts[0], &texts[1], &texts[2]);
        if own.len() > 3 && own[3..].iter().any(|text| !text.is_empty()) {
            let flow = &texts[3];
            let dense = if flow.contains("dense") { " dense" } else { "" };
            let (tracks, other) = if flow.starts_with("column") {
                (4, 5)
            } else {
                (5, 4)
            };
            let template = if tracks == 4 {
                (columns, rows)
            } else {
                (rows, columns)
            };
            if !own[other].is_empty() || template.0 != "none" || areas != "none" {
                return None;
            }
            let auto = spaced(&[&format!("auto-flow{dense}"), &own[tracks]]);
            return Some(if tracks == 4 {
                format!("{rows} / {auto}")
            } else {
                format!("{auto} / {columns}")
            });
        }
        if areas == "none" {
            return Some(if rows == "none" && columns == "none" {
                "none".into()
            } else {
                format!("{rows} / {columns}")
            });
        }
        // Each string stands beside the size of a row.
        if rows == "none" {
            return None;
        }
        let mut strings = self.items[2].iter();
        let mut text = String::new();
        let mut at = 0;
        let row = self.items[0];
        while at < row.len() {
            let end = behind(row, at);
            let own = self.text_of(&row[at..end]);
            let part = match row[at] {
                Item::Names(_) => own,
                Item::Function(name, _)
                    if self.text_of(&row[at..end]).starts_with("repeat(") || name == kw::NONE =>
                {
                    return None;
                }
                _ => {
                    let area = self.text_of(std::slice::from_ref(strings.next()?));
                    if own == "auto" {
                        area
                    } else {
                        format!("{area} {own}")
                    }
                }
            };
            text = spaced(&[&text, &part]);
            at = end;
        }
        if strings.next().is_some() {
            return None;
        }
        match columns.as_str() {
            "none" => Some(text),
            columns if columns.contains("repeat(") || columns.contains("subgrid") => None,
            columns => Some(format!("{text} / {columns}")),
        }
    }
}

/// The place in `animation` that an animation's name would be taken for: css-animations-1 §4.10 has the others read first.
fn taken_for(name: &str) -> Option<usize> {
    let words = [
        (
            1,
            "ease ease-in ease-out ease-in-out linear step-start step-end",
        ),
        (3, "infinite"),
        (4, "normal reverse alternate alternate-reverse"),
        (5, "forwards backwards both"),
        (6, "running paused"),
    ];
    let is_it = |(_, words): &&(usize, &str)| words.split(' ').any(|word| word == name);
    words.iter().find(is_it).map(|(place, _)| *place)
}
