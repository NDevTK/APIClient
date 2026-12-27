//! css-counter-styles-3: what a number is written as. The styles that a browser has by itself are rules as a page's are, in counters.css.
//!
//! Residual. Not covered: a rule in a shadow tree, which is for that tree alone, and `speak-as`. The next diff builds: the scopes of names,
//! as those of keyframes. Absence shows as: a list in a component that is numbered by another's style.

use crate::rule_text::tokenized;
use crate::sheet::Reader;
use crate::token::{Kind, Source, Token};
use renderer_base::{Text, Work};
use renderer_content::store::{Name, Store};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};
use std::task::Poll;

/// §3.1 The system descriptor. The last are those that §7 gives with an algorithm of their own.
#[derive(Clone, PartialEq, Debug)]
enum System {
    Cyclic,
    Fixed(i64),
    Symbolic,
    Alphabetic,
    Numeric,
    Additive,
    Extends(String),
    Hebrew,
    Armenian { is_upper: bool },
    Ethiopic,
    Ideographs(&'static Ideographs),
}

/// What a style that is drawn and not written shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mark {
    Disc,
    Circle,
    Square,
    Open,
    Closed,
}

/// What a rule says, each as far as it says it.
#[derive(Clone, Default, Debug)]
pub struct CounterStyle {
    system: Option<System>,
    symbols: Vec<String>,
    weights: Vec<u32>,
    negative: Option<[String; 2]>,
    prefix: Option<String>,
    suffix: Option<String>,
    range: Option<Vec<[i64; 2]>>,
    pad: Option<(usize, String)>,
    fallback: Option<String>,
    mark: Option<Mark>,
}

/// As Chrome has it, a number that would take more pieces than this is written by the fallback.
const LONGEST: usize = 120;

fn string<U: crate::unit::Unit>(source: Source<'_, U>, token: Token) -> Option<String> {
    let units = match token.kind {
        Kind::String => source.text(token),
        Kind::Ident => source.name(token),
        _ => return None,
    };
    Some(String::from_utf16_lossy(&units))
}

/// The words of a descriptor, with commas as they are.
enum Word {
    Text(String, bool),
    Number(i64),
    Comma,
}

fn words(text: &str) -> Option<Vec<Word>> {
    let units: Vec<u16> = text.encode_utf16().collect();
    tokenized(&units, |text| {
        let word = |token: &Token| match token.kind {
            Kind::Whitespace => None,
            Kind::Comma => Some(Some(Word::Comma)),
            Kind::Number => Some(Some(Word::Number(text.source.number(*token) as i64))),
            _ => {
                let is_ident = token.kind == Kind::Ident;
                Some(string(text.source, *token).map(|text| Word::Text(text, is_ident)))
            }
        };
        text.tokens.iter().filter_map(word).collect()
    })
}

