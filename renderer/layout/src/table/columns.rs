//! css-tables-3 §3.8 Computing table measures and §3.9 Available Width Distribution: how wide the columns are. Where the text leaves what
//! is done to columns at which no cell says anything, or how a rest is cut, it is as in Chrome 159.

use crate::unit::LayoutUnit;

const ZERO: LayoutUnit = LayoutUnit::ZERO;

/// The greatest width that Chrome 159 has a table ask for, where the shares of its columns leave nothing for the others.
const MOST: i32 = 1_000_000;

/// What a column asks for, or a cell of its columns.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Want {
    pub least: LayoutUnit,
    pub most: LayoutUnit,
    pub percent: Option<f32>,
    /// What the borders and paddings of a cell add to that in fixed mode, where it is of the content box: §3.9.3.1.
    pub beside: LayoutUnit,
    /// §3.8.3 "constrainedness": a length says how wide it is.
    pub is_fixed: bool,
}

impl Want {
    /// Takes a cell that is in this column alone.
    pub fn take(&mut self, cell: &Want) {
        self.least = self.least.max(cell.least);
        self.most = match (self.is_fixed, cell.is_fixed) {
            (true, false) => self.most.max(cell.least),
            (false, true) => self.least.max(cell.most),
            _ => self.most.max(cell.most),
        };
        if let Some(percent) = cell.percent {
            self.percent = Some(self.percent.map_or(percent, |own| own.max(percent)));
        }
        self.beside = self.beside.max(cell.beside);
        self.is_fixed |= cell.is_fixed;
        self.most = self.most.max(self.least);
    }

    fn share(&self, whole: LayoutUnit) -> LayoutUnit {
        let own = self.percent.map_or(ZERO, |percent| whole.percent(percent));
        own.max(self.least)
    }
}

/// What kind a column is of: §3.9.3.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Percent,
    Fixed,
    Auto,
}

fn kind(want: &Want) -> Kind {
    match (want.percent, want.is_fixed) {
        (Some(_), _) => Kind::Percent,
        (None, true) => Kind::Fixed,
        (None, false) => Kind::Auto,
    }
}

/// Shares a rest out by weights, equally where there are none. The last has what cutting leaves.
pub fn shared(rest: LayoutUnit, weights: &[LayoutUnit]) -> Vec<LayoutUnit> {
    let whole: LayoutUnit = weights.iter().copied().sum();
    let count = weights.len() as i32;
    let of = |weight: &LayoutUnit| match whole.is_zero() {
        true => rest.over(count.max(1)),
        false => rest.scaled(*weight, whole),
    };
    let mut all: Vec<LayoutUnit> = weights.iter().map(of).collect();
    let left = rest - all.iter().copied().sum();
    if let Some(last) = all.last_mut() {
        *last += left;
    }
    all
}

/// §3.9.3 Distribution algorithm: how wide each column is where all of them have so much together. `is_said`: so much is what a length
/// says, which auto columns are given before others.
pub fn distributed(wants: &[Want], whole: LayoutUnit) -> Vec<LayoutUnit> {
    let least: LayoutUnit = wants.iter().map(|want| want.least).sum();
    let whole = whole.max(least);
    // The four guesses, each of which gives one kind of columns what it prefers.
    let guess = |upto: &[Kind]| -> Vec<LayoutUnit> {
        let of = |want: &Want| match kind(want) {
            own if !upto.contains(&own) => want.least,
            Kind::Percent => want.share(whole),
            _ => want.most,
        };
        wants.iter().map(of).collect()
    };
    let steps = [Kind::Percent, Kind::Fixed, Kind::Auto];
    let mut was = guess(&[]);
    for count in 1..=steps.len() {
        let next = guess(&steps[..count]);
        let sum: LayoutUnit = next.iter().copied().sum();
        if sum < whole {
            was = next;
            continue;
        }
        let own: LayoutUnit = was.iter().copied().sum();
        let grows: Vec<usize> = (0..wants.len())
            .filter(|at| kind(&wants[*at]) == steps[count - 1])
            .collect();
        let weights: Vec<LayoutUnit> = grows.iter().map(|at| next[*at] - was[*at]).collect();
        for (at, more) in grows.into_iter().zip(shared(whole - own, &weights)) {
            was[at] += more;
        }
        return was;
    }
    // §3.9.3.2 Distributing excess width to columns.
    let rest = whole - was.iter().copied().sum();
    let of = |own: Kind| -> Vec<usize> {
        let all = 0..wants.len();
        all.filter(|at| kind(&wants[*at]) == own).collect()
    };
    let grows = [Kind::Auto, Kind::Fixed, Kind::Percent].map(of);
    let Some(grows) = grows.into_iter().find(|all| !all.is_empty()) else {
        return was;
    };
    let weights: Vec<LayoutUnit> = grows
        .iter()
        .map(|at| match wants[*at].percent {
            Some(percent) => LayoutUnit::of(percent),
            None => wants[*at].most,
        })
        .collect();
    for (at, more) in grows.into_iter().zip(shared(rest, &weights)) {
        was[at] += more;
    }
    was
}

