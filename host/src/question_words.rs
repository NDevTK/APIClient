//! What the paths to a record were asked, in words, for its detail (record_detail.rs): the questions that decide in the order that they were
//! asked, each with the text that the path had there, and the others where the person asks for them; and behind them the longer texts that they name, once each.

use std::sync::Arc;

use apiclient_view::asked::{At, From, Question, Trail, What, Words};

use crate::plain_words;
use crate::record_detail::{Act, Lines, Tone};
use crate::record_row::counted;

/// So many questions of each kind are shown at most, the last ones: a renderer chooses how many it states.
const SHOWN: usize = 100;
/// So many characters of a text are shown in a question, and of a longer one behind them.
const IN_LINE: usize = 160;
const BEHIND: usize = 4096;

fn cut(text: &str, most: usize) -> &str {
    let end = text.char_indices().nth(most).map(|(at, _)| at);
    &text[..end.unwrap_or(text.len())]
}

fn quoted(of: &Words) -> String {
    let shown = cut(&of.begin, IN_LINE);
    let is_whole = shown.encode_utf16().count() >= of.length as usize;
    let more = if is_whole { "" } else { "\u{2026}" };
    format!("\u{201C}{shown}{more}\u{201D}")
}

fn read_from(all: &[From], origin: &str) -> String {
    let each = all
        .iter()
        .map(|of| plain_words::read(&of.source, &of.path, of.how, origin));
    let mut said: Vec<String> = Vec::new();
    for of in each {
        if !said.contains(&of) {
            said.push(of);
        }
    }
    match said.is_empty() {
        true => "a text of the page".to_owned(),
        false => said.join(", and "),
    }
}

fn units(count: u32) -> String {
    format!("{count} character{}", if count == 1 { "" } else { "s" })
}

/// What was asked, as the answer has it.
fn answered(what: &What, yes: bool) -> String {
    let is = if yes { "is" } else { "is not" };
    let does = |does: &str, verb: &str| match yes {
        true => does.to_owned(),
        false => format!("does not {verb}"),
    };
    match what {
        What::Equals(text) if text.length == 0 => format!("{is} empty"),
        What::Equals(text) => format!("{is} {}", quoted(text)),
        What::Has(text, At::Somewhere) => {
            format!("{} {}", does("contains", "contain"), quoted(text))
        }
        What::Has(text, At::Start) => format!("{} with {}", does("begins", "begin"), quoted(text)),
        What::Has(text, At::End) => format!("{} with {}", does("ends", "end"), quoted(text)),
        What::Length(1, u32::MAX) if yes => "is not empty".to_owned(),
        What::Length(1, u32::MAX) => "is empty".to_owned(),
        What::Length(least, u32::MAX) => format!("{is} of {} or more", units(*least)),
        What::Length(0, most) => format!("{is} of {} or less", units(*most)),
        What::Length(least, most) if least == most => format!("{is} of {}", units(*least)),
        What::Length(least, most) => format!("{is} of {least} to {}", units(*most)),
        What::Number([(least, _), (most, _)]) if least.is_infinite() && most.is_infinite() => {
            format!("{is} a number")
        }
        What::Number([(least, _), (most, _)]) if least == most => {
            format!("{is} the number {least}")
        }
        What::Number([least, most]) => {
            let least = least.0.is_finite().then(|| match least.1 {
                true => format!("at least {}", least.0),
                false => format!("more than {}", least.0),
            });
            let most = most.0.is_finite().then(|| match most.1 {
                true => format!("at most {}", most.0),
                false => format!("less than {}", most.0),
            });
            let both: Vec<String> = least.into_iter().chain(most).collect();
            format!("{is} a number that is {}", both.join(" and "))
        }
        What::Matches(pattern, flags) => {
            let shown = cut(&pattern.begin, IN_LINE);
            let is_whole = shown.encode_utf16().count() >= pattern.length as usize;
            let more = if is_whole { "" } else { "\u{2026}" };
            format!("{} /{shown}{more}/{flags}", does("matches", "match"))
        }
        What::Json => format!("{is} JSON"),
        What::Other(said) if yes => cut(said, IN_LINE).to_owned(),
        What::Other(said) => format!("{}: no", cut(said, IN_LINE)),
    }
}

