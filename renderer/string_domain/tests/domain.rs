//! What the domain proposes, beside the operations themselves: every text it finds is asked every question for real, and no
//! shorter one may have the answers.

use renderer_base::{Text, Work, decode};
use renderer_regexp::{Compiler, Match, Outcome, Program, Step};
use renderer_string_domain::{
    Alphabet, Answer, Capture, Cut, Interval, Place, Question, Search, Split, Stage, Test,
    is_counted,
};
use std::sync::Arc;

fn pattern(pattern: &str, flags: &str) -> Arc<Program> {
    match Compiler::new(pattern.into(), flags.into()).step(&mut Work::new(1 << 30)) {
        Step::Done(program) => program.into(),
        step => panic!("/{pattern}/{flags}: {step:?}"),
    }
}

fn matches(source: &str, flags: &str) -> Test {
    Test::Pattern(pattern(source, flags))
}

fn holds(text: &str, place: Place) -> Test {
    Test::Holds {
        text: text.into(),
        place,
    }
}

/// The search's answer, or `More` where it is not known after `most` work.
fn search(alphabet: Alphabet, tests: &[(Test, bool)], most: u32) -> Answer {
    Search::new(alphabet, tests.iter().cloned()).step(&mut Work::new(most))
}

fn found(tests: &[(Test, bool)]) -> String {
    match search(Alphabet::any(), tests, 1 << 24) {
        Answer::Text(text) => text.to_string(),
        answer => panic!("{answer:?} to {tests:?}"),
    }
}

/// The answer the operation itself gives.
fn real(test: &Test, text: &[u16]) -> bool {
    let first = |sought: &[u16], from: usize| {
        (from.min(text.len())..=text.len().saturating_sub(sought.len()))
            .find(|&at| text[at..].starts_with(sought))
    };
    match test {
        Test::Equal(other) => other.units().eq(text.iter().copied()),
        Test::Length { least, most } => (least..=most).contains(&&(text.len() as u32)),
        Test::Unit { index, ranges } => {
            let unit = text.get(*index as usize);
            unit.is_some_and(|unit| {
                ranges
                    .iter()
                    .any(|range| (range.0..=range.1).contains(unit))
            })
        }
        Test::Holds {
            text: sought,
            place,
        } => {
            let sought: Vec<u16> = sought.units().collect();
            let within = |at: Option<usize>, least: u32, most: u32| {
                at.is_some_and(|at| (least..=most).contains(&(at as u32)))
            };
            match *place {
                Place::At(at) => text
                    .get((at as usize).min(text.len())..)
                    .is_some_and(|rest| rest.starts_with(&sought)),
                Place::End => text.ends_with(&sought),
                Place::First { from, least, most } => {
                    within(first(&sought, from as usize), least, most)
                }
                Place::Last { until, least, most } => {
                    let last = text
                        .len()
                        .checked_sub(sought.len())
                        .map(|last| last.min(until as usize));
                    let at = last.and_then(|last| {
                        (0..=last).rev().find(|&at| text[at..].starts_with(&sought))
                    });
                    within(at, least, most)
                }
            }
        }
        Test::Number { .. } | Test::Json => unreachable!("these have tests of their own"),
        Test::Pattern(program) => {
            let mut search = Match::new(0);
            search.step(program, &Text::from_units(text), &mut Work::new(1 << 30)) == Outcome::Found
        }
    }
}

#[test]
fn a_routers_gates() {
    let first = |least, most| Place::First {
        from: 0,
        least,
        most,
    };
    assert_eq!(
        found(&[(matches("^#\\/user\\/[0-9]+$", ""), true)]),
        "#/user/0"
    );
    assert_eq!(
        found(&[
            (matches("^#(inbox|settings)$", ""), true),
            (holds("s", first(0, u32::MAX)), true)
        ]),
        "#settings"
    );
    assert_eq!(
        found(&[(matches("^\\?id=[a-f0-9]{8}$", ""), true)]),
        "?id=aaaaaaaa"
    );
    assert_eq!(
        found(&[(matches("admin", "i"), true), (matches("admin", ""), false)]).to_lowercase(),
        "admin"
    );
    assert_eq!(
        found(&[
            (holds("?q=", Place::At(0)), true),
            (
                Test::Length {
                    least: 5,
                    most: u32::MAX
                },
                true
            )
        ]),
        "?q=aa"
    );
    assert_eq!(
        found(&[
            (holds("=", first(1, u32::MAX)), true),
            (holds("&", Place::End), true)
        ]),
        "a=&"
    );
    assert_eq!(
        found(&[
            (Test::Equal("a".into()), false),
            (Test::Length { least: 1, most: 1 }, true)
        ]),
        "b"
    );
    assert_eq!(
        found(&[
            (matches("^(?!__proto__$)[\\w.]+$", ""), true),
            (holds("__", Place::At(0)), true)
        ]),
        "__"
    );
    assert_eq!(found(&[(matches("(?<=\\bid=)\\d", ""), true)]), "id=0");
    assert_eq!(
        found(&[
            (matches("^\\p{Lu}", "u"), true),
            (matches("^[A-Z]", ""), false)
        ])
        .chars()
        .count(),
        1
    );
}

