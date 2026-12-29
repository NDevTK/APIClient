//! Matches, from ECMA-262's own examples and where an engine goes wrong easily. chrome.mjs and test262.mjs compare very many
//! more with Chrome.

use renderer_base::{Text, Work};
use renderer_regexp::{Compiler, Match, Outcome, Program, Step};

fn compile(pattern: &str, flags: &str) -> Program {
    match Compiler::new(pattern.into(), flags.into()).step(&mut Work::new(1 << 30)) {
        Step::Done(program) => program,
        step => panic!("/{pattern}/{flags}: {step:?}"),
    }
}

type Groups = Vec<Option<(u32, u32)>>;

/// The bounds of the match and of each group, searched from `at` on, and what the search is charged.
fn search(program: &Program, text: &Text, at: u32, quantum: u32) -> (Option<Groups>, u64) {
    let mut search = Match::new(at);
    let mut charged = 0;
    loop {
        let mut work = Work::new(quantum);
        let outcome = search.step(program, text, &mut work);
        charged += work.charged();
        match outcome {
            Outcome::More => {}
            Outcome::None => return (None, charged),
            Outcome::Found => {
                let groups = (0..=program.groups)
                    .map(|group| search.group(group))
                    .collect();
                return (Some(groups), charged);
            }
        }
    }
}

/// What the match and its groups are, as `exec` returns them.
fn exec(pattern: &str, flags: &str, text: &str) -> Option<Vec<Option<String>>> {
    let program = compile(pattern, flags);
    let units: Vec<u16> = text.encode_utf16().collect();
    let (groups, charged) = search(&program, &text.into(), 0, 1 << 30);
    assert_eq!(
        (groups.clone(), charged),
        search(&program, &text.into(), 0, 1),
        "a rest changes the match or its charge"
    );
    let piece = |(begin, end)| String::from_utf16_lossy(&units[begin as usize..end as usize]);
    Some(groups?.into_iter().map(|group| group.map(piece)).collect())
}

fn check(pattern: &str, flags: &str, text: &str, expected: &[Option<&str>]) {
    let expected: Vec<_> = expected
        .iter()
        .map(|group| group.map(String::from))
        .collect();
    assert_eq!(
        exec(pattern, flags, text),
        Some(expected),
        "/{pattern}/{flags} in {text:?}"
    );
}

fn none(pattern: &str, flags: &str, text: &str) {
    assert_eq!(
        exec(pattern, flags, text),
        None,
        "/{pattern}/{flags} in {text:?}"
    );
}

#[test]
fn the_standards_own_examples() {
    check(
        "((a)|(ab))((c)|(bc))",
        "",
        "abc",
        &["abc", "a", "a", "", "bc", "", "bc"].map(|g| (!g.is_empty()).then_some(g)),
    );
    check("a[a-z]{2,4}", "", "abcdefghi", &[Some("abcde")]);
    check("a[a-z]{2,4}?", "", "abcdefghi", &[Some("abc")]);
    check(
        "(aa|aabaac|ba|b|c)*",
        "",
        "aabaac",
        &[Some("aaba"), Some("ba")],
    );
    check(
        "(z)((a+)?(b+)?(c))*",
        "",
        "zaacbbbcac",
        &[
            Some("zaacbbbcac"),
            Some("z"),
            Some("ac"),
            Some("a"),
            None,
            Some("c"),
        ],
    );
    check("(a*)*", "", "b", &[Some(""), None]);
    check("(a*)b\\1+", "", "baaaac", &[Some("b"), Some("")]);
    check("(?=(a+))", "", "baaabac", &[Some(""), Some("aaa")]);
    check("(?=(a+))a*b\\1", "", "baaabac", &[Some("aba"), Some("a")]);
    check(
        "(.*?)a(?!(a+)b\\2c)\\2(.*)",
        "",
        "baaabaac",
        &[Some("baaabaac"), Some("ba"), None, Some("abaac")],
    );
}

