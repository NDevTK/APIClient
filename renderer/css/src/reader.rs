//! Reading a value: a machine that goes through the steps of a definition (`grammar.rs`) over the value's tokens. Where a step
//! does not fit, it goes back to the last place that had another way on. Its frames are never changed once made, so going back
//! only shortens rows. A text that needs many such detours has its places remembered instead: see `Tried`.
//!
//! What it met is a log. Once the value fits whole, the log is made into the value's items: what `&&` and `||` found is put in
//! the definition's order, and repetitions that say nothing are left out.

use crate::calc::{Allowed, Calculation, Read, is_channel, is_function, keyword_of, unit_of};
use crate::grammar::{Basic, Grammar, Numeric, Rule, Step};
use crate::keywords::{self, Keyword, kw};
use crate::numeric::{Measure, Unit};
use crate::parser::{Span, Text};
use crate::svg_path;
use crate::token::{Kind, Token, flag};
use crate::unit::{Unit as CodeUnit, is_digit, is_ident};
use crate::value::{Item, Values};
use crate::value_text::behind;
use crate::{color, easing};
use renderer_base::Work;
use renderer_base::hash::Seeded;
use renderer_content::store::Store;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::task::Poll;

/// Steps that take as long as an instruction.
const STEPS: u64 = 4;

/// What does not follow from the text.
#[derive(Clone, Copy)]
pub struct Reading<'a> {
    pub store: &'a Store,
    /// quirks §3.1 The hashless hex color quirk and §3.2 The unitless length quirk hold for the property.
    pub quirks: bool,
}

/// Where a machine is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Place {
    step: u32,
    at: u32,
    /// The innermost frame, an index in `frames` and one more.
    frame: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Frame {
    /// A definition, which goes back there.
    Called(u32),
    /// A function or brackets, closed by that token.
    Open(u32),
    /// The parts of a choice that were read, a bit each.
    Choice(u32),
}

/// Another way on.
#[derive(Clone, Copy, Debug)]
struct Other {
    place: Place,
    frames: u32,
    log: u32,
}

#[derive(Clone, Copy, Debug)]
enum Event {
    Item(Item),
    Function(Keyword),
    Names,
    Ends,
    Trimmed,
    Ruled(Rule),
    Choice,
    Part(u8),
    PartsEnd,
    Property(u16),
    PropertyEnds,
}

/// A longhand's part of a shorthand's value: the property, which of the list's layers it is in, and its items.
#[derive(Clone, PartialEq, Debug)]
pub struct Captured {
    pub property: u16,
    pub layer: u32,
    pub items: Range<u32>,
}

/// A value read: its items, which name what stands in the `Values` it was read with.
#[derive(Debug, Default)]
pub struct Found {
    pub items: Vec<Item>,
    /// Of a shorthand.
    pub captured: Vec<Captured>,
    pub layers: u32,
}

/// The places from which nothing fitted. How a machine came to one says nothing about what is behind it, so no way through one is tried twice:
/// a list of `n` items whose parts stand in any order has 2^n ways and more to be read.
#[derive(Debug, Default)]
struct Tried {
    places: HashSet<Place, Seeded>,
    /// The number of each frame since, so that equal ones around equal ones are one.
    frames: HashMap<(Frame, u32), u32, Seeded>,
}

/// A value being read: a plain value.
#[derive(Debug)]
pub struct Reader {
    span: Span,
    place: Place,
    frames: Vec<(Frame, u32)>,
    others: Vec<Other>,
    /// Those that were taken, and what they came to once they are more than a text has that is read without a detour.
    detours: u32,
    tried: Option<Tried>,
    log: Vec<Event>,
    /// The calculation that is being read.
    calculation: Option<Calculation>,
    /// Those that were, by the token of each and what was allowed there.
    calculations: Vec<(u32, Allowed, Option<Read>)>,
    making: Option<Making>,
}

/// What a step says.
enum Went {
    On,
    Back,
    /// The value fits.
    Fits,
    Rests,
}

impl Reader {
    /// A reader of the definition that begins at `step`.
    pub fn new(step: u32, span: Span) -> Reader {
        Reader {
            place: Place {
                step,
                at: span.start,
                frame: 0,
            },
            span,
            frames: Vec::new(),
            others: Vec::new(),
            detours: 0,
            tried: None,
            log: Vec::new(),
            calculation: None,
            calculations: Vec::new(),
            making: None,
        }
    }