/// A question with its answer.
pub fn said(of: &Question, origin: &str) -> String {
    let mut said = format!(
        "{} {}",
        read_from(&of.of, origin),
        answered(&of.what, of.yes)
    );
    let example = of.example.as_ref();
    let is_it =
        matches!(&of.what, What::Equals(text) if of.yes && !of.is_given && Some(text) == example);
    if let Some(example) = example.filter(|_| !is_it) {
        said.push_str(&format!("; here it is {}", quoted(example)));
    }
    if of.is_given {
        said.push_str("; the solver chose this answer");
    }
    said
}

fn named(of: &Question) -> impl Iterator<Item = &Words> {
    let what = match &of.what {
        What::Equals(text) | What::Has(text, _) | What::Matches(text, _) => Some(text),
        What::Length(..) | What::Number(_) | What::Json | What::Other(_) => None,
    };
    of.example.iter().chain(what)
}

/// What the page checks of a part on the way: the source, the way to it there, and what it has to be.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Check {
    pub path: Vec<String>,
    pub source: String,
    pub said: String,
}

/// The checks of these sources, by the way to the part.
pub fn checks(asked: &Trail, is_of: impl Fn(&str) -> bool) -> Vec<Check> {
    let mut all: Vec<Check> = Vec::new();
    for of in asked.questions() {
        let [from] = &of.of[..] else { continue };
        if !is_of(&from.source) || of.is_given {
            continue;
        }
        let check = Check {
            path: from.path.clone(),
            source: from.source.clone(),
            said: answered(&of.what, of.yes),
        };
        if !all.contains(&check) {
            all.push(check);
        }
    }
    all.sort_by(|a, b| a.path.cmp(&b.path));
    all
}

/// How a path to a record is told: its questions, those of them that decide whether it comes to that record or what that says, and whether the
/// person has the others opened.
pub struct Told<'a> {
    pub asked: &'a Trail,
    pub decides: &'a dyn Fn(&Question) -> bool,
    pub is_opened: bool,
}

