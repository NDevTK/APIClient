//! Scripts and what they print, run three ways that must not differ: in one go; with a rest after every instruction, a
//! trace at every rest and the frame written away and read back; and as two worlds of one fork taken at each rest in
//! turn. Every expected line is what the C engine prints, but for the wording of an error, which is V8's.

use renderer_base::Work;
use renderer_heap::World;
use renderer_js::interpret::{Interpreter, Rest};
use renderer_js::store::Store;
use renderer_js::{compiler, finish, heap};

fn begin(store: &Store, source: &str) -> (World, u32) {
    let code = compiler::compile(store, source).expect("a script that is read");
    let mut world = World::new(&heap());
    let interpreter = Interpreter::new(store);
    let realm = interpreter.realm(&mut world.mem);
    world.set_anchor(realm);
    interpreter.enter(&mut world.mem, &mut world.stack, realm, code);
    (world, code)
}

/// One instruction; whether the script has ended.
fn step(interpreter: &mut Interpreter<'_>, world: &mut World) -> bool {
    let mut work = Work::new(1);
    let realm = world.anchor();
    match interpreter.run(&mut world.mem, &mut world.stack, realm, &mut work) {
        Rest::Quantum | Rest::Full => false,
        Rest::Done(_) => true,
        Rest::Thrown(_) => panic!("the script threw"),
    }
}

fn check(source: &str, expected: &[&str]) {
    let store = Store::new();
    let (mut world, _) = begin(&store, source);
    let mut interpreter = Interpreter::new(&store);
    assert!(matches!(
        finish(&mut interpreter, &mut world, 1000),
        Rest::Done(_)
    ));
    assert_eq!(interpreter.printed, expected, "in one go");

    let (mut world, _) = begin(&store, source);
    let mut interpreter = Interpreter::new(&store);
    let mut spare = None;
    while !step(&mut interpreter, &mut world) {
        world.collect_all();
        // The world runs on as its own fork, and the side that was left is dropped at the next rest.
        let other = world.fork();
        spare = Some(world.switch(other));
    }
    drop(spare);
    assert_eq!(
        interpreter.printed, expected,
        "with a trace and a switch at every instruction"
    );

    let (mut world, _) = begin(&store, source);
    let (mut one, mut two) = (Interpreter::new(&store), Interpreter::new(&store));
    let mut other = Some(world.fork());
    let mut turn = 0u32;
    while !step(
        if turn.is_multiple_of(2) {
            &mut one
        } else {
            &mut two
        },
        &mut world,
    ) {
        turn += 1;
        if turn.is_multiple_of(7) {
            world.collect();
        }
        other = Some(world.switch(other.take().expect("the world not run")));
    }
    world.switch(other.expect("the world not run"));
    assert!(step(
        if turn.is_multiple_of(2) {
            &mut two
        } else {
            &mut one
        },
        &mut world
    ));
    assert_eq!(one.printed, expected, "the first of two worlds in turn");
    assert_eq!(two.printed, expected, "the second of two worlds in turn");
}

#[test]
fn errors_are_thrown_and_caught_at_any_depth() {
    check(
        "(function () {
            try { null.x } catch (e) { print(e) }
            try { undefinedName } catch (e) { print(e, typeof undefinedName) }
            try { (function g(n) { if (n == 0) throw { m: 'deep' }; g(n - 1) })(600) } catch (e) { print(e.m) }
            try { q; let q = 1 } catch (e) { print(e) }
            const k = 1; try { k = 2 } catch (e) { print(e) }
            try { k() } catch (e) { print(e) }
        })();",
        &[
            "TypeError: Cannot read properties of null (reading 'x')",
            "ReferenceError: undefinedName is not defined undefined",
            "deep",
            "ReferenceError: Cannot access 'q' before initialization",
            "TypeError: Assignment to constant variable.",
            "TypeError: 1 is not a function",
        ],
    );
}

#[test]
fn numbers_and_operators() {
    check(
        "var x = 1; x = x++ + ++x; print(x); var u; print(u === undefined, u == null, 0 || 'z', 0 ?? 'y', null ?? 'q', 1 && 2);
        do { x-- } while (x > 0); print(x);
        print(0.1 + 0.2, 1e21, 1 / 3, 1e-7, 123456789012, -0, 5 % 3, 7 / 2 | 0, -1 >>> 0, 1 << 31);
        print(2147483647 + 1, -2147483648 - 1, 65536 * 65536, 1 / 0, 0 / 0, 1 < 2 ? 'less' : 'more', !0, ~5, -(3));",
        &[
            "4",
            "true true z 0 q 2",
            "0",
            "0.30000000000000004 1e+21 0.3333333333333333 1e-7 123456789012 0 2 3 4294967295 -2147483648",
            "2147483648 -2147483649 4294967296 Infinity NaN less true -6 -3",
        ],
    );
}

#[test]
fn objects_grow_past_their_row_and_functions_have_their_properties() {
    check(
        "function A(a) { this.a = 1; this.b = 2; this.c = 3; this.d = 4 }
        var o = new A(); o.e = 5; o.f = 6; o.g = 7; o.h = 8; o.e = 50;
        print(o.a + o.b + o.c + o.d + o.e + o.f + o.g + o.h, o.z);
        print(A.length, A.name, A.prototype.constructor === A, typeof A, typeof o);
        A.prototype.m = function () { return this.h }; print(o.m()); A.extra = 9; print(A.extra, A.length);
        var a = [1, 2, 3, , 5]; a[5] = 6; for (let i = 0; i < a.length; i++) print(a[i]);",
        &["81 undefined", "1 A true function object", "8", "9 1", "1", "2", "3", "undefined", "5", "6"],
    );
}

#[test]
fn each_turn_of_a_loop_has_its_own_bindings() {
    check(
        "var fs = []; for (let i = 0; i < 5; i++) { if (i == 1) continue; if (i == 4) break; let j = i * 10; fs[fs.length] = () => i + j }
        print(fs.length, fs[0](), fs[1](), fs[2]());
        function counter() { let n = 0; return { up() { return ++n }, down: () => --n } }
        var c = counter(), d = counter(); c.up(); c.up(); d.down(); print(c.up(), d.up());
        { function inner() { return 'inner' } print(inner()) }",
        &["3 0 22 33", "3 0", "inner"],
    );
}