    /// Goes on. Ready with none where the text is no such value.
    pub fn step<U: CodeUnit>(
        &mut self,
        text: Text<'_, U>,
        reading: Reading<'_>,
        values: &mut Values,
        work: &mut Work,
    ) -> Poll<Option<Found>> {
        let grammar = Grammar::get();
        while self.making.is_none() {
            for _ in 0..STEPS {
                match self.go(grammar, text, reading, values, work) {
                    Went::On => {}
                    Went::Rests => return Poll::Pending,
                    Went::Fits => {
                        self.making = Some(Making::default());
                        break;
                    }
                    Went::Back => {
                        if !self.goes_back() {
                            return Poll::Ready(None);
                        }
                    }
                }
            }
            work.charge(1);
            if work.is_done() && self.making.is_none() {
                return Poll::Pending;
            }
        }
        let making = self.making.as_mut().expect("the value fits");
        if !making.step(&self.log, values, work) {
            return Poll::Pending;
        }
        Poll::Ready(Some(std::mem::take(&mut making.found)))
    }

    /// Takes the last other way that was left, if there is one that nobody took yet.
    fn goes_back(&mut self) -> bool {
        // Most texts need fewer, and are read sooner without a note of each.
        const FREE: u32 = 64;
        while let Some(other) = self.others.pop() {
            self.detours += 1;
            if self.tried.is_none() && self.detours > FREE {
                self.tried = Some(Tried::default());
            }
            if let Some(tried) = &mut self.tried {
                if !tried.places.insert(other.place) {
                    continue;
                }
            } else {
                self.frames.truncate(other.frames as usize);
            }
            self.place = other.place;
            self.log.truncate(other.log as usize);
            return true;
        }
        false
    }

    fn push(&mut self, frame: Frame) {
        let (frame, new) = ((frame, self.place.frame), self.frames.len() as u32 + 1);
        let number = match &mut self.tried {
            Some(tried) => *tried.frames.entry(frame).or_insert(new),
            None => new,
        };
        if number == new {
            self.frames.push(frame);
        }
        self.place.frame = number;
    }

    /// The innermost frame, and the one around it.
    fn frame(&self) -> Option<(Frame, u32)> {
        self.frames
            .get((self.place.frame as usize).checked_sub(1)?)
            .copied()
    }

    fn other(&mut self, step: u32) {
        self.others.push(Other {
            place: Place { step, ..self.place },
            frames: self.frames.len() as u32,
            log: self.log.len() as u32,
        });
    }

