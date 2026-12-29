//! mediaqueries-5: a list of media queries, what each asks, and whether it holds. Which features there are, and what a value of
//! each may be, is Chrome 159's, by asking it. One of its answers is not followed: it takes a length for a ratio. The features of a
//! container (`container`) are read and tested as those here are.

use crate::calc::evaluate;
use crate::condition::{Condition, ConditionReader, Op, Tests, Truth, word_of};
use crate::grammar::{Alone, Grammar};
use crate::numeric::Unit;
use crate::parser::{Span, Text};
use crate::reader::{Reader, Reading};
use crate::token::Kind;
use crate::unit::Unit as CodeUnit;
use crate::value::{Item, Value, Values};
use crate::value_text;
use renderer_base::Work;
use renderer_content::store::Store;
use std::task::Poll;

pub mod container;

/// What a feature's value is.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kinds {
    /// §2.4.3 "range" type features.
    Range(Alone),
    /// A number that is 0 or 1, with no range.
    Discrete,
    Words(&'static [&'static str]),
}

/// Which features there are, each with what a value of it is.
type Features = &'static [(&'static str, Kinds)];

/// css-conditional-5 §6.1 Size Container Features.
const OF_CONTAINERS: Features = {
    use Alone::{Length, Ratio};
    use Kinds::{Range, Words};
    &[
        ("width", Range(Length)),
        ("height", Range(Length)),
        ("inline-size", Range(Length)),
        ("block-size", Range(Length)),
        ("aspect-ratio", Range(Ratio)),
        ("orientation", Words(&["landscape", "portrait"])),
    ]
};

/// The features of Chrome 159, each with its place in `Machine::numbers` or its words.
const FEATURES: Features = {
    use Alone::{Integer, Length, Number, Ratio, Resolution};
    use Kinds::{Discrete, Range, Words};
    &[
        ("width", Range(Length)),
        ("height", Range(Length)),
        ("device-width", Range(Length)),
        ("device-height", Range(Length)),
        ("aspect-ratio", Range(Ratio)),
        ("device-aspect-ratio", Range(Ratio)),
        ("resolution", Range(Resolution)),
        ("-webkit-device-pixel-ratio", Range(Number)),
        ("color", Range(Integer)),
        ("color-index", Range(Integer)),
        ("monochrome", Range(Integer)),
        ("horizontal-viewport-segments", Range(Integer)),
        ("vertical-viewport-segments", Range(Integer)),
        ("grid", Discrete),
        ("-webkit-transform-3d", Discrete),
        ("orientation", Words(&["landscape", "portrait"])),
        ("hover", Words(&["hover", "none"])),
        ("any-hover", Words(&["hover", "none"])),
        ("pointer", Words(&["fine", "none", "coarse"])),
        ("any-pointer", Words(&["fine", "none", "coarse"])),
        ("prefers-color-scheme", Words(&["light", "dark"])),
        (
            "prefers-reduced-motion",
            Words(&["no-preference", "reduce"]),
        ),
        (
            "prefers-contrast",
            Words(&["no-preference", "more", "less", "custom"]),
        ),
        (
            "prefers-reduced-transparency",
            Words(&["no-preference", "reduce"]),
        ),
        ("forced-colors", Words(&["none", "active"])),
        (
            "display-mode",
            Words(&[
                "browser",
                "fullscreen",
                "standalone",
                "minimal-ui",
                "window-controls-overlay",
                "picture-in-picture",
                "tabbed",
            ]),
        ),
        ("update", Words(&["fast", "none", "slow"])),
        ("overflow-block", Words(&["scroll", "none", "paged"])),
        ("overflow-inline", Words(&["scroll", "none"])),
        ("scripting", Words(&["enabled", "none", "initial-only"])),
        ("color-gamut", Words(&["srgb", "p3", "rec2020"])),
        ("dynamic-range", Words(&["standard", "high"])),
        ("scan", Words(&["none", "interlace", "progressive"])),
        ("device-posture", Words(&["continuous", "folded"])),
    ]
};

