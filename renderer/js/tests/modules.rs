//! Modules and what they print, straight through and with a rest and a fork at every instruction. Every expected line is what
//! Chrome 159.0.8154.112 prints for the same files.

use renderer_base::{Text, Work};
use renderer_compile::compiler::{Compiler, Step};
use renderer_content::source::Entry;
use renderer_heap::{Value, World};
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::store::Store;
use renderer_js::text;
use renderer_js::{finish, finish_within, heap};
use std::sync::Arc;

type Files<'a> = &'a [(&'a str, &'a str)];

/// Makes the module of a file and of those that it asks for.
fn load(interpreter: &Interpreter<'_>, world: &mut World, files: Files<'_>, first: &str) -> Value {
    let store = interpreter.store;
    let mut wanted = vec![first.to_owned()];
    let mut made = Vec::new();
    while let Some(at) = wanted.pop() {
        let path = world.anchor();
        let mem = &mut world.mem;
        let name = store.name(&at);
        if interpreter.kept_module(mem, path, name).is_some() {
            continue;
        }
        let file = files.iter().find(|file| file.0 == at).expect("a file");
        let mut compiler = Compiler::text(Arc::new(Text::from(file.1)), Entry::Module);
        let code = loop {
            match compiler.step(store, &mut Work::new(1000)) {
                Step::More => {}
                Step::Done(code) => break code,
                Step::Wrong(error) => panic!("{at}: {error:?}"),
                Step::Gap(gap) => panic!("{at}: {}", gap.what),
            }
        };
        let module = interpreter.new_module(mem, code, Value::name(name.0), Value::NULL);
        interpreter.keep_module(mem, path, name, module);
        let requests = interpreter.requests_of(mem, module);
        wanted.extend(requests.iter().map(|r| store.text(r.specifier).to_string()));
        made.push(module);
    }
    let path = world.anchor();
    let mem = &mut world.mem;
    for module in made {
        for (i, request) in interpreter.requests_of(mem, module).iter().enumerate() {
            let other = interpreter.kept_module(mem, path, request.specifier);
            interpreter.answer_request(mem, module, i as u32, other.expect("made before"));
        }
    }
    let first = interpreter.kept_module(mem, path, store.name(first));
    first.expect("made before")
}

fn run(files: Files<'_>, rests: bool) -> Vec<String> {
    let store = Store::new();
    let mut world = World::new(&heap(1 << 32));
    let mut interpreter = Interpreter::new(&store);
    let path = interpreter.path(&mut world.mem);
    world.set_anchor(path);
    let first = load(&interpreter, &mut world, files, "./m.js");
    interpreter.enter_module(&mut world.mem, &mut world.stack, path, first);
    loop {
        let end = if rests {
            finish_within(&mut interpreter, &mut world, 1, 1)
        } else {
            Some(finish(&mut interpreter, &mut world, 1000))
        };
        match end {
            None => {
                let fork = world.fork();
                drop(world.switch(fork));
            }
            Some(Rest::Done(_)) => {
                let path = world.anchor();
                let Some(wanted) = interpreter.take_import(&mut world.mem, path) else {
                    break;
                };
                let specifier = text::whole(&store, &world.mem, wanted.specifier).to_string();
                let module = load(&interpreter, &mut world, files, &specifier);
                let (mem, stack) = (&mut world.mem, &mut world.stack);
                interpreter.enter_import(mem, stack, path, wanted.promise, Ok(module));
            }
            Some(Rest::Thrown(error)) => {
                interpreter
                    .printed
                    .push(interpreter.show(&world.mem, error));
                break;
            }
            Some(end) => panic!("{end:?}"),
        }
    }
    let path = world.anchor();
    let first = interpreter.kept_module(&world.mem, path, store.name("./m.js"));
    if let Some(Err(error)) = interpreter.outcome(&world.mem, first.expect("made before")) {
        interpreter
            .printed
            .push(interpreter.show(&world.mem, error));
    }
    let printed = interpreter.printed.join("\n");
    printed.split('\n').map(str::to_owned).collect()
}

fn check(files: Files<'_>, expected: &[&str]) {
    assert_eq!(run(files, false), expected, "straight through");
    assert_eq!(
        run(files, true),
        expected,
        "with a fork at every instruction"
    );
}