    fn go<U: CodeUnit>(
        &mut self,
        grammar: &Grammar,
        text: Text<'_, U>,
        reading: Reading<'_>,
        values: &mut Values,
        work: &mut Work,
    ) -> Went {
        let at = text.skip_spaces(self.place.at).min(self.span.end);
        let token = text.get(at).filter(|_| at < self.span.end);
        let step = grammar.steps[self.place.step as usize];
        let next = self.place.step + 1;
        // Those that take a token fail without one.
        let fits = |kind: Kind| token.filter(|t| t.kind == kind);
        let ident = || fits(Kind::Ident).and_then(|t| keyword_of(text, t));
        match step {
            Step::Keyword(from, to) => {
                if ident() != Some(from) {
                    return Went::Back;
                }
                self.log.push(Event::Item(Item::Keyword(to)));
                self.place.at = at + 1;
            }
            Step::OneOf(set) => {
                let set = &grammar.sets[set as usize];
                let Some(keyword) = ident().filter(|k| set.binary_search(k).is_ok()) else {
                    return Went::Back;
                };
                self.log.push(Event::Item(Item::Keyword(keyword)));
                self.place.at = at + 1;
            }
            Step::Give(item) => self.log.push(Event::Item(item)),
            Step::Skip(keyword) => {
                if ident() != Some(keyword) {
                    return Went::Back;
                }
                self.place.at = at + 1;
            }
            Step::SkipComma => {
                if fits(Kind::Comma).is_none() {
                    return Went::Back;
                }
                self.place.at = at + 1;
            }
            Step::SkipSlash => {
                if !token.is_some_and(|t| text.source.is_delim(t, b'/')) {
                    return Went::Back;
                }
                self.place.at = at + 1;
            }
            Step::Ruled(rule) => self.log.push(Event::Ruled(rule)),
            Step::Comma => {
                if fits(Kind::Comma).is_none() {
                    return Went::Back;
                }
                self.log.push(Event::Item(Item::Comma));
                self.place.at = at + 1;
            }
            Step::Slash => {
                if !token.is_some_and(|t| text.source.is_delim(t, b'/')) {
                    return Went::Back;
                }
                self.log.push(Event::Item(Item::Slash));
                self.place.at = at + 1;
            }
            Step::Basic(basic) => {
                match self.basic(grammar, basic, text, at, token, reading, values, work) {
                    Poll::Pending => return Went::Rests,
                    Poll::Ready(None) => return Went::Back,
                    Poll::Ready(Some(behind)) => self.place.at = behind,
                }
            }
            Step::Enter(name) => {
                let Some(token) =
                    fits(Kind::Function).filter(|t| keyword_of(text, *t) == Some(name))
                else {
                    return Went::Back;
                };
                self.log.push(Event::Function(name));
                self.push(Frame::Open(token.link.min(self.span.end)));
                self.place.at = at + 1;
            }
            Step::OpenSquare => {
                let Some(token) = fits(Kind::OpenSquare) else {
                    return Went::Back;
                };
                self.log.push(Event::Names);
                self.push(Frame::Open(token.link.min(self.span.end)));
                self.place.at = at + 1;
            }
            Step::Leave => {
                let Some((Frame::Open(end), around)) = self.frame() else {
                    unreachable!("a definition closes what it opened")
                };
                if at != end {
                    return Went::Back;
                }
                self.log.push(Event::Ends);
                self.place.frame = around;
                self.place.at = (at + 1).min(self.span.end);
            }
            Step::Split(other) => self.other(other),
            Step::Jump(step) => {
                self.place.step = step;
                return Went::On;
            }
            Step::Call(step) => {
                self.push(Frame::Called(next));
                self.place.step = step;
                return Went::On;
            }
            Step::Return => {
                let Some((frame, around)) = self.frame() else {
                    return if at == self.span.end {
                        Went::Fits
                    } else {
                        Went::Back
                    };
                };
                let Frame::Called(step) = frame else {
                    unreachable!("a definition closes what it opened")
                };
                self.place.frame = around;
                self.place.step = step;
                return Went::On;
            }
            Step::Property(property) => self.log.push(Event::Property(property)),
            Step::PropertyEnds => self.log.push(Event::PropertyEnds),
            Step::Trimmed => self.log.push(Event::Trimmed),
            Step::Part(number) => self.log.push(Event::Part(number)),
            Step::PartsEnd => self.log.push(Event::PartsEnd),
            Step::Any(choice) => {
                self.log.push(Event::Choice);
                self.push(Frame::Choice(0));
                return self.choose(grammar, choice, 0, token.is_some());
            }
            Step::Did(number, choice) => {
                let Some((Frame::Choice(did), around)) = self.frame() else {
                    unreachable!("a part stands in its choice")
                };
                let did = did | 1 << number;
                self.place.frame = around;
                self.push(Frame::Choice(did));
                return self.choose(grammar, choice, did, token.is_some());
            }
        }
        self.place.step = next;
        Went::On
    }

    /// Goes on with a part that was not read yet, or behind the choice where it is complete.
    fn choose(&mut self, grammar: &Grammar, number: u32, did: u32, more: bool) -> Went {
        let choice = &grammar.choices[number as usize];
        let complete = choice
            .needed
            .map_or(did != 0, |needed| did & needed == needed);
        if complete {
            let (_, around) = self.frame().expect("the choice has its frame");
            let within = self.place.frame;
            self.place.frame = around;
            self.other(choice.behind);
            self.place.frame = within;
        }
        if more {
            for (number, part) in choice.parts.iter().enumerate().rev() {
                if did & 1 << number == 0 {
                    self.other(*part);
                }
            }
        }
        Went::Back
    }