/// What the queries are asked of.
#[derive(Clone, PartialEq, Debug)]
pub struct Machine {
    /// In CSS pixels.
    pub viewport: [f64; 2],
    pub screen: [f64; 2],
    pub scale: f64,
    /// Bits a colour.
    pub color: f64,
    /// The words of features that are not the first of their row.
    pub words: Vec<(&'static str, &'static str)>,
}

impl Default for Machine {
    /// A window of a machine with a mouse and a screen of its own.
    fn default() -> Machine {
        Machine {
            viewport: [1280.0, 720.0],
            screen: [1280.0, 720.0],
            scale: 1.0,
            color: 8.0,
            words: Vec::new(),
        }
    }
}

/// What a test is asked of.
trait Answers {
    fn number(&self, feature: &str) -> f64;
    fn word(&self, feature: &str, words: &'static [&'static str]) -> &'static str;
    /// A length in pixels.
    fn length(&self, value: f64, unit: Unit) -> Option<(f64, Unit)>;
}

/// §5.1 "orientation".
fn orientation([across, down]: [f64; 2]) -> &'static str {
    if down >= across {
        "portrait"
    } else {
        "landscape"
    }
}

impl Answers for Machine {
    fn number(&self, feature: &str) -> f64 {
        let ratio = |[across, down]: [f64; 2]| across / down;
        match feature {
            "width" => self.viewport[0],
            "height" => self.viewport[1],
            "device-width" => self.screen[0],
            "device-height" => self.screen[1],
            "aspect-ratio" => ratio(self.viewport),
            "device-aspect-ratio" => ratio(self.screen),
            "resolution" | "-webkit-device-pixel-ratio" => self.scale,
            "color" => self.color,
            "color-index" | "monochrome" | "grid" => 0.0,
            // One segment each way, and transforms in space.
            _ => 1.0,
        }
    }

    fn word(&self, feature: &str, words: &'static [&'static str]) -> &'static str {
        if feature == "orientation" {
            return orientation(self.viewport);
        }
        let own = self.words.iter().find(|word| word.0 == feature);
        own.map_or(words[0], |word| word.1)
    }

    /// §1.3 Units: a length that is no element's is by the initial font.
    fn length(&self, value: f64, unit: Unit) -> Option<(f64, Unit)> {
        let [across, down] = self.viewport;
        let by = match unit {
            Unit::Em | Unit::Rem | Unit::Ic | Unit::Ric => 16.0,
            Unit::Ex | Unit::Rex | Unit::Ch | Unit::Rch => 8.0,
            Unit::Vw
            | Unit::Svw
            | Unit::Lvw
            | Unit::Dvw
            | Unit::Cqw
            | Unit::Vi
            | Unit::Svi
            | Unit::Lvi
            | Unit::Dvi
            | Unit::Cqi => across / 100.0,
            Unit::Vh
            | Unit::Svh
            | Unit::Lvh
            | Unit::Dvh
            | Unit::Cqh
            | Unit::Vb
            | Unit::Svb
            | Unit::Lvb
            | Unit::Dvb
            | Unit::Cqb => down / 100.0,
            Unit::Vmin | Unit::Svmin | Unit::Lvmin | Unit::Dvmin | Unit::Cqmin => {
                across.min(down) / 100.0
            }
            Unit::Vmax | Unit::Svmax | Unit::Lvmax | Unit::Dvmax | Unit::Cqmax => {
                across.max(down) / 100.0
            }
            // A line and a capital letter are as high as Chrome's own font has them.
            Unit::Lh | Unit::Rlh => 18.0,
            Unit::Cap | Unit::Rcap => 11.0,
            _ => return None,
        };
        Some((value * by, Unit::Px))
    }
}

/// How the feature's value stands to another one: the feature is on the left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Compared {
    Less,
    LessOrEqual,
    Equal,
    GreaterOrEqual,
    Greater,
}

