//! What a group of a match holds, as part of the pattern that found it: a question about that text is one about the text that was matched, with the
//! group's own part of the pattern put aside for what the page compares it with. The domain proposes a text by it, and the page's own RegExp then says
//! what the group holds there.
//!
//! Residual: a part of a group, a number that is read of it, and one whose pattern has a back reference are sought where they lie in the text at hand.
//! The diff that has the string domain hold the groups of a match asks it of any text; until then a path behind such a question is one whose answer was
//! given.

use crate::fact::Fact;
use renderer_base::{Text, Work};
use renderer_js::pattern;
use renderer_js::store::Store;
use renderer_regexp::{Compiler, Flags, Match, Outcome, Program, Step};
use renderer_string_domain::{Place, Stage, Test};
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

/// So many units at the least or at the most are counted by a pattern, and more by none.
const COUNTED: u32 = 1 << 10;

/// A pattern as the page wrote it, or as the engine did for a question of its own.
#[derive(Clone, Debug)]
pub(crate) struct Pattern {
    pub number: u32,
    pub source: Text,
    flags: Text,
    /// The texts that it has, where it is a question for one of a table's names.
    pub names: Option<Rc<[Text]>>,
}

impl Pattern {
    pub fn of(store: &Store, number: u32) -> Pattern {
        let of = store.pattern(number);
        let [source, flags] = [of.source, of.flags].map(|name| store.text(name).clone());
        let names = pattern::names_of(store, number);
        let names = names.map(|all| all.iter().map(|name| store.text(*name).clone()).collect());
        Pattern {
            number,
            source,
            flags,
            names,
        }
    }

    fn flags(&self) -> Flags {
        Flags::read(&self.flags).expect("the flags of a pattern that was made")
    }
}

/// The number says it all.
impl PartialEq for Pattern {
    fn eq(&self, other: &Pattern) -> bool {
        self.number == other.number
    }
}

impl Eq for Pattern {}

impl Hash for Pattern {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.number.hash(state);
    }
}

/// A group of the match that a pattern has in a text, looked for from a unit on.
#[derive(Clone)]
pub(crate) struct Group {
    pattern: Pattern,
    program: Arc<Program>,
    /// 0 for the whole match.
    pub group: u32,
    pub at: u32,
}

impl Group {
    pub fn of(store: &Store, pattern: u32, group: u32, at: u32) -> Group {
        let of = store.pattern(pattern);
        let made = of.made().map(|made| &made.program);
        let Some(Ok(program)) = made else {
            unreachable!("a pattern that has a match has a program")
        };
        Group {
            pattern: Pattern::of(store, pattern),
            program: program.clone(),
            group,
            at,
        }
    }

    /// Where it lies in this text: its first unit, and how many it has. `None` where there is no match or it takes no part.
    pub fn place(&self, units: &[u16]) -> Option<(u32, u32)> {
        let at = self.at.min(units.len() as u32);
        let found = find(&self.program, &Text::from_units(units), at)?;
        let (from, to) = found.group(self.group)?;
        Some((from, to - from))
    }

    /// Whether both are groups of one match, if they are asked of the same text.
    pub fn is_beside(&self, other: &Group) -> bool {
        (&self.pattern, self.at) == (&other.pattern, other.at)
    }

    /// The source of the pattern where each of these groups of one match holds what stands beside it, or `None` where that does not say it.
    fn written(all: &[(&Group, String)]) -> Option<String> {
        let (first, _) = all.first()?;
        let source: Vec<u16> = first.pattern.source.units().collect();
        let is_sets = first.program.flags.has(Flags::UNICODE_SETS);
        let mut spans = Vec::new();
        for (of, holds) in all {
            spans.push((span(&source, of.group, is_sets)?, holds));
        }
        spans.sort_by_key(|((from, _), _)| *from);
        let (mut written, mut done) = (String::new(), 0);
        for ((from, to), holds) in spans {
            // One that lies in another, or the same.
            let before = source.get(done..from)?;
            written.push_str(&String::from_utf16(before).ok()?);
            written.push_str(holds);
            done = to;
        }
        written.push_str(&String::from_utf16(&source[done..]).ok()?);
        Some(written)
    }

