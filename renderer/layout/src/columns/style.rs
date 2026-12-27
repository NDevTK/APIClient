//! What a style says of columns and of breaks: css-multicol-1 §3 The number and width of columns, and css-break-3 §3 Controlling Breaks.

use crate::style::{Length, length, word};
use crate::unit::LayoutUnit;
use renderer_css::style::Style;

/// Of a multi-column container.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct ColumnStyle {
    pub width: Option<LayoutUnit>,
    pub count: Option<u32>,
    /// css-align-3 §8.1: `normal` is 1em here.
    pub gap: Length,
    /// css-multicol-1 §7.1 `column-fill: auto`: one column is filled after the other, where a height is known.
    pub is_filled: bool,
}

impl ColumnStyle {
    pub fn of(style: &Style) -> Option<ColumnStyle> {
        let number = |name: &str| style.named(name).number().map(|(number, _)| number);
        let width = number("column-width").map(|width| LayoutUnit::of(width as f32));
        let count = number("column-count").map(|count| count as u32);
        width.or(count.map(|_| LayoutUnit::ZERO))?;
        let em = || LayoutUnit::of(number("font-size").unwrap_or(0.0) as f32);
        Some(ColumnStyle {
            width,
            count,
            gap: length(style.named("column-gap")).unwrap_or_else(|| Length::Of(em())),
            is_filled: word(style, "column-fill") == "auto",
        })
    }

    /// §3.4 The Pseudo-algorithm: how many columns there are and how wide each is, in so much width with such gaps.
    pub fn used(&self, whole: LayoutUnit, gap: LayoutUnit) -> (u32, LayoutUnit) {
        let fitting = self.width.map(|width| {
            let step = width + gap;
            (whole + gap).count_of(step).max(1)
        });
        let count = match (fitting, self.count) {
            (Some(fitting), Some(count)) => fitting.min(count),
            (fitting, count) => fitting.or(count).unwrap_or(1),
        };
        let count = count.max(1);
        let width = (whole + gap).over(count.min(i32::MAX as u32) as i32) - gap;
        (count, width.or_zero())
    }
}

/// What a break value says of the place before a box or behind it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum Join {
    #[default]
    Free,
    Avoid,
    Always,
}

impl Join {
    /// css-break-3 §3.1: what both say of the place between two boxes.
    pub fn with(self, other: Join) -> Join {
        match (self, other) {
            (Join::Always, _) | (_, Join::Always) => Join::Always,
            (Join::Avoid, _) | (_, Join::Avoid) => Join::Avoid,
            _ => Join::Free,
        }
    }
}

/// How a box breaks between columns.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct Breaks {
    pub before: Join,
    pub after: Join,
    /// `break-inside: avoid`.
    pub avoids: bool,
    /// css-multicol-1 §6.1 `column-span: all`.
    pub spans: bool,
}

impl Breaks {
    pub fn of(style: &Style) -> Breaks {
        // As in Chrome 159 what asks for a page has a column as well.
        let join = |name: &str| match word(style, name) {
            "auto" | "avoid-page" | "" => Join::Free,
            "avoid" | "avoid-column" => Join::Avoid,
            _ => Join::Always,
        };
        Breaks {
            before: join("break-before"),
            after: join("break-after"),
            avoids: matches!(word(style, "break-inside"), "avoid" | "avoid-column"),
            spans: word(style, "column-span") == "all",
        }
    }
}