impl Compared {
    fn text(self) -> &'static str {
        ["<", "<=", "=", ">=", ">"][self as usize]
    }

    fn turned(self) -> Compared {
        use Compared::{Equal, Greater, GreaterOrEqual, Less, LessOrEqual};
        [Greater, GreaterOrEqual, Equal, LessOrEqual, Less][self as usize]
    }

    fn holds(self, a: f64, b: f64) -> bool {
        match self {
            Compared::Less => a < b,
            Compared::LessOrEqual => a <= b,
            Compared::Equal => a == b,
            Compared::GreaterOrEqual => a >= b,
            Compared::Greater => a > b,
        }
    }
}

#[derive(Clone, Debug)]
enum Asked {
    /// §2.4.2 Evaluating Media Features in a Boolean Context.
    Present,
    Is(&'static str),
    Values(Vec<(Compared, Value)>),
}

/// A test of one feature, by its place among those of its list.
#[derive(Clone, Debug)]
pub struct Test {
    feature: usize,
    asked: Asked,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Medium {
    All,
    Screen,
    /// `print`, and every name that stands for none.
    Other,
}

#[derive(Clone, Debug)]
struct Query {
    negated: bool,
    medium: Medium,
    condition: Condition,
    /// The condition's first test among the list's.
    first: usize,
    text: String,
}

/// A media query list.
#[derive(Clone, Default, Debug)]
pub struct Media {
    queries: Vec<Query>,
    tests: Vec<Test>,
    values: Values,
}

/// The features' tests as a condition's reader meets them.
struct Reads<'a> {
    features: Features,
    store: &'a Store,
    first: usize,
    tests: &'a mut Vec<Test>,
    values: &'a mut Values,
}

impl Reads<'_> {
    fn value<U: CodeUnit>(
        &mut self,
        text: Text<'_, U>,
        span: Span,
        alone: Alone,
    ) -> Option<(Value, String)> {
        let span = text.trimmed(span);
        let plain = span.len() == 1 && text.tokens[span.start as usize].kind == Kind::Number;
        let mut reader = Reader::new(Grammar::get().alone(alone), span);
        let reading = Reading {
            store: self.store,
            quirks: false,
        };
        let Poll::Ready(found) = reader.step(text, reading, self.values, &mut Work::new(u32::MAX))
        else {
            panic!("a value of 2^32 tokens");
        };
        let value = self.values.put(&found?.items);
        let written = value_text::write(self.store, self.values, self.values.get(value));
        // A length of nothing is written without its unit, as it was.
        if plain && alone == Alone::Length {
            return Some((value, "0".into()));
        }
        Some((value, String::from_utf16_lossy(&written)))
    }

    fn put(&mut self, feature: usize, asked: Asked) -> Op {
        self.tests.push(Test { feature, asked });
        Op::Test((self.tests.len() - 1 - self.first) as u32)
    }

    fn feature(&self, name: &str) -> Option<usize> {
        self.features.iter().position(|feature| feature.0 == name)
    }
}

/// The feature of a name that may say a bound, and how its value stands to that.
fn bounded(name: &str) -> (String, Compared) {
    for (bound, compared) in [
        ("min-", Compared::GreaterOrEqual),
        ("max-", Compared::LessOrEqual),
    ] {
        if let Some(rest) = name.strip_prefix(bound) {
            return (rest.into(), compared);
        }
        if let Some(rest) = name
            .strip_prefix("-webkit-")
            .and_then(|rest| rest.strip_prefix(bound))
        {
            return (format!("-webkit-{rest}"), compared);
        }
    }
    (name.into(), Compared::Equal)
}

