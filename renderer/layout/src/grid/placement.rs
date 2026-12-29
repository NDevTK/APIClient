//! css-grid-2 §8 Placing Grid Items: the lines that an item stands between, along each axis. The first line of the explicit grid is 0,
//! and those of the implicit grid before it are negative.
//!
//! Residual. Not covered: a rest within it, though a page decides how many items there are; `dense` remembers where items of the same
//! spans went last, and everything else goes forward only. The next diff builds: the layout of a grid as a record that rests between
//! two items. Absence shows as: a step far longer than its work at a grid of a hundred thousand items.

use super::style::{Areas, Grid, GridLine, Lines, MOST, Name, Run, Times};
use renderer_base::hash::Seeded;
use std::collections::HashMap;

/// The lines of a grid along an axis, as its style says them.
#[derive(Clone)]
pub struct Axis<'a> {
    /// Each with the times that it stands there.
    runs: Vec<(u32, &'a Run)>,
    areas: &'a Areas,
    axis: usize,
    /// How many tracks the explicit grid has.
    pub count: u32,
    /// Of a subgrid, what the grid around it names there: it has no lines but these.
    around: Option<Around>,
}

/// §9: the lines and the areas that the grid around a subgrid names within it, by the subgrid's own numbers.
#[derive(Clone, PartialEq, Eq, Hash, Default, Debug)]
pub struct Around {
    pub lines: Vec<(Name, i32)>,
    pub areas: Vec<(Name, Between)>,
}

/// The first and the last line.
pub type Between = [i32; 2];

/// §8.3 What an item says along an axis: its lines, or how many tracks it goes over wherever that is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Says {
    At(Between),
    Span(u32),
}