#[test]
fn no_text_is_a_proof() {
    let none = |tests: &[(Test, bool)]| {
        assert_eq!(
            search(Alphabet::any(), tests, 1 << 24),
            Answer::None,
            "{tests:?}"
        )
    };
    none(&[(matches("^a+$", ""), true), (matches("b", ""), true)]);
    none(&[
        (matches("^[a-z]{3}$", ""), true),
        (
            Test::Length {
                least: 4,
                most: u32::MAX,
            },
            true,
        ),
    ]);
    none(&[
        (holds("abc", Place::At(0)), true),
        (
            holds(
                "b",
                Place::First {
                    from: 0,
                    least: 0,
                    most: u32::MAX,
                },
            ),
            false,
        ),
    ]);
    none(&[(matches("^[^]*$", ""), false)]);
    none(&[(matches("(?=a)b", ""), true)]);
    none(&[
        (Test::Equal("a".into()), true),
        (Test::Equal("a".into()), false),
    ]);
    // What the source cannot carry is no text of it.
    let printable = Alphabet::of([(0x20, 0x7E)]);
    assert_eq!(
        search(printable.clone(), &[(matches("\\n", ""), true)], 1 << 20),
        Answer::None
    );
    assert_eq!(
        search(printable, &[(matches("\\n", ""), false)], 1 << 20),
        Answer::Text("".into())
    );
}

#[test]
fn a_rest_changes_neither_the_answer_nor_the_charge() {
    let tests = [
        (
            matches("^(?!--)[-\\w]+@\\w+(?<!b)\\.(?:com|org)$", ""),
            true,
        ),
        (holds("o", Place::At(1)), true),
    ];
    let run = |quantum| {
        let (mut search, mut charged) = (Search::new(Alphabet::any(), tests.iter().cloned()), 0);
        loop {
            let mut work = Work::new(quantum);
            let answer = search.step(&mut work);
            charged += work.charged();
            if answer != Answer::More {
                return (answer, charged);
            }
        }
    };
    let whole = run(1 << 30);
    assert_eq!(whole.0, Answer::Text("ao@a.com".into()));
    assert_eq!(whole, run(1));
}

fn number(low: f64, high: f64, ends: bool) -> Test {
    Test::Number {
        interval: Interval {
            low,
            high,
            low_in: ends,
            high_in: ends,
        },
        nan: false,
    }
}

/// What a text converts to, in the forms the domain writes. Rust reads such decimals as ECMAScript does.
fn to_number(text: &str) -> f64 {
    if text.is_empty() {
        0.0
    } else {
        text.parse().unwrap_or(f64::NAN)
    }
}

#[test]
fn a_number_is_written_as_a_person_would() {
    let most = f64::INFINITY;
    let one = |test, yes| {
        found(&[
            (test, yes),
            (
                Test::Length {
                    least: 1,
                    most: u32::MAX,
                },
                true,
            ),
        ])
    };
    assert_eq!(one(number(18.0, most, true), true), "18");
    assert_eq!(one(number(0.0, 1.0, false), true), "0.1");
    assert_eq!(one(number(-most, 0.0, false), true), "-1");
    assert_eq!(
        one(
            Test::Number {
                interval: Interval {
                    low: 3.0,
                    high: 3.0,
                    low_in: true,
                    high_in: true
                },
                nan: false
            },
            true
        ),
        "3"
    );
    assert_eq!(
        one(
            Test::Number {
                interval: Interval {
                    low: 0.0,
                    high: 0.0,
                    low_in: false,
                    high_in: false
                },
                nan: true
            },
            true
        ),
        "a"
    );
    assert_eq!(found(&[(number(99.5, 100.0, false), true)]), "99.6");
    // `+x > 5` with `x.length === 4`, and one no such decimal serves: that is no proof.
    assert_eq!(
        found(&[
            (number(5.0, most, false), true),
            (Test::Length { least: 4, most: 4 }, true)
        ]),
        "1000"
    );
    let none = [(number(1e300, most, false), true)];
    assert_eq!(search(Alphabet::any(), &none, 1 << 24), Answer::Unproven);
}

