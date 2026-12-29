//! cssom-1 §8.1 The CSS.escape() Method, css-conditional-5 §8 The CSS namespace, and the supports() function, and
//! css-properties-values-api-1 §4.1 The registerProperty() Function.
//!
//! Residual. Not covered: the other members of `CSS`: the numbers of CSS Typed OM, highlights. The next diffs build: each with what it is of.
//! Absence shows as: the members do not exist for a page.

use crate::member::thread;
use crate::style::tokenized;
use crate::{convert, exception, platform, window};
use renderer_base::Text;
use renderer_css::registered::{Refused, Registered, Syntax};
use renderer_css::sheet::Sheet;
use renderer_css::supports;
use renderer_dom::node::{Changes, Node};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::builtins::{self, Constant, Made, Native, Role, Run, Tables};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::native::{A, B, OWN};
use renderer_js::machine::{Next, Step};
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_js::property::{self, Key};
use renderer_js::realm::Intrinsic;
use renderer_js::store::{CONFIGURABLE, HIDDEN, PLAIN, Store};
use renderer_js::{need, text};
use std::sync::Arc;

/// Puts the namespace object on the global one.
pub fn namespace(tables: &mut Tables) {
    let home = tables.homes.len() as builtins::Home;
    tables.homes.push(Made {
        class: Class::Ordinary,
        above: Some(Intrinsic::ObjectPrototype as builtins::Home),
    });
    let methods = [
        ("escape", Run::Steps(0, escape)),
        ("supports", Run::Steps(0, is_supported)),
        ("registerProperty", Run::Steps(4, registers)),
    ];
    for (name, run) in methods {
        tables
            .natives
            .push(Native::of(home, name, 1, run).role(Role::Fixed(PLAIN)));
    }
    let global = Intrinsic::Global as builtins::Home;
    tables
        .constants
        .push((global, "CSS", Constant::Home(home), HIDDEN));
    tables
        .constants
        .push((home, "@@toStringTag", Constant::Text("CSS"), CONFIGURABLE));
}

/// None once there is an argument.
fn lacks(s: &mut Step<'_, '_>, name: &str) -> Option<Next> {
    (s.count() == 0).then(|| {
        s.type_error(&format!(
            "Failed to execute '{name}' on 'CSS': 1 argument required, but only 0 present."
        ))
    })
}

fn escape(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return lacks(s, "escape").unwrap_or_else(|| convert::text_in(s, A, 1));
    }
    let store = s.interpreter.store;
    let mut escaped = Vec::new();
    let units = text::units(store, s.mem, s.at(A));
    renderer_css::serialize::identifier(units.into_iter(), &mut escaped);
    Next::Return(text::of_units(s.mem, &escaped))
}

fn is_supported(s: &mut Step<'_, '_>) -> Next {
    let two = s.count() > 1;
    match s.stage() {
        0 => return lacks(s, "supports").unwrap_or_else(|| convert::text_in(s, A, 1)),
        1 if two => return convert::text_in(s, B, 2),
        _ => {}
    }
    let store = s.interpreter.store;
    let first = text::whole(store, s.mem, s.at(A));
    let holds = if two {
        let value = text::whole(store, s.mem, s.at(B));
        let name: Vec<u16> = first.units().collect();
        // Without a character it is no declaration of a custom property either.
        !value.is_empty()
            && tokenized(&value, |text| {
                supports::declaration(store, &name, text, 0..text.end())
            })
    } else {
        tokenized(&first, |text| supports::text(store, text))
    };
    Next::Return(Value::boolean(holds))
}

/// What is kept of a registered property: its name, its syntax, whether it inherits, and its initial value or null.
pub const CELLS: usize = 4;
const KEPT: &str = "registered properties";

/// "[[registeredPropertySet]]" of a document: `CELLS` for each. A shadow tree has none of its own.
pub fn registered(store: &Store, mem: &Mem, scope: Ref<Node>) -> Vec<Value> {
    let kept = property::kept(store, mem, scope, platform::own_name(store, KEPT));
    let cells = kept.map(|kept| *mem.get(Row::at(kept)).cells);
    cells.iter().flat_map(|cells| cells.iter(mem)).collect()
}

/// The sheet that registers one of them, which a thread has once.
pub fn sheet_of(interpreter: &mut Interpreter<'_>, mem: &Mem, of: &[Value]) -> Arc<Sheet> {
    let store: &Store = interpreter.store;
    let text = |v: Value| text::whole(store, mem, v);
    let [name, syntax, inherits, initial] = of[..] else {
        unreachable!("the cells of one");
    };
    let initial = Some(initial).filter(|v| *v != Value::NULL).map(text);
    let (name, syntax) = (text(name), text(syntax));
    // A name and a syntax have no NUL, which css-syntax-3 §3.3 takes from what a script gives too.
    let key = format!("{name}\0{syntax}\0{}\0{initial:?}", inherits == Value::TRUE);
    let sheets = &mut thread(interpreter).sheets.properties;
    let sheet = sheets.entry(Text::from(&key[..])).or_insert_with(|| {
        let of = define(store, &name, &syntax, inherits == Value::TRUE, initial);
        Arc::new(Sheet::of_property(of.expect("it was one when it was kept")))
    });
    sheet.clone()
}