impl<U: CodeUnit> Tests<U> for Reads<'_> {
    /// §3 Syntax: `<media-feature>`: a name, a name and a value, or a range.
    fn bracket(&mut self, text: Text<'_, U>, within: Span) -> Option<(Op, String)> {
        let sign = |at: u32| match text.tokens[at as usize] {
            token if text.source.is_delim(token, b'<') => Some(Compared::Less),
            token if text.source.is_delim(token, b'>') => Some(Compared::Greater),
            token if text.source.is_delim(token, b'=') => Some(Compared::Equal),
            _ => None,
        };
        // The signs that stand in no function: each with the token behind it.
        let mut signs: Vec<(Compared, u32, u32)> = Vec::new();
        let mut at = within.start;
        while at < within.end {
            if let Some(compared) = sign(at) {
                let equal = compared != Compared::Equal
                    && at + 1 < within.end
                    && sign(at + 1) == Some(Compared::Equal);
                let compared = match compared {
                    Compared::Less if equal => Compared::LessOrEqual,
                    Compared::Greater if equal => Compared::GreaterOrEqual,
                    other => other,
                };
                let behind = at + 1 + u32::from(equal);
                signs.push((compared, at, behind));
                at = behind;
            } else {
                at = text.behind(at);
            }
        }
        let name_in = |span: Span| {
            let span = text.trimmed(span);
            (span.len() == 1)
                .then(|| word_of(text, span.start))
                .flatten()
        };
        let features = self.features;
        let range = |place: usize| match features[place].1 {
            Kinds::Range(alone) => Some(alone),
            _ => None,
        };
        match signs[..] {
            [] => {
                if let Some(name) = name_in(within.clone()) {
                    let place = self.feature(&name)?;
                    return Some((self.put(place, Asked::Present), format!("({name})")));
                }
                let colon = text.skip_spaces(within.start + 1);
                if text
                    .get(colon)
                    .is_none_or(|t| colon >= within.end || t.kind != Kind::Colon)
                {
                    return None;
                }
                let name = word_of(text, within.start)?;
                let (own, compared) = bounded(&name);
                // The segments of a window have no bounds by a prefix.
                let place = self
                    .feature(&own)
                    .filter(|_| own == name || !own.ends_with("-segments"))?;
                let value = colon + 1..within.end;
                let alone = match features[place].1 {
                    Kinds::Words(words) if compared == Compared::Equal => {
                        let word = name_in(value)?;
                        let word = words
                            .iter()
                            .find(|known| **known == word)
                            .filter(|word| own != "scan" || **word != "none")?;
                        return Some((
                            self.put(place, Asked::Is(word)),
                            format!("({name}: {word})"),
                        ));
                    }
                    Kinds::Discrete if compared == Compared::Equal => Alone::Integer,
                    Kinds::Range(alone) => alone,
                    _ => return None,
                };
                let (value, written) = self.value(text, value, alone)?;
                let asked = Asked::Values(vec![(compared, value)]);
                Some((self.put(place, asked), format!("({name}: {written})")))
            }
            [(compared, sign, behind)] => {
                let (left, right) = (within.start..sign, behind..within.end);
                let turned = name_in(left.clone())
                    .and_then(|name| self.feature(&name))
                    .is_none();
                let name = name_in(if turned { right.clone() } else { left.clone() })?;
                let place = self.feature(&name)?;
                let (value, written) =
                    self.value(text, if turned { left } else { right }, range(place)?)?;
                let sign = compared.text();
                let (own, written) = match turned {
                    true => (compared.turned(), format!("({written} {sign} {name})")),
                    false => (compared, format!("({name} {sign} {written})")),
                };
                Some((self.put(place, Asked::Values(vec![(own, value)])), written))
            }
            [(first, sign, behind), (second, other, end)] => {
                // Both ways alike, and no equation.
                use Compared::{Greater, GreaterOrEqual, Less, LessOrEqual};
                let up =
                    [Less, LessOrEqual].contains(&first) && [Less, LessOrEqual].contains(&second);
                let down = [Greater, GreaterOrEqual].contains(&first)
                    && [Greater, GreaterOrEqual].contains(&second);
                let name = name_in(behind..other).filter(|_| up || down)?;
                let place = self.feature(&name)?;
                let (low, a) = self.value(text, within.start..sign, range(place)?)?;
                let (high, b) = self.value(text, end..within.end, range(place)?)?;
                let asked = Asked::Values(vec![(first.turned(), low), (second, high)]);
                Some((
                    self.put(place, asked),
                    format!("({a} {} {name} {} {b})", first.text(), second.text()),
                ))
            }
            _ => None,
        }
    }

    fn function(&mut self, _: Text<'_, U>, _: u32, _: Span) -> Option<(Op, String)> {
        None
    }
}