#[test]
fn a_number_lies_where_its_double_does() {
    let mut random = Random(5);
    let decimal = |random: &mut Random| {
        let whole = random.below(1200) as f64 / [1.0, 10.0, 1000.0][random.below(3)];
        if random.below(2) == 0 { whole } else { -whole }
    };
    for _ in 0..3000 {
        let (a, b) = (decimal(&mut random), decimal(&mut random));
        let interval = Interval {
            low: a.min(b),
            high: a.max(b),
            low_in: random.below(2) == 0,
            high_in: random.below(2) == 0,
        };
        let (nan, yes, least) = (
            random.below(4) == 0,
            random.below(3) > 0,
            random.below(4) as u32,
        );
        let tests = [
            (Test::Number { interval, nan }, yes),
            (
                Test::Length {
                    least,
                    most: u32::MAX,
                },
                true,
            ),
        ];
        let within = |value: f64| {
            let above = if interval.low_in {
                value >= interval.low
            } else {
                value > interval.low
            };
            let below = if interval.high_in {
                value <= interval.high
            } else {
                value < interval.high
            };
            if value.is_nan() { nan } else { above && below }
        };
        match search(Alphabet::any(), &tests, 1 << 22) {
            Answer::Text(text) => {
                let text = text.to_string();
                assert_eq!(within(to_number(&text)), yes, "{text:?} to {tests:?}");
            }
            // A decimal between two others needs no more digits than they have and one.
            answer => assert!(a == b, "{answer:?} to {tests:?}"),
        }
    }
}

#[test]
fn a_text_is_json_or_not() {
    let whole = |text: &str, yes| {
        let answer = search(
            Alphabet::any(),
            &[(Test::Json, yes), (Test::Equal(text.into()), true)],
            1 << 24,
        );
        assert_eq!(answer, Answer::Text(text.into()), "{text:?} is JSON: {yes}");
    };
    for text in [
        "0",
        " -0.5e+10\n",
        "null",
        "true",
        "false",
        "\"\\u00e9\\n\"",
        "[]",
        "{}",
        "[1, 2,\t[]]",
        "{\"a\": {\"b\": [null]}, \"\": 0}",
        "1E5",
    ] {
        whole(text, true);
    }
    for text in [
        "",
        " ",
        "01",
        "1.",
        "-",
        ".5",
        "+1",
        "1e",
        "nul",
        "nulll",
        "'a'",
        "\"\n\"",
        "\"\\x\"",
        "\"\\u12\"",
        "[1,]",
        "[,1]",
        "{a:1}",
        "{\"a\"}",
        "{\"a\":1,}",
        "[1}",
        "]",
        "[]]",
        "\"a",
        "1 2",
        "\u{a0}1",
    ] {
        whole(text, false);
    }
    assert_eq!(found(&[(Test::Json, true)]), "0");
    let first = Place::First {
        from: 0,
        least: 0,
        most: u32::MAX,
    };
    assert_eq!(
        found(&[(Test::Json, true), (holds("\"id\":", first), true)]),
        "{\"id\":0}"
    );
    assert_eq!(
        found(&[(Test::Json, true), (matches("^[{].*b.*[}]$", ""), true)]),
        "{\"b\":0}"
    );
    assert_eq!(
        search(
            Alphabet::any(),
            &[(Test::Json, true), (holds("}", Place::At(0)), true)],
            1 << 24
        ),
        Answer::None
    );
    let deep = "[".repeat(40);
    assert_eq!(
        search(
            Alphabet::any(),
            &[(Test::Json, true), (holds(&deep, Place::At(0)), true)],
            1 << 24
        ),
        Answer::Unproven
    );
}

/// A back reference is held by no automaton: the test counts as any text, whichever answer it had, so neither arm is pruned.
#[test]
fn an_approximated_test_prunes_neither_answer() {
    for source in ["^(a+)-\\1$", "^(?<x>.)\\k<x>$", "(a)?\\1"] {
        for yes in [true, false] {
            let tests = [(matches(source, ""), yes), (holds("b", Place::At(0)), true)];
            let mut search = Search::new(Alphabet::any(), tests);
            assert_eq!(search.held(), 1, "/{source}/");
            assert_eq!(
                search.step(&mut Work::new(1 << 20)),
                Answer::Text("b".into()),
                "/{source}/ answered {yes}"
            );
        }
    }
}

