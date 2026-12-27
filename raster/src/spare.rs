//! Memory for the pixels of tiles that is used again: the system has to find and clear each page of new memory where it is written first,
//! which takes longer than most of what is drawn there. What is kept has no more meaning, and whoever takes it gets it cleared.

use crate::tile::Pixel;
use std::cell::RefCell;

/// The buffers that a thread keeps, and how many pixels they may have together: none, but in a thread that only draws.
struct Spare {
    all: Vec<Vec<Pixel>>,
    most: usize,
}

thread_local! {
    static SPARE: RefCell<Spare> = const { RefCell::new(Spare { all: Vec::new(), most: 0 }) };
}

/// This thread draws all the time, and may keep so many pixels between two tiles.
pub fn keep(most: usize) {
    SPARE.with_borrow_mut(|spare| spare.most = most);
}

/// So many pixels with nothing in them.
pub(crate) fn clear(count: usize) -> Vec<Pixel> {
    let known = SPARE.with_borrow_mut(|spare| {
        let fits = |own: &Vec<Pixel>| own.capacity() >= count && own.capacity() / 4 <= count;
        let all = spare.all.iter().enumerate().filter(|(_, own)| fits(own));
        let least = all.min_by_key(|(_, own)| own.capacity())?.0;
        Some(spare.all.swap_remove(least))
    });
    match known {
        None => vec![[0; 4]; count],
        Some(mut own) => {
            own.clear();
            own.resize(count, [0; 4]);
            own
        }
    }
}

/// Nobody needs these any more. What a thread has kept longest goes where it is too much.
pub(crate) fn give(pixels: Vec<Pixel>) {
    /// Of a smaller one the system makes another as fast.
    const LEAST: usize = 1 << 12;
    if pixels.capacity() < LEAST {
        return;
    }
    // A thread that ends has none any more.
    let _ = SPARE.try_with(|spare| {
        let mut spare = spare.borrow_mut();
        if pixels.capacity() > spare.most {
            return;
        }
        spare.all.push(pixels);
        let mut sum: usize = spare.all.iter().map(Vec::capacity).sum();
        while sum > spare.most {
            sum -= spare.all.remove(0).capacity();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_taken_again_is_clear() {
        let full = |count: usize| vec![[7; 4]; count];
        give(full(5000));
        assert_eq!(SPARE.with_borrow(|spare| spare.all.len()), 0);
        keep(20_000);
        for count in [9000, 5000, 100, 30_000, 8000] {
            give(full(count));
        }
        let kept =
            || SPARE.with_borrow(|spare| spare.all.iter().map(Vec::capacity).collect::<Vec<_>>());
        assert_eq!(kept(), [5000, 8000]);
        assert_eq!(clear(4500), vec![[0; 4]; 4500]);
        assert_eq!(kept(), [8000]);
        assert_eq!(clear(500), vec![[0; 4]; 500]);
        assert_eq!(kept(), [8000]);
    }
}
