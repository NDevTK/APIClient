//! Scripts that ask something of a text from outside, and the texts the solver finds for each answer. Every path that says it
//! was given no answer is run once more as a page runs: with its texts from the start and nobody to ask.

use renderer_base::Work;
use renderer_compile::compiler;
use renderer_heap::World;
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::machine;
use renderer_js::store::Store;
use renderer_js::unknown::Path;
use renderer_solver::{Counts, End, Explorer, Waits};

fn explore(source: &str, quantum: u32) -> (Vec<End>, Counts) {
    let store = Store::new();
    let code = compiler::compile(&store, source).expect("a script that is read");
    let mut explorer = Explorer::new(&store, code);
    while !matches!(explorer.turn(quantum), Waits::Nothing | Waits::Again(4..)) {}
    (explorer.ended, explorer.counts)
}

/// What the script prints that finds these texts, its questions answered by its own operations.
fn page(store: &Store, code: u32, held: &[(String, String)]) -> Vec<String> {
    let mut world = World::new(&renderer_js::heap());
    let mut interpreter = Interpreter::new(store);
    interpreter.asks_sources = true;
    let path = interpreter.path(&mut world.mem);
    world.set_anchor(path);
    interpreter.enter(&mut world.mem, &mut world.stack, path, code);
    loop {
        let path = world.anchor::<Path>();
        match interpreter.run(
            &mut world.mem,
            &mut world.stack,
            path,
            &mut Work::new(1 << 20),
        ) {
            Rest::Quantum => {}
            Rest::Full => world.collect(),
            Rest::Missing(code) => renderer_js::make(store, code, 1 << 20),
            Rest::Source { source, .. } => {
                let source = store.text(source).to_string();
                let (_, text) = held
                    .iter()
                    .find(|held| held.0 == source)
                    .expect("a source it read before");
                machine::give(
                    &mut world.stack,
                    renderer_heap::Value::name(store.name(text).0),
                );
            }
            Rest::Fork { likely, .. } => {
                world
                    .mem
                    .edit(path)
                    .answer(likely.expect("a text answers every question about it"));
            }
            Rest::Done(_) | Rest::Thrown(_) => return interpreter.printed,
        }
    }
}

/// Every path of the script that was given no answer, as what it held and what it printed, in order; and the counts.
fn solve(source: &str) -> (Vec<(String, String)>, Counts, usize) {
    let (ends, counts) = explore(source, 1000);
    for quantum in [1, 7] {
        // A search that has not ended when its arm's turn comes lets the arm run with its answer given, and a path found from
        // there can end before the arm's own text is found and leads to it once more.
        let [other, same] = [explore(source, quantum).0, ends.clone()].map(|mut ends| {
            ends.retain(|end| end.given == 0);
            ends.sort_by_key(|end| end.printed.clone());
            ends.dedup();
            ends
        });
        assert_eq!(other, same, "in turns of {quantum}");
    }
    let given = ends.iter().filter(|end| end.given > 0).count();
    let store = Store::new();
    let code = compiler::compile(&store, source).expect("a script that is read");
    let mut free = Vec::new();
    for end in ends.iter().filter(|end| end.given == 0) {
        assert_eq!(
            page(&store, code, &end.held),
            end.printed,
            "a page that finds {:?}",
            end.held
        );
        let held: Vec<_> = end.held.iter().map(|(_, text)| text.as_str()).collect();
        free.push((held.join(" "), end.printed.join(" / ")));
    }
    free.sort();
    (free, counts, given)
}

fn check(source: &str, expected: &[(&str, &str)], solved: u32) {
    let (free, counts, given) = solve(source);
    let expected: Vec<_> = expected
        .iter()
        .map(|(held, printed)| (held.to_string(), printed.to_string()))
        .collect();
    assert_eq!(free, expected, "{counts:?}");
    assert_eq!(
        (counts, given),
        (
            Counts {
                solved,
                ..Counts::default()
            },
            0
        )
    );
}

#[test]
fn both_arms_of_a_comparison_run_with_a_text_that_leads_there() {
    check(
        "var h = unknown('location.hash', '#home'), page = h.slice(1);
        if (page === 'admin') print('admin', h); else print('other', h);",
        &[
            ("#admin", "admin unknown(location.hash) #admin"),
            ("#home", "other unknown(location.hash) #home"),
        ],
        1,
    );
}

#[test]
fn a_part_is_solved_with_all_that_was_asked_before() {
    check(
        "var h = unknown('location.hash', '#xy=7');
        if (h.slice(0, 4) === '#id=') {
          var id = h.slice(4);
          if (id === 'new') print('new'); else if ('item-' + id == 'item-42') print('item'); else print('some');
        } else print('no id');",
        &[("#id=42", "item"), ("#id=7", "some"), ("#id=new", "new"), ("#xy=7", "no id")],
        3,
    );
}

#[test]
fn a_loop_over_a_text_is_solved_unit_by_unit() {
    check(
        "var h = unknown('location.hash', '?????'), n = 0;
        while (n < 3 && h.slice(n, n + 1) === 'key'.slice(n, n + 1)) n++;
        print(n);",
        &[
            ("?????", "0"),
            ("k????", "1"),
            ("ke???", "2"),
            ("key??", "3"),
        ],
        3,
    );
}