/// `location.hash.slice(1).split('&')[1]` of `#a=1&b&c`: the page tested the whole and the part, and the part is sought.
#[test]
fn a_part_is_sought_inside_the_whole() {
    let around = || vec![Stage::Around("#a=1&".into(), "&c".into())];
    let whole = |test, yes| Question {
        test,
        yes,
        stages: around(),
    };
    let part = |test, yes| Question {
        test,
        yes,
        stages: Vec::new(),
    };
    let ask = |questions: &[Question]| {
        Search::new(Alphabet::any(), questions.iter().cloned()).step(&mut Work::new(1 << 24))
    };
    let first = |least, most| Place::First {
        from: 0,
        least,
        most,
    };
    let gates = [
        whole(matches("^#[^&]*&x\\w{3}&", ""), true),
        part(holds("yz", Place::End), true),
    ];
    assert_eq!(ask(&gates), Answer::Text("xayz".into()));
    let long = [
        whole(
            Test::Length {
                least: 12,
                most: 12,
            },
            true,
        ),
        part(matches("^\\d+$", ""), true),
    ];
    assert_eq!(ask(&long), Answer::Text("00000".into()));
    assert_eq!(ask(&[whole(holds("&c", Place::End), false)]), Answer::None);
    assert_eq!(
        ask(&[
            whole(holds("#", first(1, u32::MAX)), true),
            part(Test::Equal("b".into()), true)
        ]),
        Answer::None
    );
}

/// An attack's bytes inside a gate: the page asks `/^#\/item\/(.*)\/view$/`, that there is a `?`, and cuts at 40 units.
#[test]
fn a_payload_stands_once_where_the_tests_let_it() {
    let payload = Text::from("<img src onerror=x>");
    let first = Place::First {
        from: 0,
        least: 0,
        most: u32::MAX,
    };
    let gates = [
        (matches("^#\\/item\\/.*\\/view$", ""), true),
        (holds("?", first), true),
    ];
    let ask = |gates: &[(Test, bool)]| {
        let letters = Alphabet::of([(0x23, 0x23), (0x2F, 0x2F), (0x3F, 0x3F), (0x61, 0x7A)]);
        Search::new(letters, gates.iter().cloned())
            .with_payload(payload.clone())
            .step(&mut Work::new(1 << 24))
    };
    assert_eq!(
        ask(&gates),
        Answer::Text("#/item/?<img src onerror=x>/view".into())
    );
    let short = [
        gates.as_slice(),
        &[(Test::Length { least: 0, most: 20 }, true)],
    ]
    .concat();
    assert_eq!(ask(&short), Answer::None);
    assert_eq!(ask(&[(holds("<", first), false)]), Answer::None);
}

struct Random(u32);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (self.0 >> 8) as usize % n
    }

    fn pick<'a>(&mut self, list: &[&'a str]) -> &'a str {
        list[self.below(list.len())]
    }

    fn pattern(&mut self, depth: usize) -> String {
        let mut out = String::new();
        for _ in 0..1 + self.below(3) {
            if self.below(7) == 0 {
                out += self.pick(&["^", "$", "\\b", "\\B"]);
            } else if depth > 0 && self.below(3) == 0 {
                let opener = self.pick(&["(", "(?:", "(?=", "(?!", "(?<=", "(?<!", "(?i:"]);
                let counts = if opener.contains(['=', '!']) {
                    [""; 6]
                } else {
                    ["", "*", "+", "?", "{2}", "{1,2}?"]
                };
                out += &format!("{opener}{}){}", self.pattern(depth - 1), self.pick(&counts));
            } else {
                out += self.pick(&[
                    "a", "b", "-", "[ab]", "[^a]", "\\w", "\\W", ".", "A", "\\n", "[]",
                ]);
                out += self.pick(&["", "", "", "*", "+", "?", "{2}", "{1,2}", "{2,}", "{0}"]);
            }
        }
        if self.below(4) == 0 {
            out += "|";
            out += self.pick(&["a", "b$", "^-", ""]);
        }
        out
    }

    fn test(&mut self) -> Test {
        let number = |random: &mut Random| random.below(3) as u32;
        let text = self.pick(&["", "a", "b", "ab", "aba", "aa", "-b"]);
        let most = |random: &mut Random| {
            if random.below(2) == 0 {
                u32::MAX
            } else {
                random.below(3) as u32
            }
        };
        match self.below(9) {
            0 => Test::Equal(text.into()),
            1 => Test::Length {
                least: number(self),
                most: most(self),
            },
            2 => Test::Unit {
                index: number(self),
                ranges: [(0x61, 0x62)].into(),
            },
            3 => holds(text, [Place::At(number(self)), Place::End][self.below(2)]),
            4 => holds(
                text,
                Place::First {
                    from: number(self),
                    least: number(self),
                    most: most(self),
                },
            ),
            5 => holds(
                text,
                Place::Last {
                    until: most(self),
                    least: number(self),
                    most: most(self),
                },
            ),
            _ => {
                let source = self.pattern(2);
                let flags = self.pick(&["", "", "i", "m", "u", "y"]);
                matches(&source, flags)
            }
        }
    }
}

