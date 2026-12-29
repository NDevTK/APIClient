//! Many questions about a text from outside are few forks.

use renderer_content::code::Compare;
use renderer_heap::{Value, World};
use renderer_js::interpret::Interpreter;
use renderer_js::store::Store;
use renderer_js::unknown::{self, Question};
use renderer_js::{heap, pattern, questions, reads};

/// What a path is asked, one after the other, that answers as the text would, and what it then says of each name: whether it is
/// a word of the text, and at last whether the text is `a b`.
fn asked(example: &str, text: &str, names: &[&str]) -> (usize, Vec<bool>) {
    let store = Store::new();
    let mut world = World::new(&heap(1 << 30));
    let mem = &mut world.mem;
    let path = Interpreter::new(&store).path(mem);
    let value = |text: &str| Value::name(store.name(text).0);
    let v = unknown::from_outside(&store, mem, store.name("class"), value(example));
    let words = names.iter().map(|name| {
        let source = format!("(?:^|[ \\t]){name}(?:[ \\t]|$)");
        Question::Match(pattern::ready(&store, &source, ""), v, 0)
    });
    let whole = Question::Compare(Compare::StrictEqual, v, value("a b"));
    let all: Vec<_> = words.chain([whole]).collect();
    let all = all.into_iter().map(|question| {
        let likely = question.likely(&store, mem);
        (question, likely.expect("a text answers it"))
    });
    let all: Vec<_> = all.collect();
    for count in 0.. {
        let question = match questions::answers(&store, mem, &all) {
            Ok(answers) => return (count, answers),
            Err(question) => question,
        };
        let other = question.map(|of| if of == v { Some(value(text)) } else { Some(of) });
        let yes = other.and_then(|question| question.likely(&store, mem));
        mem.edit(path).answer(yes.expect("a text answers it"));
        assert_eq!(unknown::ask(&store, mem, path, question), yes);
    }
    unreachable!("a path has an end")
}

#[test]
fn names_that_no_text_has_are_one_question() {
    let names = ["x", "y", "z", "a", "b", "c"];
    // `a`, which the example has, and whether any of the others is there.
    assert_eq!(
        asked("a", "a", &names),
        (2, vec![false, false, false, true, false, false, false])
    );
    assert_eq!(
        asked("a", "q", &names),
        (2, vec![false, false, false, false, false, false, false])
    );
    // One of the others is: each is asked for itself.
    assert_eq!(
        asked("a", "a b", &names),
        (8, vec![false, false, false, true, true, false, true])
    );
}

/// URL §5.1 application/x-www-form-urlencoded parsing: a broken escape stays, of an unknown text as of a known one.
#[test]
fn a_form_is_decoded() {
    let store = Store::new();
    let mut world = World::new(&heap(1 << 30));
    let mem = &mut world.mem;
    let value = Value::name(store.name("a+b%26%zz").0);
    let shown = |mem: &_, v| renderer_js::text::whole(&store, mem, v).to_string();
    let known = reads::form(&store, mem, value);
    assert_eq!(shown(mem, known), "a b&%zz");
    let v = unknown::from_outside(&store, mem, store.name("q"), value);
    let v = reads::form(&store, mem, v);
    let example = unknown::example(mem, v).expect("a text has a decoding");
    assert_eq!(shown(mem, example), "a b&%zz");
    assert_eq!(unknown::holds(mem, v), unknown::Holds::ForEvery);
}