impl CounterStyle {
    /// Of the descriptors of a rule. None where it has not the symbols that its system needs: §3.
    pub fn read(store: &Store, descriptors: &[(Name, Text)]) -> Option<CounterStyle> {
        let mut new = CounterStyle::default();
        let mut additive = None;
        for (name, text) in descriptors {
            let Some(words) = words(&text.to_string()) else {
                continue;
            };
            let one = || match words.as_slice() {
                [Word::Text(text, _)] => Some(text.clone()),
                _ => None,
            };
            match store.text(*name).to_string().as_str() {
                "system" => new.system = system(&words).or(new.system),
                "symbols" => {
                    let text = |word: &Word| match word {
                        Word::Text(text, _) => Some(text.clone()),
                        _ => None,
                    };
                    if let Some(all) = words.iter().map(text).collect::<Option<Vec<String>>>() {
                        new.symbols = all;
                    }
                }
                "additive-symbols" => additive = additive_symbols(&words).or(additive),
                "negative" => {
                    new.negative = match words.as_slice() {
                        [Word::Text(before, _)] => Some([before.clone(), String::new()]),
                        [Word::Text(before, _), Word::Text(behind, _)] => {
                            Some([before.clone(), behind.clone()])
                        }
                        _ => new.negative,
                    }
                }
                "prefix" => new.prefix = one().or(new.prefix),
                "suffix" => new.suffix = one().or(new.suffix),
                "fallback" => new.fallback = one().or(new.fallback),
                "range" => new.range = range(&words).or(new.range),
                "pad" => {
                    new.pad = match words.as_slice() {
                        [Word::Number(count), Word::Text(text, _)]
                        | [Word::Text(text, _), Word::Number(count)]
                            if *count >= 0 =>
                        {
                            Some((*count as usize, text.clone()))
                        }
                        _ => new.pad,
                    }
                }
                _ => {}
            }
        }
        let is_whole = match new.system.as_ref().unwrap_or(&System::Symbolic) {
            System::Additive => {
                (new.weights, new.symbols) = additive?.into_iter().unzip();
                true
            }
            System::Alphabetic | System::Numeric => new.symbols.len() >= 2,
            System::Cyclic | System::Fixed(_) | System::Symbolic => !new.symbols.is_empty(),
            System::Extends(_) => new.symbols.is_empty() && additive.is_none(),
            _ => true,
        };
        is_whole.then_some(new)
    }

    /// §4 Defining Anonymous Counter Styles: symbols().
    pub fn of_symbols(kind: &str, symbols: Vec<String>) -> Option<CounterStyle> {
        let system = system(&[Word::Text(kind.to_owned(), true)])?;
        Some(CounterStyle {
            system: Some(system),
            symbols,
            suffix: Some(" ".to_owned()),
            ..CounterStyle::default()
        })
    }

    /// What it does not say is as the style has it that it extends.
    fn extending(self, of: CounterStyle) -> CounterStyle {
        CounterStyle {
            system: of.system,
            symbols: of.symbols,
            weights: of.weights,
            negative: self.negative.or(of.negative),
            prefix: self.prefix.or(of.prefix),
            suffix: self.suffix.or(of.suffix),
            range: self.range.or(of.range),
            pad: self.pad.or(of.pad),
            fallback: self.fallback.or(of.fallback),
            mark: of.mark,
        }
    }

    fn holds(&self, value: i64) -> bool {
        if let Some(range) = &self.range {
            return range
                .iter()
                .any(|[from, to]| (*from..=*to).contains(&value));
        }
        match self.system.as_ref().unwrap_or(&System::Symbolic) {
            System::Symbolic | System::Alphabetic | System::Ethiopic => value >= 1,
            System::Additive => value >= 0,
            System::Hebrew => (0..=999_999).contains(&value),
            System::Armenian { .. } => (1..=99_999_999).contains(&value),
            _ => true,
        }
    }

    /// §2 step 3: the representation of the number without its sign, or none.
    fn initial(&self, value: i64) -> Option<String> {
        let count = self.symbols.len() as i64;
        let of = |at: i64| self.symbols[at as usize].as_str();
        let own = value.unsigned_abs() as i64;
        let digits = |places: Vec<i64>| Some(places.into_iter().rev().map(of).collect());
        match self.system.as_ref().unwrap_or(&System::Symbolic) {
            System::Cyclic => Some(of((value - 1).rem_euclid(count)).to_owned()),
            System::Fixed(first) => {
                let at = value - first;
                (0..count).contains(&at).then(|| of(at).to_owned())
            }
            System::Symbolic => {
                let times = (own + count - 1) / count;
                let is_short = own > 0 && times as usize <= LONGEST;
                is_short.then(|| of((own - 1) % count).repeat(times as usize))
            }
            System::Alphabetic => {
                let (mut rest, mut places) = (own, Vec::new());
                while rest > 0 {
                    places.push((rest - 1) % count);
                    rest = (rest - 1) / count;
                }
                (own > 0).then(|| digits(places))?
            }
            System::Numeric => {
                let mut places = vec![own % count];
                let mut rest = own / count;
                while rest > 0 {
                    places.push(rest % count);
                    rest /= count;
                }
                digits(places)
            }
            System::Additive => {
                if own == 0 {
                    let last = self.weights.last() == Some(&0);
                    return last.then(|| of(count - 1).to_owned());
                }
                let (mut rest, mut all, mut pieces) = (own, String::new(), 0);
                for (weight, symbol) in self.weights.iter().zip(&self.symbols) {
                    let weight = i64::from(*weight);
                    if weight == 0 || rest == 0 {
                        break;
                    }
                    pieces += (rest / weight) as usize;
                    if pieces > LONGEST {
                        return None;
                    }
                    all += &symbol.repeat((rest / weight) as usize);
                    rest %= weight;
                }
                (rest == 0).then_some(all)
            }
            System::Hebrew => Some(hebrew(own as u32)),
            System::Armenian { is_upper } => Some(armenian(own as u32, *is_upper)),
            System::Ethiopic => Some(ethiopic(own as u32)),
            System::Ideographs(of) => Some(of.write(own as u32)),
            System::Extends(_) => unreachable!("it is as what it extends"),
        }
    }

