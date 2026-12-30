//! css-break-3 §2 "box fragments": what a strip has in each column. A box that lies in one column as a whole is the fragment that it was,
//! and one that goes on in the next has a new one for each part of it.

use super::page::{Kind, kind};
use super::{Column, Strip, column_of};
use crate::flow::Layouter;
use crate::fragment::{Away, Cut, Extent, Fragment, FragmentId, Line, Parts, Piece, Point};
use crate::store::{BoxId, Contents};
use crate::unit::LayoutUnit;
use renderer_base::hash::Seeded;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

const ZERO: LayoutUnit = LayoutUnit::ZERO;

/// A box that is being cut.
struct Cutting {
    of: BoxId,
    source: FragmentId,
    /// What is of the column, from its corner.
    from: LayoutUnit,
    to: LayoutUnit,
    /// The number of the column.
    column: usize,
    /// How far down what is higher than a column goes in it.
    over: LayoutUnit,
    spans: Rc<Spans>,
    /// The next child, those that are kept, and the number and place of this one among those of the box around.
    at: usize,
    kept: Vec<(u32, Point, Option<FragmentId>)>,
    number: u32,
    place: Point,
}

/// Where the children of a box are, so that a column looks at none but those near it.
#[derive(Default)]
struct Spans {
    /// From where to where each goes with what it has. One that is out of the flow is where that before it ends.
    each: Vec<[LayoutUnit; 2]>,
    /// The furthest end up to each, and the first top from each on.
    ends: Vec<LayoutUnit>,
    tops: Vec<LayoutUnit>,
}

impl Spans {
    fn new(each: Vec<[LayoutUnit; 2]>) -> Spans {
        let mut ends: Vec<LayoutUnit> = each.iter().map(|[_, end]| *end).collect();
        let mut tops: Vec<LayoutUnit> = each.iter().map(|[top, _]| *top).collect();
        for at in 1..each.len() {
            ends[at] = ends[at].max(ends[at - 1]);
        }
        for at in (1..each.len()).rev() {
            tops[at - 1] = tops[at - 1].min(tops[at]);
        }
        Spans { each, ends, tops }
    }

    /// Those that may be between two places.
    fn near(&self, (from, to): (LayoutUnit, LayoutUnit)) -> Range<usize> {
        let first = self.ends.partition_point(|end| *end < from);
        first..self.tops.partition_point(|top| *top < to).max(first)
    }
}

/// Where something from here to there is, seen from a column that has these ends.
#[derive(PartialEq, Eq)]
enum Lies {
    Within,
    Over,
    Elsewhere,
}

impl Cutting {
    /// What the box ends with is of its last column. `deep`: how far down it goes with what it has.
    fn ends(&self, deep: LayoutUnit) -> (LayoutUnit, LayoutUnit) {
        let from = if self.from <= ZERO {
            -LayoutUnit::MAX
        } else {
            self.from
        };
        let to = if self.to >= deep {
            LayoutUnit::MAX
        } else {
            self.to
        };
        (from, to)
    }

    fn lies(&self, deep: LayoutUnit, [top, end]: [LayoutUnit; 2]) -> Lies {
        let (from, to) = self.ends(deep);
        match (top >= from, end <= to) {
            _ if top >= to || top < from && end <= from => Lies::Elsewhere,
            (true, true) => Lies::Within,
            _ => Lies::Over,
        }
    }
}

/// How far down a box goes with what it has in the flow.
fn deep(fragment: &Fragment) -> LayoutUnit {
    fragment.size[1].max(fragment.broke.deep)
}

impl Layouter {
    /// The columns of a strip.
    pub(super) fn cut_strip(
        &mut self,
        contents: &Contents,
        id: BoxId,
        strip: &Strip,
        columns: &[Column],
    ) -> Vec<FragmentId> {
        let mut known = HashMap::default();
        if let ([row], [column]) = (&strip.rows[..], columns) {
            // What stands behind its last box is not in it.
            let row = row.size.max(column.height);
            let is_all = self.get(strip.fragment).size[1] <= row;
            return vec![match is_all {
                true => strip.fragment,
                false => {
                    let ends = ([ZERO, row], 0);
                    self.cut(contents, (id, strip.fragment), ends, columns, &mut known)
                }
            }];
        }
        let cut = |(number, column): (usize, &Column)| {
            let ends = ([column.from, column.from + column.height], number);
            self.cut(contents, (id, strip.fragment), ends, columns, &mut known)
        };
        columns.iter().enumerate().map(cut).collect()
    }

