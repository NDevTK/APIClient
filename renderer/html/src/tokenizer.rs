//! HTML §13.2.5 Tokenization. A step goes through the input a run of units at a time and rests between any two, in the
//! middle of a tag, a name or a character reference as anywhere else.
//!
//! No parse error is reported: they reach nobody but a page's author (HTML §13.2.2).

use crate::entities::Match;
use crate::gather::Source;
use crate::state::{State, Step, flag};
use crate::unit::{
    CR, FF, LF, REPLACEMENT, TAB, Unit, find, find_name_end, is_alpha, is_alphanumeric, is_space,
};
use crate::{NOTHING, Rest, tree::Token};
use renderer_base::Work;
use renderer_content::store::Name;
use renderer_dom::{QName, node};
use renderer_heap::Value;
use renderer_js::text;

const LESS: u16 = b'<' as u16;
const AMPERSAND: u16 = b'&' as u16;
const GREATER: u16 = b'>' as u16;
const SLASH: u16 = b'/' as u16;
const DASH: u16 = b'-' as u16;
const BANG: u16 = b'!' as u16;
const QUESTION: u16 = b'?' as u16;
const EQUALS: u16 = b'=' as u16;
const DOUBLE: u16 = b'"' as u16;
const SINGLE: u16 = b'\'' as u16;
const BRACKET: u16 = b']' as u16;
const SPACE: u16 = b' ' as u16;
const SEMICOLON: u16 = b';' as u16;

/// Units of input that take as long as an instruction.
const UNITS: usize = 16;

/// What a state made of the unit it was given.
enum Took {
    /// It goes on behind the unit.
    Unit,
    /// It switched to a state that reads the unit again.
    Nothing,
    /// It read up to here.
    To(usize),
}

/// HTML §13.2.5.84 Numeric character reference end state: the code points for 0x80 to 0x9F, 0 where the number stands.
const CONTROLS: [u16; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0, 0x017D, 0, 0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC,
    0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
];

fn referenced(code: u32) -> char {
    let code = match code {
        0x80..=0x9F => match CONTROLS[code as usize - 0x80] {
            0 => code,
            other => u32::from(other),
        },
        0 => u32::from(REPLACEMENT),
        code => code,
    };
    // A surrogate and what lies past the last code point are none.
    char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
}