#[test]
fn two_sources_are_solved_each_from_its_own_read() {
    check(
        "var a = unknown('a', '1'); if (a === 'x') print('ax');
        var b = unknown('b', '2'); if (b === 'y') print('by', a);",
        &[
            ("1 2", ""),
            ("1 y", "by unknown(a) 1"),
            ("x 2", "ax"),
            ("x y", "ax / by unknown(a) x"),
        ],
        3,
    );
}

/// Joined with what the page puts before it no text is the other: the arm is not run at all.
#[test]
fn an_arm_no_text_leads_to_is_not_run() {
    let source = "var h = unknown('h', 'a'); if ('id=' + h === 'name') print('never'); else print('always');";
    let (free, counts, given) = solve(source);
    assert_eq!(free, [("a".into(), "always".into())]);
    assert_eq!(
        (counts, given),
        (
            Counts {
                proven: 1,
                ..Counts::default()
            },
            0
        )
    );
}

/// A question the domain does not hold is no proof: the arm runs with its answer given.
#[test]
fn an_arm_without_a_text_runs_all_the_same() {
    let source = "var h = unknown('h', 'b'); if (h < 'aa') print('before'); else print('behind');";
    let (ends, counts) = explore(source, 1000);
    let printed: Vec<_> = ends
        .iter()
        .map(|end| (end.given, end.printed.concat()))
        .collect();
    assert_eq!(printed, [(0, "behind".into()), (1, "before".into())]);
    assert_eq!(
        counts,
        Counts {
            given: 1,
            ..Counts::default()
        }
    );
}

/// A cut that took all there was takes less of a longer text: that no text is both proves nothing.
#[test]
fn a_cut_that_took_all_proves_nothing() {
    let source = "var h = unknown('h', '#id=');
        if (h.slice(0, 4) === '#id=') { if (h === '#id=5') print('five'); else print('id'); } else print('no id');";
    let (free, counts, given) = solve(source);
    let printed: Vec<_> = free.iter().map(|(_, printed)| &printed[..]).collect();
    assert_eq!(printed, ["no id", "id", "five"], "{free:?}");
    assert_eq!((counts.proven, given), (0, 0));
}

/// A question of the whole text is solved from an empty one.
#[test]
fn an_empty_text_is_solved() {
    check(
        "var h = unknown('h', ''); if (h) { if ('#' + h === '#a') print('a'); else print('some'); } else print('none');",
        &[("", "none"), ("a", "a"), ("b", "some")],
        2,
    );
}

/// The cut took nothing, so that nothing says yet where its units would be: the first text shows it.
#[test]
fn a_cut_that_took_nothing_is_solved_by_a_second_text() {
    let source = "var h = unknown('h', ''); if (h.slice(1) === 'admin') print('admin'); else print('other');";
    let (free, counts, given) = solve(source);
    assert_eq!(
        free,
        [
            ("".into(), "other".into()),
            ("aadmin".into(), "admin".into())
        ]
    );
    assert_eq!((counts.solved, counts.strayed, given), (1, 1, 0));
}

/// Small scripts by chance, each run as a page on every short text: what a page can print, some path of the solver prints too,
/// and one it was given no answer on where it says it left nothing open.
#[test]
fn no_path_a_page_can_take_is_missing() {
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    let mut pick = |of: &[&str]| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        of[(state >> 33) as usize % of.len()].to_string()
    };
    let texts: Vec<String> = (0..=4u32)
        .flat_map(|len| (0..3u32.pow(len)).map(move |n| (len, n)))
        .map(|(len, n)| (0..len).map(move |i| char::from(b'a' + (n / 3u32.pow(i) % 3) as u8)))
        .map(Iterator::collect)
        .collect();
    let (mut paths, mut proven) = (0, 0);
    for _ in 0..100 {
        let example = pick(&["", "a", "b", "ab", "abc", "ca"]);
        let mut source = format!("var h = unknown('h', '{example}'), s = '';\n");
        for i in 0..3 {
            let text = pick(&[
                "h",
                "h",
                "'a' + h",
                "h + 'b'",
                "h.slice(0, 1)",
                "h.slice(1)",
                "h.slice(-1)",
                "h.slice(1, 3) + 'c'",
            ]);
            let other = pick(&["''", "'a'", "'b'", "'ab'", "'bc'", "'abc'", "'aab'", "'bb'"]);
            let how = pick(&["===", "===", "!=="]);
            let asked = match &pick(&["compare", "compare", "compare", "truth"])[..] {
                "truth" => text,
                _ => format!("{text} {how} {other}"),
            };
            let early = pick(&["", "", "print(s); "]);
            source += &format!("if ({asked}) {{ s += '{i}'; {early}}}\n");
        }
        source += "print(s);";
        let (ends, counts) = explore(&source, 1000);
        proven += counts.proven;
        let store = Store::new();
        let code = compiler::compile(&store, &source).expect("a script that is read");
        for text in &texts {
            let printed = page(&store, code, &[("h".into(), text.clone())]);
            let found = ends
                .iter()
                .any(|end| end.printed == printed && (end.given == 0 || counts.given > 0));
            assert!(
                found,
                "a page that finds {text:?} prints {printed:?}: {counts:?} {ends:?}\n{source}"
            );
            paths += 1;
        }
        for end in ends.iter().filter(|end| end.given == 0) {
            assert_eq!(
                page(&store, code, &end.held),
                end.printed,
                "{end:?}\n{source}"
            );
        }
    }
    assert!(paths > 10_000 && proven > 30, "{paths} {proven}");
}
