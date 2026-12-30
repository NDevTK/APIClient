//! A table that a path keeps, most of which it shares with those that it came from.

use std::rc::Rc;

/// Values by number. Two paths share what they have in common, and what one changes copies a part for each level: of `n` values as many
/// as the logarithm of `n`.
#[derive(Clone)]
pub(crate) struct Table<T> {
    all: Slot<T>,
    len: u32,
}

/// So many ways to go on from a part, by the last bits of the number that are left.
const WIDE: u32 = 8;

#[derive(Clone)]
enum Slot<T> {
    Free,
    /// The one value whose number leads here, however many of its bits are left.
    One(u32, T),
    More(Rc<[Slot<T>; WIDE as usize]>),
}

impl<T> Default for Table<T> {
    fn default() -> Table<T> {
        let all = Slot::Free;
        Table { all, len: 0 }
    }
}

impl<T: Clone> Table<T> {
    pub fn len(&self) -> u32 {
        self.len
    }

    pub fn get(&self, number: u32) -> Option<&T> {
        let (mut at, mut left) = (&self.all, number);
        loop {
            match at {
                Slot::More(part) => at = &part[(left % WIDE) as usize],
                Slot::One(other, value) => return (*other == number).then_some(value),
                Slot::Free => return None,
            }
            left /= WIDE;
        }
    }

    pub fn set(&mut self, number: u32, value: T) {
        // What the bits are divided by that led here.
        let (mut at, mut behind) = (&mut self.all, 1);
        loop {
            if let Slot::One(other, _) = at
                && *other != number
            {
                let mut part = [const { Slot::Free }; WIDE as usize];
                let place = *other / behind % WIDE;
                part[place as usize] = std::mem::replace(at, Slot::Free);
                *at = Slot::More(Rc::new(part));
            }
            match at {
                Slot::More(part) => {
                    at = &mut Rc::make_mut(part)[(number / behind % WIDE) as usize];
                    behind = behind.saturating_mul(WIDE);
                }
                one => {
                    self.len += u32::from(matches!(one, Slot::Free));
                    *one = Slot::One(number, value);
                    return;
                }
            }
        }
    }
}

impl<T: PartialEq> Table<T> {
    /// Whether they have the same values. What they share is not looked at.
    pub fn is_same(&self, other: &Table<T>) -> bool {
        fn are<T: PartialEq>(one: &Slot<T>, other: &Slot<T>) -> bool {
            match (one, other) {
                (Slot::Free, Slot::Free) => true,
                (Slot::One(a, one), Slot::One(b, other)) => a == b && one == other,
                (Slot::More(one), Slot::More(other)) => {
                    Rc::ptr_eq(one, other) || one.iter().zip(&other[..]).all(|(a, b)| are(a, b))
                }
                _ => false,
            }
        }
        self.len == other.len && are(&self.all, &other.all)
    }
}

#[cfg(test)]
mod tests {
    use super::Table;

    #[test]
    fn tables_are_kept_apart() {
        let numbers = || {
            (0..100)
                .map(|i| i * 331)
                .chain([u32::MAX, u32::MAX - (1 << 30), 1 << 31])
        };
        let mut all = vec![Table::default()];
        for number in numbers() {
            let mut next = all.last().unwrap().clone();
            next.set(number, number / 2);
            all.push(next);
        }
        for (count, table) in all.iter().enumerate() {
            assert_eq!(table.len() as usize, count);
            for (i, number) in numbers().enumerate() {
                let is = (i < count).then_some(number / 2);
                assert_eq!(table.get(number).copied(), is);
            }
        }
        let last = all.last_mut().unwrap();
        last.set(331, 7);
        assert_eq!((last.get(331), last.len()), (Some(&7), 103));
    }
}
