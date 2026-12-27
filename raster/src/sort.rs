//! Skia's sort of edges. More than a few of them it leaves in no stable order, and which of two that are the same comes first is seen
//! in the picture where they wind in opposite directions, so the order is its own.

/// As many as are sorted by insertion.
const FEW: usize = 32;

pub fn sort<T: Copy, K: Ord>(all: &mut [T], key: impl Fn(&T) -> K) {
    let less = |a: &T, b: &T| key(a) < key(b);
    let n = all.len();
    if n <= 1 {
        return;
    }
    // Twice the logarithm of n - 1, rounded up.
    let depth = 2 * (n - 1).next_power_of_two().trailing_zeros();
    let mut left = vec![(0, n, depth)];
    while let Some((from, to, depth)) = left.pop() {
        let part = &mut all[from..to];
        if part.len() <= FEW {
            insertion(part, less);
        } else if depth == 0 {
            heap(part, less);
        } else {
            let pivot = from + partition(part, less);
            left.push((pivot + 1, to, depth - 1));
            left.push((from, pivot, depth - 1));
        }
    }
}

fn insertion<T: Copy>(all: &mut [T], less: impl Fn(&T, &T) -> bool) {
    for next in 1..all.len() {
        let mut hole = next;
        while hole > 0 && less(&all[hole], &all[hole - 1]) {
            all.swap(hole, hole - 1);
            hole -= 1;
        }
    }
}

/// Puts what is less than the one in the middle before it, and says where that one then is.
fn partition<T: Copy>(all: &mut [T], less: impl Fn(&T, &T) -> bool) -> usize {
    let (middle, last) = ((all.len() - 1) / 2, all.len() - 1);
    let value = all[middle];
    all.swap(middle, last);
    let mut pivot = 0;
    for i in 0..last {
        if less(&all[i], &value) {
            all.swap(i, pivot);
            pivot += 1;
        }
    }
    all.swap(pivot, last);
    pivot
}

fn heap<T: Copy>(all: &mut [T], less: impl Fn(&T, &T) -> bool) {
    // Places count from 1 here, so that those below `root` are twice it and one more.
    let greater = |all: &[T], child: usize, bottom: usize| {
        child + usize::from(child < bottom && less(&all[child - 1], &all[child]))
    };
    let count = all.len();
    for start in (1..=count / 2).rev() {
        let (value, mut root) = (all[start - 1], start);
        while 2 * root <= count {
            let child = greater(all, 2 * root, count);
            if !less(&value, &all[child - 1]) {
                break;
            }
            all[root - 1] = all[child - 1];
            root = child;
        }
        all[root - 1] = value;
    }
    for bottom in (1..count).rev() {
        all.swap(0, bottom);
        // Down to the last place, and up again as far as it belongs.
        let (value, mut root) = (all[0], 1);
        while 2 * root <= bottom {
            let child = greater(all, 2 * root, bottom);
            all[root - 1] = all[child - 1];
            root = child;
        }
        while root > 1 && less(&all[root / 2 - 1], &value) {
            all[root - 1] = all[root / 2 - 1];
            root /= 2;
        }
        all[root - 1] = value;
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_way_of_sorting_sorts() {
        let mut state = 7_u32;
        for n in 0..300 {
            let next = |_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                state >> 26
            };
            let given: Vec<u32> = (0..n).map(next).collect();
            let mut sorted = given.clone();
            sorted.sort_unstable();
            let ways: [fn(&mut [u32]); 3] = [
                |all| super::sort(all, |v| *v),
                |all| super::insertion(all, |a, b| a < b),
                |all| super::heap(all, |a, b| a < b),
            ];
            for way in ways {
                let mut all = given.clone();
                way(&mut all);
                assert_eq!(all, sorted);
            }
        }
    }
}