    /// The number as far as this style can write it: §2 without its fallback.
    fn write(&self, value: i32) -> Option<String> {
        let value = i64::from(value);
        let (length, pad) = self.pad.clone().unwrap_or_default();
        if length > LONGEST || !self.holds(value) {
            return None;
        }
        let own = self.initial(value)?;
        let has_sign = value < 0 && !matches!(self.system, Some(System::Cyclic | System::Fixed(_)));
        let sign = match (has_sign, &self.negative) {
            (false, _) => [String::new(), String::new()],
            (true, None) => ["-".to_owned(), String::new()],
            (true, Some(sign)) => sign.clone(),
        };
        let count = |text: &str| text.chars().count();
        let length = length.saturating_sub(count(&own) + count(&sign[0]) + count(&sign[1]));
        let [before, behind] = sign;
        Some(before + &pad.repeat(length) + &own + &behind)
    }
}

fn system(words: &[Word]) -> Option<System> {
    let (Word::Text(name, true), rest) = words.split_first()? else {
        return None;
    };
    let name = name.to_ascii_lowercase();
    Some(match (name.as_str(), rest) {
        ("cyclic", []) => System::Cyclic,
        ("fixed", []) => System::Fixed(1),
        ("fixed", [Word::Number(first)]) => System::Fixed(*first),
        ("symbolic", []) => System::Symbolic,
        ("alphabetic", []) => System::Alphabetic,
        ("numeric", []) => System::Numeric,
        ("additive", []) => System::Additive,
        ("extends", [Word::Text(of, true)]) => System::Extends(of.clone()),
        ("-internal-hebrew", []) => System::Hebrew,
        ("-internal-lower-armenian", []) => System::Armenian { is_upper: false },
        ("-internal-upper-armenian", []) => System::Armenian { is_upper: true },
        ("-internal-ethiopic-numeric", []) => System::Ethiopic,
        (name, []) => {
            let of = IDEOGRAPHS.iter().find(|of| of.name == name)?;
            System::Ideographs(of)
        }
        _ => return None,
    })
}

/// §3.8: weights that go down, each with its symbol, in either order.
fn additive_symbols(words: &[Word]) -> Option<Vec<(u32, String)>> {
    let mut all: Vec<(u32, String)> = Vec::new();
    for pair in words.split(|word| matches!(word, Word::Comma)) {
        let (weight, text) = match pair {
            [Word::Number(weight), Word::Text(text, _)]
            | [Word::Text(text, _), Word::Number(weight)] => (*weight, text),
            _ => return None,
        };
        let weight = u32::try_from(weight).ok()?;
        if all.last().is_some_and(|(before, _)| *before <= weight) {
            return None;
        }
        all.push((weight, text.clone()));
    }
    Some(all)
}