/// §3.9.3.1 Changes to width distribution in fixed mode.
pub fn fixed(wants: &[Want], whole: LayoutUnit) -> Vec<LayoutUnit> {
    let percent: f32 = wants.iter().filter_map(|want| want.percent).sum();
    // As in Chrome 159 shares of more than the whole are cut to it, each by as much.
    let by = 100.0 / percent.max(100.0);
    let said: LayoutUnit = wants
        .iter()
        .filter(|want| kind(want) == Kind::Fixed)
        .map(|want| want.most)
        .sum();
    let has_auto = wants.iter().any(|want| kind(want) == Kind::Auto);
    let mut own: Vec<LayoutUnit> = wants
        .iter()
        .map(|want| match kind(want) {
            Kind::Percent => whole.percent(want.percent.unwrap_or(0.0) * by) + want.beside,
            Kind::Fixed => want.most,
            Kind::Auto => ZERO,
        })
        .collect();
    let shares: LayoutUnit = own.iter().copied().sum::<LayoutUnit>() - said;
    if shares + said > whole && !shares.is_zero() {
        // The shares have what the lengths leave.
        let all: Vec<usize> = (0..wants.len())
            .filter(|at| kind(&wants[*at]) == Kind::Percent)
            .collect();
        let weights: Vec<LayoutUnit> = all.iter().map(|at| own[*at]).collect();
        let room = (whole - said).or_zero();
        let mut parts = shared(room, &weights);
        if let (Some(last), true) = (parts.last_mut(), has_auto) {
            // What cutting leaves is a rest, which the auto columns have.
            let sum: LayoutUnit = weights.iter().copied().sum();
            *last = room.scaled(weights[weights.len() - 1], sum);
        }
        for (at, part) in all.into_iter().zip(parts) {
            own[at] = part;
        }
    }
    let rest = whole - own.iter().copied().sum();
    if rest <= ZERO {
        return own;
    }
    let is_one = |at: &usize| match has_auto {
        true => kind(&wants[*at]) == Kind::Auto,
        false if !said.is_zero() => kind(&wants[*at]) == Kind::Fixed,
        false => true,
    };
    let all: Vec<usize> = (0..wants.len()).filter(is_one).collect();
    let weights: Vec<LayoutUnit> = all
        .iter()
        .map(|at| if has_auto { ZERO } else { own[*at] })
        .collect();
    for (at, more) in all.into_iter().zip(shared(rest, &weights)) {
        own[at] += more;
    }
    own
}

/// §3.8.3: what a cell of several columns has them ask for beyond what those of fewer do.
pub fn spread(columns: &mut [Want], cell: &Want, spacing: LayoutUnit) {
    let count = columns.len() as u32;
    let between = spacing.of_many(count.saturating_sub(1));
    if let Some(percent) = cell.percent {
        let own: f32 = columns.iter().filter_map(|want| want.percent).sum();
        let rest = (percent - own).max(0.0);
        let open: Vec<usize> = (0..columns.len())
            .filter(|at| columns[*at].percent.is_none())
            .collect();
        if rest > 0.0 && !open.is_empty() {
            let whole: LayoutUnit = open.iter().map(|at| columns[*at].most).sum();
            let each = 1.0 / open.len() as f32;
            for at in open {
                let part = match whole.is_zero() {
                    true => each,
                    false => columns[at].most.float() / whole.float(),
                };
                columns[at].percent = Some(rest * part);
            }
        }
    }
    let [least, most] = [cell.least, cell.most].map(|own| (own - between).or_zero());
    let [least, most] = [least, most].map(|own| distributed(columns, own));
    // As in Chrome 159 columns that all say how wide they are get no wider for what a cell would like that says nothing.
    let is_open = cell.is_fixed || columns.iter().any(|want| kind(want) != Kind::Fixed);
    let most = if is_open { most } else { least.clone() };
    for ((want, least), most) in columns.iter_mut().zip(least).zip(most) {
        want.least = want.least.max(least);
        want.most = want.most.max(most).max(want.least);
    }
}

/// §3.9.1 GRIDMIN and GRIDMAX, but for what is no column's. `has_shares`: the shares of the columns count, for how wide the table is where
/// each has what it asks for.
pub fn ends(wants: &[Want], has_shares: bool) -> [LayoutUnit; 2] {
    let least: LayoutUnit = wants.iter().map(|want| want.least).sum();
    let mut most: LayoutUnit = wants.iter().map(|want| want.most).sum();
    let percent: f32 = wants.iter().filter_map(|want| want.percent).sum();
    let percent = percent.min(100.0);
    if has_shares && percent > 0.0 {
        let others = wants.iter().filter(|want| want.percent.is_none());
        let others: LayoutUnit = others.map(|want| want.most).sum();
        let by_others = match others.is_zero() {
            true => ZERO,
            false if percent >= 100.0 => LayoutUnit::whole(MOST),
            false => others.times(100.0 / (100.0 - percent)),
        };
        let by_own = wants.iter().filter_map(|want| {
            let percent = want.percent.filter(|percent| *percent > 0.0)?;
            Some(want.most.times(100.0 / percent))
        });
        most = most.max(by_others).max(by_own.max().unwrap_or(ZERO));
        most = most.min(LayoutUnit::whole(MOST).max(least));
    }
    [least, most.max(least)]
}