#[test]
fn every_answer_is_the_operations_own() {
    let letters: Vec<u16> = "abAB- \n".encode_utf16().collect();
    let mut texts: Vec<Vec<u16>> = vec![Vec::new()];
    for length in 0..5 {
        let longest: Vec<_> = texts
            .iter()
            .filter(|text| text.len() == length)
            .cloned()
            .collect();
        texts.extend(
            longest
                .iter()
                .flat_map(|text| letters.iter().map(|&c| [&text[..], &[c]].concat())),
        );
    }
    let mut random = Random(1);
    let mut count = [0; 3];
    for _ in 0..4000 {
        let tests: Vec<(Test, bool)> = (0..1 + random.below(3))
            .map(|_| (random.test(), random.below(3) > 0))
            .collect();
        let serves = |text: &[u16]| tests.iter().all(|(test, yes)| real(test, text) == *yes);
        let shown = || {
            let show = |test: &Test| match test {
                Test::Pattern(program) => format!("{:?} {:?}", program.flags, program.code),
                other => format!("{other:?}"),
            };
            tests
                .iter()
                .map(|(test, yes)| format!("{yes}: {}\n", show(test)))
                .collect::<String>()
        };
        match search(Alphabet::any(), &tests, 1 << 18) {
            Answer::Unproven => unreachable!("every test here holds every text"),
            Answer::More => count[0] += 1,
            Answer::None => {
                count[1] += 1;
                let text = texts.iter().find(|text| serves(text));
                assert!(
                    text.is_none(),
                    "no text was found, but {text:?} serves\n{}",
                    shown()
                );
            }
            Answer::Text(text) => {
                count[2] += 1;
                let units: Vec<u16> = text.units().collect();
                assert!(serves(&units), "{units:?} does not serve\n{}", shown());
                // Counted in characters: one past the BMP is two units.
                let length = char::decode_utf16(text.units()).count();
                let shorter = texts
                    .iter()
                    .find(|text| text.len() < length && serves(text));
                assert!(
                    shorter.is_none(),
                    "{shorter:?} is shorter than {units:?}\n{}",
                    shown()
                );
            }
        }
    }
    println!("{count:?} without an answer in time, without a text, with one");
    assert!(
        count[0] < 400 && count[1] > 400 && count[2] > 1000,
        "{count:?}: the questions show too little"
    );
}

/// `decodeURIComponent('%' + h)` and `decodeURIComponent(h + '61')`: an escape whose other part is known is not proposed, and that
/// none was found is no proof.
#[test]
fn an_escape_that_is_known_in_part_proves_nothing() {
    for (before, after) in [("%", ""), ("%6", ""), ("", "61")] {
        let question = Question {
            test: Test::Equal("a".into()),
            yes: true,
            stages: vec![
                Stage::Around(before.into(), after.into()),
                Stage::Decode { plus: false },
            ],
        };
        let mut search = Search::new(Alphabet::any(), [question]);
        let answer = search.step(&mut Work::new(1 << 24));
        assert_eq!(answer, Answer::Unproven, "{before:?} {after:?}");
    }
}