    /// What a text has where each of these groups of one match holds what stands beside it. `chain`: the groups that this match was looked for in, each
    /// in the one before, and the first of them in that text.
    pub fn test(chain: &[Rc<Group>], all: &[(&Group, String)]) -> Option<Test> {
        let mut source = Group::written(all)?;
        let mut last = &all.first()?.0.pattern;
        for of in chain.iter().rev() {
            source = Group::written(&[(of, inside(&source, last, of)?)])?;
            last = &of.pattern;
        }
        let of = chain.first().map(|of| &**of);
        let mut groups = of.into_iter().chain(all.iter().map(|(of, _)| *of));
        let first = groups.next()?;
        let taken = first.program.optional.contains(&first.group);
        let taken = taken.then_some(first.group);
        let program = program(&source, &first.pattern.flags, taken)?;
        Some(Test::Pattern(Arc::new(program)))
    }

    /// What the pattern takes for a unit of it: that of a run of one set, as `[^&#]*`, and any where it is more than that. With it what says that no
    /// more of these follows, where nothing in the pattern does: such a run has all that there are.
    fn unit(&self) -> (String, String) {
        let source: Vec<u16> = self.pattern.source.units().collect();
        let is_sets = self.program.flags.has(Flags::UNICODE_SETS);
        let span = span(&source, self.group, is_sets);
        let is_last = span.is_some_and(|(_, to)| to == source.len());
        let own = span.and_then(|(from, to)| String::from_utf16(&source[from..to]).ok());
        let is_lazy = own.as_deref().is_some_and(|own| own.ends_with('?'));
        let run = own.as_deref().and_then(|own| {
            let own = own.strip_suffix('?').unwrap_or(own);
            let one = own.strip_suffix(['*', '+'])?;
            let is_set = one.len() > 2
                && one.starts_with('[')
                && one.find(']') == Some(one.len() - 1)
                && !one.contains("\\]");
            let is_kind = matches!(one, "." | "\\w" | "\\W" | "\\d" | "\\D" | "\\s" | "\\S");
            (is_set || is_kind).then(|| one.to_owned())
        });
        let ends = match &run {
            Some(run) if is_last && !is_lazy => format!("(?!{run})"),
            _ => String::new(),
        };
        (run.unwrap_or_else(|| "[^]".to_owned()), ends)
    }

    /// What it holds where the answer is yes, with these stages between it and the question; `None` where that is not said.
    pub fn holds(&self, fact: &Fact, stages: &[Stage]) -> Option<Content> {
        if let (Test::Pattern(_), Some(pattern)) = (&fact.test, &fact.pattern) {
            let source = pattern.source.to_string();
            let texts = inside(&source, pattern, self).filter(|_| stages.is_empty())?;
            return Some(Content::Texts(texts, 0, false));
        }
        let mut test = fact.test.clone();
        let mut spells = None;
        // From the question inwards.
        for stage in stages.iter().rev() {
            match stage {
                Stage::Around(before, after) if spells.is_none() => {
                    test = without(&test, before, after)?;
                }
                // A second one finds the escapes that the first made of nothing but `%25`.
                Stage::Decode { plus } => {
                    spells = Some(spells.map_or((1, *plus), |(times, _)| (times + 1, *plus)));
                }
                // What is in the case stays as it is.
                Stage::Case { .. } => {}
                _ => return None,
            }
        }
        let is_spelled = spells.is_some();
        let (least, most) = match &test {
            Test::Length { least, most } => (*least, *most),
            Test::Equal(text) if text.is_empty() => (0, 0),
            _ => {
                let writes = Writes {
                    is_program: fact.number.is_none(),
                    ..self.writes(spells)
                };
                let texts = writes.test(&test)?;
                return Some(Content::Texts(texts, 1, is_spelled));
            }
        };
        let is_counted = least <= COUNTED.min(most) && (most == u32::MAX || most <= COUNTED);
        is_counted.then_some(Content::Units(least, most, is_spelled))
    }

    fn writes(&self, spells: Option<(u32, bool)>) -> Writes {
        Writes {
            spells,
            folds: self.program.flags.has(Flags::IGNORE_CASE),
            unit: self.unit().0,
            is_program: false,
        }
    }

