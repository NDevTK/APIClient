//! The compiler as a machine: what it makes when, and that neither a rest nor another path's work before shows.

use renderer_base::{Text, Work};
use renderer_compile::compiler::{Compiler, Step, compile};
use renderer_content::code::{Code, Op};
use renderer_content::source::Entry;
use renderer_content::store::Store;
use std::sync::Arc;

const SOURCE: &str = "var total = 0;
function add(a, b) { while (a < b) { a = a + 1; total = total + a; } return total; }
var twice = function (f) { return function (x) { return f(f(x)); }; };
switch (add(1, 2)) { case 1: twice(add); default: total = { a: 1, b: [1, 2] }; }";

/// The code's number, and in how many steps of the given work it was made.
fn finish(store: &Store, mut compiler: Compiler, work: u32) -> (u32, u32) {
    let mut steps = 1;
    loop {
        match compiler.step(store, &mut Work::new(work)) {
            Step::More => steps += 1,
            Step::Done(code) => return (code, steps),
            step => panic!("the text is compiled: {step:?}"),
        }
    }
}

fn text(source: &str) -> Compiler {
    Compiler::text(Arc::new(Text::from(source)), Entry::Script)
}

fn says(code: &Code) -> String {
    format!("{:?} {:?} {}", code.ops, code.places, code.frame)
}

#[test]
fn a_function_is_made_when_it_is_asked_for() {
    let store = Store::new();
    let (first, _) = finish(&store, text(SOURCE), u32::MAX);
    let functions = store.source_of(first).0.tree.functions.len() as u32;
    assert_eq!(functions, 4);
    let made = || (first..first + functions).filter(|code| store.made(*code).is_some());
    assert_eq!(made().count(), 1);
    let (code, _) = finish(&store, Compiler::function(&store, first + 2), u32::MAX);
    assert_eq!((code, made().count()), (first + 2, 2));
}

#[test]
fn a_text_read_before_is_found_by_what_it_holds() {
    let store = Store::new();
    let (first, steps) = finish(&store, text(SOURCE), 10);
    let (again, fewer) = finish(&store, text(SOURCE), 10);
    assert_eq!(first, again);
    assert!(fewer * 10 < steps, "{fewer} steps after {steps}");
    let (other, _) = finish(&store, text(&format!("{SOURCE} ")), 10);
    assert_ne!(first, other);
    let entry = Entry::Eval(Default::default());
    let other = Compiler::text(Arc::new(Text::from(SOURCE)), entry);
    assert_ne!(first, finish(&store, other, 10).0);
}

#[test]
fn a_rest_after_every_unit_of_work_changes_no_code() {
    let (one, other) = (Store::new(), Store::new());
    let first = compile(&one, SOURCE).expect("a script");
    let (rested, steps) = finish(&other, text(SOURCE), 1);
    assert_eq!(first, rested);
    assert!(steps > 500, "{steps} steps");
    for code in first..first + 4 {
        finish(&one, Compiler::function(&one, code), u32::MAX);
        finish(&other, Compiler::function(&other, code), 1);
        assert_eq!(says(one.code(code)), says(other.code(code)));
    }
}

#[test]
fn an_instruction_knows_where_it_stands() {
    let store = Store::new();
    let source = "print(1 + x);\nif (a.b < y) throw late;";
    let code = store.code(compile(&store, source).expect("a script"));
    let at = |want: fn(&Op) -> bool| {
        let op = code.ops.iter().position(want).expect("such an instruction");
        &source[code.place(op as u32) as usize..][..4]
    };
    assert_eq!(at(|op| matches!(op, Op::Add { .. })), "+ x)");
    assert_eq!(at(|op| matches!(op, Op::GetProperty { .. })), "b < ");
    assert_eq!(at(|op| matches!(op, Op::JumpNotLess { .. })), "< y)");
    assert_eq!(at(|op| matches!(op, Op::Throw { .. })), "thro");
    assert_eq!(at(|op| matches!(op, Op::Call { .. })), "prin");
}

#[test]
fn what_is_not_built_is_named_where_the_text_needs_it() {
    let store = Store::new();
    let mut compiler = text("f();\nfor (var x of y) f(x);");
    match compiler.step(&store, &mut Work::new(u32::MAX)) {
        Step::Gap(gap) => assert_eq!(gap.at, 5),
        step => panic!("for-of is not built: {step:?}"),
    }
}