impl<'a> Axis<'a> {
    /// `fills`: how many times what is repeated to fill the grid stands there.
    pub fn new(grid: &'a Grid, axis: usize, fills: u32) -> Axis<'a> {
        let times = |run: &Run| match run.times {
            Times::Of(times) => times,
            _ => fills,
        };
        let mut runs = Vec::new();
        let mut count = 0;
        for run in &grid.template[axis] {
            // As in Chrome 159 nothing stands behind the last line.
            let tracks = run.tracks.len() as u32;
            let most = (MOST as u32 - count) / tracks.max(1);
            let times = times(run).min(most);
            count += times * tracks;
            runs.push((times, run));
        }
        Axis {
            runs,
            areas: &grid.areas,
            axis,
            count: count.max(grid.areas.count[axis]),
            around: None,
        }
    }

    /// That of a subgrid of so many tracks.
    pub fn within(grid: &'a Grid, axis: usize, count: u32, around: Around) -> Axis<'a> {
        let runs = grid.subgrid[axis].as_deref().unwrap_or_default();
        let lines = count + 1;
        let own = |run: &Run| run.tracks.len() as u32;
        let others = runs.iter().map(|run| match run.times {
            Times::Of(times) => times.saturating_mul(own(run)),
            _ => 0,
        });
        let left = others.fold(lines, u32::saturating_sub);
        let runs = runs.iter().map(|run| match run.times {
            Times::Of(times) => (times.min(lines), run),
            // As many as there is room for, which may be none.
            _ => (left / own(run).max(1), run),
        });
        Axis {
            runs: runs.collect(),
            areas: &grid.areas,
            axis,
            count,
            around: Some(around),
        }
    }

    /// What a subgrid that goes over these lines hears of their names. `is_turned`: its first line is the last of these.
    pub fn around_of(&self, [start, end]: Between, is_turned: bool) -> Around {
        let own = |line: i32| match is_turned {
            true => end - line,
            false => line - start,
        };
        let is_in = |line: &i32| (start..=end).contains(line);
        let mut lines = Vec::new();
        for (first, times, run) in self.runs() {
            let count = run.tracks.len().max(1) as i32;
            let first = first as i32;
            let from = ((start - first).div_euclid(count) - 1).clamp(0, times as i32);
            let to = ((end - first).div_euclid(count) + 1).clamp(0, times as i32);
            for time in from..to {
                for (at, names) in run.names.iter().enumerate() {
                    let line = first + time * count + at as i32;
                    let names = names
                        .iter()
                        .filter(|_| is_in(&line) && line <= self.count as i32);
                    lines.extend(names.map(|name| (name.clone(), own(line))));
                }
            }
        }
        let areas = self.areas.named.iter().map(|(name, lines)| {
            let [first, last] = lines[self.axis].map(|line| line as i32);
            (name, [first, last.min(self.count as i32)])
        });
        let mut all: Vec<(Name, Between)> = Vec::new();
        let around = self.around.iter();
        let further = around.clone().flat_map(|around| &around.areas);
        for (name, [first, last]) in areas.chain(further.map(|(name, lines)| (name, *lines))) {
            if first < end && last > start {
                let [first, last] = [first.max(start), last.min(end)].map(own);
                all.push((name.clone(), [first.min(last), first.max(last)]));
            }
        }
        let further = around.flat_map(|around| &around.lines);
        let further = further.filter(|(_, line)| is_in(line));
        lines.extend(further.map(|(name, line)| (name.clone(), own(*line))));
        Around { lines, areas: all }
    }

    /// §9: a subgrid has no implicit lines, so what goes further ends at its own.
    fn clamped(&self, [start, end]: Between) -> Between {
        let count = self.count as i32;
        match self.around.is_some() {
            true => {
                let start = start.clamp(0, count - 1);
                [start, end.clamp(start + 1, count)]
            }
            false => [start, end],
        }
    }

    /// The runs with the number of the first track of each.
    pub fn runs(&self) -> impl Iterator<Item = (u32, u32, &'a Run)> + '_ {
        let mut first = 0;
        self.runs.iter().map(move |(times, run)| {
            let own = first;
            first += times * run.tracks.len() as u32;
            (own, *times, *run)
        })
    }

    /// The names that the style gives the lines of its own tracks.
    pub fn names(&self) -> Vec<Vec<Name>> {
        let mut names: Vec<Vec<Name>> = vec![Vec::new()];
        for (_, times, run) in self.runs() {
            for _ in 0..times {
                let [first, rest @ ..] = &run.names[..] else {
                    unreachable!("a line is before the first track");
                };
                let last = names.last_mut().expect("a line is behind the last track");
                last.extend(first.iter().cloned());
                names.extend(rest.iter().cloned());
            }
        }
        names
    }

    /// The lines that have a name, in their order: §7.2.2 and §7.3.2.
    fn named(&self, name: &str) -> Vec<i32> {
        let mut lines: Vec<i32> = Vec::new();
        for (first, times, run) in self.runs() {
            let has = |names: &Vec<Name>| names.iter().any(|own| **own == *name);
            if !run.names.iter().any(has) {
                continue;
            }
            for time in 0..times {
                let first = first + time * run.tracks.len() as u32;
                for (at, _) in run.names.iter().enumerate().filter(|(_, names)| has(names)) {
                    let line = first as i32 + at as i32;
                    if lines.last() != Some(&line) {
                        lines.push(line);
                    }
                }
            }
        }
        let sides = [("-start", 0), ("-end", 1)];
        for (side, end) in sides {
            let Some(area) = name.strip_suffix(side) else {
                continue;
            };
            let own = self.areas.named.iter().find(|(own, _)| **own == *area);
            let own = own.map(|(_, lines)| lines[self.axis][end] as i32);
            let around = self.around.iter().flat_map(|around| &around.areas);
            let around = around.filter(|(own, _)| **own == *area);
            lines.extend(own.into_iter().chain(around.map(|(_, lines)| lines[end])));
        }
        let around = self.around.iter().flat_map(|around| &around.lines);
        let around = around.filter(|(own, _)| **own == *name);
        lines.extend(around.map(|(_, line)| *line));
        lines.sort_unstable();
        lines.dedup();
        if self.around.is_some() {
            lines.retain(|line| (0..=self.count as i32).contains(line));
        }
        lines
    }

    /// The line of a number, counted from the end where it is negative. Of a name that too few have, those outside have it.
    fn line(&self, number: i32, name: Option<&str>) -> i32 {
        let (last, from) = (self.count as i32, number.unsigned_abs() as i32);
        let Some(name) = name else {
            return if number > 0 {
                from - 1
            } else {
                last + 1 - from
            };
        };
        let lines = self.named(name);
        let count = lines.len() as i32;
        match (number > 0, from <= count) {
            (true, true) => lines[from as usize - 1],
            (true, false) => last + from - count,
            (false, true) => lines[(count - from) as usize],
            (false, false) => count - from,
        }
    }

    fn placed(&self, line: &GridLine, side: usize) -> Option<i32> {
        match line {
            GridLine::At(number, name) => Some(self.line(*number, name.as_deref())),
            GridLine::Named(name) => {
                let area = format!("{name}{}", ["-start", "-end"][side]);
                let first = self.named(&area).first().copied();
                Some(first.unwrap_or_else(|| self.line(1, Some(name))))
            }
            _ => None,
        }
    }

    /// The line so many, with a name if one is said, behind a line or before it.
    fn off(&self, from: i32, span: &GridLine, is_behind: bool) -> i32 {
        let GridLine::Span(count, name) = span else {
            return if is_behind { from + 1 } else { from - 1 };
        };
        let count = *count as i32;
        let Some(name) = name else {
            return if is_behind {
                from + count
            } else {
                from - count
            };
        };
        let lines = self.named(name);
        let found: Vec<i32> = match is_behind {
            true => lines.into_iter().filter(|line| *line > from).collect(),
            false => lines
                .into_iter()
                .rev()
                .filter(|line| *line < from)
                .collect(),
        };
        let rest = count - found.len() as i32;
        match (rest <= 0, is_behind) {
            (true, _) => found[count as usize - 1],
            (false, true) => from.max(self.count as i32) + rest,
            (false, false) => from.min(0) - rest,
        }
    }

    /// §8.3.1 Grid Placement Conflict Handling.
    pub fn says(&self, [start, end]: &[GridLine; 2]) -> Says {
        let within = |[start, end]: Between| {
            // One that is outside of what a grid can have is in its last track.
            let start = start.clamp(-MOST, MOST - 1);
            Says::At(self.clamped([start, end.clamp(start + 1, MOST)]))
        };
        let most = match self.around {
            Some(_) => self.count,
            None => MOST as u32,
        };
        match (self.placed(start, 0), self.placed(end, 1)) {
            (Some(start), Some(end)) if start == end => within([start, start + 1]),
            (Some(start), Some(end)) => within([start.min(end), start.max(end)]),
            (Some(start), None) => within([start, self.off(start, end, true)]),
            (None, Some(end)) => within([self.off(end, start, false), end]),
            (None, None) => Says::Span(match (start, end) {
                (GridLine::Span(count, None), _) => (*count).min(most),
                (GridLine::Span(..), _) => 1,
                (_, GridLine::Span(count, None)) => (*count).min(most),
                _ => 1,
            }),
        }
    }

    /// §10.1: the lines of a box that is out of the flow, each where it says one that there is.
    pub fn around(&self, says: &[GridLine; 2], there: Between) -> [Option<i32>; 2] {
        let [start, end] = says;
        let both = match (self.placed(start, 0), self.placed(end, 1)) {
            // As in Chrome 159 the line behind it is the end then, as that of an item is.
            (Some(start), Some(end)) if start == end => [Some(start), Some(start + 1)],
            (Some(start), Some(end)) => [Some(start.min(end)), Some(start.max(end))],
            (Some(from), None) => {
                let is_auto = *end == GridLine::Auto;
                [Some(from), (!is_auto).then(|| self.off(from, end, true))]
            }
            (None, Some(from)) => {
                let is_auto = *start == GridLine::Auto;
                [(!is_auto).then(|| self.off(from, start, false)), Some(from)]
            }
            (None, None) => [None; 2],
        };
        both.map(|line| line.filter(|line| (there[0]..=there[1]).contains(line)))
    }
}

/// Where the items of a grid stand, and from which line to which it goes along each axis.
pub struct Placed {
    pub items: Vec<[Between; 2]>,
    pub grid: [Between; 2],
}

/// The cells that are occupied. `minor` is the axis that a line of cells is filled along: across for `grid-auto-flow: row`.
struct Cells {
    /// Lines along the major axis, and along the minor one.
    taken: Vec<[Between; 2]>,
}

impl Cells {
    /// Those that are in the way of an item, or none.
    fn blocks(&self, major: Between, minor: Between) -> Option<&[Between; 2]> {
        let meet = |a: &Between, b: Between| a[0] < b[1] && b[0] < a[1];
        self.taken
            .iter()
            .find(|[a, b]| meet(a, major) && meet(b, minor))
    }

    /// Those that end before a line are in nobody's way any more.
    fn pass(&mut self, line: i32) {
        self.taken.retain(|[major, _]| major[1] > line);
    }
}

/// The place of the next item along both axes.
#[derive(Clone, Copy)]
struct Cursor {
    major: i32,
    minor: i32,
}

fn over(from: i32, count: u32) -> Between {
    [from, from + count as i32]
}

/// §8.5 Grid Item Placement Algorithm, for items in the order that `order` gives them.
pub fn place(grid: &Grid, axes: &[Axis<'_>; 2], items: &[&Lines]) -> Placed {
    let (minor, major) = if grid.by_column { (1, 0) } else { (0, 1) };
    let says: Vec<[Says; 2]> = items
        .iter()
        .map(|item| [0, 1].map(|axis: usize| axes[axis].says(&item[axis])))
        .collect();
    let mut found: Vec<Option<[Between; 2]>> = vec![None; items.len()];
    let whole = |major_at: Between, minor_at: Between| {
        let mut own = [major_at; 2];
        own[minor] = minor_at;
        own
    };
    let mut ends = [0, 1].map(|axis: usize| [0, axes[axis].count as i32]);
    let mut widest = 0;
    for own in &says {
        for axis in 0..2 {
            if let Says::At([start, end]) = own[axis] {
                ends[axis] = [ends[axis][0].min(start), ends[axis][1].max(end)];
            }
        }
        if let Says::Span(count) = own[minor] {
            widest = widest.max(count);
        }
    }
    let first = Cursor {
        major: ends[major][0],
        minor: ends[minor][0],
    };

    // Step 1: "position anything that's not auto-positioned".
    let mut cells = Cells { taken: Vec::new() };
    for (own, found) in says.iter().zip(&mut found) {
        if let (Says::At(a), Says::At(b)) = (own[major], own[minor]) {
            cells.taken.push([a, b]);
            *found = Some(whole(a, b));
        }
    }
    // Step 2: "process the items locked to a given row".
    let mut rows: HashMap<i32, i32, Seeded> = HashMap::default();
    for (own, found) in says.iter().zip(&mut found) {
        let (Says::At(at), Says::Span(count)) = (own[major], own[minor]) else {
            continue;
        };
        let past = rows.get(&at[0]).copied().filter(|_| !grid.is_dense);
        let mut to = over(past.unwrap_or(first.minor), count);
        while let Some([_, own]) = cells.blocks(at, to) {
            to = over(own[1], count);
        }
        rows.insert(at[0], to[1]);
        cells.taken.push([at, to]);
        ends[minor][1] = ends[minor][1].max(to[1]);
        *found = Some(whole(at, to));
    }
    // Step 3: "determine the columns in the implicit grid".
    ends[minor][1] = ends[minor][1].max(first.minor + widest as i32);
    let last = ends[minor][1];

    // Step 4: "position the remaining grid items".
    let mut cursor = first;
    // Where the last one of the same spans, or of the same place, went: a grid only fills up.
    let mut known: HashMap<(u32, Says), Cursor, Seeded> = HashMap::default();
    for (own, found) in says.iter().zip(&mut found) {
        let Says::Span(down) = own[major] else {
            continue;
        };
        let key = (down, own[minor]);
        if grid.is_dense {
            cursor = known.get(&key).copied().unwrap_or(first);
        }
        let to = match own[minor] {
            Says::At(at) => {
                if !grid.is_dense {
                    cursor.major += i32::from(at[0] < cursor.minor);
                }
                cursor.minor = at[0];
                while let Some([own, _]) = cells.blocks(over(cursor.major, down), at) {
                    cursor.major = own[1];
                }
                at
            }
            Says::Span(count) => loop {
                // Where a whole line of cells has no room the next one is where something in the way ends.
                let is_whole = cursor.minor == first.minor;
                let mut next = i32::MAX;
                let to = loop {
                    let to = over(cursor.minor, count);
                    if to[1] > last {
                        break None;
                    }
                    match cells.blocks(over(cursor.major, down), to) {
                        Some([own, across]) => {
                            next = next.min(own[1]);
                            cursor.minor = across[1];
                        }
                        None => break Some(to),
                    }
                };
                if let Some(to) = to {
                    break to;
                }
                cursor.major = match is_whole && next < i32::MAX {
                    true => next.max(cursor.major + 1),
                    false => cursor.major + 1,
                };
                cursor.minor = first.minor;
            },
        };
        let at = over(cursor.major, down);
        if grid.is_dense {
            known.insert(key, cursor);
        } else {
            cells.pass(cursor.major);
        }
        cells.taken.push([at, to]);
        ends[major][1] = ends[major][1].max(at[1]);
        *found = Some(whole(at, to));
    }
    let within = |lines: [Between; 2]| [0, 1].map(|axis: usize| axes[axis].clamped(lines[axis]));
    let items = found
        .into_iter()
        .map(|own| within(own.expect("each has its place")))
        .collect();
    let grid = [0, 1].map(|axis: usize| match axes[axis].around {
        Some(_) => [0, axes[axis].count as i32],
        None => ends[axis],
    });
    Placed { items, grid }
}
