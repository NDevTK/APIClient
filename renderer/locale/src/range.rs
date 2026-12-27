//! A range of dates as text: UTS #35 Part 4 §2.6.3 "intervalFormats", with the patterns that ICU's `DateIntervalFormat` chooses and with
//! what V8 says of whose each part is.

use crate::calendar::Calendar;
use crate::data::Locale;
use crate::date::{DateTimeFormat, HourCycle, Piece, calendar_text, hours_by, plain};
use crate::number::{Part, part};
use crate::pattern::{Generator, Item, items, skeleton, written};

/// ECMA-402 §11.5.8 PartitionDateTimeRangePattern ( dateTimeFormat, x, y ): the [[Source]] of a part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Start,
    End,
    Shared,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Start => "startRange",
            Source::End => "endRange",
            Source::Shared => "shared",
        }
    }
}

/// The fields by which two dates may differ, the largest one first: the letters of their patterns, and a level for each that grows as they
/// become smaller.
const FIELDS: [(char, i32); 9] = [
    ('G', 0),
    ('y', 10),
    ('M', 20),
    ('d', 30),
    ('a', 40),
    ('h', 50),
    ('m', 60),
    ('s', 70),
    ('S', 80),
];
const ERA: usize = 0;
const YEAR: usize = 1;
const MONTH: usize = 2;
const DAY: usize = 3;
const HALF: usize = 4;
const HOUR: usize = 5;
const MINUTE: usize = 6;

fn level(letter: char) -> i32 {
    match letter {
        'y' | 'Y' | 'u' | 'U' | 'r' => 10,
        'M' | 'L' | 'Q' | 'q' | 'w' => 20,
        'd' | 'E' | 'e' | 'c' | 'F' | 'W' => 30,
        'a' => 40,
        'h' | 'H' | 'k' | 'K' => 50,
        'm' => 60,
        's' => 70,
        'S' => 80,
        'B' | 'b' => -1,
        _ => 0,
    }
}

/// `SimpleDateFormat::isFieldUnitIgnored`: whether all that a pattern has is larger than the field.
fn is_ignored(pattern: &[Item], field: usize) -> bool {
    pattern.iter().all(|item| match item {
        Item::Field(letter, _) => FIELDS[field].1 > level(*letter),
        Item::Text(_) => true,
    })
}

/// What stands for a difference: the pattern of the one date and that of the other, or with an empty first one the pattern of both.
#[derive(Clone, Default, Debug)]
struct Interval {
    first: Vec<Item>,
    second: Vec<Item>,
    is_later_first: bool,
}

/// How often a letter is in a skeleton.
fn width(skeleton: &str, letter: char) -> usize {
    skeleton.chars().filter(|own| *own == letter).count()
}

/// How well one skeleton is for another: `DateIntervalInfo::getBestSkeleton`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Fit {
    Same,
    /// The same fields in other lengths.
    Lengths,
    /// The same but for letters that no skeleton of an interval has.
    Letters,
    Other,
}

type Known = Vec<(&'static str, [Option<&'static str>; 9])>;

/// The intervals that a calendar has in a locale, by the skeletons and the fields.
fn known(locale: Locale, calendar: Calendar) -> Known {
    let mut all = Known::new();
    let texts = calendar.texts();
    let names: Vec<String> = match texts {
        [] => vec!["interval/".to_owned()],
        texts => texts.iter().map(|own| format!("{own}/interval/")).collect(),
    };
    for named in names.iter().flat_map(|name| locale.all(name)) {
        let Some((skeleton, field)) = named.name.split_once('/') else {
            continue;
        };
        let field = match field {
            "B" => "a",
            "H" => "h",
            field => field,
        };
        let Some(field) = FIELDS.iter().position(|(own, _)| field.starts_with(*own)) else {
            continue;
        };
        let at = all.iter().position(|(own, _)| *own == skeleton);
        let at = at.unwrap_or_else(|| {
            all.push((skeleton, [None; 9]));
            all.len() - 1
        });
        all[at].1[field].get_or_insert(named.text);
    }
    all
}