    /// A value of a basic type at `at`: the place behind it.
    #[expect(clippy::too_many_arguments, reason = "all of it is the machine's own")]
    fn basic<U: CodeUnit>(
        &mut self,
        grammar: &Grammar,
        basic: Basic,
        text: Text<'_, U>,
        at: u32,
        token: Option<Token>,
        reading: Reading<'_>,
        values: &mut Values,
        work: &mut Work,
    ) -> Poll<Option<u32>> {
        if matches!(basic, Basic::SizeSum | Basic::BasisSum) {
            let Some((Frame::Open(end), _)) = self.frame() else {
                unreachable!("calc-size() is open")
            };
            let size = basic == Basic::SizeSum;
            let end = if size {
                end
            } else {
                text.find(at..end, |kind| kind == Kind::Comma)
            };
            let allowed = Allowed {
                size,
                sum: true,
                ..allowed(Measure::Length, true)
            };
            return self.calculated(at, end, None, allowed, text, reading, values, work);
        }
        let Some(token) = token else {
            return Poll::Ready(None);
        };
        let number = || text.source.number(token);
        let item = match (basic, token.kind) {
            // Chrome 159 has no calculation of flexible lengths.
            (Basic::Numeric(numeric), Kind::Function) if numeric.measure == Measure::Flex => None,
            (Basic::Numeric(numeric), Kind::Function) => {
                let allowed = Allowed {
                    anchor: numeric.anchor,
                    anchor_size: numeric.anchor_size,
                    ..allowed(numeric.measure, numeric.percent)
                };
                return self.function(text, at, token, allowed, reading, values, work);
            }
            (Basic::Numeric(numeric), _) => self.numeric(numeric, text, token, reading, values),
            (Basic::NumberOrPercentage | Basic::Share, Kind::Function) => {
                let as_number = self.function(
                    text,
                    at,
                    token,
                    allowed(Measure::Number, false),
                    reading,
                    values,
                    work,
                );
                match as_number {
                    Poll::Ready(None) => {}
                    other => return other,
                }
                return self.function(
                    text,
                    at,
                    token,
                    allowed(Measure::Percent, true),
                    reading,
                    values,
                    work,
                );
            }
            (Basic::NumberOrPercentage, Kind::Number) => {
                Some(values.numeric(number(), Unit::Number))
            }
            (Basic::NumberOrPercentage, Kind::Percentage) => {
                Some(values.numeric(number() / 100.0, Unit::Number))
            }
            (Basic::Share, Kind::Number | Kind::Percentage) => {
                let whole = if token.kind == Kind::Number {
                    1.0
                } else {
                    100.0
                };
                Some(values.numeric((number() / whole).clamp(0.0, 1.0), Unit::Number))
            }
            (Basic::Channel(space) | Basic::HueChannel(space), Kind::Function) => {
                let other = match basic {
                    Basic::Channel(_) => (Measure::Percent, true),
                    _ => (Measure::Angle, false),
                };
                for (measure, percent) in [(Measure::Number, false), other] {
                    let allowed = Allowed {
                        channels: Some(space),
                        ..allowed(measure, percent)
                    };
                    let read = self.function(text, at, token, allowed, reading, values, work);
                    match read {
                        Poll::Ready(None) => {}
                        other => return other,
                    }
                }
                None
            }
            (Basic::Channel(space) | Basic::HueChannel(space), Kind::Ident) => {
                keyword_of(text, token)
                    .filter(|word| *word == kw::NONE || is_channel(*word, space))
                    .map(Item::Keyword)
            }
            (Basic::Channel(_) | Basic::HueChannel(_), Kind::Number) => {
                Some(values.numeric(number(), Unit::Number))
            }
            (Basic::Channel(_), Kind::Percentage) => Some(values.numeric(number(), Unit::Percent)),
            (Basic::HueChannel(_), Kind::Dimension) => unit_of(text, token)
                .filter(|unit| unit.measure() == Measure::Angle)
                .map(|unit| values.numeric(number(), unit)),
            (Basic::Tag, Kind::String) => {
                let tag = text.source.text(token);
                let is = tag.len() == 4 && tag.iter().all(|unit| (0x20..=0x7E).contains(unit));
                is.then(|| Item::String(values.text(renderer_base::Text::from_units(&tag))))
            }
            (Basic::Zero, Kind::Number) => {
                (number() == 0.0).then(|| values.numeric(0.0, Unit::Deg))
            }
            (Basic::CustomIdent(not), Kind::Ident) => {
                let keyword = keyword_of(text, token);
                // §4.2: the CSS-wide keywords and `default` are no names.
                let not = keyword.is_some_and(|k| {
                    k <= kw::DEFAULT || grammar.sets[not as usize].binary_search(&k).is_ok()
                });
                (!not).then(|| Item::Ident(reading.store.intern(text.source.name_text(token))))
            }
            (Basic::Path, Kind::String) => {
                let path =
                    svg_path::parse(&text.source.text(token)).filter(|path| !path.is_empty());
                path.map(|path| Item::String(values.text(svg_path::write(&path).as_str().into())))
            }
            (Basic::Truncated, Kind::Function) => {
                return self.function(
                    text,
                    at,
                    token,
                    allowed(Measure::Number, false),
                    reading,
                    values,
                    work,
                );
            }
            (Basic::Truncated, Kind::Number) => {
                Some(values.numeric(number().trunc(), Unit::Number))
            }
            (Basic::DashedIdent, Kind::Ident) => (text.is_dashed(token))
                .then(|| Item::Ident(reading.store.intern(text.source.name_text(token)))),
            (Basic::String, Kind::String) => Some(Item::String(
                values.text(renderer_base::Text::from_units(&text.source.text(token))),
            )),
            (Basic::StringName, Kind::String) => {
                let name = renderer_base::Text::from_units(&text.source.text(token));
                // One that would be a keyword stays a string.
                let given = name.to_string();
                if given.eq_ignore_ascii_case("none") || keywords::is_reserved(&given) {
                    Some(Item::String(values.text(name)))
                } else {
                    (!name.is_empty()).then(|| Item::Ident(reading.store.intern(name)))
                }
            }
            (Basic::Family, Kind::String) => {
                let name = renderer_base::Text::from_units(&text.source.text(token));
                Some(Item::String(values.text(name)))
            }
            (Basic::Family, Kind::Ident) => {
                let mut name = text.source.name(token);
                let mut behind = at + 1;
                loop {
                    let next = text.skip_spaces(behind);
                    let Some(more) = text
                        .get(next)
                        .filter(|t| next < self.span.end && t.kind == Kind::Ident)
                    else {
                        break;
                    };
                    name.push(0x20);
                    name.extend(text.source.name(more));
                    behind = next + 1;
                }
                let plain = !is_digit(name[0]) && name.iter().all(|unit| is_ident(*unit));
                let name = renderer_base::Text::from_units(&name);
                let item = if behind == at + 1 && plain {
                    if keyword_of(text, token).is_some_and(|k| k <= kw::DEFAULT) {
                        return Poll::Ready(None);
                    }
                    Item::Ident(reading.store.intern(name))
                } else {
                    Item::String(values.text(name))
                };
                self.log.push(Event::Item(item));
                return Poll::Ready(Some(behind));
            }
            (Basic::StringUrl, Kind::String) | (Basic::Url, Kind::Url) => Some(Item::Url(
                values.text(renderer_base::Text::from_units(&text.source.text(token))),
            )),
            (Basic::Url, Kind::Function) if text.source.is(token, "url") => {
                let string = text.skip_spaces(at + 1);
                let end = token.link.min(self.span.end);
                let Some(string) = text
                    .get(string)
                    .filter(|s| string < end && s.kind == Kind::String)
                else {
                    return Poll::Ready(None);
                };
                if text.skip_spaces(text.find(at + 1..end, |k| k == Kind::String) + 1) < end {
                    return Poll::Ready(None);
                }
                let url = values.text(renderer_base::Text::from_units(&text.source.text(string)));
                self.log.push(Event::Item(Item::Url(url)));
                return Poll::Ready(Some((end + 1).min(self.span.end)));
            }
            (Basic::HexColor, _) => color::hex(text, token, reading.quirks).map(Item::Color),
            (Basic::NamedColor, Kind::Ident) => (keyword_of(text, token))
                .filter(|word| grammar.colors.binary_search(word).is_ok())
                .map(Item::Keyword),
            (Basic::AnyValue, _) => {
                let Some((Frame::Open(end), _)) = self.frame() else {
                    unreachable!("it stands in a function")
                };
                let place = token.start as usize..text.tokens[end as usize - 1].end as usize;
                let tokens = values.text(U::text(&text.source.units[place]));
                self.log.push(Event::Item(Item::Tokens(tokens)));
                return Poll::Ready(Some(end));
            }
            _ => None,
        };
        let Some(item) = item else {
            return Poll::Ready(None);
        };
        self.log.push(Event::Item(item));
        Poll::Ready(Some(at + 1))
    }