impl Media {
    /// §3.1 "parse a media query list".
    pub fn read<U: CodeUnit>(store: &Store, text: Text<'_, U>, span: Span) -> Media {
        let mut media = Media::default();
        let whole = text.trimmed(span);
        if whole.is_empty() {
            return media;
        }
        let mut start = whole.start;
        loop {
            let end = text.find(start..whole.end, |kind| kind == Kind::Comma);
            let (tests, texts) = (media.tests.len(), media.values.clone());
            let query = media.query(store, text, text.trimmed(start..end));
            media.queries.push(query.unwrap_or_else(|| {
                media.tests.truncate(tests);
                media.values = texts;
                // §3.2 Error Handling.
                Query {
                    negated: true,
                    medium: Medium::All,
                    condition: Condition::default(),
                    first: tests,
                    text: "not all".into(),
                }
            }));
            if end >= whole.end {
                return media;
            }
            start = end + 1;
        }
    }

    fn query<U: CodeUnit>(
        &mut self,
        store: &Store,
        text: Text<'_, U>,
        span: Span,
    ) -> Option<Query> {
        if span.is_empty() {
            return None;
        }
        let first = self.tests.len();
        let mut tests = Reads {
            features: FEATURES,
            store,
            first,
            tests: &mut self.tests,
            values: &mut self.values,
        };
        let mut condition = |span: Span, no_or: bool| {
            let mut reader = ConditionReader::new(span, no_or);
            match reader.step(text, &mut tests, &mut Work::new(u32::MAX)) {
                Poll::Ready(condition) => condition,
                Poll::Pending => panic!("a query of 2^32 tokens"),
            }
        };
        let mut at = span.start;
        let mut word = word_of(text, at);
        let prefix = word.clone().filter(|word| word == "not" || word == "only");
        let next = text.skip_spaces(at + 1);
        let typed = next < span.end && word_of(text, next).is_some();
        if prefix.is_none() && word.is_none() || prefix.as_deref() == Some("not") && !typed {
            let condition = condition(span, false)?;
            let text = condition.text.clone();
            return Some(Query {
                negated: false,
                medium: Medium::All,
                condition,
                first,
                text,
            });
        }
        if prefix.is_some() {
            at = next;
            word = word_of(text, at).filter(|_| at < span.end);
        }
        let name =
            word.filter(|word| !["not", "only", "and", "or", "layer"].contains(&word.as_str()))?;
        let medium = match name.as_str() {
            "all" => Medium::All,
            "screen" => Medium::Screen,
            _ => Medium::Other,
        };
        let mut identifier = Vec::new();
        crate::serialize::identifier(name.encode_utf16(), &mut identifier);
        let mut written = match &prefix {
            Some(prefix) => format!("{prefix} {}", String::from_utf16_lossy(&identifier)),
            None => String::from_utf16_lossy(&identifier),
        };
        let and = text.skip_spaces(at + 1);
        let negated = prefix.as_deref() == Some("not");
        if and >= span.end {
            return Some(Query {
                negated,
                medium,
                condition: Condition::default(),
                first,
                text: written,
            });
        }
        word_of(text, and).filter(|word| word == "and")?;
        let condition = condition(text.trimmed(and + 1..span.end), true)?;
        // cssom-1 §4.2: `all` is written where nothing else would say so.
        if medium == Medium::All && prefix.is_none() {
            written = condition.text.clone();
        } else {
            written += " and ";
            written += &condition.text;
        }
        Some(Query {
            negated,
            medium,
            condition,
            first,
            text: written,
        })
    }

    /// Whether the span is a `<media-condition>` that holds.
    fn is_condition<U: CodeUnit>(
        store: &Store,
        text: Text<'_, U>,
        span: Span,
        of: &Machine,
    ) -> bool {
        // A query without a type is one condition.
        let starts = match word_of(text, span.start) {
            Some(word) => {
                let next = text.skip_spaces(span.start + 1);
                word == "not" && next < span.end && word_of(text, next).is_none()
            }
            None => true,
        };
        let mut media = Media::default();
        let query = media.query(store, text, span).filter(|_| starts);
        query.is_some_and(|query| media.holds(&query, of))
    }

