//! The pattern of a date for the fields that are asked for: UTS #35 Part 4 §2.6.2.2 "Matching Skeletons" as ICU's
//! `DateTimePatternGenerator` does it, whose distances and whose order decide between patterns that fit as well.

use crate::calendar::Calendar;
use crate::data::{Locale, Named};
use crate::date::{calendar_text, own_text};

/// The fields of a skeleton in ICU's order.
const FIELDS: usize = 16;
const YEAR: usize = 1;
const MONTH: usize = 3;
const WEEKDAY: usize = 6;
const PERIOD: usize = 10;
const HOUR: usize = 11;
const MINUTE: usize = 12;
const SECOND: usize = 13;
const FRACTION: usize = 14;
/// The fields of a date, and those of a time.
const DATE: u32 = (1 << PERIOD) - 1;
const TIME: u32 = (1 << FIELDS) - 1 - DATE;

/// What a letter is of as many times: its field, and a type whose distance to another says how well one stands for the other. Numbers
/// have types above zero, to which their length is added.
fn kind(letter: char, len: usize) -> Option<(usize, i32)> {
    const NUMBER: i32 = 0x100;
    const NARROW: i32 = -0x101;
    const SHORTER: i32 = -0x102;
    const SHORT: i32 = -0x103;
    const LONG: i32 = -0x104;
    const BY: i32 = 0x10;
    let word = match len {
        0..=3 => SHORT,
        4 => LONG,
        5 => NARROW,
        _ => SHORTER,
    };
    let number = NUMBER + len as i32;
    Some(match letter {
        'G' => (0, word),
        'y' => (YEAR, number),
        'Y' => (YEAR, number + BY),
        'u' => (YEAR, number + 2 * BY),
        'r' => (YEAR, number + 3 * BY),
        'U' => (YEAR, word),
        'Q' if len < 3 => (2, number),
        'Q' => (2, word),
        'q' if len < 3 => (2, number + BY),
        'q' => (2, word - BY),
        'M' if len < 3 => (MONTH, number),
        'M' => (MONTH, word),
        'L' if len < 3 => (MONTH, number + BY),
        'L' => (MONTH, word - BY),
        'w' => (4, number),
        'W' => (5, number),
        'E' => (WEEKDAY, word),
        'c' if len < 3 => (WEEKDAY, number + 2 * BY),
        'c' => (WEEKDAY, word - 2 * BY),
        'e' if len < 3 => (WEEKDAY, number + BY),
        'e' => (WEEKDAY, word - BY),
        'D' => (7, number),
        'F' => (8, number),
        'd' => (9, number),
        'g' => (9, number + BY),
        'a' => (PERIOD, word),
        'b' => (PERIOD, word - BY),
        'B' => (PERIOD, word - 3 * BY),
        'H' => (HOUR, number + 10 * BY),
        'k' => (HOUR, number + 11 * BY),
        'h' => (HOUR, number),
        'K' => (HOUR, number + BY),
        'm' => (MINUTE, number),
        's' => (SECOND, number),
        'A' => (SECOND, number + BY),
        'S' => (FRACTION, number),
        'v' if len < 4 => (15, SHORT - 2 * BY),
        'v' => (15, LONG - 2 * BY),
        'z' if len < 4 => (15, SHORT),
        'z' => (15, LONG),
        'Z' if len < 4 => (15, NARROW - BY),
        'Z' if len == 4 => (15, LONG - BY),
        'Z' => (15, SHORT - BY),
        'O' if len < 4 => (15, SHORT - BY),
        'O' => (15, LONG - BY),
        'V' if len < 4 => (15, SHORT - 2 * BY),
        'V' => (15, LONG - 2 * BY),
        _ => return None,
    })
}

/// A piece of a pattern: a field, or a text without its quotes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Item {
    Field(char, usize),
    Text(String),
}

/// UTS #35 Part 4 §8 Date Format Patterns.
pub fn items(pattern: &str) -> Vec<Item> {
    let mut out: Vec<Item> = Vec::new();
    let text = |c: char, out: &mut Vec<Item>| match out.last_mut() {
        Some(Item::Text(text)) => text.push(c),
        _ => out.push(Item::Text(c.to_string())),
    };
    let mut is_quoted = false;
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            if chars.peek() == Some(&'\'') {
                chars.next();
                text(c, &mut out);
            } else {
                is_quoted = !is_quoted;
            }
        } else if is_quoted || !c.is_ascii_alphabetic() {
            text(c, &mut out);
        } else {
            let mut len = 1;
            while chars.next_if_eq(&c).is_some() {
                len += 1;
            }
            out.push(Item::Field(c, len));
        }
    }
    out
}