    fn numeric<U: CodeUnit>(
        &self,
        numeric: Numeric,
        text: Text<'_, U>,
        token: Token,
        reading: Reading<'_>,
        values: &mut Values,
    ) -> Option<Item> {
        let (value, unit) = match token.kind {
            Kind::Number if numeric.integer && !token.has(flag::INTEGER) => return None,
            Kind::Number => {
                let value = text.source.number(token);
                match numeric.measure {
                    Measure::Number if numeric.integer => (value, Unit::Integer),
                    Measure::Number => (value, Unit::Number),
                    Measure::Length if value == 0.0 || reading.quirks => (value, Unit::Px),
                    _ => return None,
                }
            }
            Kind::Percentage if numeric.percent => (text.source.number(token), Unit::Percent),
            Kind::Dimension => {
                let unit = unit_of(text, token).filter(|unit| unit.measure() == numeric.measure)?;
                (text.source.number(token), unit)
            }
            _ => return None,
        };
        let value = if numeric.clamped {
            value.min(f64::from(numeric.to))
        } else {
            value
        };
        // As in Chrome 159 the number is compared, whatever its unit.
        if !(f64::from(numeric.from)..=f64::from(numeric.to)).contains(&value) {
            return None;
        }
        if unit == Unit::Integer {
            let value = value.clamp(f64::from(i32::MIN), f64::from(i32::MAX));
            return Some(Item::Numeric(unit, 0, value as i32));
        }
        let most = f64::from(f32::MAX);
        Some(values.numeric(value.clamp(-most, most), unit))
    }

