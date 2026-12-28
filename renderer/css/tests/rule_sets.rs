//! Rules that went on from those before a sheet came, went or was exchanged are those that all sheets make together.

#[path = "common/random.rs"]
mod random;

use random::Random;
use renderer_base::Work;
use renderer_css::cascade::Origin;
use renderer_css::media::Machine;
use renderer_css::rules::{InLayer, Placed, Rules, Used};
use renderer_css::sheet::Reader;
use renderer_js::store::Store;
use std::sync::Arc;
use std::task::Poll;

const PIECES: [&str; 9] = [
    ".a { top: 1px }",
    ".b .c { top: 2px } .d { top: 3px }",
    "@layer one { .a { top: 4px } }",
    "@layer two, one.three;",
    "@layer { .b { top: 5px } }",
    "@layer one.three { .c { top: 6px } }",
    "@media (min-width: 1px) { .e { top: 7px } }",
    "@container (width > 1px) { .f { top: 8px } }",
    "",
];

fn used(store: &Store, random: &mut Random, number: u32) -> Used {
    let count = random.of(&[1, 1, 1, 2, 30]);
    let css: String = (0..count).map(|_| random.of(&PIECES)).collect();
    let read = Reader::new(false).step(css.as_bytes(), store, &mut Work::new(u32::MAX));
    let Poll::Ready(sheet) = read else {
        unreachable!("it rests with work left");
    };
    let mut used = Used::whole(Origin::Author, Arc::new(sheet), None);
    if random.below(6) == 0 {
        used.layers = Arc::new([InLayer::Alone(number)]);
    }
    used
}

/// All of a rule but the number of its condition, which counts in its set alone.
fn all(rules: &Rules) -> Vec<(u32, u32, u16, bool)> {
    let of = |rule: Placed| (rule.sheet, rule.rule, rule.layer, rule.within != 0);
    (0..).map_while(|at| rules.get(at)).map(of).collect()
}

#[test]
fn rules_that_go_on_are_those_of_all_sheets() {
    let (store, machine) = (Store::default(), Machine::default());
    for seed in 1..=60 {
        let mut random = Random::new(seed);
        let mut sheets: Vec<Used> = Vec::new();
        let mut rules = Rules::default();
        for turn in 0..80 {
            // Most come at one place, as where a library adds rule by rule.
            let at = match random.below(4) {
                0 => random.below(sheets.len() + 1),
                _ => sheets.len() - sheets.len() / 3,
            };
            let gone = random.of(&[0, 0, 0, 1]).min(sheets.len() - at);
            let new = used(&store, &mut random, turn);
            sheets.splice(at..at + gone, [new]);
            rules = Rules::after(&rules, &sheets, &machine);
            let anew = Rules::new(&sheets, &machine);
            assert_eq!(all(&rules), all(&anew), "seed {seed}, turn {turn}");
            assert_eq!(rules.len(), anew.len(), "seed {seed}, turn {turn}");
            assert!(rules.rows().count() <= 12, "seed {seed}, turn {turn}");
        }
    }
}

/// One rule after the other costs no more than a few rows of rules made, however many there are.
#[test]
fn a_rule_that_comes_has_few_others_read_again() {
    let (store, machine) = (Store::default(), Machine::default());
    let read = |css: String| {
        let read = Reader::new(false).step(css.as_bytes(), &store, &mut Work::new(u32::MAX));
        let Poll::Ready(sheet) = read else {
            unreachable!("it rests with work left");
        };
        Used::whole(Origin::Author, Arc::new(sheet), None)
    };
    let one = |i| read(format!(".c{i} {{ top: {i}px }}"));
    let large = |of: &str| {
        read(
            (0..500)
                .map(|i| format!(".{of}{i} {{ top: 1px }}"))
                .collect(),
        )
    };
    let mut sheets = vec![large("a"), large("b")];
    let mut rules = Rules::new(&sheets, &machine);
    let mut made = 0;
    for i in 0..1000 {
        sheets.insert(sheets.len() - 1, one(i));
        let new = Rules::after(&rules, &sheets, &machine);
        made += new.made_since(&rules);
        rules = new;
    }
    // Each of the 2000 is read about as often as the number of rules doubles.
    assert!(made < 2000 * 12, "{made} rules were read");
}