/// How far an interval's skeleton is from another one.
fn distance(own: &str, other: &str) -> (usize, Fit) {
    let (mut distance, mut fit) = (0, Fit::Lengths);
    for letter in ('A'..='z').filter(char::is_ascii_alphabetic) {
        let (own, other) = (width(own, letter), width(other, letter));
        if own == other {
            continue;
        }
        if own == 0 || other == 0 {
            (distance, fit) = (distance + 0x1000, Fit::Other);
        } else if letter == 'M' && (own <= 2) != (other <= 2) {
            distance += 0x100;
        } else {
            distance += own.abs_diff(other);
        }
    }
    (distance, if distance == 0 { Fit::Same } else { fit })
}

fn best(known: &Known, skeleton: &str) -> Option<(&'static str, Fit)> {
    let plain: String = skeleton
        .chars()
        .filter(|letter| !matches!(letter, 'a' | 'b'))
        .map(|letter| match letter {
            'z' => 'v',
            'k' => 'H',
            'K' => 'h',
            letter => letter,
        })
        .collect();
    let of = known.iter().map(|(own, _)| (distance(&plain, own), *own));
    let ((_, fit), own) = of.min_by_key(|((distance, _), _)| *distance)?;
    let fit = match fit {
        Fit::Other => Fit::Other,
        _ if plain != skeleton => Fit::Letters,
        fit => fit,
    };
    Some((own, fit))
}

/// `DateIntervalFormat::adjustFieldWidth`: the pattern with fields as long as they are asked for, where it has them as long as its skeleton.
fn adjusted(pattern: &str, asked: &str, own: &str, fit: Fit) -> Vec<Item> {
    let mut all = items(pattern);
    for item in &mut all {
        let Item::Field(letter, len) = item else {
            continue;
        };
        if fit == Fit::Letters {
            *letter = match *letter {
                'v' if asked.contains('z') => 'z',
                'h' if asked.contains('K') => 'K',
                'H' if asked.contains('k') => 'k',
                'a' if asked.contains('b') => 'b',
                letter => letter,
            };
        }
        let of = if *letter == 'L' { 'M' } else { *letter };
        let own = match width(own, of) {
            0 if matches!(of, 'a' | 'b') => 1,
            own => own,
        };
        if own == *len {
            *len = width(asked, of).max(own);
        }
    }
    all
}

/// The four skeletons of `DateIntervalFormat::getDateTimeSkeleton`: that of the date, the same without lengths that intervals do not tell
/// apart, and those of the time.
#[derive(Default, Debug)]
struct Skeletons {
    date: String,
    plain_date: String,
    time: String,
    plain_time: String,
}

impl Skeletons {
    fn of(skeleton: &str) -> Skeletons {
        let mut all = Skeletons::default();
        let mut hour = None;
        for letter in skeleton.chars() {
            match letter {
                'E' | 'd' | 'M' | 'y' => all.date.push(letter),
                'h' | 'H' | 'k' | 'K' => {
                    all.time.push(letter);
                    hour = hour.or(Some(letter));
                }
                'm' | 'z' | 'v' => all.time.push(letter),
                'a' | 'V' | 'Z' | 's' | 'S' | 'A' | 'b' | 'B' => {
                    all.time.push(letter);
                    all.plain_time.push(letter);
                }
                'G' | 'Y' | 'u' | 'Q' | 'q' | 'L' | 'W' | 'w' | 'D' | 'F' | 'g' | 'e' | 'c'
                | 'U' | 'r' => {
                    all.date.push(letter);
                    all.plain_date.push(letter);
                }
                _ => {}
            }
        }
        let count = |letter: char| width(skeleton, letter);
        let repeat = |letter: char, count: usize| letter.to_string().repeat(count);
        all.plain_date += &repeat('y', count('y'));
        all.plain_date += &repeat(
            'M',
            if count('M') < 3 {
                count('M').min(1)
            } else {
                count('M').min(5)
            },
        );
        all.plain_date += &repeat(
            'E',
            if count('E') <= 3 {
                count('E').min(1)
            } else {
                count('E').min(5)
            },
        );
        all.plain_date += &repeat('d', count('d').min(1));
        all.plain_time.extend(hour);
        for letter in ['m', 'z', 'v'] {
            all.plain_time += &repeat(letter, count(letter).min(1));
        }
        all
    }
}