fn define(
    store: &Store,
    name: &Text,
    syntax: &Text,
    inherits: bool,
    initial: Option<Text>,
) -> Result<Registered, (&'static str, &'static str)> {
    let refused = |why| Err(("SyntaxError", why));
    let own = name.to_string();
    if !own.starts_with("--") || own.len() == 2 {
        return refused("Custom property names must start with '--'.");
    }
    let Some(syntax) = Syntax::read(&syntax.to_string()) else {
        return refused("The syntax provided is not a valid custom property syntax.");
    };
    let said = (store.intern(name.clone()), syntax, inherits);
    let of = Registered::by_script(store, said, initial);
    of.or_else(|why| {
        refused(match why {
            Refused::NoInitial => "An initial value must be provided if the syntax is not '*'",
            Refused::Other => "The initial value provided does not parse for the given syntax.",
            Refused::Dependent => "The initial value provided is not computationally independent.",
        })
    })
}

/// §4.1 "register a custom property". The members of a dictionary are read in the order of their names.
fn registers(s: &mut Step<'_, '_>) -> Next {
    const INHERITS: usize = OWN;
    const INITIAL: usize = OWN + 1;
    const NAME: usize = OWN + 2;
    const SYNTAX: usize = OWN + 3;
    const FAILED: &str = "Failed to execute 'registerProperty' on 'CSS'";
    let given = s.at(A);
    let store = s.interpreter.store;
    let get = |s: &mut Step<'_, '_>, name: &str, into, then| {
        s.get(given, Key::Name(store.name(name)), into, then)
    };
    let lacks_member = |s: &mut Step<'_, '_>, name: &str| {
        s.type_error(&format!(
            "{FAILED}: Failed to read the '{name}' property from 'PropertyDefinition': Required member is undefined."
        ))
    };
    match s.stage() {
        0 => {
            if let Some(refused) = lacks(s, "registerProperty") {
                return refused;
            }
            if given.as_object().is_none() {
                let why = "The provided value is not of type 'PropertyDefinition'.";
                return s.type_error(&format!("{FAILED}: {why}"));
            }
            return get(s, "inherits", INHERITS, 1);
        }
        1 if s.at(INHERITS) == Value::UNDEFINED => return lacks_member(s, "inherits"),
        1 => {
            let is_so = need!(s.truth(s.at(INHERITS)));
            s.set(INHERITS, Value::boolean(is_so));
            return get(s, "initialValue", INITIAL, 2);
        }
        2 if s.at(INITIAL) == Value::UNDEFINED => return s.give(INITIAL, Value::NULL, 3),
        2 => return convert::text_in(s, INITIAL, 3),
        3 => return get(s, "name", NAME, 4),
        4 if s.at(NAME) == Value::UNDEFINED => return lacks_member(s, "name"),
        4 => return convert::text_in(s, NAME, 5),
        5 => return get(s, "syntax", SYNTAX, 6),
        6 if s.at(SYNTAX) == Value::UNDEFINED => {
            return s.give(SYNTAX, Value::name(store.name("*").0), 7);
        }
        6 => return convert::text_in(s, SYNTAX, 7),
        _ => {}
    }
    let refused = |s: &mut Step<'_, '_>, (name, why): (&str, &str)| {
        exception::next_whole(s, name, &format!("{FAILED}: {why}"))
    };
    let new = [NAME, SYNTAX, INHERITS, INITIAL].map(|of| s.at(of));
    let text = |s: &Step<'_, '_>, v: Value| text::whole(store, s.mem, v);
    let (name, syntax) = (text(s, new[0]), text(s, new[1]));
    let initial = Some(new[3]).filter(|v| *v != Value::NULL);
    let initial = initial.map(|v| text(s, v));
    // The name is looked at first, then whether it is registered.
    let of = define(store, &name, &syntax, new[2] == Value::TRUE, initial);
    let document = window::document(s.interpreter, s.mem);
    let kept = registered(store, s.mem, document);
    let mut names = kept.chunks(CELLS).map(|of| of[0]);
    if names.any(|own| text::whole(store, s.mem, own) == name) {
        let why = "The name provided has already been registered.";
        return refused(s, ("InvalidModificationError", why));
    }
    if let Err(why) = of {
        return refused(s, why);
    }
    let all = List::default().extend(s.mem, kept.into_iter().chain(new));
    let all = Row::value(Row::of(s.mem, all));
    let key = platform::own_name(store, KEPT);
    platform::keep(s.interpreter, s.mem, document, key, all);
    Changes::note(s.mem, document);
    Next::Return(Value::UNDEFINED)
}
