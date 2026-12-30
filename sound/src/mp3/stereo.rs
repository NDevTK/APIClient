//! §2.4.3.4.9 "Stereo processing": the two channels of what a frame has as their sum and difference, or as one and what each has of it.

use super::side::Granule;
use super::{Header, LINES, Lines, quarters};

/// How much each has of the lines of a band, by the place of that.
const SHARES: [[f32; 2]; 7] = [
    [0.0, 1.0],
    [0.211_324_87, 0.788_675_1],
    [0.366_025_4, 0.633_974_6],
    [0.5, 0.5],
    [0.633_974_6, 0.366_025_4],
    [0.788_675_1, 0.211_324_87],
    [1.0, 0.0],
];

/// `places`: the scale factors of the right channel, which say the places of the bands of which it has no line.
pub fn splits(
    header: &Header,
    [left, right]: &mut [Lines; 2],
    granule: &[Granule; 2],
    places: &mut [u8; 40],
) {
    let sums = |left: &mut [f32], right: &mut [f32]| {
        for (left, right) in left.iter_mut().zip(right) {
            (*left, *right) = (*left + *right, *left - *right);
        }
    };
    if !header.is_shared {
        if header.is_sum {
            sums(left, right);
        }
        return;
    }
    let own = &granule[0];
    let windows = if own.long < own.bands.len() { 3 } else { 1 };
    // The last band of each window in which the right channel has a line, and one more; those behind are the left one's alone.
    let mut ends = [0; 3];
    let mut from = 0;
    for (at, size) in own.bands.iter().enumerate() {
        let lines = &right[from..from + usize::from(*size)];
        if lines.iter().any(|of| *of != 0.0) {
            ends[at % 3] = at + 1;
        }
        from += usize::from(*size);
    }
    if own.long > 0 {
        ends = [ends.into_iter().max().expect("three"); 3];
    }
    // No scale factor says the place of the last band.
    let count = own.bands.len();
    for (window, ends) in ends.into_iter().enumerate().take(windows) {
        let top = count - windows + window;
        let before = top - windows;
        places[top] = match ends > before {
            true if header.is_first => 3,
            true => 0,
            false => places[before],
        };
    }
    let step = granule[1].lengths & 1;
    let loud = if header.is_sum {
        std::f32::consts::SQRT_2
    } else {
        1.0
    };
    let mut from = 0;
    for (at, size) in own.bands.iter().enumerate() {
        let band = from..(from + usize::from(*size)).min(LINES);
        from = band.end;
        let (left, right) = (&mut left[band.clone()], &mut right[band]);
        let place = places[at];
        if at < ends[at % 3] || place >= if header.is_first { 7 } else { 64 } {
            if header.is_sum {
                sums(left, right);
            }
            continue;
        }
        let [one, two] = match header.is_first {
            true => SHARES[usize::from(place)],
            false => {
                let less = quarters(-(i32::from(place.div_ceil(2)) << step));
                if place & 1 == 1 {
                    [less, 1.0]
                } else {
                    [1.0, less]
                }
            }
        };
        for (left, right) in left.iter_mut().zip(right) {
            (*left, *right) = (*left * one * loud, *left * two * loud);
        }
    }
}
