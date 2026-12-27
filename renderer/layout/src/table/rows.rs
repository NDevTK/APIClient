//! css-tables-3 §3.10 Available Height Distribution. The text has no rules that browsers agree on for what is shared out: they are those of
//! Chrome 159, measured.

use super::columns::shared;
use crate::unit::LayoutUnit;

const ZERO: LayoutUnit = LayoutUnit::ZERO;

/// A row, as high as what is in it and what says its height have it.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Row {
    pub height: LayoutUnit,
    /// How far below its upper edge its baseline is.
    pub baseline: LayoutUnit,
    pub percent: Option<f32>,
    /// A length says how high it is, or one of its cells.
    pub is_fixed: bool,
    /// A cell of several rows begins in it.
    pub begins_span: bool,
}

/// What rows are given a height for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum For {
    /// A cell that is in all of them.
    Cell,
    /// Their section, of which shares are.
    Whole,
}

/// Has rows be so high together, with the spaces between them, where they are less.
pub fn grow(rows: &mut [Row], whole: LayoutUnit, spacing: LayoutUnit, of: For) {
    let between = spacing.of_many((rows.len() as u32).saturating_sub(1));
    let own: LayoutUnit = rows.iter().map(|row| row.height).sum();
    let mut rest = whole - between - own;
    if rest <= ZERO || rows.is_empty() {
        return;
    }
    let give = |rows: &mut [Row], to: &[usize], rest: LayoutUnit, weights: &[LayoutUnit]| {
        for (at, more) in to.iter().zip(shared(rest, weights)) {
            rows[*at].height += more;
        }
    };
    if of == For::Whole {
        // Those with shares first, up to those.
        let lacks = |row: &Row| match row.percent {
            Some(percent) if percent > 0.0 => (whole.percent(percent) - row.height).or_zero(),
            _ => ZERO,
        };
        let lacks: Vec<LayoutUnit> = rows.iter().map(lacks).collect();
        let to: Vec<usize> = (0..rows.len()).filter(|at| lacks[*at] > ZERO).collect();
        if !to.is_empty() {
            let weights: Vec<LayoutUnit> = to.iter().map(|at| lacks[*at]).collect();
            let part = rest.min(weights.iter().copied().sum());
            give(rows, &to, part, &weights);
            rest -= part;
            if rest <= ZERO {
                return;
            }
        }
    }
    let all = |is_one: &dyn Fn(usize, &Row) -> bool, rows: &[Row]| -> Vec<usize> {
        (0..rows.len())
            .filter(|at| is_one(*at, &rows[*at]))
            .collect()
    };
    if of == For::Cell {
        let to = all(&|at, row| at > 0 && row.begins_span, rows);
        if !to.is_empty() {
            give(rows, &to, rest, &vec![ZERO; to.len()]);
            return;
        }
    }
    let is_said = |row: &Row| match row.percent {
        Some(_) => of == For::Whole,
        None => row.is_fixed,
    };
    let to = all(&|_, row| !row.height.is_zero() && !is_said(row), rows);
    if !to.is_empty() {
        let weights: Vec<LayoutUnit> = to.iter().map(|at| rows[*at].height).collect();
        give(rows, &to, rest, &weights);
        return;
    }
    let empty = all(&|_, row| row.height.is_zero(), rows);
    if of == For::Cell {
        if empty.len() == rows.len() {
            rows[empty.len() - 1].height += rest;
            return;
        }
    } else if !empty.is_empty() {
        let open: Vec<usize> = empty
            .iter()
            .copied()
            .filter(|at| !is_said(&rows[*at]))
            .collect();
        let to = if open.is_empty() {
            empty.clone()
        } else {
            open.clone()
        };
        if empty.len() == rows.len() || !open.is_empty() {
            give(rows, &to, rest, &vec![ZERO; to.len()]);
            return;
        }
    }
    let to = all(&|_, row| !row.height.is_zero(), rows);
    let weights: Vec<LayoutUnit> = to.iter().map(|at| rows[*at].height).collect();
    give(rows, &to, rest, &weights);
}