pub fn lines(l: &mut Lines, of: &Told<'_>, origin: &str) {
    let Told {
        asked,
        decides,
        is_opened,
    } = *of;
    if asked.count() == 0 {
        return;
    }
    let (own, rest): (Vec<_>, Vec<_>) = asked.questions().partition(|of| decides(of));
    l.heading("What the page asks first");
    let mut last: Vec<&Question> = Vec::new();
    let tells = |l: &mut Lines, all: &[&'_ Question]| {
        let before = all.len().saturating_sub(SHOWN);
        if before > 0 {
            l.field("", &format!("{before} more before these"));
        }
        for (at, of) in all[..all.len() - before].iter().rev().enumerate() {
            let number = (before + at + 1).to_string();
            l.acting(&number, &said(of, origin), Tone::Plain, None);
        }
        all.len() - before
    };
    let shown = tells(l, &own);
    last.extend(&own[..shown]);
    if own.is_empty() {
        l.field("", "nothing that was seen to turn this request on or off");
    }
    if !rest.is_empty() {
        let count = counted(rest.len() as u64, "other question");
        l.link("", &format!("{count} on the way"), Act::Questions);
        if is_opened {
            let shown = tells(l, &rest);
            last.extend(&rest[..shown]);
        }
    }
    let mut behind: Vec<(&Arc<str>, String)> = Vec::new();
    for of in &last {
        for text in named(of).filter_map(|text| text.behind.as_ref()) {
            if !behind.iter().any(|(own, _)| Arc::ptr_eq(own, text)) {
                let is_read = of.example.as_ref().and_then(|own| own.behind.as_ref());
                let is_read = is_read.is_some_and(|own| Arc::ptr_eq(own, text));
                let whose: Vec<From> = of
                    .of
                    .iter()
                    .map(|of| From {
                        path: Vec::new(),
                        ..of.clone()
                    })
                    .collect();
                let whose = if is_read { &whose[..] } else { &[] };
                behind.push((text, read_from(whose, origin)));
            }
        }
    }
    if !behind.is_empty() {
        l.heading("The texts that it asks about");
    }
    for (text, whose) in behind {
        let shown = cut(text, BEHIND);
        let more = match text.len() - shown.len() {
            0 => String::new(),
            more => format!("\u{2026} and {more} bytes more"),
        };
        l.acting(&whose, &format!("{shown}{more}"), Tone::Plain, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_view::unknown::How;

    fn short(text: &str) -> Words {
        Words {
            begin: text.to_owned(),
            length: text.encode_utf16().count() as u32,
            behind: None,
        }
    }

    fn of(path: &[&str], example: Words, what: What, [yes, is_given]: [bool; 2]) -> Question {
        Question {
            of: vec![From {
                source: "reply 1 to GET https://a.test/me".to_owned(),
                path: path.iter().map(|name| (*name).to_owned()).collect(),
                how: How::Same,
            }],
            example: Some(example),
            what,
            yes,
            is_given,
        }
    }

    fn shown(asked: &Trail) -> Vec<(String, String)> {
        let mut l = Lines::default();
        let of = Told {
            asked,
            decides: &|_| true,
            is_opened: false,
        };
        lines(&mut l, &of, "https://a.test");
        let of = l.0.into_iter();
        of.map(|line| (line.label, line.value)).collect()
    }

    #[test]
    fn questions_in_words() {
        let whole: Arc<str> = "{\"role\":\"user\",\"text\":\"long\"}".into();
        let part = Words {
            begin: "lo".to_owned(),
            length: 4,
            behind: Some(whole.clone()),
        };
        let all = [
            of(
                &["role"],
                short("user"),
                What::Equals(short("admin")),
                [true, true],
            ),
            of(
                &["role"],
                short("user"),
                What::Equals(short("user")),
                [true, false],
            ),
            of(
                &["text"],
                part.clone(),
                What::Has(short("x"), At::Start),
                [false, false],
            ),
            of(
                &["text"],
                part,
                What::Matches(short("^a"), "i".to_owned()),
                [true, true],
            ),
            of(
                &["n"],
                short("7"),
                What::Number([(1.0, true), (f64::INFINITY, false)]),
                [true, false],
            ),
        ];
        let asked = all
            .into_iter()
            .fold(Trail::default(), |of, next| of.with(next));
        let said = [
            ("What the page asks first", ""),
            (
                "1",
                "the reply of /me, field role is \u{201C}admin\u{201D}; here it is \u{201C}user\u{201D}; the solver chose this answer",
            ),
            ("2", "the reply of /me, field role is \u{201C}user\u{201D}"),
            (
                "3",
                "the reply of /me, field text does not begin with \u{201C}x\u{201D}; here it is \u{201C}lo\u{2026}\u{201D}",
            ),
            (
                "4",
                "the reply of /me, field text matches /^a/i; here it is \u{201C}lo\u{2026}\u{201D}; the solver chose this answer",
            ),
            (
                "5",
                "the reply of /me, field n is a number that is at least 1; here it is \u{201C}7\u{201D}",
            ),
            ("The texts that it asks about", ""),
            ("the reply of /me", &whole),
        ];
        let said = said.map(|(label, value)| (label.to_owned(), value.to_owned()));
        assert_eq!(shown(&asked), said);
    }

    /// Of very many the last ones are shown, and it says how many there are before them.
    #[test]
    fn a_long_trail_is_cut() {
        let one = || of(&[], short("a"), What::Json, [false, false]);
        let asked = (0..SHOWN + 5).fold(Trail::default(), |of, _| of.with(one()));
        let shown = shown(&asked);
        assert_eq!(shown.len(), SHOWN + 2);
        assert_eq!(shown[1].1, "5 more before these");
        assert_eq!(shown[2].0, "6");
    }
}