    /// That as a part of the pattern.
    pub fn part(&self, content: &Content) -> String {
        let part = match content {
            Content::Texts(texts, ..) => texts.clone(),
            Content::Units(least, most, is_spelled) => {
                let spells = is_spelled.then_some((1, false));
                self.writes(spells).units(*least, *most)
            }
        };
        part + &self.unit().1
    }
}

/// What a group holds, and whether escapes spell it, each of which stands whole.
#[derive(Clone)]
pub(crate) enum Content {
    /// So many units.
    Units(u32, u32, bool),
    /// The texts of this pattern, which have so many at the least.
    Texts(String, u32, bool),
}

impl Content {
    /// Both of the same group, where one says it.
    pub fn with(&self, other: &Content) -> Option<Content> {
        match (self, other) {
            (Content::Units(a, b, one), Content::Units(c, d, two)) => {
                let (least, most) = (*a.max(c), *b.min(d));
                (least <= most).then_some(Content::Units(least, most, *one || *two))
            }
            (texts @ Content::Texts(_, has, one), Content::Units(least, u32::MAX, two))
            | (Content::Units(least, u32::MAX, two), texts @ Content::Texts(_, has, one)) => {
                (least <= has && (*one || !two)).then(|| texts.clone())
            }
            _ => None,
        }
    }
}

/// The program is that of the pattern.
impl PartialEq for Group {
    fn eq(&self, other: &Group) -> bool {
        self.is_beside(other) && self.group == other.group
    }
}

impl Eq for Group {}

impl Hash for Group {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (&self.pattern, self.group, self.at).hash(state);
    }
}

impl std::fmt::Debug for Group {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (group, source) = (self.group, &self.pattern.source);
        write!(f, "Group({group} of /{source}/ from {})", self.at)
    }
}

pub(crate) fn program(source: &str, flags: &Text, taken: Option<u32>) -> Option<Program> {
    let mut compiler = Compiler::taking(Text::from(source), flags.clone(), taken);
    loop {
        match compiler.step(&mut Work::new(u32::MAX)) {
            Step::More => {}
            Step::Done(program) => break Some(program),
            Step::Wrong(_) => break None,
        }
    }
}

pub(crate) fn find(program: &Program, text: &Text, at: u32) -> Option<Match> {
    let mut found = Match::new(at);
    loop {
        match found.step(program, text, &mut Work::new(u32::MAX)) {
            Outcome::More => {}
            Outcome::Found => break Some(found),
            Outcome::None => break None,
        }
    }
}

/// The texts that this pattern finds a match in, written so, as what a group of another pattern holds: from the start on where it says so, and to the
/// end.
fn inside(source: &str, pattern: &Pattern, group: &Group) -> Option<String> {
    let (unit, _) = group.unit();
    // The number of a group is another one there.
    let mut escapes = source.split('\\').skip(1);
    if escapes.any(|of| of.starts_with(|c: char| c.is_ascii_digit() && c != '0')) {
        return None;
    }
    let (before, source) = match source.strip_prefix('^') {
        Some(source) => (String::new(), source),
        None => (format!("{unit}*"), source),
    };
    let ends = source.strip_suffix('$').filter(|of| !of.ends_with('\\'));
    let after = ends.map_or(format!("{unit}*"), |_| String::new());
    let source = ends.unwrap_or(source);
    let flags = [
        (Flags::IGNORE_CASE, 'i'),
        (Flags::MULTILINE, 'm'),
        (Flags::DOT_ALL, 's'),
    ];
    let (own, others) = (pattern.flags(), group.pattern.flags());
    let of = |has: Flags, not: Flags| -> String {
        let more = |flag: &Flags| has.has(*flag) && !not.has(*flag);
        let more = flags.iter().filter(|(flag, _)| more(flag));
        more.map(|(_, letter)| *letter).collect()
    };
    let (more, less) = (of(own, others), of(others, own));
    let less = if less.is_empty() {
        less
    } else {
        format!("-{less}")
    };
    Some(format!("{before}(?{more}{less}:{source}){after}"))
}

