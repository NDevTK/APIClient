//! A match in a world, against the same match over a list of its own, which chrome.mjs and test262.mjs compare with Chrome.

use renderer_base::{Text, Work};
use renderer_heap::{Mem, Value, World};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Environment, tag};
use renderer_js::store::Store;
use renderer_js::unknown::{self, Question};
use renderer_js::{matching, pattern, text};
use renderer_regexp::{Compiler, Match, Outcome, Program, Step};

fn compile(pattern: &str, flags: &str) -> Program {
    match Compiler::new(pattern.into(), flags.into()).step(&mut Work::new(1 << 30)) {
        Step::Done(program) => program,
        step => panic!("/{pattern}/{flags}: {step:?}"),
    }
}

/// The text in the forms a world may hold it in: a name, a cut of one, a short text, and a long one that was laid flat.
fn forms(store: &Store, mem: &mut Mem, of: &str) -> Vec<Value> {
    let units: Vec<u16> = of.encode_utf16().collect();
    let len = units.len() as u32;
    let name = |of: &str| Value::name(store.name(of).0);
    let around = name(&format!("<{of}>"));
    let mut forms = vec![name(of), text::cut(store, mem, around, 1, len)];
    if units.len() <= 60 {
        forms.push(text::short(mem, &units));
    }
    let filled = name(&"-".repeat(70));
    let long = text::join(store, mem, filled, name(of)).expect("short texts");
    if let Some(join) = text::in_pieces(store, mem, long) {
        let laying = text::lay(store, mem, join);
        while text::lay_next(store, mem, join, laying).is_some() {}
    }
    forms.push(text::cut(store, mem, long, 70, len));
    forms
}

#[test]
fn a_match_in_a_world_is_the_match() {
    let store = Store::new();
    let long = format!("{}c", "ab".repeat(400));
    for (pattern, flags, of) in [
        ("(a+)(b+)?c", "", "aabaabbac"),
        ("(?:(a+)(b+)?)+c", "", "aabaabbac"),
        ("(?<=(\\w)-)(\\d+)|x", "", "a-12"),
        ("(.)\\1", "iu", "\u{1F600}\u{1F600}"),
        ("\u{416}+", "i", "- \u{436}\u{416} -"),
        ("(?:(a)|b)*c", "", &long),
        ("^b", "", "ab"),
    ] {
        let (program, of_text) = (compile(pattern, flags), Text::from(of));
        let mut own = Match::new(0);
        let expected = own.step(&program, &of_text, &mut Work::new(1 << 30));
        let mut world = World::new(&renderer_js::heap(1 << 32));
        for form in 0..forms(&store, &mut world.mem, of).len() {
            let v = forms(&store, &mut world.mem, of)[form];
            let matching = matching::begin(&mut world.mem, 0);
            // What the world holds: a fork reclaims the rest.
            let (held, environment) = world.mem.make::<Environment>(2);
            environment.cells[0] = Value::handle::<{ tag::STATE }, _>(matching);
            environment.cells[1] = v;
            world.set_anchor(held);
            let mut left = Vec::new();
            let outcome = loop {
                let mut work = Work::new(3);
                let outcome =
                    matching::step(&store, &mut world.mem, matching, &program, v, &mut work);
                if outcome != Outcome::More {
                    break outcome;
                }
                if left.len() < 3 {
                    // Another world goes on with the match from here, later.
                    left.push(world.fork());
                }
            };
            let check = |world: &World, outcome| {
                assert_eq!(outcome, expected, "/{pattern}/{flags}");
                if outcome == Outcome::Found {
                    for group in 0..=program.groups {
                        let bounds = matching::group(&world.mem, matching, group);
                        assert_eq!(bounds, own.group(group), "/{pattern}/{flags} group {group}");
                    }
                }
            };
            check(&world, outcome);
            for other in left {
                let mine = world.switch(other);
                let mut work = Work::new(1 << 30);
                let outcome =
                    matching::step(&store, &mut world.mem, matching, &program, v, &mut work);
                check(&world, outcome);
                drop(world.switch(mine));
            }
        }
    }
}

/// Whether a pattern matches an unknown is a question like a comparison: asked once, and kept as a value that remembers it.
#[test]
fn a_match_of_an_unknown_is_a_question() {
    let store = Store::new();
    let pattern = store.pattern_of(store.name("^#\\d+$"), store.name(""));
    pattern::make(&store, pattern, 1);
    let mut world = World::new(&renderer_js::heap(1 << 32));
    let path = Interpreter::new(&store).path(&mut world.mem);
    let mem = &mut world.mem;
    let example = Value::name(store.name("#12").0);
    let h = unknown::from_outside(&store, mem, store.name("h"), example);
    let question = |v| Question::Match(pattern, v, 0);
    assert_eq!(
        unknown::answer(&store, mem, question(example), true),
        Value::FALSE
    );
    let kept = unknown::answer(&store, mem, question(h), true);
    assert_eq!(unknown::example(mem, kept), Some(Value::FALSE));
    assert_eq!(unknown::ask(&store, mem, path, Question::Truth(kept)), None);
    mem.edit(path).answer(true);
    assert_eq!(
        unknown::ask(&store, mem, path, Question::Truth(kept)),
        Some(true)
    );
    assert_eq!(unknown::ask(&store, mem, path, question(h)), Some(false));
    assert_eq!(
        unknown::ask(&store, mem, path, Question::Match(pattern, h, 1)),
        None
    );
}
