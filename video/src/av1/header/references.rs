//! Which frames a frame is made from, where its header does not name each (AV1 §7.8 "Set frame refs process", §5.9.22 "Skip mode params syntax").

use super::super::sequence::Sequence;
use super::{ALTERNATE, ALTERNATE2, BACKWARD, GOLDEN, KEPT, LAST, LAST2, LAST3, NAMED};

/// ref_frame_idx, by the order hints of those that are kept and by which of them the last frame and the golden one are.
pub fn named(
    of: &Sequence,
    order_hint: u32,
    kept: &[Option<u32>; KEPT],
    last: usize,
    golden: usize,
) -> Option<[usize; NAMED]> {
    // How far each is behind this frame. RefOrderHint is 0 of what is not there.
    let hints = kept.map(|hint| of.apart(hint.unwrap_or(0), order_hint));
    if hints[last] >= 0 || hints[golden] >= 0 {
        return None;
    }
    let mut found = [None; NAMED];
    let mut is_used = [false; KEPT];
    let place = |of: i8| (of - LAST) as usize;
    for (name, which) in [(LAST, last), (GOLDEN, golden)] {
        found[place(name)] = Some(which);
        is_used[which] = true;
    }
    let mut names = |name: i8, is_behind: bool, is_latest: bool| {
        if found[place(name)].is_some() {
            return;
        }
        let free = (0..KEPT).filter(|i| !is_used[*i] && (hints[*i] >= 0) == is_behind);
        // Of several the last is the latest one, and the first the earliest.
        let which = match is_latest {
            true => free.max_by_key(|i| hints[*i]),
            false => free.min_by_key(|i| hints[*i]),
        };
        if let Some(which) = which {
            found[place(name)] = Some(which);
            is_used[which] = true;
        }
    };
    names(ALTERNATE, true, true);
    names(BACKWARD, true, false);
    names(ALTERNATE2, true, false);
    for name in [LAST2, LAST3, BACKWARD, ALTERNATE2, ALTERNATE] {
        names(name, false, true);
    }
    let earliest = (0..KEPT)
        .min_by_key(|i| hints[*i])
        .expect("there are eight");
    Some(found.map(|of| of.unwrap_or(earliest)))
}

/// SkipModeFrame, or none where skipModeAllowed is 0: the nearest frame before this one, and the nearest behind it or the one before that.
pub fn skipped(of: &Sequence, order_hint: u32, order_hints: &[u32; KEPT]) -> Option<[i8; 2]> {
    let names = || (LAST..=ALTERNATE).map(|name| (name, order_hints[name as usize]));
    // The first of those that are as near.
    let latest_before = |hint: u32| {
        let before = names().filter(move |(_, own)| of.apart(*own, hint) < 0);
        before.reduce(|best, next| match of.apart(next.1, best.1) {
            1.. => next,
            _ => best,
        })
    };
    let forward = latest_before(order_hint)?;
    let behind = names().filter(|(_, own)| of.apart(*own, order_hint) > 0);
    let backward = behind.reduce(|best, next| match of.apart(next.1, best.1) {
        ..0 => next,
        _ => best,
    });
    let (other, _) = backward.or_else(|| latest_before(forward.1))?;
    Some([forward.0.min(other), forward.0.max(other)])
}