/// §3.5. An empty list is `auto`, which is what the system has.
fn range(words: &[Word]) -> Option<Vec<[i64; 2]>> {
    let bound = |word: &Word, endless: i64| match word {
        Word::Number(bound) => Some(*bound),
        Word::Text(text, true) if text.eq_ignore_ascii_case("infinite") => Some(endless),
        _ => None,
    };
    if matches!(words, [Word::Text(text, true)] if text.eq_ignore_ascii_case("auto")) {
        return None;
    }
    let mut all = Vec::new();
    for pair in words.split(|word| matches!(word, Word::Comma)) {
        let [from, to] = pair else { return None };
        let own = [bound(from, i64::MIN)?, bound(to, i64::MAX)?];
        if own[0] > own[1] {
            return None;
        }
        all.push(own);
    }
    Some(all)
}

/// The styles that a document has by their names, those of its own before the browser's.
#[derive(Clone, Default, Debug)]
pub struct CounterStyles {
    pub own: HashMap<String, Arc<CounterStyle>>,
}

/// Those of the browser, whose names Chrome lets no page write in another way than small letters.
fn browsers() -> &'static HashMap<String, Arc<CounterStyle>> {
    static ALL: OnceLock<HashMap<String, Arc<CounterStyle>>> = OnceLock::new();
    ALL.get_or_init(|| {
        let store = Store::default();
        let mut reader = Reader::of_counters();
        let text = include_str!("counters.css").as_bytes();
        let Poll::Ready(sheet) = reader.step(text, &store, &mut Work::new(u32::MAX)) else {
            unreachable!("the text is short");
        };
        let marks = [
            ("disc", Mark::Disc),
            ("circle", Mark::Circle),
            ("square", Mark::Square),
            ("disclosure-open", Mark::Open),
            ("disclosure-closed", Mark::Closed),
        ];
        let named = sheet.counters.iter().map(|(_, name, style)| {
            let (name, mut style) = (name.clone(), CounterStyle::clone(style));
            let mark = marks.iter().find(|(of, _)| *of == name);
            style.mark = mark.map(|(_, mark)| *mark);
            (name, Arc::new(style))
        });
        named.collect()
    })
}

impl CounterStyles {
    fn named(&self, name: &str) -> Option<&Arc<CounterStyle>> {
        self.own.get(name).or_else(|| browsers().get(name))
    }

    /// The style of a name with all that it takes from others: §3.1.7 "extends". One that nothing defines is `decimal`, and so is what
    /// a style extends that extends it.
    pub fn get(&self, name: &str) -> CounterStyle {
        let mut chain: Vec<(String, CounterStyle)> = Vec::new();
        let mut name = name.to_owned();
        let mut last = loop {
            let is_again = chain.iter().any(|(before, _)| *before == name);
            let style = self.named(&name).filter(|_| !is_again);
            let Some(style) = style else {
                break CounterStyle::clone(&browsers()["decimal"]);
            };
            let Some(System::Extends(of)) = &style.system else {
                break CounterStyle::clone(style);
            };
            chain.push((
                std::mem::replace(&mut name, of.clone()),
                CounterStyle::clone(style),
            ));
        };
        for (_, style) in chain.into_iter().rev() {
            last = style.extending(last);
        }
        last
    }

    /// §2 Counter Styles, "generate a counter representation".
    pub fn write(&self, style: &CounterStyle, value: i32) -> String {
        let mut tried: Vec<String> = Vec::new();
        let mut style = std::borrow::Cow::Borrowed(style);
        loop {
            if let Some(text) = style.write(value) {
                return text;
            }
            let next = style.fallback.clone().unwrap_or("decimal".to_owned());
            // A circle of them ends with `decimal`, which writes any.
            let next = match tried.contains(&next) {
                true => "decimal".to_owned(),
                false => next,
            };
            style = std::borrow::Cow::Owned(self.get(&next));
            tried.push(next);
        }
    }