#[test]
fn a_look_behind_reads_backwards() {
    check(
        "(?<=(\\d+)(\\d+))$",
        "",
        "1053",
        &[Some(""), Some("1"), Some("053")],
    );
    check("(?<=\\1(a))b", "", "aab", &[Some("b"), Some("a")]);
    check("(?<=^|b)a", "", "ba", &[Some("a")]);
    check("(?<!\\$)\\b\\d+", "", "$10 20", &[Some("20")]);
    check("(?<=\u{1F600})x", "u", "\u{1F600}x", &[Some("x")]);
}

#[test]
fn a_loop_ends_on_nothing_and_forgets_its_groups() {
    check("(?:a?)*?$", "", "aa", &[Some("aa")]);
    check("(?:|a)+$", "", "aa", &[Some("aa")]);
    check("(?:(a)|b){2}", "", "ab", &[Some("ab"), None]);
    check("(?:(?=(a))a|b)*", "", "ab", &[Some("ab"), None]);
    check("(?:ab|a){2,3}?c", "", "aabac", &[Some("aabac")]);
}

#[test]
fn case_is_ignored_as_the_flags_say() {
    check("\\w+", "iu", "\u{17F}\u{212A}", &[Some("\u{17F}\u{212A}")]);
    none("\\w", "i", "\u{17F}\u{212A}");
    none("[^\\W]", "u", "\u{212A}");
    check("\u{3A9}", "iu", "\u{2126}", &[Some("\u{2126}")]);
    none("\u{3A9}", "i", "\u{2126}");
    none("\u{DF}", "i", "SS");
    check("(?i:a)b", "", "Ab", &[Some("Ab")]);
    none("(?i:a)b", "", "AB");
    check(
        "(\u{10400})\\1",
        "iu",
        "\u{10400}\u{10428}",
        &[Some("\u{10400}\u{10428}"), Some("\u{10400}")],
    );
    none("[^\\P{Lu}]", "v", "a");
    check("[^\\P{Lu}]", "iv", "a", &[Some("a")]);
}

#[test]
fn a_class_takes_every_member() {
    check("[a-c\\d]+", "", "\nabc324234\n", &[Some("abc324234")]);
    check("[\\d\\sa]+", "", "x1 a", &[Some("1 a")]);
    check("[\\w--[a-c]--\\d]+", "v", "ab1xyz", &[Some("xyz")]);
    check("[[a-z]&&[^aeiou]]+", "v", "aubcd", &[Some("bcd")]);
    check("^[\\q{ab|abc|}]c", "v", "abcc", &[Some("abcc")]);
    check(
        "^\\p{RGI_Emoji}$",
        "v",
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}",
        &[Some("\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}")],
    );
    none("[]", "", "a");
    check("[^]", "", "\n", &[Some("\n")]);
}

#[test]
fn a_reference_means_the_group_of_its_name_that_matched() {
    check(
        "(?:(?<y>\\d)-|(?<y>b))\\k<y>",
        "",
        "bb",
        &[Some("bb"), None, Some("b")],
    );
    check("\\k<a>(?<a>x)", "", "x", &[Some("x"), Some("x")]);
}

/// §22.2.7.2 RegExpBuiltinExec: with `u` a `lastIndex` between two units of a character names that character.
#[test]
fn a_search_begins_where_it_is_told() {
    let text = Text::from("a\u{1F600}a");
    let at = |pattern, flags, at| {
        search(&compile(pattern, flags), &text, at, 1 << 30)
            .0
            .map(|groups| groups[0])
    };
    assert_eq!(at("", "u", 2), Some(Some((1, 1))));
    assert_eq!(at("", "", 2), Some(Some((2, 2))));
    assert_eq!(at("a", "", 1), Some(Some((3, 4))));
    assert_eq!(at("a", "y", 1), None);
    assert_eq!(at("^a", "", 1), None);
    assert_eq!(at("$", "", 4), Some(Some((4, 4))));
    assert_eq!(at("a", "", 4), None);
}