/// A DateTimeFormat for ranges.
#[derive(Debug)]
pub struct RangeFormat {
    format: DateTimeFormat,
    pattern: Vec<Item>,
    /// The patterns of the date and of the time alone, where there are both.
    parts: Option<(Vec<Item>, Vec<Item>)>,
    /// How a time and a date come together, and two dates without a pattern of their own.
    both: &'static str,
    fallback: &'static str,
    intervals: [Option<Interval>; 9],
}

struct Maker {
    known: Known,
    generator: Generator,
    cycle: HourCycle,
    is_later_first: bool,
    intervals: [Option<Interval>; 9],
    /// The skeletons with the last field in front that they had no pattern for.
    longer: Option<(String, String)>,
}

impl Maker {
    fn best(&self, skeleton: &str) -> String {
        hours_by(&self.generator.best(skeleton), self.cycle)
    }

    /// `DateIntervalFormat::normalizeHourMetacharacters`: an hour of twelve is one letter, with one for the half of the day behind it.
    fn plain_hours(&self, skeleton: &str) -> String {
        let is_hour = |letter: char| matches!(letter, 'h' | 'H' | 'k' | 'K');
        let is_half = |letter: char| matches!(letter, 'a' | 'b' | 'B');
        let Some(hour) = skeleton.chars().find(|letter| is_hour(*letter)) else {
            return skeleton.to_owned();
        };
        let of = items(&self.best(&hour.to_string()));
        let find = |all: &[char]| {
            let has = |letter: &char| {
                of.iter()
                    .any(|item| matches!(item, Item::Field(own, _) if own == letter))
            };
            all.iter().copied().find(has)
        };
        let count =
            |is_it: &dyn Fn(char) -> bool| skeleton.chars().filter(|letter| is_it(*letter)).count();
        let len = match count(&is_hour).max(count(&is_half)) {
            5.. => 5,
            3.. => 3,
            _ => 1,
        };
        let hour = find(&['h', 'K', 'k']).unwrap_or('H');
        let half = find(&['b', 'B']);
        let half = half
            .or_else(|| skeleton.chars().find(|letter| is_half(*letter)))
            .unwrap_or('a');
        let mut out = String::new();
        let mut is_there = false;
        for letter in skeleton.chars().filter(|letter| !is_half(*letter)) {
            if !is_hour(letter) {
                out.push(letter);
            } else if !std::mem::replace(&mut is_there, true) {
                out.push(hour);
                if matches!(hour, 'h' | 'K') {
                    out.extend(std::iter::repeat_n(half, len));
                }
            }
        }
        out
    }

    /// Two parts of a pattern, the second of which begins with the first field that comes again.
    fn split(&mut self, field: usize, pattern: Vec<Item>, is_later_first: bool) {
        let mut seen = Vec::new();
        let at = pattern.iter().position(|item| match item {
            Item::Field(letter, _) if seen.contains(letter) => true,
            Item::Field(letter, _) => {
                seen.push(*letter);
                false
            }
            Item::Text(_) => false,
        });
        let at = at.unwrap_or(pattern.len());
        self.intervals[field] = Some(Interval {
            second: pattern[at..].to_vec(),
            first: pattern[..at].to_vec(),
            is_later_first,
        });
    }

    fn whole(&mut self, field: usize, skeleton: &str) {
        self.intervals[field] = Some(Interval {
            first: Vec::new(),
            second: items(&self.best(skeleton)),
            is_later_first: self.is_later_first,
        });
    }

