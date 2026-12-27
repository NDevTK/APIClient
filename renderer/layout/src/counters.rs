//! css-lists-3 §4 Automatic Numbering With Counters, and css-content-3 §2.4.2 the nesting of quotation marks: what the builder of the boxes
//! knows of them on its way through the document. As in Chrome 159 a counter that an element makes is there for its later siblings only
//! where no element around has one of that name.
//!
//! What the box of an element was made with is kept beside it, so that boxes behind a change stand as long as they show the same numbers.
//!
//! Residual. Not covered: style containment, which no counter goes out of. The next diff builds: an end of a row that nothing but reading
//! goes over. Absence shows as: a number that goes on behind an element with `contain: style`, or that goes on in a container where it
//! begins again.

use renderer_base::hash::Seeded;
use renderer_content::store::Name;
use renderer_css::style::Style;
use renderer_css::value::Item as Value;
use std::collections::HashMap;
use std::sync::Arc;

/// What an element says of one counter: css-lists-3 §4.1 to §4.3, in this order.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Says {
    pub reset: Option<i32>,
    pub add: Option<i32>,
    pub set: Option<i32>,
}

/// What a style says of counters, each name once.
pub fn said(style: &Style) -> Vec<(Name, Says)> {
    let mut all: Vec<(Name, Says)> = Vec::new();
    for (property, at) in ["counter-reset", "counter-increment", "counter-set"]
        .into_iter()
        .zip(0..)
    {
        let value = style.named(property);
        let mut items = value.items().iter().peekable();
        while let Some(item) = items.next() {
            let Value::Ident(name) = item else { continue };
            let number = items.next_if(|item| value.values().number(**item).is_some());
            let number = number.and_then(|item| value.values().number(*item));
            let number = number.map_or(i32::from(at == 1), |(number, _)| number as i32);
            let known = all.iter().position(|(of, _)| of == name);
            let place = known.unwrap_or_else(|| {
                all.push((*name, Says::default()));
                all.len() - 1
            });
            let says = &mut all[place].1;
            match at {
                0 => says.reset = Some(number),
                // One that is named more than once goes on by all of them.
                1 => says.add = Some(says.add.unwrap_or(0).saturating_add(number)),
                _ => says.set = Some(number),
            }
        }
    }
    all
}

/// A counter, with those of its name around it.
#[derive(Clone, Debug)]
struct Counter {
    value: i32,
    /// How deep the element is that made it. It ends with that one's parent.
    level: u32,
    /// What a list item goes on by: css-lists-3 §4.6, `ol[reversed]`.
    step: i32,
    /// When it was made, set and read last, by `Counters::now`.
    made: u64,
    set: u64,
    read: u64,
    around: Row,
}

#[derive(Clone, Default, Debug)]
struct Row {
    last: Option<Arc<Counter>>,
    count: u32,
}

impl Row {
    fn put(&mut self, counter: Counter) {
        self.count = counter.around.count + 1;
        self.last = Some(Arc::new(counter));
    }

    fn values(&self) -> impl Iterator<Item = i32> + '_ {
        let counters = std::iter::successors(self.last.as_deref(), |counter| {
            counter.around.last.as_deref()
        });
        counters.map(|counter| counter.value)
    }

    fn standing(&self) -> Before {
        let last = self.last.as_deref();
        let (level, step) = last.map_or((0, 0), |last| (last.level, last.step));
        (self.count, level, step)
    }

    /// Where only so many of its counters are, the last first.
    fn at(&self, count: u32) -> &Row {
        let mut row = self;
        while row.count > count {
            row = &row.last.as_deref().expect("it counts them").around;
        }
        row
    }
}

impl Drop for Row {
    /// One after the other, since the page decides how many there are.
    fn drop(&mut self) {
        let mut next = self.last.take();
        while let Some(counter) = next {
            next = Arc::into_inner(counter).and_then(|mut counter| counter.around.last.take());
        }
    }
}