/// Two copies of one match in progress go on apart, each to the answer the match has.
#[test]
fn a_copy_goes_on_by_itself() {
    let (program, text) = (compile("(?:(a+)(b+)?)+c", ""), Text::from("aabaabbac"));
    let whole = search(&program, &text, 0, 1 << 30);
    let mut first = Match::new(0);
    let mut before = 0;
    while first.step(&program, &text, &mut Work::new(1)) == Outcome::More {
        before += 1;
        let mut copy = first.clone();
        assert_eq!(
            copy.step(&program, &text, &mut Work::new(1 << 30)),
            Outcome::Found
        );
        let groups: Vec<_> = (0..=program.groups)
            .map(|group| copy.group(group))
            .collect();
        assert_eq!(Some(groups), whole.0, "a copy made after {before} steps");
    }
}

#[test]
fn a_long_text_takes_no_stack_and_work_by_its_length() {
    let many = 300_000;
    let text = Text::from(format!("{}c", "ab".repeat(many)).as_str());
    for pattern in ["(?:(a)|b)*c", "(?:ab)+c", ".*c", "(?=(?:a|b)*c)", "[^c]*c"] {
        let (groups, charged) = search(&compile(pattern, ""), &text, 0, 4096);
        assert!(groups.is_some(), "/{pattern}/");
        assert!(
            charged < 30 * 2 * many as u64,
            "/{pattern}/ is charged {charged}"
        );
    }
}

/// A class of many ranges is asked of units by a table and of others by its ranges, and characters that only a set is asked of
/// cost little beside others.
#[test]
fn a_class_of_properties_is_asked_of_every_character() {
    let class = compile(r"[^\p{L}\p{M}\p{N}]", "u");
    let plain = [r"\p{L}", r"\p{M}", r"\p{N}"].map(|of| compile(of, "u"));
    let has = |program: &Program, text: &Text| search(program, text, 0, 1 << 30).0.is_some();
    for c in (0..0x11_0000).step_by(7).filter_map(char::from_u32) {
        let text = Text::from(&*c.to_string());
        let is_one = plain.iter().any(|program| has(program, &text));
        assert_eq!(has(&class, &text), !is_one, "U+{:04X}", u32::from(c));
    }
    let text = Text::from("plain words. ".repeat(1000).as_str());
    for pattern in [r"q(label|title)$", r"\d+"] {
        let (groups, charged) = search(&compile(pattern, ""), &text, 0, 1 << 30);
        assert!(groups.is_none() && charged < text.len() as u64 / 4);
    }
}

/// ECMAScript §22.2.2.1 Notation: a group that took no part is undefined. Which may be left out, and which texts have a match with
/// such a group.
#[test]
fn a_pattern_can_be_asked_for_a_group() {
    let optional = |source: &str| {
        let compiled = Compiler::new(source.into(), "".into()).step(&mut Work::new(1 << 30));
        let Step::Done(program) = compiled else {
            panic!("{source}: {compiled:?}");
        };
        program.optional.to_vec()
    };
    assert_eq!(
        optional("(a)(?:(b)|c)(d)?(e)*(f)+(?!(g))(?=(h)?)(i){0}"),
        [2, 3, 4, 7]
    );
    assert_eq!(optional("(a)|(b(c))"), [1, 2, 3]);
    let matches = |source: &str, group: u32, text: &str| {
        let mut compiler = Compiler::taking(source.into(), "".into(), Some(group));
        let Step::Done(program) = compiler.step(&mut Work::new(1 << 30)) else {
            panic!("{source}");
        };
        let mut search = Match::new(0);
        search.step(&program, &text.into(), &mut Work::new(1 << 20)) == Outcome::Found
    };
    let source = "[?&]id(=([^&#]*)|&|#|$)";
    for (text, has) in [
        ("?id", false),
        ("?id&", false),
        ("?id=", true),
        ("?a&id=7", true),
    ] {
        assert_eq!(matches(source, 2, text), has, "{text}");
        assert!(matches(source, 1, text), "{text}");
    }
    assert!(!matches("^(?:(a)|b)*$", 1, "bb") && matches("^(?:(a)|b)*$", 1, "aa"));
}