    /// Where the children of a box are.
    fn spans(&self, contents: &Contents, of: BoxId, source: &Fragment) -> Spans {
        let of = source.grown.map_or(of, |grown| grown.id);
        let mut down = ZERO;
        let span = |(number, at, id): (u32, Point, Option<FragmentId>)| {
            let Some(kid) = id else {
                return [down; 2];
            };
            let boxes = contents.get(of).content.kids().expect("it has boxes");
            let height = match kind(contents.get(boxes[number as usize])) {
                Kind::Whole => self.get(kid).size[1],
                _ => deep(self.get(kid)),
            };
            down = at[1] + height;
            [at[1], down]
        };
        Spans::new(source.numbered().map(span).collect())
    }

    /// The part of a box that a column has. `known`: of the boxes that were cut before.
    fn cut(
        &mut self,
        contents: &Contents,
        (of, source): (BoxId, FragmentId),
        ([from, to], column): ([LayoutUnit; 2], usize),
        columns: &[Column],
        known: &mut HashMap<FragmentId, Rc<Spans>, Seeded>,
    ) -> FragmentId {
        let mut begins =
            |of: BoxId, source: FragmentId, [from, to]: [LayoutUnit; 2], layouter: &Layouter| {
                let fragment = layouter.get(source);
                let spans = known.entry(source);
                let spans =
                    spans.or_insert_with(|| Rc::new(layouter.spans(contents, of, fragment)));
                let mut own = Cutting {
                    of,
                    source,
                    from,
                    to,
                    column,
                    over: ZERO,
                    spans: spans.clone(),
                    at: 0,
                    kept: Vec::new(),
                    number: 0,
                    place: [ZERO; 2],
                };
                own.at = own.spans.near(own.ends(deep(fragment))).start;
                own
            };
        let mut open = vec![begins(of, source, [from, to], self)];
        loop {
            let own = open.last_mut().expect("one is open until all is cut");
            let fragment = self.get(own.source).clone();
            let whole = deep(&fragment);
            let near = own.spans.near(own.ends(whole));
            if near.contains(&own.at) {
                let (number, at, id) = fragment.kid(own.at).expect("each has a span");
                let lies = own.lies(whole, own.spans.each[own.at]);
                own.at += 1;
                let Some(kid) = id else {
                    if lies != Lies::Elsewhere {
                        own.kept.push((number, at, None));
                    }
                    continue;
                };
                let own_id = fragment.grown.map_or(own.of, |grown| grown.id);
                let boxes = contents.get(own_id).content.kids().expect("it has boxes");
                let of = boxes[number as usize];
                let is_high = self.get(kid).broke.tall > own.to - own.from;
                // Columns that stand in these were broken with them: a row of them is in one.
                let is_whole = kind(contents.get(of)) == Kind::Whole
                    || matches!(self.get(kid).parts, Parts::Columns(_));
                let is_cut = (lies == Lies::Over || lies == Lies::Within && is_high) && !is_whole;
                if is_cut {
                    let mut next = begins(of, kid, [own.from - at[1], own.to - at[1]], self);
                    (next.number, next.place) = (number, at);
                    open.push(next);
                } else if lies == Lies::Within || lies == Lies::Over && at[1] >= own.from {
                    own.kept.push((number, at, Some(kid)));
                }
                continue;
            }
            let own = open.pop().expect("it is the last");
            let part = self.part(&fragment, &own, columns);
            let height = part.size[1];
            let id = self.keep(part);
            let Some(around) = open.last_mut() else {
                return id;
            };
            let place = [own.place[0], own.place[1].max(around.from)];
            if height > to - from {
                around.over = around.over.max(place[1] - around.from.or_zero() + height);
            }
            around.kept.push((own.number, place, Some(id)));
        }
    }