/// Applies the stages as a page does; `None` where a text spells none.
fn staged(text: &str, stages: &[Stage]) -> Option<Vec<u16>> {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    for stage in stages {
        text = match stage {
            Stage::Around(before, after) => {
                before.units().chain(text).chain(after.units()).collect()
            }
            Stage::Cut(cut) => {
                let length = text.len();
                let inside = |&(i, _): &(usize, u16)| {
                    let (count, left) = (i as u32, (length - i) as u32);
                    count >= cut.skip
                        && left <= cut.last.unwrap_or(u32::MAX)
                        && count < cut.first.unwrap_or(u32::MAX)
                        && left > cut.drop
                };
                let units = text.into_iter().enumerate().filter(inside);
                units.map(|(_, unit)| unit).collect()
            }
            Stage::Split(split) => {
                // The places in their order: the start, and before and behind each such unit.
                let mut places = vec![0];
                let units = text
                    .iter()
                    .enumerate()
                    .filter(|(_, unit)| **unit == split.unit);
                places.extend(units.flat_map(|(i, _)| [i, i + 1]));
                let place = |n: u32| places.get(n as usize).copied().unwrap_or(text.len());
                let (from, to) = (place(split.from), split.to.map_or(text.len(), place));
                text[from..to.max(from)].to_vec()
            }
            Stage::Decode { plus } => decode::decoded(text, *plus)?,
            Stage::Capture(Capture { program, group }) => {
                let (mut found, whole) = (Match::new(0), Text::from_units(&text));
                let outcome = found.step(program, &whole, &mut Work::new(1 << 24));
                assert_ne!(outcome, Outcome::More, "a short text is matched at once");
                let (from, to) = Some(found)
                    .filter(|_| outcome == Outcome::Found)?
                    .group(*group)?;
                text[from as usize..to as usize].to_vec()
            }
            Stage::Case { upper } => {
                let text = String::from_utf16(&text).expect("no half of a character");
                let text = match upper {
                    true => text.to_uppercase(),
                    false => text.to_lowercase(),
                };
                text.encode_utf16().collect()
            }
        };
    }
    Some(text)
}

#[test]
fn a_question_about_a_cut_is_answered_as_every_text_answers_it() {
    ask_by_chance(&["a", "b", "c"], 6, None, 3000);
}

#[test]
fn a_question_about_a_decoded_text_is_answered_as_every_text_answers_it() {
    ask_by_chance(&["a", "b", "%61", "%63", "%C3%A9", "+"], 3, DECODES, 1000);
}

/// Every text has a decoding as a form, one with a broken escape too, and only spelled ones are proposed.
#[test]
fn a_question_about_a_form_is_answered_as_every_text_answers_it() {
    ask_by_chance(&["a", "%", "6", "1", "+"], 4, DECODES, 1000);
}

/// A search proves nothing of these, for a letter past ASCII may have one of them in its other case.
#[test]
fn a_question_about_a_case_is_answered_as_every_text_answers_it() {
    ask_by_chance(
        &["a", "b", "A", "B", "c"],
        4,
        Some(|yes| Stage::Case { upper: yes }),
        2000,
    );
}

const DECODES: Option<fn(bool) -> Stage> = Some(|plus| Stage::Decode { plus });

/// Questions by chance about cuts of texts and what was joined around them, against every text of up to `most` of the letters.
fn ask_by_chance(letters: &[&str], most: usize, more: Option<fn(bool) -> Stage>, count: usize) {
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    let mut pick = |most: u32| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 33) as u32 % most
    };
    let mut texts = vec![String::new()];
    let mut from = 0;
    for _ in 0..most {
        let to = texts.len();
        for i in from..to {
            texts.extend(
                letters
                    .iter()
                    .map(|letter| texts[i].clone() + letter)
                    .collect::<Vec<_>>(),
            );
        }
        from = to;
    }
    let (mut found, mut none) = (0, 0);
    while found + none < count {
        let questions: Vec<Question> = (0..1 + pick(3))
            .map(|_| {
                let stages: Vec<Stage> = (0..pick(4))
                    .map(|_| match pick(3 + 2 * u32::from(more.is_some())) {
                        3.. => more.expect("a number past those before")(pick(2) == 0),
                        0 => Stage::Around(texts[pick(5) as usize].as_str().into(), "b".into()),
                        1 if pick(2) == 0 => Stage::Split(Split {
                            unit: 0x61 + pick(2) as u16,
                            from: pick(5),
                            to: (pick(2) == 0).then(|| pick(6)),
                        }),
                        _ => Stage::Cut(Cut {
                            skip: pick(3),
                            last: (pick(3) == 0).then(|| pick(4)),
                            first: (pick(3) == 0).then(|| pick(4)),
                            drop: pick(2) * pick(3),
                        }),
                    })
                    .collect();
                let sought = texts[pick(30) as usize].as_str();
                let test = match pick(6) {
                    0 => Test::Length {
                        least: pick(3),
                        most: 3,
                    },
                    1 => holds(sought, Place::End),
                    2 => holds(
                        sought,
                        Place::First {
                            from: 0,
                            least: 0,
                            most: u32::MAX,
                        },
                    ),
                    3 => matches("^(ab|c)+$", ""),
                    _ => Test::Equal(sought.into()),
                };
                Question {
                    test,
                    yes: pick(3) > 0,
                    stages,
                }
            })
            .filter(|question| is_counted(&question.stages))
            .collect();
        let has = |text: &str| {
            questions.iter().all(|question| {
                let text = staged(text, &question.stages);
                text.is_some_and(|text| real(&question.test, &text) == question.yes)
            })
        };
        let mut search = Search::new(Alphabet::any(), questions.iter().cloned());
        let shortest = texts.iter().find(|text| has(text));
        match search.step(&mut Work::new(1 << 24)) {
            Answer::Text(text) => {
                let text = text.to_string();
                assert!(has(&text), "{text:?} to {questions:?}");
                let least = shortest.map_or(usize::MAX, |text| text.len());
                // An escape is one character to the search, and three units.
                assert!(
                    letters.contains(&"%") || text.chars().count() <= least,
                    "{text:?}, not {shortest:?}, to {questions:?}"
                );
                found += 1;
            }
            Answer::None => {
                assert_eq!(shortest, None, "{questions:?}");
                none += 1;
            }
            // Only a decoded text is asked about by escapes that another test looks at.
            Answer::Unproven if more.is_some() => {}
            answer => panic!("{answer:?} to {questions:?}"),
        }
    }
    assert!(none > count / 10, "{found} {none}");
}

