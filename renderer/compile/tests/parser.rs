//! What the parser says of a text beyond whether it is one, which test262 asks (`examples/syntax.rs`).

use renderer_base::{Text, Work};
use renderer_compile::lexer::SyntaxError;
use renderer_compile::parser::Parser;
use renderer_content::source::{Around, Entry};
use renderer_content::store::{Name, Store};
use renderer_content::tree::{Declared, Exported, Meaning, Node, Tree};
use std::sync::Arc;

/// The tree, and in how many steps of the given work it was read.
fn read(store: &Store, source: &str, entry: Entry, work: u32) -> Result<(Tree, u32), SyntaxError> {
    let text = Arc::new(Text::from(source));
    assert!(matches!(&*text, Text::Latin1(_)), "a source of bytes");
    let mut parser = Parser::<u8>::new(text, entry);
    let mut steps = 1;
    while !parser.step(store, &mut Work::new(work))? {
        steps += 1;
    }
    Ok((parser.take_tree(), steps))
}

fn script(source: &str) -> (Tree, Store) {
    let store = Store::new();
    let tree = read(&store, source, Entry::Script, 1_000_000)
        .expect(source)
        .0;
    (tree, store)
}

fn refused(source: &str, entry: Entry) -> String {
    let store = Store::new();
    match read(&store, source, entry, 1_000_000) {
        Ok(_) => panic!("{source} was taken"),
        Err(error) => format!("{}: {}", error.at, error.reason),
    }
}

/// The identifiers of the source in its order, each with what it names: `?` where it has to ask first, then the
/// place its binding was declared at, or `free`.
fn names(source: &str) -> String {
    let (tree, store) = script(source);
    let mut found: Vec<(u32, String)> = Vec::new();
    for (node, place) in tree.nodes.iter().zip(&tree.places) {
        let Node::Identifier { name, meaning } = node else {
            continue;
        };
        let spelled = store.text(*name).to_string();
        if !source[*place as usize..].starts_with(&spelled) {
            continue;
        }
        let bound = |b: u32| {
            let binding = &tree.bindings[b as usize];
            let mut marks = String::new();
            if binding.captured {
                marks.push('c');
            }
            if binding.early {
                marks.push('e');
            }
            format!("{:?}{marks}", binding.declared)
        };
        let says = match *meaning {
            Meaning::Free => "free".to_owned(),
            Meaning::AskedFree => "?free".to_owned(),
            Meaning::Binding(b) => bound(b),
            Meaning::AskedBinding(b) => format!("?{}", bound(b)),
        };
        found.push((*place, format!("{spelled}:{says}")));
    }
    found.sort();
    found.dedup();
    let words: Vec<String> = found.into_iter().map(|(_, says)| says).collect();
    words.join(" ")
}

#[test]
fn an_identifier_names_the_innermost_binding() {
    assert_eq!(
        names("let a = 1; { let a = 2; a; } b;"),
        "a:Let a:Let a:Let b:free"
    );
    assert_eq!(
        names("function f(a, b) { var c = a; return () => b + c; }"),
        "f:free a:Parameter b:Parameterc c:Varc a:Parameter b:Parameterc c:Varc"
    );
    assert_eq!(
        names("(a, b = a) => a + b"),
        "a:Parametere b:Parametere a:Parametere a:Parametere b:Parametere"
    );
    assert_eq!(names("(a, b)"), "a:free b:free");
    assert_eq!(
        names("try {} catch (e) { var e = 1; e; }"),
        "e:Caught e:Caught e:Caught"
    );
}