/// The same question about what stands between the two; `None` where it is not one about that alone.
fn without(test: &Test, before: &Text, after: &Text) -> Option<Test> {
    let (skip, none) = (before.len() as u32, after.is_empty());
    Some(match test {
        Test::Equal(text) => {
            let units: Vec<u16> = text.units().collect();
            let [before, after] = [before, after].map(|of| of.units().collect::<Vec<u16>>());
            let inside = units.strip_prefix(&before[..])?.strip_suffix(&after[..])?;
            Test::Equal(Text::from_units(inside))
        }
        Test::Holds { text, place } => {
            let place = match *place {
                Place::At(at) => Place::At(at.checked_sub(skip)?),
                Place::End if none => Place::End,
                Place::First { from, least, most } => Place::First {
                    from: from.saturating_sub(skip),
                    least: least.saturating_sub(skip),
                    most: match most {
                        u32::MAX => most,
                        most => most.checked_sub(skip)?,
                    },
                },
                _ => return None,
            };
            Test::Holds {
                text: text.clone(),
                place,
            }
        }
        Test::Length { least, most } => {
            let around = skip + after.len() as u32;
            Test::Length {
                least: least.saturating_sub(around),
                most: match *most {
                    u32::MAX => u32::MAX,
                    most => most.checked_sub(around)?,
                },
            }
        }
        Test::Unit { index, ranges } if none => Test::Unit {
            index: index.checked_sub(skip)?,
            ranges: ranges.clone(),
        },
        _ => return None,
    })
}

/// How a text is written in a pattern.
struct Writes {
    /// Whether it is spelled there with escapes, then how many times it is decoded, and whether a `+` is a space at first.
    spells: Option<(u32, bool)>,
    /// Whether the pattern takes a letter for the same in the other case.
    folds: bool,
    /// What the pattern takes for a unit.
    unit: String,
    /// Whether it is an attack's, which has all its signs by their escapes.
    is_program: bool,
}

impl Writes {
    fn test(&self, test: &Test) -> Option<String> {
        let any = self.units(0, u32::MAX);
        Some(match test {
            Test::Equal(text) => self.text(text)?,
            Test::Holds { text, place } => {
                let most = match *place {
                    Place::At(at) => at,
                    Place::First {
                        from, least, most, ..
                    } => from.max(least).max(if most == u32::MAX { 0 } else { most }),
                    _ => 0,
                };
                let text = self.text(text).filter(|_| most <= COUNTED)?;
                match *place {
                    Place::At(at) => format!("{}{text}{any}", self.units(at, at)),
                    Place::End => format!("{any}{text}"),
                    Place::First { from, least, most } if from.max(least) <= most => {
                        format!("{}{text}{any}", self.units(from.max(least), most))
                    }
                    _ => return None,
                }
            }
            // The least of each kind: what a page asks of its members then puts them there.
            Test::Json => {
                let least = ["0", "{}", "[]", "\"\""].map(Text::from);
                let least: Option<Vec<String>> = least.iter().map(|of| self.text(of)).collect();
                format!("(?:{})", least?.join("|"))
            }
            Test::Unit { index, ranges } if self.spells.is_none() => {
                let of = |(from, to): &(u16, u16)| format!("\\u{from:04x}-\\u{to:04x}");
                let ranges: String = ranges.iter().map(of).collect();
                format!("{}[{ranges}]{any}", self.units(*index, *index))
            }
            _ => return None,
        })
    }

    /// So many units, whichever they are.
    fn units(&self, least: u32, most: u32) -> String {
        // An escape stands whole, and neither another `%` nor one that is spelled.
        const ESCAPE: &str = "%(?:[013-7][0-9a-fA-F]|2[0-46-9a-fA-F])";
        let one = match (self.spells, self.unit.strip_prefix("[^")) {
            (None, _) => self.unit.clone(),
            (Some(_), Some(set)) => format!("(?:[^%{set}|{ESCAPE})"),
            (Some(_), None) => format!("(?:(?!%){}|{ESCAPE})", self.unit),
        };
        match (least, most) {
            (0, 0) => String::new(),
            (0, u32::MAX) => format!("{one}*"),
            (least, u32::MAX) => format!("{one}{{{least},}}"),
            (least, most) => format!("{one}{{{least},{most}}}"),
        }
    }

    /// Whether the character by itself may stand in the group.
    fn takes(&self, c: char) -> bool {
        let flags = Text::from(if self.folds { "i" } else { "" });
        let program = program(&format!("^{}$", self.unit), &flags, None);
        let text = Text::from(&c.to_string()[..]);
        program.is_none_or(|program| find(&program, &text, 0).is_some())
    }