/// The pattern again.
pub fn written(items: &[Item]) -> String {
    let mut out = String::new();
    for item in items {
        match item {
            Item::Field(c, len) => out.extend(std::iter::repeat_n(*c, *len)),
            Item::Text(text) => {
                let is_plain = !text.contains(|c: char| c.is_ascii_alphabetic());
                let text = text.replace('\'', "''");
                match is_plain {
                    true => out += &text,
                    false => out += &format!("'{text}'"),
                }
            }
        }
    }
    out
}

/// Which fields there are and how each is written.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Skeleton {
    kinds: [i32; FIELDS],
    /// The letters as they are given.
    given: [Option<(char, usize)>; FIELDS],
}

impl Skeleton {
    fn of(pattern: &str) -> Skeleton {
        let mut skeleton = Skeleton::default();
        for item in items(pattern) {
            let Item::Field(letter, len) = item else {
                continue;
            };
            if let Some((field, kind)) = kind(letter, len) {
                skeleton.kinds[field] = kind;
                skeleton.given[field] = Some((letter, len));
            }
        }
        // A part of a second is one of a second, and an hour of twelve has its half of the day.
        if skeleton.kinds[FRACTION] != 0
            && skeleton.kinds[MINUTE] != 0
            && skeleton.kinds[SECOND] == 0
        {
            skeleton.set(SECOND, 's', 1);
        }
        match skeleton.given[HOUR] {
            Some(('h' | 'K', _)) if skeleton.kinds[PERIOD] == 0 => skeleton.set(PERIOD, 'a', 1),
            Some(('H' | 'k', _)) => {
                skeleton.kinds[PERIOD] = 0;
                skeleton.given[PERIOD] = None;
            }
            _ => {}
        }
        skeleton
    }

    fn set(&mut self, field: usize, letter: char, len: usize) {
        self.kinds[field] = kind(letter, len).expect("a letter of the table").1;
        self.given[field] = Some((letter, len));
    }

    fn mask(&self) -> u32 {
        let has = self
            .kinds
            .iter()
            .enumerate()
            .filter(|(_, kind)| **kind != 0);
        has.fold(0, |mask, (field, _)| mask | 1 << field)
    }

    /// The letters again, in the order of the fields.
    fn written(&self) -> String {
        let letters = self.given.iter().flatten();
        letters
            .flat_map(|(letter, len)| std::iter::repeat_n(*letter, *len))
            .collect()
    }

    /// How far another is from the fields of the mask, and those that it misses.
    fn distance(&self, other: &Skeleton, mask: u32) -> (i32, u32) {
        let (mut distance, mut missing) = (0, 0);
        for field in 0..FIELDS {
            let own = if mask & 1 << field == 0 {
                0
            } else {
                self.kinds[field]
            };
            let others = other.kinds[field];
            distance += match (own, others) {
                _ if own == others => 0,
                (0, _) => 0x10000,
                (_, 0) => {
                    missing |= 1 << field;
                    0x1000
                }
                _ => (own - others).abs(),
            };
        }
        (distance, missing)
    }

    /// Its first letter, by which ICU's map goes.
    fn first(&self) -> u8 {
        self.given
            .iter()
            .flatten()
            .next()
            .map_or(0, |(letter, _)| *letter as u8)
    }

    /// Its letters without what tells patterns of the same fields apart only by a number's length.
    fn base(&self) -> [Option<(char, usize)>; FIELDS] {
        self.given.map(|given| {
            let (letter, len) = given?;
            let is_number = kind(letter, len).is_some_and(|(_, kind)| kind > 0);
            Some((letter, if is_number { 1 } else { len }))
        })
    }
}

struct Known {
    skeleton: Skeleton,
    pattern: String,
    /// Whether the locale names the skeleton, and it is not read from the pattern.
    is_named: bool,
}