    /// cssom-1 §4.2 "serialize a media query list".
    pub fn text(&self) -> String {
        let queries: Vec<&str> = self
            .queries
            .iter()
            .map(|query| query.text.as_str())
            .collect();
        queries.join(", ")
    }

    /// §2.1 Combining Media Queries: whether one of them holds. An empty list does.
    pub fn matches(&self, of: &Machine) -> bool {
        self.queries.is_empty() || self.queries.iter().any(|query| self.holds(query, of))
    }

    fn holds(&self, query: &Query, of: &Machine) -> bool {
        let truth = match query.medium {
            Medium::Other => Some(false),
            _ if query.condition.ops.is_empty() => Some(true),
            _ => query.condition.evaluate(None, |test| {
                let test = &self.tests[query.first + test as usize];
                holds(test, FEATURES, &self.values, of)
            }),
        };
        // §3.1: what is unknown is false in the end, also behind a `not`.
        truth.is_some_and(|truth| truth != query.negated)
    }
}

fn holds(test: &Test, features: Features, values: &Values, of: &impl Answers) -> Truth {
    let (name, kind) = features[test.feature];
    Some(match (&test.asked, kind) {
        (Asked::Present, Kinds::Words(words)) => {
            !["none", "no-preference"].contains(&of.word(name, words))
        }
        (Asked::Present, _) => of.number(name) != 0.0,
        (Asked::Is(word), Kinds::Words(words)) => {
            let own = of.word(name, words);
            // §5.3: a screen of a wider gamut has the narrower ones too, and so with the dynamic range.
            let wide = matches!(name, "color-gamut" | "dynamic-range");
            let place = |word: &str| words.iter().position(|known| *known == word);
            if wide {
                place(word) <= place(own)
            } else {
                own == *word
            }
        }
        (Asked::Values(all), _) => {
            // Two ratios are one where they differ by their divisions' rounding alone.
            let rounded = |value: f64| f64::from(value as f32);
            let own = rounded(of.number(name));
            let mut is_so = true;
            for (compared, value) in all {
                is_so &= compared.holds(own, rounded(number(values, *value, of)?));
            }
            is_so
        }
        _ => return None,
    })
}

fn number(values: &Values, value: Value, of: &impl Answers) -> Option<f64> {
    let mut parts = values.get(value).split(|item| *item == Item::Slash);
    let mut part = || {
        evaluate(parts.next()?, values, |value, unit| of.length(value, unit)).map(|number| number.0)
    };
    let first = part()?;
    Some(part().map_or(first, |second| first / second))
}

/// HTML §4.8.4.3.11 "parse a sizes attribute", in CSS pixels. `auto`: the width that the word `auto` stands for, if the image allows it.
pub fn source_size<U: CodeUnit>(
    store: &Store,
    text: Text<'_, U>,
    of: &Machine,
    auto: Option<f64>,
) -> f64 {
    let mut start = 0;
    while start < text.end() {
        let end = text.find(start..text.end(), |kind| kind == Kind::Comma);
        let span = text.trimmed(start..end);
        start = end + 1;
        if span.is_empty() {
            continue;
        }
        if span.len() == 1 && word_of(text, span.start).as_deref() == Some("auto") {
            match auto {
                Some(width) => return width,
                None => continue,
            }
        }
        // The last component value, and what is before it.
        let mut last = span.start;
        loop {
            let next = text.skip_spaces(text.behind(last));
            if next >= span.end {
                break;
            }
            last = next;
        }
        let mut media = Media::default();
        let mut reads = Reads {
            features: FEATURES,
            store,
            first: 0,
            tests: &mut media.tests,
            values: &mut media.values,
        };
        let is_function = text.tokens[last as usize].opens();
        let Some((value, _)) = reads.value(text, last..span.end, Alone::Length) else {
            continue;
        };
        let Some(size) = number(&media.values, value, of) else {
            continue;
        };
        if size < 0.0 && !is_function {
            continue;
        }
        let before = text.trimmed(span.start..last);
        if before.is_empty() || Media::is_condition(store, text, before, of) {
            return size.max(0.0);
        }
    }
    of.viewport[0]
}