#[test]
fn a_binding_that_may_be_read_too_early_says_so() {
    assert_eq!(names("{ a; let a = 1; }"), "a:Lete a:Lete");
    assert_eq!(names("{ let a = a; }"), "a:Lete a:Lete");
    assert_eq!(names("{ let a = 1; a; }"), "a:Let a:Let");
    assert_eq!(names("{ let a = 1; () => a; }"), "a:Letce a:Letce");
    assert_eq!(
        names("switch (0) { case 0: let a = 1; case 1: a; }"),
        "a:Lete a:Lete"
    );
    assert_eq!(names("for (let a of a) a;"), "a:Lete a:Lete a:Lete");
    assert_eq!(
        names("function f(a = b, b) {}"),
        "f:free a:Parameter b:Parametere b:Parametere"
    );
}

#[test]
fn a_name_asks_where_an_object_or_an_eval_may_have_it() {
    assert_eq!(
        names("function f(a) { with (o) { let b; a; b; } }"),
        "f:free a:Parameter o:free b:Let a:?Parameter b:Let"
    );
    assert_eq!(
        names("function f(a) { { let b; eval('') } a; c; }"),
        "f:free a:Parameterc b:Letc eval:?free a:Parameterc c:?free"
    );
    assert_eq!(
        names("function f(a) { 'use strict'; eval(''); a; c; }"),
        "f:free a:Parameterc eval:free a:Parameterc c:free"
    );
}

#[test]
fn a_function_of_a_block_is_copied_out_unless_a_declaration_forbids_it() {
    let copied = |source| {
        let (tree, _) = script(source);
        tree.hoists.iter().map(|h| h.to != 0).collect::<Vec<_>>()
    };
    assert_eq!(copied("{ function f() {} } f;"), [true]);
    assert_eq!(
        copied("function g() { { function f() {} } return f; }"),
        [true]
    );
    assert_eq!(
        copied("function g(f) { { function f() {} } return f; }"),
        [false]
    );
    assert_eq!(copied("{ let f; { function f() {} } }"), [false]);
    assert_eq!(copied("let f; { function f() {} }"), [false]);
    assert_eq!(copied("try {} catch (f) { { function f() {} } }"), [true]);
    assert_eq!(
        copied("try {} catch ([f]) { { function f() {} } }"),
        [false]
    );
    assert_eq!(copied("{ function f() {} function f() {} }"), [true]);
    assert_eq!(copied("'use strict'; { function f() {} }"), [] as [bool; 0]);
    let (tree, _) = script("function g() { { function f() {} } return f; }");
    let kinds: Vec<Declared> = tree.bindings.iter().map(|b| b.declared).collect();
    assert_eq!(kinds, [Declared::BlockFunction, Declared::Var]);
}