/// The first way through a pattern that matches says what its groups hold, however many others would: patterns by chance, against every text of up to four
/// letters.
#[test]
fn a_question_about_a_group_is_answered_as_every_text_answers_it() {
    let letters = ["a", "b", "-", "A", "\n"];
    let mut texts = vec![String::new()];
    let mut from = 0;
    for _ in 0..4 {
        let to = texts.len();
        for i in from..to {
            let longer: Vec<String> = letters.iter().map(|c| texts[i].clone() + c).collect();
            texts.extend(longer);
        }
        from = to;
    }
    let mut random = Random(7);
    let mut count = [0; 4];
    while count.iter().sum::<u32>() < 3000 {
        let mut ask = || {
            let source = random.pattern(3);
            let flags = random.pick(&["", "", "i", "m", "u", "y"]);
            let program = pattern(&source, flags);
            let group = random.below(program.groups as usize + 1) as u32;
            let capture = Capture { program, group };
            let is_held = capture.is_held();
            let mut stages = vec![Stage::Capture(capture)];
            match random.below(4) {
                0 => stages.push(Stage::Around("a".into(), "b".into())),
                1 => stages.push(Stage::Cut(Cut {
                    skip: 1,
                    ..Cut::default()
                })),
                _ => {}
            }
            let question = Question {
                test: random.test(),
                yes: random.below(3) > 0,
                stages,
            };
            is_held.then_some((question, format!("/{source}/{flags} {group}")))
        };
        let all: Vec<_> = (0..1 + count[0] % 2).filter_map(|_| ask()).collect();
        if all.is_empty() {
            count[3] += 1;
            continue;
        }
        let (questions, written): (Vec<Question>, Vec<String>) = all.into_iter().unzip();
        let has = |text: &str| {
            questions.iter().all(|question| {
                let text = staged(text, &question.stages);
                text.is_some_and(|text| real(&question.test, &text) == question.yes)
            })
        };
        let shown = || {
            let asked = questions.iter().map(|of| match &of.test {
                Test::Pattern(program) => (of.yes, format!("{:?}", program.code)),
                test => (of.yes, format!("{test:?}")),
            });
            format!("{written:?} {:?}", asked.collect::<Vec<_>>())
        };
        let shortest = texts.iter().find(|text| has(text));
        let mut search = Search::new(Alphabet::any(), questions.iter().cloned());
        match search.step(&mut Work::new(1 << 20)) {
            Answer::Text(text) => {
                let text = text.to_string();
                assert!(has(&text), "{text:?} to {}", shown());
                let least = shortest.map_or(usize::MAX, |text| text.len());
                assert!(
                    text.chars().count() <= least,
                    "{text:?}, not {shortest:?}, to {}",
                    shown()
                );
                count[0] += 1;
            }
            Answer::None => {
                assert_eq!(shortest, None, "{}", shown());
                count[1] += 1;
            }
            // Where one of the patterns reads the halves of a character and another the whole, those are left out.
            Answer::More | Answer::Unproven => count[2] += 1,
        }
    }
    println!("{count:?} with a text, without, without an answer in time, and not held");
    assert!(
        count[0] > 500 && count[1] > 400 && count[2] < 200,
        "{count:?}: the questions show too little"
    );
}