    fn text(&self, text: &Text) -> Option<String> {
        let written = match self.spells {
            None => pattern::literal(text),
            Some((times, plus)) => {
                let characters: Result<Vec<char>, _> = char::decode_utf16(text.units()).collect();
                let spelled = |c: char| {
                    let own = pattern::literal(&Text::from(&c.to_string()[..]));
                    let mut bytes = [0; 4];
                    let bytes = c.encode_utf8(&mut bytes).bytes();
                    let escapes: String = bytes.map(|byte| format!("%{byte:02X}")).collect();
                    match c {
                        '%' => format!("%{}", "25".repeat(times as usize)),
                        ' ' if plus => format!("(?:\\+|{escapes})"),
                        '+' if plus => escapes,
                        // What would end the group where it stands as itself goes by its escapes.
                        c if !self.takes(c) => escapes,
                        c if c.is_ascii_alphanumeric() => own,
                        _ if self.is_program => escapes,
                        _ => format!("(?:{own}|{escapes})"),
                    }
                };
                characters.ok()?.into_iter().map(spelled).collect()
            }
        };
        Some(match self.folds {
            true => format!("(?-i:{written})"),
            false => written,
        })
    }
}

/// Where what a capturing group is made of stands in the source of a pattern that has it: ECMAScript §22.2.1 Patterns. 0 is the whole of it, but for
/// what ties it to the start of the text.
fn span(source: &[u16], group: u32, is_sets: bool) -> Option<(usize, usize)> {
    let is = |at: usize, unit: char| source.get(at) == Some(&(unit as u16));
    if group == 0 {
        // In `^a|b` the one ties no more than its own part.
        let is_tied = is(0, '^') && !source.contains(&u16::from(b'|'));
        return Some((usize::from(is_tied), source.len()));
    }
    let (mut count, mut classes, mut at) = (0, 0u32, 0);
    // What is open, by whether it is the one.
    let mut open: Vec<bool> = Vec::new();
    let mut from = 0;
    while at < source.len() {
        let unit = char::from_u32(source[at].into()).unwrap_or('\0');
        match unit {
            '\\' => at += 1,
            // A class stands in another only by the flag `v`.
            '[' if classes == 0 || is_sets => classes += 1,
            ']' if classes > 0 => classes -= 1,
            '(' if classes == 0 => {
                let is_named = is(at + 1, '?') && is(at + 2, '<');
                let is_named = is_named && !is(at + 3, '=') && !is(at + 3, '!');
                let captures = is_named || !is(at + 1, '?');
                count += u32::from(captures);
                let is_it = captures && count == group;
                if is_it {
                    let named = source[at..]
                        .iter()
                        .position(|unit| *unit == u16::from(b'>'));
                    from = at + 1 + if is_named { named? } else { 0 };
                }
                open.push(is_it);
            }
            ')' if classes == 0 && open.pop()? => return Some((from, at)),
            _ => {}
        }
        at += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::span;

    #[test]
    fn a_group_is_found_in_its_pattern() {
        let of = |source: &str, group, is_sets| {
            let units: Vec<u16> = source.encode_utf16().collect();
            let found = span(&units, group, is_sets);
            found.map(|(from, to)| source[from..to].to_owned())
        };
        for (source, group, holds) in [
            (r"^(\w+)=(.*)$", 1, Some(r"\w+")),
            (r"^(\w+)=(.*)$", 2, Some(".*")),
            (r"^(\w+)=(.*)$", 3, None),
            (r"[?&]a(=([^&#]*)|&|#|$)", 2, Some("[^&#]*")),
            (r"\((?:a|(b))[(](?<c>(d)e)(?!f)(?<=g)(h)", 1, Some("b")),
            (r"\((?:a|(b))[(](?<c>(d)e)(?!f)(?<=g)(h)", 2, Some("(d)e")),
            (r"\((?:a|(b))[(](?<c>(d)e)(?!f)(?<=g)(h)", 4, Some("h")),
            (r"[[(](a)", 1, Some("a")),
            (r"^[^&#]+", 0, Some("[^&#]+")),
            (r"^a|b", 0, Some("^a|b")),
        ] {
            assert_eq!(of(source, group, false).as_deref(), holds, "{source}");
        }
        assert_eq!(of(r"[[(]](a)", 1, true).as_deref(), Some("a"));
    }
}