/// The patterns of a locale.
pub struct Generator {
    locale: Locale,
    calendar: Calendar,
    system: String,
    known: Vec<Known>,
    /// Whether an hour is as long as it is asked for, and not as the pattern has it.
    is_hour_asked: bool,
}

/// The names of the widths of a date or a time.
pub const WIDTHS: [&str; 4] = ["full", "long", "medium", "short"];

impl Generator {
    pub fn new(locale: Locale, calendar: Calendar, system: &str) -> Generator {
        let mut this = Generator {
            locale,
            calendar,
            system: system.to_owned(),
            known: Vec::new(),
            is_hour_asked: true,
        };
        let single = [
            "G", "y", "Q", "M", "w", "W", "E", "d", "D", "F", "a", "H", "m", "s", "S", "v",
        ];
        for letter in single {
            this.add(letter, None);
        }
        for width in WIDTHS {
            this.add(
                calendar_text(locale, calendar, &format!("date/{width}")),
                None,
            );
            let time = calendar_text(locale, calendar, &format!("time/{width}"));
            this.add(time, None);
        }
        let mut named = Vec::new();
        for own in calendar.texts().iter().copied().chain([""]) {
            // The patterns of the Gregorian calendar are those of no other.
            let name = match own {
                "" if !named.is_empty() => break,
                "" => "skeleton/".to_owned(),
                own => format!("{own}/skeleton/"),
            };
            for other in locale.all(&name) {
                if !named.iter().any(|named: &Named| named.name == other.name) {
                    named.push(other);
                }
            }
        }
        // Those of the locale itself come first.
        named.sort_unstable_by_key(|named| (named.above, named.name));
        for named in named {
            this.add(named.text, Some(named.name));
        }
        // ICU goes through its map by the first letter, capitals first.
        this.known.sort_by_key(|known| known.skeleton.first());
        this
    }

    fn add(&mut self, pattern: &str, named: Option<&str>) {
        let skeleton = Skeleton::of(named.unwrap_or(pattern));
        let base = skeleton.base();
        let is_same_base = |known: &&Known| known.skeleton.base() == base;
        if named.is_none() && self.known.iter().any(|known| is_same_base(&known)) {
            return;
        }
        match self
            .known
            .iter_mut()
            .find(|known| known.skeleton == skeleton)
        {
            Some(known) if known.is_named => {}
            Some(known) => (known.pattern, known.is_named) = (pattern.to_owned(), true),
            None => self.known.push(Known {
                skeleton,
                pattern: pattern.to_owned(),
                is_named: named.is_some(),
            }),
        }
    }

    /// The nearest pattern for the fields of the mask, and the fields that it misses.
    fn nearest(&self, wanted: &Skeleton, mask: u32) -> (&Known, u32) {
        let mut best = None::<(i32, u32, &Known)>;
        for known in &self.known {
            let (distance, missing) = wanted.distance(&known.skeleton, mask);
            let is_better = best
                .as_ref()
                .is_none_or(|best| distance < best.0 || distance == best.0 && best.1 < missing);
            if is_better {
                best = Some((distance, missing, known));
            }
            if distance == 0 {
                break;
            }
        }
        let (_, missing, known) = best.expect("a locale has patterns");
        (known, missing)
    }

    /// The same with hours as long as the locale has them.
    pub fn with_own_hours(mut self) -> Generator {
        self.is_hour_asked = false;
        self
    }

    /// `getBestPattern`, with the hour as long as it is asked for.
    pub fn best(&self, skeleton: &str) -> String {
        let wanted = Skeleton::of(skeleton);
        let mask = wanted.mask();
        let (known, missing) = self.nearest(&wanted, u32::MAX);
        let (_, extra) = known.skeleton.distance(&wanted, u32::MAX);
        if missing == 0 && extra == 0 {
            return self.adjusted(&known.pattern, known, &wanted, false);
        }
        let date = self.appended(&wanted, mask & DATE);
        let time = self.appended(&wanted, mask & TIME);
        let (Some(date), Some(time)) = (&date, &time) else {
            return date.or(time).unwrap_or_default();
        };
        let month = wanted.given[MONTH].map_or(0, |(_, len)| len);
        let width = match month {
            4 if wanted.kinds[WEEKDAY] != 0 => "full",
            4 => "long",
            3 => "medium",
            _ => "short",
        };
        let both = calendar_text(self.locale, self.calendar, &format!("at/{width}"));
        both.replace("{1}", date).replace("{0}", time)
    }