    fn text(&self, skeleton: &str, field: usize) -> Option<&'static str> {
        let of = self.known.iter().find(|(own, _)| *own == skeleton);
        of.and_then(|(_, all)| all[field])
    }

    /// `setIntervalPattern` of a field: whether it has a pattern, and some field so far was put in front of the skeletons.
    fn set(&mut self, field: usize, asked: &str, own: &str, mut fit: Fit, extends: bool) -> bool {
        let mut own = own.to_owned();
        let mut text = self.text(&own, field);
        if text.is_none() {
            if is_ignored(&items(&own), field) {
                return false;
            }
            if field == HALF {
                if let Some(text) = self.text(&own, HOUR) {
                    self.put(field, text, asked, &own, fit, true);
                }
                return false;
            }
            if extends {
                let letter = FIELDS[field].0;
                let more = (format!("{letter}{asked}"), format!("{letter}{own}"));
                text = self.text(&more.1, field);
                if text.is_none()
                    && fit == Fit::Same
                    && let Some((nearest, next)) = best(&self.known, &more.1)
                {
                    fit = next;
                    if fit != Fit::Other {
                        text = self.text(nearest, field);
                        own = nearest.to_owned();
                    }
                }
                self.longer = Some(more);
            }
        }
        let Some(text) = text else {
            return false;
        };
        self.put(field, text, asked, &own, fit, false);
        self.longer.is_some()
    }

    fn put(&mut self, field: usize, text: &str, asked: &str, own: &str, fit: Fit, always: bool) {
        let (text, is_later_first) = match text.split_once("First:") {
            Some(("latest", text)) => (text, true),
            Some(("earliest", text)) => (text, false),
            _ => (text, self.is_later_first),
        };
        let pattern = match fit {
            Fit::Same if !always => items(text),
            _ => adjusted(text, asked, own, fit),
        };
        self.split(field, pattern, is_later_first);
    }

    /// `setSeparateDateTimePtn`: whether there are intervals of these fields.
    fn separate(&mut self, of: &Skeletons) -> bool {
        let is_date = of.plain_time.is_empty();
        let asked = if is_date {
            &of.plain_date
        } else {
            &of.plain_time
        };
        let Some((own, fit)) = best(&self.known, asked) else {
            return false;
        };
        if fit == Fit::Other {
            return false;
        }
        if !is_date {
            for field in [MINUTE, HOUR, HALF] {
                self.set(field, asked, own, fit, false);
            }
            return true;
        }
        let (mut asked, mut own) = (asked.clone(), own.to_owned());
        self.set(DAY, &asked, &own, fit, true);
        if self.set(MONTH, &asked, &own, fit, true) {
            (asked, own) = self.longer.clone().expect("it says that there are some");
        }
        self.set(YEAR, &asked, &own, fit, true);
        self.set(ERA, &asked, &own, fit, true);
        true
    }
}

impl RangeFormat {
    pub fn new(format: DateTimeFormat, cycle: HourCycle) -> RangeFormat {
        let (locale, calendar) = (format.locale, format.calendar);
        let own = skeleton(&written(&format.pattern));
        let fallback = calendar_text(locale, calendar, "interval/intervalFormatFallback");
        let mut maker = Maker {
            known: known(locale, calendar),
            generator: Generator::new(locale, calendar, &format.system).with_own_hours(),
            cycle,
            is_later_first: fallback.find("{1}") < fallback.find("{0}"),
            intervals: Default::default(),
            longer: None,
        };
        let of = Skeletons::of(&maker.plain_hours(&own));
        let both = locale.say("both/medium");
        let pattern = items(&maker.best(&own));
        let has = [!of.date.is_empty(), !of.time.is_empty()];
        let is_found = maker.separate(&of);
        if has == [false, true] {
            // Of two days a time alone has its date with it.
            for (field, date) in [(DAY, "yMd"), (MONTH, "yMd"), (YEAR, "yMd"), (ERA, "GyMd")] {
                maker.whole(field, &format!("{date}{}", of.time));
            }
        } else if is_found && has == [true, true] {
            let mut own = own;
            for field in [DAY, MONTH, YEAR, ERA] {
                let letter = FIELDS[field].0;
                if !of.date.contains(letter) {
                    own.insert(0, letter);
                    maker.whole(field, &own);
                }
            }
            let date = maker.best(&of.date);
            for field in [HALF, HOUR, MINUTE] {
                let Some(interval) = maker.intervals[field]
                    .clone()
                    .filter(|of| !of.first.is_empty())
                else {
                    continue;
                };
                let time = written(&interval.first) + &written(&interval.second);
                let all = both.replace("{1}", &date).replace("{0}", &time);
                maker.split(field, items(&all), interval.is_later_first);
            }
        }
        let is_whole = !of.plain_date.is_empty() && !of.plain_time.is_empty();
        let parts = is_whole.then(|| {
            let [date, time] = [&of.plain_date, &of.plain_time].map(|of| items(&maker.best(of)));
            (date, time)
        });
        RangeFormat {
            intervals: maker.intervals,
            format,
            pattern,
            parts,
            both,
            fallback,
        }
    }