    #[expect(clippy::too_many_arguments, reason = "all of it is the machine's own")]
    fn function<U: CodeUnit>(
        &mut self,
        text: Text<'_, U>,
        at: u32,
        token: Token,
        allowed: Allowed,
        reading: Reading<'_>,
        values: &mut Values,
        work: &mut Work,
    ) -> Poll<Option<u32>> {
        let call = keyword_of(text, token).filter(|call| is_function(*call, &allowed));
        if call.is_none() {
            return Poll::Ready(None);
        }
        let end = token.link.min(self.span.end);
        self.calculated(at, end, call, allowed, text, reading, values, work)
    }

    /// The calculation at `at`: a function, or what is left of the one around. It is read once, whatever definition asks for it.
    #[expect(clippy::too_many_arguments, reason = "all of it is the machine's own")]
    fn calculated<U: CodeUnit>(
        &mut self,
        at: u32,
        end: u32,
        call: Option<Keyword>,
        allowed: Allowed,
        text: Text<'_, U>,
        reading: Reading<'_>,
        values: &mut Values,
        work: &mut Work,
    ) -> Poll<Option<u32>> {
        let known = self
            .calculations
            .iter()
            .rev()
            .find(|(a, b, _)| *a == at && *b == allowed);
        let read = if let Some((_, _, read)) = known {
            read.clone()
        } else {
            let new = || match call {
                Some(call) => Calculation::new(at, call, end, allowed),
                None => Calculation::of_sum(at..end, allowed),
            };
            let calculation = self.calculation.get_or_insert_with(new);
            let Poll::Ready(read) = calculation.step(text, reading.store, values, work) else {
                return Poll::Pending;
            };
            self.calculation = None;
            self.calculations.push((at, allowed, read.clone()));
            read
        };
        let Some(read) = read else {
            return Poll::Ready(None);
        };
        self.log
            .extend(read.items.iter().map(|item| Event::Item(*item)));
        let behind = if call.is_some() { end + 1 } else { end };
        Poll::Ready(Some(behind.min(self.span.end)))
    }
}