/// What a number was read of.
#[derive(Clone, Debug)]
enum Read {
    Nothing,
    Last(i32),
    All(Row),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Does {
    Nothing,
    Add(i32),
    Set(i32),
}

/// How many counters of a name there are, and of the last one how deep its element is and what a list item goes on by.
type Before = (u32, u32, i32);

/// What an element and all in it had to do with the counters of a name around it.
#[derive(Clone, Debug)]
pub struct Passed {
    name: Name,
    before: Before,
    read: Read,
    does: Does,
    /// One that it made and that stays: its value, how deep it was made and what a list item goes on by.
    leaves: Option<(i32, u32, i32)>,
}

/// Where an element begins.
#[derive(Clone, Copy, Debug)]
pub struct Begun {
    noted: usize,
    now: u64,
}

/// All counters at a place of the document.
#[derive(Default)]
pub struct Counters {
    rows: HashMap<Name, (Row, u64), Seeded>,
    /// The rows as they were ahead of what the elements that are open did, for each name at least the first.
    noted: Vec<(Name, Row)>,
    now: u64,
}

impl Counters {
    /// The same for what is made of an element later, which nothing behind it goes on from.
    pub fn apart(&self) -> Counters {
        Counters {
            rows: self.rows.clone(),
            noted: Vec::new(),
            now: self.now,
        }
    }

    /// Everything is read, since what is in the element that is open may do so.
    pub fn read_all(&mut self) {
        let mut names: Vec<Name> = self.rows.keys().copied().collect();
        names.sort_unstable_by_key(|name| name.0);
        for name in names {
            self.all(name);
        }
    }

    fn note(&mut self, name: Name) -> &mut Row {
        self.now += 1;
        let row = &mut self.rows.entry(name).or_default().0;
        self.noted.push((name, row.clone()));
        row
    }

    pub fn begin(&self) -> Begun {
        Begun {
            noted: self.noted.len(),
            now: self.now,
        }
    }

    /// css-lists-3 §4.4.2 Instantiating Counters, of an element that is so deep. `step`: what the items of a list go on by that it begins.
    pub fn say(&mut self, name: Name, says: Says, level: u32, step: Option<i32>) {
        let row = self.note(name).clone();
        let now = self.now;
        let last = row.last.as_deref();
        let value = says.set.unwrap_or_else(|| {
            let before = says.reset.or(last.map(|last| last.value)).unwrap_or(0);
            before.checked_add(says.add.unwrap_or(0)).unwrap_or(before)
        });
        let is_set = says.reset.is_some() || says.set.is_some();
        let new = match last {
            Some(last) if says.reset.is_none() => Counter {
                value,
                set: if is_set { now } else { last.set },
                ..last.clone()
            },
            _ => {
                // That of a sibling before it ends.
                let around = match last {
                    Some(last) if last.level == level => last.around.clone(),
                    _ => row.clone(),
                };
                Counter {
                    value,
                    level,
                    step: step.unwrap_or(1),
                    made: now,
                    set: now,
                    read: 0,
                    around,
                }
            }
        };
        self.rows.entry(name).or_default().0.put(new);
    }

    /// What the next item of a list goes on by.
    pub fn step(&self, name: Name) -> i32 {
        let row = self.rows.get(&name);
        let last = row.and_then(|(row, _)| row.last.as_deref());
        last.map_or(1, |last| last.step)
    }

    /// css-lists-3 §4.7 "counter()": the value of the innermost one, or 0 where there is none.
    pub fn last(&mut self, name: Name) -> i32 {
        let row = self.note(name).clone();
        let now = self.now;
        let Some(last) = row.last.as_deref() else {
            return 0;
        };
        let (value, new) = (
            last.value,
            Counter {
                read: now,
                ..last.clone()
            },
        );
        self.rows.entry(name).or_default().0.put(new);
        value
    }

    /// The same for "counters()": the values of all, the outermost first.
    pub fn all(&mut self, name: Name) -> Vec<i32> {
        let row = self.note(name).clone();
        self.rows.entry(name).or_default().1 = self.now;
        let mut all: Vec<i32> = row.values().collect();
        all.reverse();
        if all.is_empty() {
            all.push(0);
        }
        all
    }

    /// An element that is so deep ends, and what was made in it. What it had to do with those around it.
    pub fn end(&mut self, begun: Begun, level: u32) -> Vec<Passed> {
        let noted = self.noted.split_off(begun.noted);
        let mut all: Vec<Passed> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (name, before) in noted {
            if !seen.insert(name) {
                continue;
            }
            let (row, all_read) = self.rows.get_mut(&name).expect("it was noted");
            while let Some(last) = row.last.as_deref().filter(|last| last.level > level) {
                *row = last.around.clone();
            }
            // Later siblings go on with that of an element around.
            if let Some(last) = row.last.as_deref()
                && (last.level, last.made > begun.now) == (level, true)
                && last.around.count > 0
            {
                *row = last.around.clone();
            }
            let own = row.at(before.count);
            let is_same_count = own.count == before.count;
            debug_assert!(
                is_same_count,
                "what is around an element does not end in it"
            );
            let (does, read) = match (own.last.as_deref(), before.last.as_deref()) {
                (Some(own), Some(was)) => (
                    match own.set > begun.now {
                        true => Does::Set(own.value),
                        false if own.value == was.value => Does::Nothing,
                        false => Does::Add(own.value.wrapping_sub(was.value)),
                    },
                    match own.read > begun.now {
                        true => Read::Last(was.value),
                        false => Read::Nothing,
                    },
                ),
                _ => (Does::Nothing, Read::Nothing),
            };
            let leaves = (row.count > before.count).then(|| {
                let last = row.last.as_deref().expect("it has one");
                (last.value, last.level, last.step)
            });
            all.push(Passed {
                name,
                before: before.standing(),
                read: match *all_read > begun.now {
                    true => Read::All(before.clone()),
                    false => read,
                },
                does,
                leaves,
            });
            self.noted.push((name, before));
        }
        all
    }