impl Step<'_> {
    /// Reads `source` from `self.at` on: to its end, which gives none, or to a rest.
    pub fn read<U: Unit>(&mut self, source: Source<'_, U>, work: &mut Work) -> Option<Rest> {
        let units = source.units;
        let mut at = self.at as usize;
        let mut counted = at;
        let rest = loop {
            if work.is_done() {
                break Some(Rest::Quantum);
            }
            let Some(unit) = units.get(at) else {
                break None;
            };
            let mut unit = unit.unit();
            if self.has(flag::AFTER_CR) {
                self.set(flag::AFTER_CR, false);
                if unit == LF {
                    at += 1;
                    continue;
                }
            }
            // HTML §13.2.3.5 Preprocessing the input stream: Infra's "normalize newlines".
            let is_cr = unit == CR;
            if is_cr {
                unit = LF;
            }
            let from = at;
            match self.state(source, at, unit) {
                Took::Unit => {
                    at += 1;
                    self.set(flag::AFTER_CR, is_cr);
                }
                Took::To(to) => at = to,
                Took::Nothing => {}
            }
            work.charge((1 + (at - from) / UNITS) as u64 + std::mem::take(&mut self.walked));
            if self.has(flag::TEXT_BEGINS) {
                self.set(flag::TEXT_BEGINS, false);
                self.count_lines(&units[counted..at]);
                counted = at;
                if self.context.is_none() && !self.has(flag::AHEAD) && self.marks.is_empty() {
                    let place = [self.line + 1, self.column + 1];
                    node::set_text_place(self.mem, self.current, place);
                }
            }
            if self.stopped.is_some() {
                break self.stopped.take();
            }
        };
        self.at = at as u32;
        self.count_lines(&units[counted..at]);
        rest
    }

    /// Adds the lines of what was read. As in Chrome 159 a line feed alone ends one, and what a script writes has none.
    fn count_lines<U: Unit>(&mut self, read: &[U]) {
        if !self.marks.is_empty() {
            return;
        }
        let is_end = |of: &U| of.unit() == LF;
        self.column = match read.iter().rposition(is_end) {
            Some(end) => {
                self.line += read.iter().filter(|of| is_end(of)).count() as u32;
                (read.len() - end - 1) as u32
            }
            None => self.column + read.len() as u32,
        };
    }

    /// Adds the units from `from` to `to` to the character tokens.
    fn emit<U: Unit>(&mut self, source: Source<'_, U>, from: usize, to: usize) {
        self.text.add(self.store, self.mem, source, from, to);
    }

    /// Emits characters that are not the source's own.
    fn emit_units<U: Unit>(&mut self, source: Source<'_, U>, units: &[u16]) {
        self.text.push(self.store, self.mem, source, units);
    }

    /// Emits `characters`, which are the ones read last before `at`.
    fn emit_read<U: Unit>(&mut self, source: Source<'_, U>, at: usize, characters: &[u16]) {
        match at.checked_sub(characters.len()) {
            Some(from) => self.emit(source, from, at),
            None => self.emit_units(source, characters),
        }
    }

    /// Emits the unit at `at`: a line feed that stands for a carriage return is not the source's own.
    fn emit_one<U: Unit>(&mut self, source: Source<'_, U>, at: usize, unit: u16) {
        if source.units[at].unit() == unit {
            self.emit(source, at, at + 1);
        } else {
            self.emit_units(source, &[unit]);
        }
    }

    fn part<U: Unit>(&mut self, source: Source<'_, U>, from: usize, to: usize) {
        self.part.add(self.store, self.mem, source, from, to);
    }

    fn part_units<U: Unit>(&mut self, source: Source<'_, U>, units: &[u16]) {
        self.part.push(self.store, self.mem, source, units);
    }

    /// Adds one unit to the part, a U+0000 as U+FFFD.
    fn part_one<U: Unit>(&mut self, source: Source<'_, U>, at: usize, unit: u16) {
        if unit == 0 {
            self.part_units(source, &[REPLACEMENT]);
        } else if source.units[at].unit() == unit {
            self.part(source, at, at + 1);
        } else {
            self.part_units(source, &[unit]);
        }
    }

    fn part_value<U: Unit>(&mut self, source: Source<'_, U>) -> Value {
        let length = self.part.len();
        let value = self.part.value(self.store, self.mem, source, 0, length);
        self.part.clear();
        value
    }

    /// The name that the part spells, its ASCII letters in lowercase.
    fn part_name<U: Unit>(&mut self, source: Source<'_, U>) -> Name {
        let name = match self.part.run(source) {
            Some(run) => self.names.lower(self.store, run),
            None => {
                let units = self.part.all(self.store, self.mem, source);
                self.names.lower(self.store, &units)
            }
        };
        self.part.clear();
        name
    }

    fn part_is<U: Unit>(&mut self, source: Source<'_, U>, name: Name) -> bool {
        let units = self.part.all(self.store, self.mem, source);
        self.names.lower(self.store, &units) == name
    }

    fn switch(&mut self, state: State) -> Took {
        self.state = state;
        Took::Unit
    }

    fn reconsume(&mut self, state: State) -> Took {
        self.state = state;
        Took::Nothing
    }

    /// Goes back to the content's state for the unit at `at`. Chrome 159 reads a U+0000 in any state but the data state and
    /// RCDATA as U+FFFD before it goes back to them, where the standard has them see the U+0000.
    fn reread<U: Unit>(&mut self, source: Source<'_, U>, content: State, unit: u16) -> Took {
        if unit != 0 {
            return self.reconsume(content);
        }
        self.emit_units(source, &[REPLACEMENT]);
        self.switch(content)
    }

    /// Reads characters of a content up to one of `stops`, which besides them are U+0000 and a carriage return.
    fn content<U: Unit, const N: usize>(
        &mut self,
        source: Source<'_, U>,
        at: usize,
        unit: u16,
        stops: [u8; N],
        keeps_nul: bool,
    ) -> Option<Took> {
        let to = find(source.units, at, stops);
        if to > at {
            self.emit(source, at, to);
            return Some(Took::To(to));
        }
        let is_cr = source.units[at].unit() == CR;
        if is_cr {
            self.emit_units(source, &[LF]);
        } else if unit == 0 {
            // In the data state and in RCDATA the tree builder says what a U+0000 comes to. In a CDATA section the standard
            // leaves it to it too, but Chrome 159 replaces it also where the section lies in HTML's rules, as in a MathML mi.
            self.set(flag::NULS, keeps_nul || self.has(flag::NULS));
            self.emit_units(source, &[if keeps_nul { 0 } else { REPLACEMENT }]);
        } else {
            return None;
        }
        Some(Took::Unit)
    }

    /// Reads data of a comment, a value or a processing instruction up to one of `stops`.
    fn data<U: Unit, const N: usize>(
        &mut self,
        source: Source<'_, U>,
        at: usize,
        unit: u16,
        stops: [u8; N],
    ) -> Option<Took> {
        let to = find(source.units, at, stops);
        if to > at {
            self.part(source, at, to);
            return Some(Took::To(to));
        }
        if unit == 0 || source.units[at].unit() == CR {
            self.part_one(source, at, unit);
            return Some(Took::Unit);
        }
        None
    }

    /// Reads a name up to what ends one.
    fn read_name<U: Unit>(&mut self, source: Source<'_, U>, at: usize, unit: u16) -> Took {
        let to = find_name_end(source.units, at);
        if to > at {
            self.part(source, at, to);
            return Took::To(to);
        }
        self.part_one(source, at, unit);
        Took::Unit
    }

    fn begin_tag<U: Unit>(&mut self, source: Source<'_, U>, at: usize, end: bool) {
        self.part.clear();
        self.attributes.clear();
        self.more_attributes = Default::default();
        self.set(flag::END, end);
        self.set(flag::SELF_CLOSING, false);
        self.set(flag::TWICE, false);
        if source.marked {
            self.raw.clear();
            let before = if end { 2 } else { 1 };
            match at.checked_sub(before) {
                Some(from) => self.raw.add(self.store, self.mem, source, from, at),
                None => {
                    let open = [LESS, SLASH];
                    self.raw.push(self.store, self.mem, source, &open[..before]);
                }
            }
        }
    }

    /// Reads the tag whose name begins at `at` in one go, as far as it is written the way most are: names, and values in quotes
    /// that mean what they say. Anything else, the end of the source among it, is left to the states.
    fn whole_tag<U: Unit>(&mut self, source: Source<'_, U>, at: usize) -> Took {
        let units = source.units;
        let unit = |at: usize| units.get(at).map(|unit| unit.unit());
        let end = find_name_end(units, at);
        self.state = State::TagName;
        if !matches!(unit(end), Some(SPACE | TAB | LF | FF | SLASH | GREATER)) {
            return Took::To(at);
        }
        self.tag = self.names.lower(self.store, &units[at..end]);
        let mut at = end;
        loop {
            while matches!(unit(at), Some(SPACE | TAB | LF | FF)) {
                at += 1;
            }
            self.state = State::BeforeAttributeName;
            match unit(at) {
                Some(GREATER) => {
                    self.emit_tag(source, at);
                    return Took::To(at + 1);
                }
                Some(SLASH) if unit(at + 1) == Some(GREATER) => {
                    self.set(flag::SELF_CLOSING, true);
                    self.emit_tag(source, at + 1);
                    return Took::To(at + 2);
                }
                None | Some(SLASH | EQUALS | CR) => return Took::To(at),
                _ => {}
            }
            let end = find_name_end(units, at);
            let quote = match (unit(end), unit(end + 1)) {
                (Some(GREATER), _) => 0,
                (Some(EQUALS), Some(DOUBLE)) => b'"',
                (Some(EQUALS), Some(SINGLE)) => b'\'',
                _ => return Took::To(at),
            };
            let value = end + 2;
            let mut to = end;
            if quote != 0 {
                to = find(units, value, [quote, b'&', 0, CR as u8]);
                if unit(to) != Some(u16::from(quote)) {
                    return Took::To(at);
                }
            }
            self.attribute = self.names.lower(self.store, &units[at..end]);
            self.add_attribute();
            at = to;
            if quote != 0 {
                if value < to {
                    self.part(source, value, to);
                    self.end_value(source);
                }
                at += 1;
                if !matches!(unit(at), Some(SPACE | TAB | LF | FF | SLASH | GREATER)) {
                    self.state = State::AfterAttributeValue;
                    return Took::To(at);
                }
            }
        }
    }

    /// The tag token is whole, with the unit at `at`.
    fn emit_tag<U: Unit>(&mut self, source: Source<'_, U>, at: usize) -> Took {
        self.state = State::Data;
        let is_end = self.has(flag::END);
        if !is_end {
            self.last_tag = self.tag;
        }
        self.origin = Value::HOLE;
        if !is_end && (source.marked || !self.raw.is_empty()) {
            let from = self.raw.end as usize;
            self.raw.add(self.store, self.mem, source, from, at + 1);
            let length = self.raw.len();
            let raw = self.raw.value(self.store, self.mem, source, 0, length);
            let length = text::len(self.store, self.mem, raw);
            if !text::runs(self.store, self.mem, raw, 0, length).is_empty() {
                self.origin = raw;
            }
        }
        self.emit_token(
            source,
            if is_end {
                Token::End(self.tag)
            } else {
                Token::Start(self.tag)
            },
        );
        self.attributes.clear();
        self.more_attributes = Default::default();
        self.raw.clear();
        Took::Unit
    }

    fn emit_token<U: Unit>(&mut self, source: Source<'_, U>, token: Token) {
        self.emit_characters(source);
        self.build(token);
        if self.stopped.is_none() && self.mem.full() {
            self.stopped = Some(Rest::Full);
        }
    }

    /// Gives the characters read so far to the tree builder.
    pub fn emit_characters<U: Unit>(&mut self, source: Source<'_, U>) {
        if !self.text.is_empty() {
            self.characters(source);
            self.text.clear();
            self.set(flag::NULS, false);
        }
    }

    fn emit_comment<U: Unit>(&mut self, source: Source<'_, U>) -> Took {
        let data = self.part_value(source);
        self.state = State::Data;
        self.emit_token(source, Token::Comment(data));
        Took::Unit
    }

    fn emit_doctype<U: Unit>(&mut self, source: Source<'_, U>) -> Took {
        self.part.clear();
        self.state = State::Data;
        self.emit_token(source, Token::Doctype);
        Took::Unit
    }

    fn emit_instruction<U: Unit>(&mut self, source: Source<'_, U>) -> Took {
        let data = self.part_value(source);
        self.state = State::Data;
        let target = Name(self.name.as_name().expect("a target is a name"));
        self.emit_token(source, Token::Instruction(target, data));
        Took::Unit
    }

    /// HTML §13.2.5.33 Attribute name state, where it is left: a second attribute of one name is dropped.
    ///
    /// Residual: the names so far are looked through one by one, so a tag of n attributes takes n² / 2 looks, which are
    /// charged. A set of the names, once they are many, would end that; a tag of 100,000 attributes shows it.
    #[inline(never)]
    fn end_attribute_name<U: Unit>(&mut self, source: Source<'_, U>) {
        self.attribute = self.part_name(source);
        self.add_attribute();
    }

    /// Adds the current attribute to the token, with no value yet.
    fn add_attribute(&mut self) {
        let name = QName::plain(self.attribute);
        let before = self.attributes.len() as u64 / 2 + u64::from(self.more_attributes.len()) / 2;
        self.walked += before / 8;
        let is_new = !self.has_token_name(name);
        self.set(flag::DUPLICATE, !is_new);
        if !is_new {
            self.set(flag::TWICE, true);
        } else {
            self.push_attribute(name, Value::name(Name::EMPTY.0));
        }
    }

    fn end_value<U: Unit>(&mut self, source: Source<'_, U>) {
        if self.has(flag::DUPLICATE) {
            self.part.clear();
        } else {
            let value = self.part_value(source);
            self.set_value(value);
        }
    }

    /// Whether the end tag token is an appropriate one: its name is that of the last start tag.
    fn is_appropriate<U: Unit>(&mut self, source: Source<'_, U>) -> bool {
        self.last_tag != Name::EMPTY && self.part_is(source, self.last_tag)
    }

    /// Emits the `</` and the name of an end tag that is not appropriate, whose name ends before `at`.
    #[inline(never)]
    fn emit_unmatched<U: Unit>(&mut self, source: Source<'_, U>, at: usize) {
        match at.checked_sub(self.part.len() as usize + 2) {
            Some(from) => self.emit(source, from, at),
            None => {
                let units = self.part.all(self.store, self.mem, source);
                self.emit_units(source, &[LESS, SLASH]);
                self.emit_units(source, &units);
            }
        }
        self.part.clear();
    }

    /// Begins a character reference that goes back to the current state.
    #[inline(never)]
    fn refer(&mut self) -> Took {
        self.back = self.state;
        self.reference_length = 0;
        self.switch(State::CharacterReference)
    }

    /// HTML §13.2.5 "flush code points consumed as a character reference".
    fn flush_reference<U: Unit>(&mut self, source: Source<'_, U>, units: &[u16]) {
        if self.is_in_attribute() {
            self.part_units(source, units);
        } else {
            self.emit_units(source, units);
        }
        self.state = self.back;
    }

    /// Flushes the ampersand and what was read behind it.
    fn flush_unmatched<U: Unit>(&mut self, source: Source<'_, U>) {
        let mut units = [AMPERSAND; 33];
        let length = self.reference_length;
        for (unit, c) in units[1..].iter_mut().zip(&self.reference[..length]) {
            *unit = u16::from(*c);
        }
        self.flush_reference(source, &units[..=length]);
    }

    fn is_in_attribute(&self) -> bool {
        matches!(
            self.back,
            State::ValueDoubleQuoted | State::ValueSingleQuoted | State::ValueUnquoted
        )
    }

    fn remember(&mut self, unit: u16) {
        self.reference[self.reference_length] = unit as u8;
        self.reference_length += 1;
    }

    /// HTML §13.2.5.78 Named character reference state, at a unit that no longer name goes on with, or at the end.
    fn end_named_reference<U: Unit>(&mut self, source: Source<'_, U>, next: Option<u16>) {
        let read = self.reference_length;
        let length = self.matched.length as usize;
        // What was read behind the longest name are letters and digits, which mean themselves in every state it goes back to.
        let next = self.reference[..read]
            .get(length)
            .map_or(next, |c| Some(u16::from(*c)));
        let is_open = length > 0 && self.reference[length - 1] != b';';
        let stays = is_open
            && self.is_in_attribute()
            && next.is_some_and(|c| c == EQUALS || is_alphanumeric(c));
        if !self.matched.is_found() || stays {
            return self.flush_unmatched(source);
        }
        let mut units = Vec::with_capacity(read + 2);
        for c in self.matched.characters() {
            units.extend_from_slice(c.encode_utf16(&mut [0; 2]));
        }
        units.extend(self.reference[length..read].iter().map(|c| u16::from(*c)));
        self.flush_reference(source, &units);
    }

    fn end_numeric_reference<U: Unit>(&mut self, source: Source<'_, U>) {
        let mut units = [0; 2];
        let units = referenced(self.code).encode_utf16(&mut units);
        self.flush_reference(source, units);
    }

    /// Whether `keyword`, in lowercase where `folds`, goes on with `unit` behind what was read of it.
    fn keyword(&self, unit: u16, keyword: &[u8], folds: bool) -> bool {
        let read = self.reference_length;
        let is = |c: u8, other: u8| c == other || folds && c == other.to_ascii_lowercase();
        let mut before = keyword.iter().zip(&self.reference[..read]);
        before.all(|(c, other)| is(*c, *other))
            && keyword
                .get(read)
                .is_some_and(|c| u8::try_from(unit).is_ok_and(|unit| is(*c, unit)))
    }

    /// Makes what was read of a keyword that was none the start of a comment.
    fn read_as_comment<U: Unit>(&mut self, source: Source<'_, U>, at: usize) {
        self.part.clear();
        let length = self.reference_length;
        match at.checked_sub(length) {
            Some(from) => self.part(source, from, at),
            None => {
                let units = self.reference.map(u16::from);
                self.part_units(source, &units[..length]);
            }
        }
        self.reference_length = 0;
    }

    /// HTML §13.2.5.42 Markup declaration open state.
    #[inline(never)]
    fn open_declaration<U: Unit>(&mut self, source: Source<'_, U>, at: usize, unit: u16) -> Took {
        const KEYWORDS: [(&[u8], bool); 3] =
            [(b"--", false), (b"doctype", true), (b"[CDATA[", false)];
        let read = self.reference_length;
        let keyword = KEYWORDS
            .iter()
            .find(|(keyword, folds)| self.keyword(unit, keyword, *folds));
        let Some((keyword, _)) = keyword else {
            self.read_as_comment(source, at);
            return self.reconsume(State::BogusComment);
        };
        self.remember(unit);
        if read + 1 < keyword.len() {
            return Took::Unit;
        }
        self.reference_length = 0;
        self.part.clear();
        match keyword[0] {
            b'-' => self.switch(State::CommentStart),
            b'd' => self.switch(State::Doctype),
            _ if self.is_foreign_inside() => self.switch(State::CDataSection),
            _ => {
                self.part_units(source, &b"[CDATA[".map(u16::from));
                self.switch(State::BogusComment)
            }
        }
    }

    fn quoted_value<U: Unit>(
        &mut self,
        source: Source<'_, U>,
        at: usize,
        unit: u16,
        quote: u8,
    ) -> Took {
        if let Some(took) = self.data(source, at, unit, [quote, b'&', 0, CR as u8]) {
            return took;
        }
        if unit == AMPERSAND {
            return self.refer();
        }
        self.end_value(source);
        self.switch(State::AfterAttributeValue)
    }

    /// A new DOCTYPE token.
    fn begin_doctype(&mut self) {
        (self.name, self.public, self.system) = (Value::HOLE, Value::HOLE, Value::HOLE);
        self.set(flag::FORCE_QUIRKS, false);
        self.part.clear();
    }

    fn quirky_doctype<U: Unit>(&mut self, source: Source<'_, U>) -> Took {
        self.set(flag::FORCE_QUIRKS, true);
        self.emit_doctype(source)
    }

    fn bogus_doctype(&mut self) -> Took {
        self.set(flag::FORCE_QUIRKS, true);
        self.reconsume(State::BogusDoctype)
    }

    /// The states before a DOCTYPE's identifier: a quote begins it.
    #[inline(never)]
    fn begin_identifier<U: Unit>(
        &mut self,
        source: Source<'_, U>,
        unit: u16,
        quoted: [State; 2],
    ) -> Took {
        match unit {
            DOUBLE => self.switch(quoted[0]),
            SINGLE => self.switch(quoted[1]),
            GREATER => self.quirky_doctype(source),
            _ => self.bogus_doctype(),
        }
    }

    /// Reads a DOCTYPE's identifier up to its end, which is its quote or a `>`.
    #[inline(never)]
    fn identifier<U: Unit>(
        &mut self,
        source: Source<'_, U>,
        at: usize,
        unit: u16,
        quote: u8,
        is_public: bool,
    ) -> Took {
        if let Some(took) = self.data(source, at, unit, [quote, b'>', 0, CR as u8]) {
            return took;
        }
        self.end_identifier(source, is_public);
        if unit == GREATER {
            return self.quirky_doctype(source);
        }
        self.switch(if is_public {
            State::AfterDoctypePublicIdentifier
        } else {
            State::AfterDoctypeSystemIdentifier
        })
    }

    fn end_identifier<U: Unit>(&mut self, source: Source<'_, U>, is_public: bool) {
        let value = self.part_value(source);
        if is_public {
            self.public = value;
        } else {
            self.system = value;
        }
    }

    fn end_doctype_name<U: Unit>(&mut self, source: Source<'_, U>) {
        self.name = QName::plain(self.part_name(source)).value();
    }

    /// The target that the part spells, or a comment instead: HTML §13.2.5.73.
    fn end_target<U: Unit>(&mut self, source: Source<'_, U>) -> Took {
        let units = self.part.all(self.store, self.mem, source);
        let is = |name: &str| {
            units.len() == name.len()
                && units
                    .iter()
                    .zip(name.bytes())
                    .all(|(a, b)| crate::names::lower(*a) == u16::from(b))
        };
        if is("xml") || is("xml-stylesheet") {
            return self.instruction_as_comment(source);
        }
        self.name = Value::name(self.names.exact(self.store, &units).0);
        self.part.clear();
        self.reconsume(State::AfterInstructionTarget)
    }

    /// HTML §13.2.5 "convert the temporary buffer to a comment", and the bogus comment state.
    fn instruction_as_comment<U: Unit>(&mut self, source: Source<'_, U>) -> Took {
        let units = self.part.all(self.store, self.mem, source);
        self.part.clear();
        self.part_units(source, &[QUESTION]);
        self.part_units(source, &units);
        self.reconsume(State::BogusComment)
    }

    /// One state's work at the unit `unit`, which stands at `at`, a carriage return as a line feed.
    #[inline]
    fn state<U: Unit>(&mut self, source: Source<'_, U>, at: usize, unit: u16) -> Took {
        match self.state {
            State::Data => {
                let stops = [b'<', b'&', 0, CR as u8];
                let to = find(source.units, at, stops);
                if to > at {
                    self.emit(source, at, to);
                }
                let next = |i: usize| source.units.get(to + i).map_or(0, |unit| unit.unit());
                if next(0) == LESS {
                    // A tag that is written like most is read in the same step.
                    let is_end = next(1) == SLASH;
                    let name = 1 + usize::from(is_end);
                    if is_alpha(next(name)) {
                        self.begin_tag(source, to + name, is_end);
                        return self.whole_tag(source, to + name);
                    }
                    self.state = State::TagOpen;
                    return Took::To(to + 1);
                }
                if to > at {
                    return Took::To(to);
                }
                match self.content(source, at, unit, stops, true) {
                    Some(took) => took,
                    None => self.refer(),
                }
            }
            State::RcData => {
                let stops = [b'<', b'&', 0, CR as u8];
                match self.content(source, at, unit, stops, true) {
                    Some(took) => took,
                    None if unit == LESS => {
                        self.back = State::RcData;
                        self.switch(State::TextLess)
                    }
                    None => self.refer(),
                }
            }
            State::RawText => match self.content(source, at, unit, [b'<', 0, CR as u8], false) {
                Some(took) => took,
                None => {
                    self.back = State::RawText;
                    self.switch(State::TextLess)
                }
            },
            State::ScriptData => match self.content(source, at, unit, [b'<', 0, CR as u8], false) {
                Some(took) => took,
                None => self.switch(State::ScriptLess),
            },
            State::PlainText => self
                .content(source, at, unit, [0, CR as u8], false)
                .expect("nothing ends it"),
            State::TagOpen => match unit {
                BANG => {
                    self.reference_length = 0;
                    self.switch(State::MarkupDeclarationOpen)
                }
                SLASH => self.switch(State::EndTagOpen),
                QUESTION => {
                    self.part.clear();
                    self.switch(State::InstructionOpen)
                }
                _ if is_alpha(unit) => {
                    self.begin_tag(source, at, false);
                    self.whole_tag(source, at)
                }
                _ => {
                    self.emit_read(source, at, &[LESS]);
                    self.reread(source, State::Data, unit)
                }
            },
            State::EndTagOpen => match unit {
                GREATER => self.switch(State::Data),
                _ if is_alpha(unit) => {
                    self.begin_tag(source, at, true);
                    self.whole_tag(source, at)
                }
                _ => {
                    self.part.clear();
                    self.reconsume(State::BogusComment)
                }
            },
            State::TagName => {
                let next = match unit {
                    SPACE | TAB | LF | FF => State::BeforeAttributeName,
                    SLASH => State::SelfClosingStartTag,
                    GREATER => State::Data,
                    _ => return self.read_name(source, at, unit),
                };
                self.tag = self.part_name(source);
                if unit == GREATER {
                    return self.emit_tag(source, at);
                }
                self.switch(next)
            }
            State::TextLess | State::TextEndTagOpen | State::TextEndTagName => {
                self.text_end_tag(source, at, unit)
            }
            State::ScriptLess
            | State::ScriptEscapeStart
            | State::ScriptEscapeStartDash
            | State::ScriptEscaped
            | State::ScriptEscapedDash
            | State::ScriptEscapedDashDash
            | State::ScriptEscapedLess
            | State::ScriptDoubleEscapeStart
            | State::ScriptDoubleEscaped
            | State::ScriptDoubleEscapedDash
            | State::ScriptDoubleEscapedDashDash
            | State::ScriptDoubleEscapedLess
            | State::ScriptDoubleEscapeEnd => self.script(source, at, unit),
            State::BeforeAttributeName
            | State::AttributeName
            | State::AfterAttributeName
            | State::BeforeAttributeValue
            | State::ValueDoubleQuoted
            | State::ValueSingleQuoted
            | State::ValueUnquoted
            | State::AfterAttributeValue
            | State::SelfClosingStartTag => self.tag(source, at, unit),
            State::MarkupDeclarationOpen => self.open_declaration(source, at, unit),
            State::BogusComment
            | State::CommentStart
            | State::CommentStartDash
            | State::Comment
            | State::CommentLess
            | State::CommentLessBang
            | State::CommentLessBangDash
            | State::CommentLessBangDashDash
            | State::CommentEndDash
            | State::CommentEnd
            | State::CommentEndBang => self.comment(source, at, unit),
            State::Doctype
            | State::BeforeDoctypeName
            | State::DoctypeName
            | State::AfterDoctypeName
            | State::AfterDoctypePublicKeyword
            | State::BeforeDoctypePublicIdentifier
            | State::PublicDoubleQuoted
            | State::PublicSingleQuoted
            | State::AfterDoctypePublicIdentifier
            | State::BetweenDoctypeIdentifiers
            | State::AfterDoctypeSystemKeyword
            | State::BeforeDoctypeSystemIdentifier
            | State::SystemDoubleQuoted
            | State::SystemSingleQuoted
            | State::AfterDoctypeSystemIdentifier
            | State::BogusDoctype => self.doctype(source, at, unit),
            State::CDataSection => {
                match self.content(source, at, unit, [b']', 0, CR as u8], false) {
                    Some(took) => took,
                    None => self.switch(State::CDataSectionBracket),
                }
            }
            State::CDataSectionBracket => match unit {
                BRACKET => self.switch(State::CDataSectionEnd),
                _ => {
                    self.emit_read(source, at, &[BRACKET]);
                    self.reconsume(State::CDataSection)
                }
            },
            State::CDataSectionEnd => match unit {
                BRACKET => {
                    self.emit_units(source, &[BRACKET]);
                    Took::Unit
                }
                GREATER => self.switch(State::Data),
                _ => {
                    self.emit_units(source, &[BRACKET, BRACKET]);
                    self.reconsume(State::CDataSection)
                }
            },
            State::InstructionOpen
            | State::InstructionTarget
            | State::AfterInstructionTarget
            | State::InstructionData
            | State::InstructionQuestionable => self.instruction(source, at, unit),
            State::CharacterReference
            | State::NamedCharacterReference
            | State::NumericCharacterReference
            | State::HexadecimalReferenceStart
            | State::HexadecimalReference
            | State::DecimalReference => self.character_reference(source, unit),
        }
    }

    /// HTML §13.2.5.9 to §13.2.5.17 and §13.2.5.23 to §13.2.5.25: an end tag in a content that only its own ends.
    #[inline(never)]
    fn text_end_tag<U: Unit>(&mut self, source: Source<'_, U>, at: usize, unit: u16) -> Took {
        match self.state {
            State::TextLess if unit == SLASH => self.switch(State::TextEndTagOpen),
            State::TextLess => {
                self.emit_read(source, at, &[LESS]);
                self.reread(source, self.back, unit)
            }
            State::TextEndTagOpen if is_alpha(unit) => {
                self.begin_tag(source, at, true);
                self.reconsume(State::TextEndTagName)
            }
            State::TextEndTagOpen => {
                self.emit_read(source, at, &[LESS, SLASH]);
                self.reread(source, self.back, unit)
            }
            _ if is_alpha(unit) => {
                self.part(source, at, at + 1);
                Took::Unit
            }
            _ => {
                let next = match unit {
                    SPACE | TAB | LF | FF => State::BeforeAttributeName,
                    SLASH => State::SelfClosingStartTag,
                    GREATER => State::Data,
                    _ => self.back,
                };
                if next == self.back || !self.is_appropriate(source) {
                    self.emit_unmatched(source, at);
                    return self.reread(source, self.back, unit);
                }
                self.tag = self.last_tag;
                self.part.clear();
                if unit == GREATER {
                    return self.emit_tag(source, at);
                }
                self.switch(next)
            }
        }
    }

    /// HTML §13.2.5.15 to §13.2.5.31: the escaped and double escaped states of script data.
    #[inline(never)]
    fn script<U: Unit>(&mut self, source: Source<'_, U>, at: usize, unit: u16) -> Took {
        let is_escaped = matches!(
            self.state,
            State::ScriptEscaped | State::ScriptEscapedDash | State::ScriptEscapedDashDash
        );
        match self.state {
            State::ScriptLess => match unit {
                SLASH => {
                    self.back = State::ScriptData;
                    self.switch(State::TextEndTagOpen)
                }
                BANG => {
                    self.emit_read(source, at, &[LESS]);
                    self.emit_one(source, at, unit);
                    self.switch(State::ScriptEscapeStart)
                }
                _ => {
                    self.emit_read(source, at, &[LESS]);
                    self.reconsume(State::ScriptData)
                }
            },
            State::ScriptEscapeStart | State::ScriptEscapeStartDash if unit != DASH => {
                self.reconsume(State::ScriptData)
            }
            State::ScriptEscapeStart => {
                self.emit_one(source, at, unit);
                self.switch(State::ScriptEscapeStartDash)
            }
            State::ScriptEscapeStartDash => {
                self.emit_one(source, at, unit);
                self.switch(State::ScriptEscapedDashDash)
            }
            State::ScriptEscaped | State::ScriptDoubleEscaped => {
                let stops = [b'-', b'<', 0, CR as u8];
                match self.content(source, at, unit, stops, false) {
                    Some(took) => took,
                    None if unit == DASH => {
                        self.emit_one(source, at, unit);
                        self.switch(if is_escaped {
                            State::ScriptEscapedDash
                        } else {
                            State::ScriptDoubleEscapedDash
                        })
                    }
                    None => self.script_escaped_less(source, at, is_escaped),
                }
            }
            State::ScriptEscapedDash
            | State::ScriptEscapedDashDash
            | State::ScriptDoubleEscapedDash
            | State::ScriptDoubleEscapedDashDash => {
                let is_second = matches!(
                    self.state,
                    State::ScriptEscapedDashDash | State::ScriptDoubleEscapedDashDash
                );
                match unit {
                    DASH => {
                        self.emit_one(source, at, unit);
                        self.switch(if is_escaped {
                            State::ScriptEscapedDashDash
                        } else {
                            State::ScriptDoubleEscapedDashDash
                        })
                    }
                    LESS => self.script_escaped_less(source, at, is_escaped),
                    GREATER if is_second => {
                        self.emit_one(source, at, unit);
                        self.switch(State::ScriptData)
                    }
                    _ => self.reconsume(if is_escaped {
                        State::ScriptEscaped
                    } else {
                        State::ScriptDoubleEscaped
                    }),
                }
            }
            State::ScriptEscapedLess => match unit {
                SLASH => {
                    self.back = State::ScriptEscaped;
                    self.switch(State::TextEndTagOpen)
                }
                _ => {
                    self.emit_read(source, at, &[LESS]);
                    if is_alpha(unit) {
                        self.part.clear();
                        self.reconsume(State::ScriptDoubleEscapeStart)
                    } else {
                        self.reconsume(State::ScriptEscaped)
                    }
                }
            },
            State::ScriptDoubleEscapedLess => {
                if unit != SLASH {
                    return self.reconsume(State::ScriptDoubleEscaped);
                }
                self.part.clear();
                self.emit_one(source, at, unit);
                self.switch(State::ScriptDoubleEscapeEnd)
            }
            _ => {
                let (matched, other) = if self.state == State::ScriptDoubleEscapeStart {
                    (State::ScriptDoubleEscaped, State::ScriptEscaped)
                } else {
                    (State::ScriptEscaped, State::ScriptDoubleEscaped)
                };
                if is_alpha(unit) {
                    self.emit_one(source, at, unit);
                    self.part(source, at, at + 1);
                    return Took::Unit;
                }
                if !(is_space(unit) || unit == SLASH || unit == GREATER) {
                    return self.reconsume(other);
                }
                let is_script = self.part_is(source, Name::SCRIPT);
                self.part.clear();
                self.emit_one(source, at, unit);
                self.switch(if is_script { matched } else { other })
            }
        }
    }

    fn script_escaped_less<U: Unit>(
        &mut self,
        source: Source<'_, U>,
        at: usize,
        is_escaped: bool,
    ) -> Took {
        if is_escaped {
            return self.switch(State::ScriptEscapedLess);
        }
        self.emit_one(source, at, LESS);
        self.switch(State::ScriptDoubleEscapedLess)
    }

    /// HTML §13.2.5.32 to §13.2.5.40: a tag behind its name.
    fn tag<U: Unit>(&mut self, source: Source<'_, U>, at: usize, unit: u16) -> Took {
        match self.state {
            State::BeforeAttributeName => match unit {
                SPACE | TAB | LF | FF => Took::Unit,
                SLASH | GREATER => self.reconsume(State::AfterAttributeName),
                _ => {
                    self.part.clear();
                    self.state = State::AttributeName;
                    // An equals sign here begins a name.
                    if unit == EQUALS {
                        self.part(source, at, at + 1);
                        return Took::Unit;
                    }
                    self.read_name(source, at, unit)
                }
            },
            State::AttributeName => match unit {
                SPACE | TAB | LF | FF | SLASH | GREATER => {
                    self.end_attribute_name(source);
                    self.reconsume(State::AfterAttributeName)
                }
                EQUALS => {
                    self.end_attribute_name(source);
                    self.switch(State::BeforeAttributeValue)
                }
                _ => self.read_name(source, at, unit),
            },
            State::AfterAttributeName => match unit {
                SPACE | TAB | LF | FF => Took::Unit,
                SLASH => self.switch(State::SelfClosingStartTag),
                EQUALS => self.switch(State::BeforeAttributeValue),
                GREATER => self.emit_tag(source, at),
                _ => {
                    self.part.clear();
                    self.reconsume(State::AttributeName)
                }
            },
            State::BeforeAttributeValue => match unit {
                SPACE | TAB | LF | FF => Took::Unit,
                DOUBLE => self.switch(State::ValueDoubleQuoted),
                SINGLE => self.switch(State::ValueSingleQuoted),
                GREATER => self.emit_tag(source, at),
                _ => self.reconsume(State::ValueUnquoted),
            },
            State::ValueDoubleQuoted => self.quoted_value(source, at, unit, b'"'),
            State::ValueSingleQuoted => self.quoted_value(source, at, unit, b'\''),
            State::ValueUnquoted => match unit {
                SPACE | TAB | LF | FF => {
                    self.end_value(source);
                    self.switch(State::BeforeAttributeName)
                }
                AMPERSAND => self.refer(),
                GREATER => {
                    self.end_value(source);
                    self.emit_tag(source, at)
                }
                _ => self
                    .data(source, at, unit, *b" \t\n\x0C&>\0\r")
                    .expect("what ends the value was asked for"),
            },
            State::AfterAttributeValue => match unit {
                SPACE | TAB | LF | FF => self.switch(State::BeforeAttributeName),
                SLASH => self.switch(State::SelfClosingStartTag),
                GREATER => self.emit_tag(source, at),
                _ => self.reconsume(State::BeforeAttributeName),
            },
            _ => {
                if unit == GREATER {
                    self.set(flag::SELF_CLOSING, true);
                    return self.emit_tag(source, at);
                }
                self.reconsume(State::BeforeAttributeName)
            }
        }
    }

    /// HTML §13.2.5.41 and §13.2.5.43 to §13.2.5.52: a comment.
    #[inline(never)]
    fn comment<U: Unit>(&mut self, source: Source<'_, U>, at: usize, unit: u16) -> Took {
        match self.state {
            State::BogusComment => match self.data(source, at, unit, [b'>', 0, CR as u8]) {
                Some(took) => took,
                None => self.emit_comment(source),
            },
            State::Comment => match self.data(source, at, unit, [b'-', b'<', 0, CR as u8]) {
                Some(took) => took,
                None if unit == DASH => self.switch(State::CommentEndDash),
                None => {
                    self.part(source, at, at + 1);
                    self.switch(State::CommentLess)
                }
            },
            State::CommentStart | State::CommentStartDash if unit == GREATER => {
                self.emit_comment(source)
            }
            State::CommentStart if unit == DASH => self.switch(State::CommentStartDash),
            State::CommentStart => self.reconsume(State::Comment),
            State::CommentStartDash | State::CommentEndDash => {
                if unit == DASH {
                    return self.switch(State::CommentEnd);
                }
                self.part_units(source, &[DASH]);
                self.reconsume(State::Comment)
            }
            State::CommentLess => match unit {
                BANG => {
                    self.part(source, at, at + 1);
                    self.switch(State::CommentLessBang)
                }
                LESS => {
                    self.part(source, at, at + 1);
                    Took::Unit
                }
                _ => self.reconsume(State::Comment),
            },
            State::CommentLessBang if unit == DASH => self.switch(State::CommentLessBangDash),
            State::CommentLessBang => self.reconsume(State::Comment),
            State::CommentLessBangDash if unit == DASH => {
                self.switch(State::CommentLessBangDashDash)
            }
            State::CommentLessBangDash => self.reconsume(State::CommentEndDash),
            State::CommentLessBangDashDash => self.reconsume(State::CommentEnd),
            State::CommentEnd => match unit {
                GREATER => self.emit_comment(source),
                BANG => self.switch(State::CommentEndBang),
                DASH => {
                    self.part_units(source, &[DASH]);
                    Took::Unit
                }
                _ => {
                    self.part_units(source, &[DASH, DASH]);
                    self.reconsume(State::Comment)
                }
            },
            _ => match unit {
                GREATER => self.emit_comment(source),
                DASH => {
                    self.part_units(source, &[DASH, DASH, BANG]);
                    self.switch(State::CommentEndDash)
                }
                _ => {
                    self.part_units(source, &[DASH, DASH, BANG]);
                    self.reconsume(State::Comment)
                }
            },
        }
    }

    /// HTML §13.2.5.53 to §13.2.5.68: a DOCTYPE.
    #[inline(never)]
    fn doctype<U: Unit>(&mut self, source: Source<'_, U>, at: usize, unit: u16) -> Took {
        if is_space(unit)
            && !matches!(
                self.state,
                State::PublicDoubleQuoted
                    | State::PublicSingleQuoted
                    | State::SystemDoubleQuoted
                    | State::SystemSingleQuoted
            )
        {
            let next = match self.state {
                State::Doctype => State::BeforeDoctypeName,
                State::DoctypeName => {
                    self.end_doctype_name(source);
                    self.reference_length = 0;
                    State::AfterDoctypeName
                }
                State::AfterDoctypeName if self.reference_length > 0 => {
                    return self.bogus_doctype();
                }
                State::AfterDoctypePublicKeyword => State::BeforeDoctypePublicIdentifier,
                State::AfterDoctypePublicIdentifier => State::BetweenDoctypeIdentifiers,
                State::AfterDoctypeSystemKeyword => State::BeforeDoctypeSystemIdentifier,
                state => state,
            };
            return self.switch(next);
        }
        const PUBLIC: [State; 2] = [State::PublicDoubleQuoted, State::PublicSingleQuoted];
        const SYSTEM: [State; 2] = [State::SystemDoubleQuoted, State::SystemSingleQuoted];
        match self.state {
            State::Doctype => self.reconsume(State::BeforeDoctypeName),
            State::BeforeDoctypeName => {
                self.begin_doctype();
                if unit == GREATER {
                    return self.quirky_doctype(source);
                }
                self.part_one(source, at, unit);
                self.switch(State::DoctypeName)
            }
            State::DoctypeName => {
                if unit == GREATER {
                    self.end_doctype_name(source);
                    return self.emit_doctype(source);
                }
                self.part_one(source, at, unit);
                Took::Unit
            }
            State::AfterDoctypeName => {
                if unit == GREATER && self.reference_length == 0 {
                    return self.emit_doctype(source);
                }
                let is_public = self.keyword(unit, b"public", true);
                if !is_public && !self.keyword(unit, b"system", true) {
                    return self.bogus_doctype();
                }
                self.remember(unit);
                if self.reference_length < 6 {
                    return Took::Unit;
                }
                self.switch(if is_public {
                    State::AfterDoctypePublicKeyword
                } else {
                    State::AfterDoctypeSystemKeyword
                })
            }
            State::AfterDoctypePublicKeyword | State::BeforeDoctypePublicIdentifier => {
                self.begin_identifier(source, unit, PUBLIC)
            }
            State::PublicDoubleQuoted => self.identifier(source, at, unit, b'"', true),
            State::PublicSingleQuoted => self.identifier(source, at, unit, b'\'', true),
            State::AfterDoctypePublicIdentifier | State::BetweenDoctypeIdentifiers => {
                if unit == GREATER {
                    return self.emit_doctype(source);
                }
                self.begin_identifier(source, unit, SYSTEM)
            }
            State::AfterDoctypeSystemKeyword | State::BeforeDoctypeSystemIdentifier => {
                self.begin_identifier(source, unit, SYSTEM)
            }
            State::SystemDoubleQuoted => self.identifier(source, at, unit, b'"', false),
            State::SystemSingleQuoted => self.identifier(source, at, unit, b'\'', false),
            _ => {
                if unit == GREATER {
                    return self.emit_doctype(source);
                }
                // Behind the system identifier this does not make the document quirky.
                self.switch(State::BogusDoctype)
            }
        }
    }

    /// HTML §13.2.5.72 to §13.2.5.76: a processing instruction.
    #[inline(never)]
    fn instruction<U: Unit>(&mut self, source: Source<'_, U>, at: usize, unit: u16) -> Took {
        match self.state {
            State::InstructionOpen => {
                if is_alpha(unit) || unit == u16::from(b'_') {
                    return self.reconsume(State::InstructionTarget);
                }
                self.instruction_as_comment(source)
            }
            State::InstructionTarget => match unit {
                SPACE | TAB | LF | FF | QUESTION | GREATER => self.end_target(source),
                _ if is_alphanumeric(unit) || unit == DASH || unit == u16::from(b'_') => {
                    self.part(source, at, at + 1);
                    Took::Unit
                }
                _ => self.instruction_as_comment(source),
            },
            State::AfterInstructionTarget if is_space(unit) => Took::Unit,
            State::AfterInstructionTarget => self.reconsume(State::InstructionData),
            State::InstructionData => {
                let to = find(source.units, at, [b'?', b'>', CR as u8]);
                if to > at {
                    self.part(source, at, to);
                    return Took::To(to);
                }
                match unit {
                    QUESTION => self.switch(State::InstructionQuestionable),
                    GREATER => self.emit_instruction(source),
                    _ => {
                        self.part_units(source, &[unit]);
                        Took::Unit
                    }
                }
            }
            _ => {
                if unit == GREATER {
                    return self.emit_instruction(source);
                }
                self.part_units(source, &[QUESTION]);
                self.reconsume(State::InstructionData)
            }
        }
    }

    /// HTML §13.2.5.77 to §13.2.5.84: a character reference.
    #[inline(never)]
    fn character_reference<U: Unit>(&mut self, source: Source<'_, U>, unit: u16) -> Took {
        match self.state {
            State::CharacterReference => match unit {
                0x23 => {
                    self.remember(unit);
                    self.code = 0;
                    self.switch(State::NumericCharacterReference)
                }
                _ if is_alphanumeric(unit) => {
                    self.matched = Match::new();
                    self.reconsume(State::NamedCharacterReference)
                }
                _ => {
                    self.flush_unmatched(source);
                    Took::Nothing
                }
            },
            State::NamedCharacterReference => {
                let read = self.reference_length;
                let goes_on = (is_alphanumeric(unit) || unit == SEMICOLON)
                    && read < self.reference.len()
                    && self.matched.take(read, unit as u8);
                if goes_on {
                    self.remember(unit);
                    // No name goes on behind it, and what a script writes next may be long in coming.
                    if unit == SEMICOLON {
                        self.end_named_reference(source, None);
                    }
                    return Took::Unit;
                }
                self.end_named_reference(source, Some(unit));
                Took::Nothing
            }
            State::NumericCharacterReference => match unit {
                0x58 | 0x78 => {
                    self.remember(unit);
                    self.switch(State::HexadecimalReferenceStart)
                }
                0x30..=0x39 => self.reconsume(State::DecimalReference),
                _ => {
                    self.flush_unmatched(source);
                    Took::Nothing
                }
            },
            State::HexadecimalReferenceStart => {
                if u8::try_from(unit).is_ok_and(|c| c.is_ascii_hexdigit()) {
                    return self.reconsume(State::HexadecimalReference);
                }
                self.flush_unmatched(source);
                Took::Nothing
            }
            _ => {
                let base = if self.state == State::DecimalReference {
                    10
                } else {
                    16
                };
                if let Some(digit) = char::from_u32(unit.into()).and_then(|c| c.to_digit(base)) {
                    self.code = self.code.saturating_mul(base).saturating_add(digit);
                    return Took::Unit;
                }
                self.end_numeric_reference(source);
                if unit == SEMICOLON {
                    Took::Unit
                } else {
                    Took::Nothing
                }
            }
        }
    }

    /// The end of the input, in whatever state: what the state emits for "EOF", then the end-of-file token.
    pub fn end(&mut self) {
        let none = NOTHING;
        // A character reference is flushed, and then its return state meets the end.
        match self.state {
            State::NamedCharacterReference => self.end_named_reference(none, None),
            State::HexadecimalReference | State::DecimalReference => {
                self.end_numeric_reference(none);
            }
            State::CharacterReference
            | State::NumericCharacterReference
            | State::HexadecimalReferenceStart => self.flush_unmatched(none),
            _ => {}
        }
        match self.state {
            State::TagOpen | State::TextLess | State::ScriptLess | State::ScriptEscapedLess => {
                self.emit_units(none, &[LESS]);
            }
            State::EndTagOpen | State::TextEndTagOpen => self.emit_units(none, &[LESS, SLASH]),
            State::TextEndTagName => self.emit_unmatched(none, 0),
            State::CDataSectionBracket => self.emit_units(none, &[BRACKET]),
            State::CDataSectionEnd => self.emit_units(none, &[BRACKET, BRACKET]),
            State::MarkupDeclarationOpen => {
                self.read_as_comment(none, 0);
                self.emit_comment(none);
            }
            State::InstructionOpen => {}
            State::BogusComment
            | State::CommentStart
            | State::CommentStartDash
            | State::Comment
            | State::CommentLess
            | State::CommentLessBang
            | State::CommentLessBangDash
            | State::CommentLessBangDashDash
            | State::CommentEndDash
            | State::CommentEnd
            | State::CommentEndBang => {
                self.emit_comment(none);
            }
            State::Doctype | State::BeforeDoctypeName => {
                self.begin_doctype();
                self.quirky_doctype(none);
            }
            State::DoctypeName => {
                self.end_doctype_name(none);
                self.quirky_doctype(none);
            }
            State::PublicDoubleQuoted | State::PublicSingleQuoted => {
                self.end_identifier(none, true);
                self.quirky_doctype(none);
            }
            State::SystemDoubleQuoted | State::SystemSingleQuoted => {
                self.end_identifier(none, false);
                self.quirky_doctype(none);
            }
            State::BogusDoctype => {
                self.emit_doctype(none);
            }
            State::AfterDoctypeName
            | State::AfterDoctypePublicKeyword
            | State::BeforeDoctypePublicIdentifier
            | State::AfterDoctypePublicIdentifier
            | State::BetweenDoctypeIdentifiers
            | State::AfterDoctypeSystemKeyword
            | State::BeforeDoctypeSystemIdentifier
            | State::AfterDoctypeSystemIdentifier => {
                self.quirky_doctype(none);
            }
            _ => {}
        }
        self.emit_token(none, Token::Eof);
    }
}