/// `/[?&]next=([^&]*)/.exec(search)`, and what is asked of the parameter, spelled or not, whatever the text at hand has there.
#[test]
fn a_parameter_is_sought_by_what_is_asked_of_it() {
    let capture = |source: &str| {
        let program = pattern(source, "");
        Stage::Capture(Capture { program, group: 1 })
    };
    let ask = |all: &[(&str, bool, Test, bool)]| {
        let questions = all.iter().map(|(source, decodes, test, yes)| Question {
            test: test.clone(),
            yes: *yes,
            stages: [capture(source)]
                .into_iter()
                .chain(decodes.then_some(Stage::Decode { plus: true }))
                .collect(),
        });
        match Search::new(Alphabet::any(), questions).step(&mut Work::new(1 << 24)) {
            Answer::Text(text) => text.to_string(),
            answer => format!("{answer:?}"),
        }
    };
    let next = "[?&]next=([^&]*)";
    let web = || matches("^https?:", "");
    assert_eq!(ask(&[(next, false, web(), true)]), "&next=http:");
    assert_eq!(ask(&[(next, true, web(), true)]), "&next=http:");
    let equal = |text: &str| Test::Equal(text.into());
    assert_eq!(ask(&[(next, true, equal("a&b"), true)]), "&next=a%26b");
    assert_eq!(ask(&[(next, false, equal("a&b"), true)]), "None");
    // The first of two that have the name.
    let two = [
        (next, false, equal("a"), true),
        ("^(?:[^]*[?&])next=([^&]*)", false, equal("b"), true),
    ];
    assert_eq!(ask(&two), "&next=a&next=b");
    // As much as it can, and as little.
    assert_eq!(ask(&[("(a*)", false, equal("a"), true)]), "a");
    assert_eq!(ask(&[("(a*?)", false, equal("a"), true)]), "None");
    assert_eq!(ask(&[("(a*?)-", false, equal("aa"), true)]), "aa-");
    // An empty one, and one that takes no part.
    assert_eq!(ask(&[("a(b)?", false, equal(""), true)]), "None");
    assert_eq!(ask(&[("a(b?)", false, equal(""), true)]), "a");
}

/// `decodeURIComponent(location.hash.slice(1))`: what the page tests is spelled with escapes in the text sought.
#[test]
fn a_decoded_text_is_sought_as_it_is_spelled() {
    let stages = || {
        let slice = Cut {
            skip: 1,
            ..Cut::default()
        };
        vec![Stage::Cut(slice), Stage::Decode { plus: false }]
    };
    let fragment = Question::from((matches("^(?:#[!#-;=?-_a-~]+)?$", ""), true));
    let ask = |test, yes| {
        let decoded = Question {
            test,
            yes,
            stages: stages(),
        };
        Search::new(Alphabet::any(), [fragment.clone(), decoded]).step(&mut Work::new(1 << 24))
    };
    let equal = |text: &str| Test::Equal(text.into());
    assert_eq!(ask(equal("a b"), true), Answer::Text("#a%20b".into()));
    assert_eq!(ask(equal("<"), true), Answer::Text("#%3C".into()));
    let Answer::Text(text) = ask(equal("\u{1F600}"), true) else {
        panic!("an emoji has a spelling");
    };
    assert_eq!(text.to_string().to_lowercase(), "#%f0%9f%98%80");
    assert_eq!(
        ask(matches("^[<>]{2}$", ""), true),
        Answer::Text("#%3C%3C".into())
    );
    // A lone surrogate has none.
    let half = Text::from_units(&[0xD83D]);
    assert_eq!(ask(Test::Equal(half), true), Answer::None);
    assert_eq!(ask(matches("^\\s?$", ""), true), Answer::Text("".into()));
    // A test of the escapes themselves is held as far as it goes, and no proof is made of it.
    let digits = Question::from((matches("%c3", ""), true));
    let decoded = |yes| Question {
        test: matches("[^\\0-\\x7f]", ""),
        yes,
        stages: vec![Stage::Decode { plus: false }],
    };
    let ask = |yes| {
        let questions = [digits.clone(), decoded(yes)];
        Search::new(Alphabet::any(), questions).step(&mut Work::new(1 << 24))
    };
    assert_eq!(ask(false), Answer::Unproven);
}