    /// The fragment of what a column has of a box.
    fn part(&self, source: &Fragment, own: &Cutting, columns: &[Column]) -> Fragment {
        let whole = source.size[1];
        let from = own.from.or_zero();
        let to = own.to.min(whole).max(from);
        let deep = deep(source);
        let is_in = |y: LayoutUnit| own.lies(deep, [y; 2]) != Lies::Elsewhere;
        let up = |[x, y]: Point| [x, y - from];
        // The lines are one below the other.
        let near = |lines: &[Line]| {
            let (from, to) = own.ends(deep);
            let first = lines.partition_point(|line| line.top < from);
            first..lines.partition_point(|line| line.top < to).max(first)
        };
        let mut over = own.over;
        if let Parts::Lines(lines) = &source.parts {
            let high = lines[near(lines)]
                .iter()
                .filter(|line| line.height > own.to - own.from);
            over = high.fold(over, |over, line| over.max(line.top - from + line.height));
        }
        let height = (to - from).max(over);
        let mut part = Fragment::of_kids([source.size[0], height], Vec::new());
        part.padding = source.padding;
        (part.bars, part.is_bar_left) = (source.bars, source.is_bar_left);
        part.is_gutter = source.is_gutter;
        part.is_asked = source.is_asked;
        part.grown = source.grown;
        part.baselines = source
            .baselines
            .map(|of| of.filter(|y| is_in(*y)).map(|y| y - from));
        // What is out of the flow stands in the column that it is in, seen from this one: it is found from where it would have stood.
        let part_of = |away: &Away| {
            let here = &columns[own.column];
            let there = &columns[column_of(columns, here.from + away.at[1] - own.from)];
            let by = [
                there.at[0] - here.at[0],
                here.from - there.from + there.at[1] - here.at[1] - from,
            ];
            away.moved(by)
        };
        part.away = source.away.iter().map(part_of).collect();
        part.frame = source.frame.map(|[at, size]| [up(at), size]);
        part.gap = source.gap.map(|[at, size]| [up(at), size]);
        part.slots = source.slots.as_ref().map(|slots| {
            let [columns, rows] = &**slots;
            let rows = rows.iter().map(|ends| ends.map(|y| y - from));
            [columns.clone(), rows.collect()].into()
        });
        part.seen = source
            .seen
            .iter()
            .map(|[at, size]| [up(*at), *size])
            .collect();
        let was = source.cut.unwrap_or(Cut { above: ZERO, whole });
        part.cut = Some(Cut {
            above: was.above + from,
            ..was
        });
        if let Parts::Lines(lines) = &source.parts {
            let lines = &lines[near(lines)];
            let lines: Vec<Line> = lines
                .iter()
                .map(|line| Line {
                    top: line.top - from,
                    height: line.height,
                    baseline: line.baseline - from,
                    span: line.span,
                    ellipsis: line.ellipsis.clone(),
                    shown: line.shown,
                    is_rtl: line.is_rtl,
                    unit: line.unit,
                    spread: line.spread.clone(),
                    pieces: line
                        .pieces
                        .iter()
                        .map(|piece| Piece {
                            at: up(piece.at),
                            ..*piece
                        })
                        .collect(),
                })
                .collect();
            let pieces = lines.iter().flat_map(|line| &line.pieces);
            part.reach = pieces.fold(Extent::default(), |was, piece| {
                was.with(piece.at, Some(Extent::of(piece.size)))
            });
            part.parts = Parts::Lines(lines);
            return part;
        }
        let kept: Vec<_> = own
            .kept
            .iter()
            .map(|(number, at, id)| (*number, up(*at), *id))
            .collect();
        part.reach = kept.iter().fold(Extent::default(), |was, (_, at, id)| {
            was.with(*at, id.and_then(|id| self.get(id).extent()))
        });
        part.parts = Parts::Some(kept);
        part
    }
}