fn allowed(measure: Measure, percent: bool) -> Allowed {
    Allowed {
        measure,
        percent,
        anchor: false,
        anchor_size: false,
        channels: None,
        size: false,
        sum: false,
    }
}

/// Events that take as long as an instruction.
const EVENTS: usize = 16;

/// The log being made into items.
#[derive(Debug, Default)]
struct Making {
    at: usize,
    found: Found,
    open: Vec<Opened>,
    /// Where the parts of those that are open begin, with their numbers.
    parts: Vec<(u8, u32)>,
}

#[derive(Debug)]
struct Opened {
    event: Event,
    /// Its first item, its first part and the captured ones before it.
    item: u32,
    part: u32,
    captured: u32,
}

impl Making {
    /// Goes on with the log. Whether it is done.
    fn step(&mut self, log: &[Event], values: &mut Values, work: &mut Work) -> bool {
        while self.at < log.len() {
            if work.is_done() {
                return false;
            }
            let end = log.len().min(self.at + EVENTS);
            for event in &log[self.at..end] {
                self.event(*event, values, work);
            }
            self.at = end;
            work.charge(1);
        }
        true
    }

    fn event(&mut self, event: Event, values: &mut Values, work: &mut Work) {
        let next = self.found.items.len() as u32;
        match event {
            Event::Item(item) => {
                // A list's comma that stands in no function and in no property is one between layers.
                let outside = !self
                    .open
                    .iter()
                    .any(|o| matches!(o.event, Event::Function(_) | Event::Property(_)));
                self.found.layers += u32::from(item == Item::Comma && outside);
                self.found.items.push(item);
            }
            Event::Part(number) => self.parts.push((number, next)),
            Event::Function(_)
            | Event::Names
            | Event::Trimmed
            | Event::Ruled(_)
            | Event::Choice
            | Event::Property(_) => {
                self.open.push(Opened {
                    event,
                    item: next,
                    part: self.parts.len() as u32,
                    captured: self.found.captured.len() as u32,
                });
                match event {
                    Event::Function(name) => self.found.items.push(Item::Function(name, 0)),
                    Event::Names => self.found.items.push(Item::Names(0)),
                    _ => {}
                }
            }
            Event::Ends | Event::PartsEnd | Event::PropertyEnds => {
                let opened = self.open.pop().expect("a definition closes what it opened");
                let start = opened.item as usize;
                match opened.event {
                    Event::Function(name) => {
                        let name = match name {
                            kw::RGBA => kw::RGB,
                            kw::HSLA => kw::HSL,
                            kw::WEBKIT_IMAGE_SET => kw::IMAGE_SET,
                            name => name,
                        };
                        let arguments = &self.found.items[start + 1..];
                        let other = match name {
                            kw::LINEAR => easing::linear(arguments, values),
                            kw::CUBIC_BEZIER => easing::known(name, arguments, values),
                            kw::COLOR_MIX | kw::PALETTE_MIX => color::shares(arguments, values)
                                .map(|mut items| {
                                    items.insert(0, Item::Function(name, items.len() as u32));
                                    items
                                }),
                            _ => {
                                let is_color = |open: &Opened| matches!(open.event, Event::Function(name) if color::is_of_colors(name));
                                let within = self.open.iter().any(is_color);
                                color::simplified(name, arguments, values, within)
                            }
                        };
                        if let Some(other) = other {
                            self.found.items.truncate(start);
                            self.found.items.extend(other);
                            return self.parts.truncate(opened.part as usize);
                        }
                        self.found.items[start] = Item::Function(name, next - opened.item - 1);
                    }
                    Event::Names => self.found.items[start] = Item::Names(next - opened.item - 1),
                    Event::Property(property) => {
                        let layer = self.found.layers;
                        self.found.captured.push(Captured {
                            property,
                            layer,
                            items: opened.item..next,
                        });
                    }
                    Event::Trimmed => self.trim(&opened),
                    Event::Ruled(rule) => self.rule(rule, start),
                    // What a shorthand captured says where it stands, and is written from the longhands.
                    Event::Choice
                        if self.found.captured.len() as u32 == opened.captured
                            && !matches!(
                                self.open.last(),
                                Some(Opened {
                                    event: Event::Ruled(Rule::Written),
                                    ..
                                })
                            ) =>
                    {
                        self.sort(&opened, work)
                    }
                    _ => {}
                }
                self.parts.truncate(opened.part as usize);
            }
        }
    }