    /// The first of the fields that two dates differ by, as a place in `FIELDS`.
    fn difference(&self, from: i64, to: i64) -> Option<usize> {
        let [from, to] = [from, to].map(|time| self.format.fields(time));
        from.iter().zip(&to).position(|(from, to)| from != to)
    }

    fn pieces(&self, from: i64, to: i64) -> Option<Vec<Piece>> {
        let field = self.difference(from, to)?;
        let one = |pattern: &[Item], time: i64| self.format.pieces(pattern, time);
        let literal = |text: &str| vec![(None, part("literal", plain(text)))];
        // The parts of a pattern with places, without quotes.
        let filled = |pattern: &str, of: [&dyn Fn() -> Vec<Piece>; 2]| {
            let mut out = Vec::new();
            let mut left = pattern;
            while let Some(at) = left.find('{') {
                out.extend(literal(&left[..at]));
                out.extend(of[usize::from(&left[at + 1..at + 2] == "1")]());
                left = &left[at + 3..];
            }
            out.extend(literal(left));
            out
        };
        let two = |pattern: &[Item]| {
            filled(
                self.fallback,
                [&|| one(pattern, from), &|| one(pattern, to)],
            )
        };
        let fallback = |pattern: &[Item]| match &self.parts {
            Some((date, time)) if field >= HALF => {
                filled(self.both, [&|| two(time), &|| one(date, from)])
            }
            _ => two(pattern),
        };
        Some(match &self.intervals[field] {
            None if is_ignored(&self.pattern, field) => return None,
            None => fallback(&self.pattern),
            Some(interval) if interval.first.is_empty() => fallback(&interval.second),
            Some(interval) => {
                let (first, second) = if interval.is_later_first {
                    (to, from)
                } else {
                    (from, to)
                };
                let mut all = one(&interval.first, first);
                all.extend(one(&interval.second, second));
                all
            }
        })
    }

    /// The parts of a range, or none where one date stands for both.
    pub fn parts(&self, from: i64, to: i64) -> Option<Vec<(Part, Source)>> {
        let mut all: Vec<(Option<char>, Part, usize)> = Vec::new();
        let mut end = 0;
        for (letter, part) in self.pieces(from, to)? {
            end += part.text.len();
            match all
                .last_mut()
                .filter(|last| letter.is_none() && last.0.is_none())
            {
                Some(last) => {
                    (last.1.text, last.2) = (format!("{}{}", last.1.text, part.text), end)
                }
                None if part.text.is_empty() => {}
                None => all.push((letter, part, end)),
            }
        }
        let place = |(_, part, end): &(Option<char>, Part, usize)| (end - part.text.len(), *end);
        // Each date reaches from its first field that the other one has too to its last.
        let mut spans = [(usize::MAX, 0); 2];
        for (i, one) in all.iter().enumerate().filter(|(_, one)| one.0.is_some()) {
            let Some(other) = all[i + 1..].iter().find(|other| other.0 == one.0) else {
                continue;
            };
            for (span, of) in spans.iter_mut().zip([one, other]) {
                let (start, end) = place(of);
                *span = (span.0.min(start), span.1.max(end));
            }
        }
        if spans[0].0 == usize::MAX {
            return None;
        }
        if self.is_later_first(from, to) {
            spans.swap(0, 1);
        }
        let parts = all.into_iter().map(|of| {
            let (start, end) = place(&of);
            let is_in = |span: (usize, usize)| span.0 <= start && end <= span.1;
            let source = match spans {
                [first, _] if is_in(first) => Source::Start,
                [_, second] if is_in(second) => Source::End,
                _ => Source::Shared,
            };
            (of.1, source)
        });
        Some(parts.collect())
    }

    fn is_later_first(&self, from: i64, to: i64) -> bool {
        let field = self.difference(from, to);
        match field.and_then(|field| self.intervals[field].as_ref()) {
            Some(interval) if !interval.first.is_empty() => interval.is_later_first,
            _ => self.fallback.find("{1}") < self.fallback.find("{0}"),
        }
    }
}