    /// A pattern for the fields, behind which the pattern of the highest field that the nearest one misses is put. Others that it misses are left out, as in ICU.
    fn appended(&self, wanted: &Skeleton, fields: u32) -> Option<String> {
        if fields == 0 {
            return None;
        }
        let (known, mut missing) = self.nearest(wanted, fields);
        let mut pattern = self.adjusted(&known.pattern, known, wanted, false);
        let seconds = 1 << SECOND | 1 << FRACTION;
        if missing & seconds == 1 << FRACTION && fields & seconds == seconds {
            pattern = self.adjusted(&pattern, known, wanted, true);
            missing &= !(1 << FRACTION);
        }
        if missing != 0 {
            let (known, next) = self.nearest(wanted, missing);
            let more = self.adjusted(&known.pattern, known, wanted, false);
            if let Some(field) = (missing & !next).checked_ilog2() {
                pattern = self.append(field as usize, &pattern, &more);
            }
        }
        Some(pattern)
    }

    fn append(&self, field: usize, pattern: &str, more: &str) -> String {
        let names = [
            ("Era", "era"),
            ("Year", "year"),
            ("Quarter", "quarter"),
            ("Month", "month"),
            ("Week", "week"),
            ("*", "weekOfMonth"),
            ("Day-Of-Week", "weekday"),
            ("*", "dayOfYear"),
            ("*", "weekdayOfMonth"),
            ("Day", "day"),
            ("*", "dayperiod"),
            ("Hour", "hour"),
            ("Minute", "minute"),
            ("Second", "second"),
            ("*", "F14"),
            ("Timezone", "zone"),
        ];
        let (key, name) = names[field];
        let of = format!("append/{key}");
        let of = own_text(self.locale, self.calendar, &of).or_else(|| self.locale.text(&of));
        let name = self.locale.text(&format!("field/{name}")).unwrap_or(name);
        let of = of.unwrap_or("{0} \u{251C}{2}: {1}\u{2524}");
        let name = written(&[Item::Text(name.to_owned())]);
        of.replace("{2}", &name)
            .replace("{1}", more)
            .replace("{0}", pattern)
    }

    /// `adjustFieldTypes`: the fields of a pattern as they are asked for.
    fn adjusted(
        &self,
        pattern: &str,
        of: &Known,
        wanted: &Skeleton,
        with_fraction: bool,
    ) -> String {
        let mut out = Vec::new();
        for item in items(pattern) {
            let Item::Field(letter, len) = item else {
                out.push(item);
                continue;
            };
            let Some((field, own)) = kind(letter, len) else {
                out.push(item);
                continue;
            };
            if with_fraction && field == SECOND {
                out.push(item);
                let own = self.locale.text(&format!("symbol/{}/decimal", self.system));
                let decimal = own.unwrap_or_else(|| self.locale.say("symbol/latn/decimal"));
                out.push(Item::Text(decimal.to_owned()));
                out.extend(wanted.given[FRACTION].map(|(letter, len)| Item::Field(letter, len)));
                continue;
            }
            let Some((asked, asked_len)) = wanted.given[field] else {
                out.push(item);
                continue;
            };
            let asked_len = if asked == 'E' {
                asked_len.max(3)
            } else {
                asked_len
            };
            let mut new = asked_len;
            if field == MINUTE || field == SECOND || field == HOUR && !self.is_hour_asked {
                new = len;
            } else if of.is_named && !matches!(asked, 'c' | 'e') {
                let named = of.skeleton.given[field].map_or(0, |(_, len)| len);
                let is_asked_number = wanted.kinds[field] > 0;
                if named == asked_len || (own > 0) != is_asked_number {
                    new = len;
                }
            }
            let keeps = matches!(field, HOUR | MONTH | WEEKDAY) || field == YEAR && asked != 'Y';
            let letter = match if keeps { letter } else { asked } {
                'E' if new < 3 => 'e',
                letter => letter,
            };
            out.push(Item::Field(letter, new));
        }
        written(&out)
    }
}

/// The fields of a pattern: `staticGetSkeleton`.
pub fn skeleton(pattern: &str) -> String {
    Skeleton::of(pattern).written()
}