    /// What becomes of the items from `start` on.
    fn rule(&mut self, rule: Rule, start: usize) {
        let items = &mut self.found.items;
        let word = |item: &Item| matches!(item, Item::Keyword(_));
        // A percentage of nothing is not taken for one.
        let zero =
            |item: &Item| matches!(item, Item::Numeric(unit, _, 0) if *unit != Unit::Percent);
        let within = &items[start..];
        let out = match rule {
            Rule::ZeroPixels => within.iter().all(|item| {
                matches!(
                    item,
                    Item::Numeric(Unit::Px, _, 0) | Item::Keyword(_) | Item::Slash
                )
            }),
            Rule::Zeros => within
                .iter()
                .all(|item| zero(item) || word(item) || *item == Item::Slash),
            Rule::Center => {
                let center = |item: &Item| {
                    matches!(
                        *item,
                        Item::Keyword(kw::CENTER) | Item::Numeric(Unit::Percent, 1, 5)
                    )
                };
                within.len() > 2 && within[1..].iter().all(center)
            }
            Rule::Half => *within == [Item::Numeric(Unit::Deg, 1, 18)],
            Rule::Written => false,
            Rule::Comma => *within == [Item::Comma],
            Rule::Empty => *within == [Item::Names(0)],
            Rule::One => matches!(*within, [Item::Numeric(Unit::Integer | Unit::Number, 0, 1)]),
            Rule::Start => *within == [Item::Numeric(Unit::Percent, 0, 0)],
            Rule::End => *within == [Item::Numeric(Unit::Percent, 2, 1)],
            Rule::Area => {
                let all = |item: Item| item == Item::Keyword(kw::SPAN_ALL);
                let center = |item: Item| item == Item::Keyword(kw::CENTER);
                if let [first, second] = *within {
                    if first == second || all(second) && !center(first) {
                        items.pop();
                    } else if all(first) && !center(second) {
                        items.remove(start);
                    }
                }
                false
            }
            Rule::Twice => {
                let color = behind(within, 0);
                let second = behind(within, color);
                let color = within[..color].to_vec();
                let place = items.split_off(start + second);
                items.push(Item::Comma);
                items.extend(color);
                items.extend(place);
                false
            }
        };
        if out {
            items.truncate(start);
        }
    }

    /// Of one to four repetitions leaves out the last ones that say what stands across, as the longhands of a box do.
    fn trim(&mut self, opened: &Opened) {
        let parts = &self.parts[opened.part as usize..];
        let end = self.found.items.len() as u32;
        let part = |i: usize| {
            let end = parts.get(i + 1).map_or(end, |p| p.1);
            &self.found.items[parts[i].1 as usize..end as usize]
        };
        let mut count = parts.len();
        while count > 1 && part(count - 1) == part(if count > 2 { count - 3 } else { 0 }) {
            count -= 1;
        }
        if let Some(behind) = parts.get(count) {
            self.found.items.truncate(behind.1 as usize);
        }
    }

    /// Puts parts in the order of the definition.
    fn sort(&mut self, opened: &Opened, work: &mut Work) {
        let parts = &mut self.parts[opened.part as usize..];
        if parts.is_sorted() {
            return;
        }
        let end = self.found.items.len() as u32;
        let mut ranges: Vec<(u8, Range<usize>)> = (0..parts.len())
            .map(|i| {
                (
                    parts[i].0,
                    parts[i].1 as usize..parts.get(i + 1).map_or(end, |p| p.1) as usize,
                )
            })
            .collect();
        ranges.sort_by_key(|(number, _)| *number);
        let items = &mut self.found.items;
        let sorted: Vec<Item> = ranges
            .iter()
            .flat_map(|(_, range)| items[range.clone()].iter().copied())
            .collect();
        work.charge((sorted.len() / EVENTS) as u64);
        items.truncate(opened.item as usize);
        items.extend(sorted);
    }
}
