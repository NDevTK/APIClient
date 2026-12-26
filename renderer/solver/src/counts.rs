//! Numbers that a path counts by, most of which it shares with those that it came from.

use std::rc::Rc;

/// How often each number was counted. Two paths share what they have in common, and what one counts copies as many levels as
/// there are.
#[derive(Clone, Default)]
pub(crate) struct Counts(Option<Rc<All>>);

type All = Level<Level<Level<Level<Counted>>>>;

/// So many numbers, by the last of their digits.
const WIDE: u32 = 32;

#[derive(Clone, Default)]
struct Counted([u32; WIDE as usize]);

#[derive(Clone)]
struct Level<T>([Option<Rc<T>>; WIDE as usize]);

impl<T> Default for Level<T> {
    fn default() -> Level<T> {
        Level([const { None }; WIDE as usize])
    }
}

/// A part of the counts, for the numbers below `MOST`.
trait Digits: Clone + Default {
    const MOST: u32;
    fn get(&self, number: u32) -> u32;
    fn set(&mut self, number: u32, is: u32);
}

impl Digits for Counted {
    const MOST: u32 = WIDE;

    fn get(&self, number: u32) -> u32 {
        self.0[number as usize]
    }

    fn set(&mut self, number: u32, is: u32) {
        self.0[number as usize] = is;
    }
}

impl<T: Digits> Digits for Level<T> {
    const MOST: u32 = WIDE * T::MOST;

    fn get(&self, number: u32) -> u32 {
        let below = self.0[(number % WIDE) as usize].as_ref();
        below.map_or(0, |below| below.get(number / WIDE))
    }

    fn set(&mut self, number: u32, is: u32) {
        let below = &mut self.0[(number % WIDE) as usize];
        Rc::make_mut(below.get_or_insert_default()).set(number / WIDE, is);
    }
}

impl Counts {
    pub fn get(&self, number: u32) -> u32 {
        self.0.as_ref().map_or(0, |all| all.get(number))
    }

    pub fn set(&mut self, number: u32, is: u32) {
        assert!(number < All::MOST, "more than memory holds");
        Rc::make_mut(self.0.get_or_insert_default()).set(number, is);
    }
}

#[cfg(test)]
mod tests {
    use super::Counts;

    #[test]
    fn counts_are_kept_apart() {
        let numbers = || (0..100).map(|i| i * 331);
        let mut all = vec![Counts::default()];
        for number in numbers() {
            let mut next = all.last().unwrap().clone();
            next.set(number, number + 1);
            all.push(next);
        }
        for (count, counts) in all.iter().enumerate() {
            for (i, number) in numbers().enumerate() {
                let is = if i < count { number + 1 } else { 0 };
                assert_eq!(counts.get(number), is);
            }
        }
    }
}
