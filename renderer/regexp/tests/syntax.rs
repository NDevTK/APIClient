//! Patterns and what the crate says of them. Every message is Chrome 159.0.8154.112's; chrome.mjs compares very many more.

use renderer_base::{Text, Work};
use renderer_regexp::{Compiler, Flags, Program, Reason, Step};

/// Reads the pattern in steps of `quantum`, each by a copy of the compiler that made the last: a rest keeps the whole state.
fn read(pattern: &str, flags: &str, quantum: u32) -> (Result<Program, String>, u64) {
    let (pattern, flags) = (Text::from(pattern), Text::from(flags));
    let mut compiler = Compiler::new(pattern.clone(), flags.clone());
    let mut charged = 0;
    loop {
        let mut work = Work::new(quantum);
        let mut next = compiler.clone();
        let step = next.step(&mut work);
        charged += work.charged();
        compiler = next;
        match step {
            Step::More => {}
            Step::Done(program) => return (Ok(program), charged),
            Step::Wrong(error) => {
                let message = error.message(&pattern, &flags).to_string();
                return (Err(message), charged);
            }
        }
    }
}

fn answer(pattern: &str, flags: &str) -> Result<Program, String> {
    let whole = read(pattern, flags, 1 << 30);
    assert_eq!(
        whole,
        read(pattern, flags, 1),
        "/{pattern}/{flags}: a rest changes the answer or the charge"
    );
    whole.0
}

#[test]
fn a_wrong_pattern_says_why() {
    for (pattern, flags, words) in [
        ("(", "", "Unterminated group"),
        (")", "", "Unmatched ')'"),
        ("a**", "", "Nothing to repeat"),
        ("a{2,1}", "", "numbers out of order in {} quantifier"),
        ("a{1", "u", "Incomplete quantifier"),
        ("]", "u", "Lone quantifier brackets"),
        ("(?=a)*", "u", "Invalid quantifier"),
        ("(?<=a)*", "", "Invalid quantifier"),
        ("(?#a)", "", "Invalid group"),
        ("(?-:a)", "", "Invalid flag group"),
        ("(?i-i:a)", "", "Repeated flag in flag group"),
        ("(?i-s-m:a)", "", "Multiple dashes in flag group"),
        ("(?<1>a)", "", "Invalid capture group name"),
        ("(?<a>.)(?<a>.)", "", "Duplicate capture group name"),
        ("(?<a>(?<a>.))", "", "Duplicate capture group name"),
        ("(?:(?<a>.)|b)(?<a>.)", "", "Duplicate capture group name"),
        ("(?<a>.)\\k", "", "Invalid named reference"),
        ("(?<a>.)\\k<b>", "", "Invalid named capture referenced"),
        ("\\", "", "\\ at end of pattern"),
        ("\\-", "u", "Invalid escape"),
        ("(a)\\2", "u", "Invalid escape"),
        ("\\00", "u", "Invalid decimal escape"),
        ("\\u{110000}", "u", "Invalid Unicode escape"),
        ("\\p{ascii}", "u", "Invalid property name"),
        ("\\p{RGI_Emoji}", "u", "Invalid property name"),
        (
            "[\\p{Foo}]",
            "u",
            "Invalid property name in character class",
        ),
        ("[a", "", "Unterminated character class"),
        ("[\\d-a]", "u", "Invalid character class"),
        ("[b-a]", "", "Range out of order in character class"),
        ("[(]", "v", "Invalid character in character class"),
        ("[a--b&&c]", "v", "Invalid set operation in character class"),
        (
            "[^\\q{ab}]",
            "v",
            "Negated character class may contain strings",
        ),
    ] {
        let message = format!("Invalid regular expression: /{pattern}/{flags}: {words}");
        assert_eq!(answer(pattern, flags), Err(message));
    }
}

#[test]
fn a_flag_stands_once_and_u_not_beside_v() {
    for flags in ["gg", "x", "uv", "G", "dgimsuvy"] {
        let message = format!("Invalid flags supplied to RegExp constructor '{flags}'");
        assert_eq!(
            answer("(", flags),
            Err(message),
            "flags are read before the pattern"
        );
    }
    let program = answer("a", "ymi").expect("three flags");
    assert_eq!(
        program.flags,
        Flags::STICKY
            .with(Flags::MULTILINE)
            .with(Flags::IGNORE_CASE)
    );
    let error = match Compiler::new("a".into(), "gig".into()).step(&mut Work::new(9)) {
        Step::Wrong(error) => error,
        step => panic!("{step:?}"),
    };
    assert_eq!((error.at, error.reason), (2, Reason::Flags));
}

#[test]
fn annex_b_reads_what_u_refuses() {
    for pattern in [
        "{", "a{,2}", "\\c", "[\\c]", "\\k<a>", "\\8", "\\1", "(?=a)*", "[\\d-z]", "\\x1", "\\u{",
        "]", "[a-\\d]",
    ] {
        assert!(answer(pattern, "").is_ok(), "/{pattern}/");
        assert!(answer(pattern, "u").is_err(), "/{pattern}/u");
    }
}

#[test]
fn groups_are_counted_and_named() {
    let program = answer(
        "(a)(?:b)(?<year>c)|(?<\\u0061\\u{10400}>[(](?=(d)))|(?<year>)\\((?!e)",
        "",
    )
    .expect("a pattern");
    assert_eq!(program.groups, 5);
    let names: Vec<_> = program
        .names
        .iter()
        .map(|(name, number)| (name.to_string(), *number))
        .collect();
    assert_eq!(
        names,
        [
            ("year".into(), 2),
            ("a\u{10400}".into(), 3),
            ("year".into(), 5)
        ]
    );
}

#[test]
fn a_long_pattern_takes_no_stack_and_work_by_its_length() {
    let many = 200_000;
    let nested = "(".repeat(many) + &")*".repeat(many);
    let sets = "[a".repeat(many) + &"]".repeat(many);
    let digits = format!("a{{{}1}}\\u{{{}61}}", "0".repeat(many), "0".repeat(many));
    for (pattern, flags) in [(nested, ""), (sets, "v"), (digits, "u")] {
        let (program, charged) = read(&pattern, flags, 1 << 30);
        assert!(program.is_ok());
        let units = pattern.len() as u64;
        assert!(
            (units..3 * units).contains(&charged),
            "{charged} for {units} units"
        );
    }
}