#[test]
fn a_namespace_shows_what_a_module_exports() {
    check(
        &[
            (
                "./m.js",
                r#"import * as n from "./a.js";
            import def, {q, setq, r} from "./a.js";
            print(Object.keys(n), Object.prototype.toString.call(n), def, q, r); setq(7);
            print(q, r, n.q); function t(f){try{print('ok',f())}catch(e){print(String(f).slice(4),e)}}
t(()=>n.q=1);t(()=>delete n.q);t(()=>delete n.zz);t(()=>n.zz=1);t(()=>Object.defineProperty(n,'q',{value:2}));t(()=>Object.defineProperty(n,'q',{value:7})===n);t(()=>Object.defineProperty(n,'zz',{value:7}));t(()=>Object.freeze(n));t(()=>Object.seal(n)===n);t(()=>Object.isSealed(n));t(()=>Object.isFrozen(n));t(()=>Object.setPrototypeOf(n,{}));t(()=>Object.setPrototypeOf(n,null)===n);t(()=>n.x);t(()=>JSON.stringify(Object.getOwnPropertyDescriptors(n)));t(()=>n+'');t(()=>'x' in n);t(()=>q=5);t(()=>q++);t(()=>n=1);t(()=>n());t(()=>q());t(()=>def.foo.bar);t(()=>w);let w=1;t(()=>typeof this);t(()=>JSON.stringify(n));t(()=>{for(var k in n)print(k)});
print(Object.keys(import.meta)[0], Object.getPrototypeOf(import.meta), import.meta===import.meta);
import('./a.js',5).catch(e=>print(1,e));
            import('./a.js',{with:5}).catch(e=>print(2,e));
            import('./a.js',{with:{type:5}}).catch(e=>print(3,e));
            import({toString(){throw 6}}).catch(e=>print(5,e));
            import(Symbol()).catch(e=>print(6,e));
            import('./a.js').then(m=>print(7,m===n, m.default));
            print('sync end');
            await 1;
            print('after await');"#,
            ),
            (
                "./a.js",
                r#"export * from "./b.js";
            export * from "./c.js";
            export let q = 1;
            export default 5;
            export function setq(v) { q = v }
            export { q as r }"#,
            ),
            ("./b.js", r#"export let x = 1, y = 2;"#),
            ("./c.js", r#"export let x = 3;"#),
        ],
        &[
            "default,q,r,setq,y [object Module] 5 1 1",
            "7 7 7",
            "n.q=1 TypeError: Cannot assign to property 'q' of [object Module]",
            "delete n.q TypeError: Cannot delete property 'q' of [object Module]",
            "ok true",
            "n.zz=1 TypeError: Cannot assign to property 'zz' of [object Module]",
            "Object.defineProperty(n,'q',{value:2}) TypeError: Cannot redefine property: q",
            "ok true",
            "Object.defineProperty(n,'zz',{value:7}) TypeError: Cannot redefine property: zz",
            "Object.freeze(n) TypeError: Cannot redefine property: default",
            "ok true",
            "ok true",
            "ok false",
            "Object.setPrototypeOf(n,{}) TypeError: [object Module] is not extensible",
            "ok true",
            "ok undefined",
            "ok {\"default\":{\"value\":5,\"writable\":true,\"enumerable\":true,\"configurable\":false},\"q\":{\"value\":7,\"writable\":true,\"enumerable\":true,\"configurable\":false},\"r\":{\"value\":7,\"writable\":true,\"enumerable\":true,\"configurable\":false},\"setq\":{\"writable\":true,\"enumerable\":true,\"configurable\":false},\"y\":{\"value\":2,\"writable\":true,\"enumerable\":true,\"configurable\":false}}",
            "n+'' TypeError: Cannot convert object to primitive value",
            "ok false",
            "q=5 TypeError: Assignment to constant variable.",
            "q++ TypeError: Assignment to constant variable.",
            "n=1 TypeError: Assignment to constant variable.",
            "n() TypeError: n is not a function",
            "q() TypeError: q is not a function",
            "def.foo.bar TypeError: Cannot read properties of undefined (reading 'bar')",
            "w ReferenceError: Cannot access 'w' before initialization",
            "ok undefined",
            "ok {\"default\":5,\"q\":7,\"r\":7,\"y\":2}",
            "default",
            "q",
            "r",
            "setq",
            "y",
            "ok undefined",
            "url null true",
            "sync end",
            "1 TypeError: The second argument to import() must be an object",
            "2 TypeError: The 'with' option must be an object",
            "3 TypeError: Import attribute value must be a string",
            "5 6",
            "6 TypeError: Cannot convert a Symbol value to a string",
            "after await",
            "7 true 5",
        ],
    );
}

#[test]
fn modules_run_once_and_in_order() {
    check(
        &[
            (
                "./m.js",
                r#"print("m");
            import "./a.js";
            import {b, late} from "./b.js";
            import "./a.js";
            print("m", b, late());"#,
            ),
            (
                "./a.js",
                r#"import {b} from "./b.js";
            import * as self from "./a.js";
            export function f() { return "f" + b }
            export const a = 1;
            print("a", b, self.a);
            export * as deep from "./b.js";
            export default function () { }"#,
            ),
            (
                "./b.js",
                r#"import {f, a} from "./a.js";
            import * as ns from "./a.js";
            export let b = "b";
            export let late = () => a + f() + ns.default.name + ns.deep.b;
            try { a } catch (e) { print(e) }
            try { ns.a } catch (e) { print(e) }
            print("b", typeof f, f === ns.f);"#,
            ),
        ],
        &[
            "ReferenceError: Cannot access 'a' before initialization",
            "ReferenceError: Failed to read the 'a' property from 'Module': Cannot access 'a' before initialization",
            "b function true",
            "a b 1",
            "m",
            "m b 1fbdefaultb",
        ],
    );
}

#[test]
fn an_await_at_the_top_holds_what_asks_for_it() {
    check(
        &[
            (
                "./m.js",
                r#"import {a} from "./a.js";
            import "./c.js";
            import {b} from "./b.js";
            print("m", a, b);
            await null;
            print("m end");
            await Promise.reject(new Error("late"));"#,
            ),
            (
                "./a.js",
                r#"print("a");
            await 1;
            print("a 1");
            await 2;
            export let a = 3;
            print("a end");"#,
            ),
            (
                "./b.js",
                r#"print("b");
            export let b = await Promise.resolve("bb");
            print("b end"); Promise.resolve().then(() => print("job"));"#,
            ),
            (
                "./c.js",
                r#"import "./a.js";
            print("c")"#,
            ),
        ],
        &[
            "a",
            "b",
            "a 1",
            "b end",
            "a end",
            "job",
            "c",
            "m 3 bb",
            "m end",
            "Error: late",
        ],
    );
}

#[test]
fn a_name_that_no_module_gives_is_refused() {
    check(
        &[
            (
                "./m.js",
                r#"import "./a.js";
            print("never");
            import {nope} from "./b.js";"#,
            ),
            ("./a.js", r#"print("never")"#),
            ("./b.js", r#"export let x"#),
        ],
        &["SyntaxError: The requested module './b.js' does not provide an export named 'nope'"],
    );
}

#[test]
fn two_stars_that_give_a_name_conflict() {
    check(
        &[
            (
                "./m.js",
                r#"import {x} from "./a.js";
            print(x)"#,
            ),
            (
                "./a.js",
                r#"export * from "./b.js";
            export * from "./c.js""#,
            ),
            ("./b.js", r#"export let x"#),
            ("./c.js", r#"export let x"#),
        ],
        &[
            "SyntaxError: The requested module './a.js' contains conflicting star exports for name 'x'",
        ],
    );
}

#[test]
fn a_name_that_goes_round_is_refused() {
    check(
        &[
            (
                "./m.js",
                r#"import {z} from "./a.js";
            print(z)"#,
            ),
            ("./a.js", r#"export {z} from "./b.js""#),
            ("./b.js", r#"export {z} from "./a.js""#),
        ],
        &["SyntaxError: Detected cycle while resolving name 'z' in './b.js'"],
    );
}

#[test]
fn import_gives_a_namespace_or_why_not() {
    check(
        &[
            (
                "./m.js",
                r#"let n = import("./a.js");
            print(n);
            let m = await n;
            print(m.default, m === await import("./a.js"));
            for (let i = 0; i < 2; i++) await import("./b.js").catch(e => print(e));
            await import("./c.js").catch(e => print(e));
            export let mine = 1;
            print((await import("./m2.js")).mine);"#,
            ),
            (
                "./a.js",
                r#"print("a");
            export default "d""#,
            ),
            ("./b.js", r#"print("b"); throw new Error("no")"#),
            ("./c.js", r#"import {x} from "./b.js""#),
            (
                "./m2.js",
                r#"export * from "./a.js";
            await 0;
            export let mine = 2"#,
            ),
        ],
        &[
            "[object Promise]",
            "a",
            "d true",
            "b",
            "Error: no",
            "Error: no",
            "SyntaxError: The requested module './b.js' does not provide an export named 'x'",
            "2",
        ],
    );
}

#[test]
fn a_graph_fails_with_the_first_that_throws() {
    check(
        &[
            (
                "./m.js",
                r#"import "./a.js";
            import "./b.js";
            print("never")"#,
            ),
            (
                "./a.js",
                r#"print("a");
            await 1;
            print("a end"); throw new TypeError("a")"#,
            ),
            (
                "./b.js",
                r#"import "./c.js";
            print("b");
            import("./a.js").catch(e => print("again", e))"#,
            ),
            ("./c.js", r#"print("c")"#),
        ],
        &["a", "c", "b", "a end", "again TypeError: a", "TypeError: a"],
    );
}