const EVERYTHING: &str = r#"
    label: for (const [a, { b = 1, ...c }] of xs) { if (a) continue label; else break; }
    class A extends (class {}) { #x = 1; static y = this; static { this.z = A; } get #g() { return #x in this; }
        constructor(...r) { super(...r); this.#x = super.k; } async *m({ n }, o = n) { yield* o; await n; } }
    var f = async (p, { q } = {}) => p ?? q, g = async x => x, h = async(1, 2), { i, j: [k] } = o;
    switch (f) { case 1: { function late() {} } default: late: do {} while (i++ < 3) }
    try { throw `a${1 + `b${2}`}c`; } catch { } finally { with (o) delete k.l?.[m](n).p; }
    ({ a, [b]: c = 2, d: { e } } = o); [a, , ...b] = c; x = y => ({ z: /[/]\/(?<n>a+)/gi, 'w': 0x1F, 3n: 1_0.5e1 });
    new new X()(new.target_ ? 1 : 2, tag`\u{zz}${3}`); for (var u in v, w); for (;;) { debugger; break }
"#;

#[test]
fn a_rest_after_every_unit_of_work_changes_nothing() {
    let source = EVERYTHING.replace("new.target_ ", "a ");
    let store = Store::new();
    let read = |work| read(&store, &source, Entry::Script, work).expect("a script");
    let ((whole, one), (rested, many)) = (read(1_000_000), read(1));
    assert_eq!(one, 1);
    assert!(many > 1000, "{many} steps");
    assert_eq!(format!("{whole:?}"), format!("{rested:?}"));
}

#[test]
fn a_text_of_any_depth_is_read() {
    let deep = 50_000;
    let nested = |open: &str, middle: &str, close: &str| {
        format!("{}{middle}{}", open.repeat(deep), close.repeat(deep))
    };
    for source in [
        nested("(", "a", ")"),
        nested("[", "", "]"),
        nested("{", "", "}"),
        nested("(a, b = ", "1", ") => 1"),
        nested("function f() {", "", "}"),
        nested("a ? ", "1", " : 2"),
        nested("`${", "1", "}`"),
        nested("- ", "1", ""),
        nested("a ** ", "1", ""),
        nested("if (a) ", "1", ""),
        nested("x => ", "1", ""),
        format!("{} = 1", nested("[", "a", "]")),
        format!(
            "{};",
            nested("class { [", "1", "] }").replacen("class", "(class", 1) + ")"
        ),
    ] {
        script(&source);
    }
}

#[test]
fn a_text_is_read_as_what_it_is() {
    let eval = || Entry::Eval(Around::default());
    assert_eq!(
        refused("super.a", eval()),
        "0: 'super' keyword unexpected here"
    );
    assert_eq!(
        refused("new.target", eval()),
        "0: new.target expression is not allowed here"
    );
    let store = Store::new();
    let around = Entry::Eval(Around {
        super_property: true,
        new_target: true,
        privates: vec![store.name("x")],
        ..Around::default()
    });
    let source = "super.a; new.target; o.#x; class C { m() { return this.#x; } }";
    read(&store, source, around.clone(), 100).expect("what stands around it allows it");
    let error = read(&store, "o.#y", around, 100).expect_err("no such name");
    assert_eq!(
        error.reason,
        "Private field '#y' must be declared in an enclosing class"
    );
    assert_eq!(
        refused(
            "arguments",
            Entry::Eval(Around {
                no_arguments: true,
                ..Around::default()
            })
        ),
        "0: 'arguments' is not allowed in class field initializer or static initialization block"
    );

    let function = |parameters: &str, body: &str| {
        let head = format!("(function anonymous({parameters}\n");
        let entry = Entry::Function {
            parameters_end: head.len() as u32,
            site: None,
        };
        let store = Store::new();
        read(&store, &format!("{head}) {{\n{body}\n}})"), entry, 1000).map_err(|e| e.reason)
    };
    let (tree, _) = function("a, b", "return a + b").expect("a function");
    assert_eq!(tree.functions[1].length, 2);
    assert_eq!(
        function("a) { /*", "*/").expect_err("refused"),
        "Arg string terminates parameters early"
    );
    assert_eq!(
        function("", "}), (function () {").expect_err("refused"),
        "Unexpected token ')'"
    );
}

#[test]
fn a_module_says_what_it_asks_for_and_gives() {
    let store = Store::new();
    let source = "import d, { x as y } from 'a'; import * as n from 'a'; export * from 'b';
        export { y as default, n }; export const { p, q: [r] } = { s() { function t() {} } };
        export async function u() { class v {} }";
    let (tree, _) = read(&store, source, Entry::Module, 100).expect("a module");
    assert_eq!(tree.module.requests.len(), 2);
    assert_eq!(tree.module.imports.len(), 3);
    let text = |name: Name| store.text(name).to_string();
    let exports: Vec<String> = tree
        .module
        .exports
        .iter()
        .map(|e| match (e.name, e.what) {
            (Some(name), Exported::Local(local)) => format!("{}={}", text(name), text(local)),
            (name, _) => format!("{:?} from", name.map(text)),
        })
        .collect();
    assert_eq!(
        exports,
        ["None from", "default=y", "n=n", "p=p", "r=r", "u=u"]
    );
    assert_eq!(
        refused("export { a };", Entry::Module),
        "9: Export 'a' is not defined in module"
    );
    assert_eq!(
        refused("var a; export { a, a };", Entry::Module),
        "19: Duplicate export of 'a'"
    );
}