    /// The same between what the style has around it in a marker.
    pub fn marker(&self, style: &CounterStyle, value: i32) -> String {
        let before = style.prefix.clone().unwrap_or_default();
        let behind = style.suffix.clone().unwrap_or(". ".to_owned());
        before + &self.write(style, value) + &behind
    }
}

impl CounterStyle {
    pub fn mark(&self) -> Option<Mark> {
        self.mark
    }
}

/// §7.1 Longhand East Asian Counter Styles.
#[derive(PartialEq, Debug)]
struct Ideographs {
    name: &'static str,
    /// Of ten thousand, a hundred million and a million million; of ten, a hundred and a thousand; and the digits from nought on.
    groups: [&'static str; 3],
    places: [char; 3],
    digits: [char; 10],
    is_korean: bool,
    is_informal: bool,
}

const CHINESE: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
const TRADITIONAL: [&str; 3] = ["萬", "億", "兆"];

const IDEOGRAPHS: [Ideographs; 7] = [
    Ideographs {
        name: "-internal-simp-chinese-informal",
        groups: ["万", "亿", "万亿"],
        places: ['十', '百', '千'],
        digits: CHINESE,
        is_korean: false,
        is_informal: true,
    },
    Ideographs {
        name: "-internal-simp-chinese-formal",
        groups: ["万", "亿", "万亿"],
        places: ['拾', '佰', '仟'],
        digits: ['零', '壹', '贰', '叁', '肆', '伍', '陆', '柒', '捌', '玖'],
        is_korean: false,
        is_informal: false,
    },
    Ideographs {
        name: "-internal-trad-chinese-informal",
        groups: TRADITIONAL,
        places: ['十', '百', '千'],
        digits: CHINESE,
        is_korean: false,
        is_informal: true,
    },
    Ideographs {
        name: "-internal-trad-chinese-formal",
        groups: TRADITIONAL,
        places: ['拾', '佰', '仟'],
        digits: ['零', '壹', '貳', '參', '肆', '伍', '陸', '柒', '捌', '玖'],
        is_korean: false,
        is_informal: false,
    },
    Ideographs {
        name: "-internal-korean-hangul-formal",
        groups: ["만", "억", "조"],
        places: ['십', '백', '천'],
        digits: ['영', '일', '이', '삼', '사', '오', '육', '칠', '팔', '구'],
        is_korean: true,
        is_informal: false,
    },
    Ideographs {
        name: "-internal-korean-hanja-informal",
        groups: TRADITIONAL,
        places: ['十', '百', '千'],
        digits: CHINESE,
        is_korean: true,
        is_informal: true,
    },
    Ideographs {
        name: "-internal-korean-hanja-formal",
        groups: TRADITIONAL,
        places: ['拾', '百', '仟'],
        digits: ['零', '壹', '貳', '參', '四', '五', '六', '七', '八', '九'],
        is_korean: true,
        is_informal: false,
    },
];

impl Ideographs {
    fn write(&self, value: u32) -> String {
        if value == 0 {
            return self.digits[0].to_string();
        }
        let mut groups: Vec<u32> = Vec::new();
        let mut rest = value;
        while rest > 0 {
            groups.push(rest % 10_000);
            rest /= 10_000;
        }
        let mut all = String::new();
        // Between two digits that are none any number of noughts is written once, in Chinese alone.
        let mut skipped = false;
        for (at, group) in groups.iter().enumerate().rev() {
            let mut own = String::new();
            for place in (0..4).rev() {
                let digit = group / 10u32.pow(place) % 10;
                if digit == 0 {
                    skipped |= !all.is_empty() || !own.is_empty();
                    continue;
                }
                if std::mem::take(&mut skipped) && !self.is_korean {
                    own.push(self.digits[0]);
                }
                let drops_one = self.is_informal
                    && digit == 1
                    && match self.is_korean {
                        true => place > 0 || at > 0,
                        // The ten of a group up to nineteen.
                        false => place == 1 && *group < 20,
                    };
                if !drops_one {
                    own.push(self.digits[digit as usize]);
                }
                if place > 0 {
                    own.push(self.places[place as usize - 1]);
                }
            }
            if *group > 0 && at > 0 {
                own += self.groups[at - 1];
                if self.is_korean {
                    own.push(' ');
                }
            }
            all += &own;
        }
        all.trim_end().to_owned()
    }
}

/// §7.2? of Chrome 159: `hebrew` up to 999999, a thousand behind a geresh.
fn hebrew(value: u32) -> String {
    let below = |value: u32| {
        let of = |code: u32| char::from_u32(code).expect("a Hebrew letter");
        let mut all = "ת".repeat((value / 400) as usize);
        let hundreds = value % 400 / 100;
        if hundreds > 0 {
            all.push(of(1511 + hundreds - 1));
        }
        let rest = value % 100;
        // They would spell a name of God.
        if matches!(rest, 15 | 16) {
            all.extend([of(1496), of(1487 + rest - 9)]);
            return all;
        }
        if rest >= 10 {
            all.push(['י', 'כ', 'ל', 'מ', 'נ', 'ס', 'ע', 'פ', 'צ'][rest as usize / 10 - 1]);
        }
        if !rest.is_multiple_of(10) {
            all.push(of(1487 + rest % 10));
        }
        all
    };
    match value {
        0 => "אפס".to_owned(),
        1..1000 => below(value),
        _ => below(value / 1000) + "׳" + &below(value % 1000),
    }
}

/// The same of the Armenian numbers up to 99999999, those above 9999 with a circumflex.
fn armenian(value: u32, is_upper: bool) -> String {
    let mut all = String::new();
    for (part, is_high) in [(value / 10_000, true), (value % 10_000, false)] {
        for (place, first) in [(1000, 0x54C), (100, 0x543), (10, 0x53A), (1, 0x531)] {
            let digit = part / place % 10;
            if digit == 0 {
                continue;
            }
            let code = match (place, digit) {
                (1000, 7) => 0x552,
                _ => first + digit - 1,
            };
            let code = code + if is_upper { 0 } else { 0x30 };
            all.push(char::from_u32(code).expect("an Armenian letter"));
            all.extend(is_high.then_some('\u{302}'));
        }
    }
    all
}

/// §7.3 Ethiopic Numeric Counter Style.
fn ethiopic(value: u32) -> String {
    let mut groups: Vec<u32> = Vec::new();
    let mut rest = value;
    while rest > 0 {
        groups.push(rest % 100);
        rest /= 100;
    }
    let mut all = String::new();
    let last = groups.len() - 1;
    let of = |code: u32| char::from_u32(code).expect("an Ethiopic number");
    for (at, group) in groups.iter().enumerate().rev() {
        let is_odd = at % 2 == 1;
        let is_dropped = *group == 1 && (at == last && last > 0 || is_odd);
        if *group > 0 && !is_dropped {
            all.extend((group / 10 > 0).then(|| of(0x1371 + group / 10)));
            all.extend((group % 10 > 0).then(|| of(0x1368 + group % 10)));
        }
        if is_odd && *group > 0 {
            all.push('\u{137B}');
        } else if !is_odd && at > 0 {
            all.push('\u{137C}');
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// tests/counters.txt has what Chrome 159 writes, by tests/counters.mjs.
    #[test]
    fn numbers_are_written_as_in_chrome() {
        let all = CounterStyles::default();
        let write = |name: &str, value: i32| all.write(&all.get(name), value);
        let rows = include_str!("../tests/counters.txt").lines();
        let mut wrong = Vec::new();
        for row in rows {
            let mut parts = row.split('\t');
            let mut next = || parts.next().expect("three parts");
            let (name, value, text) = (next(), next().parse().expect("a number"), next());
            let own = write(name, value);
            if own != text {
                wrong.push(format!("{name} {value}: {own} and not {text}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert_eq!(all.marker(&all.get("cjk-decimal"), 10), "一〇、");
        assert_eq!(all.get("circle").mark(), Some(Mark::Circle));
    }
}