    /// Whether what an element had to do with them is as it was made; and if so, all of that is done.
    pub fn pass(&mut self, passed: &[Passed]) -> bool {
        let none = Row::default();
        let is_as_it_was = |of: &Passed| {
            let row = self.rows.get(&of.name).map_or(&none, |(row, _)| row);
            let last = row.last.as_deref();
            row.standing() == of.before
                && match &of.read {
                    Read::Nothing => true,
                    Read::Last(value) => last.is_some_and(|last| last.value == *value),
                    Read::All(was) => was.values().eq(row.values()),
                }
        };
        if !passed.iter().all(is_as_it_was) {
            return false;
        }
        for of in passed {
            self.note(of.name);
            let now = self.now;
            let (row, all_read) = self.rows.entry(of.name).or_default();
            if matches!(of.read, Read::All(_)) {
                *all_read = now;
            }
            if let Some(last) = row.last.as_deref() {
                let mut new = last.clone();
                match of.does {
                    Does::Nothing => {}
                    Does::Add(by) => new.value = new.value.saturating_add(by),
                    Does::Set(value) => (new.value, new.set) = (value, now),
                }
                if matches!(of.read, Read::Last(_)) {
                    new.read = now;
                }
                row.put(new);
            }
            if let Some((value, level, step)) = of.leaves {
                let around = row.clone();
                row.put(Counter {
                    value,
                    level,
                    step,
                    made: now,
                    set: now,
                    read: 0,
                    around,
                });
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use renderer_content::store::Store;

    fn add(by: i32) -> Says {
        Says {
            add: Some(by),
            ..Says::default()
        }
    }

    fn reset(to: i32) -> Says {
        Says {
            reset: Some(to),
            ..Says::default()
        }
    }

    #[test]
    fn a_counter_ends_with_the_parent_of_its_element() {
        let store = Store::default();
        let (a, b) = (store.name("a"), store.name("b"));
        let mut counters = Counters::default();
        let [root, first] = [counters.begin(); 2];
        // The first child makes both, and the second goes on with them.
        counters.say(a, reset(3), 1, None);
        counters.say(b, add(1), 1, None);
        counters.end(first, 1);
        let second = counters.begin();
        counters.say(a, add(1), 1, None);
        assert_eq!((counters.last(a), counters.last(b)), (4, 1));
        // One in it has its own, which those around it do not see.
        let third = counters.begin();
        counters.say(a, reset(7), 2, None);
        assert_eq!(counters.all(a), [4, 7]);
        counters.end(third, 2);
        assert_eq!(counters.all(a), [4]);
        counters.end(second, 1);
        counters.end(root, 0);
        assert_eq!(counters.all(a), [0]);
    }

    #[test]
    fn what_passed_holds_where_the_numbers_that_it_shows_do() {
        let store = Store::default();
        let a = store.name("a");
        let mut counters = Counters::default();
        counters.say(a, reset(0), 0, None);
        let begun = counters.begin();
        counters.say(a, add(2), 1, None);
        let quiet = counters.end(begun, 1);
        let begun = counters.begin();
        counters.say(a, add(1), 1, None);
        assert_eq!(counters.last(a), 3);
        let shows = counters.end(begun, 1);
        assert!(counters.pass(&quiet));
        assert_eq!(counters.last(a), 5);
        assert!(!counters.pass(&shows), "it showed 3 and would show 6");
        counters.say(a, reset(2), 0, None);
        // Around it the reading is told of as well.
        let begun = counters.begin();
        assert!(counters.pass(&shows));
        let around = counters.end(begun, 1);
        assert_eq!(counters.last(a), 3);
        assert!(!counters.pass(&around));
        counters.say(a, reset(2), 0, None);
        assert!(counters.pass(&around));
    }
}
