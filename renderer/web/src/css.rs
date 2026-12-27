//! cssom-1 §8.1 The CSS.escape() Method and css-conditional-5 §8 The CSS namespace, and the supports() function.
//!
//! Residual. Not covered: the other members of `CSS`: registerProperty(), the numbers of CSS Typed OM, highlights. The next diffs
//! build: the first with the cascade, which asks a property's registration. Absence shows as: the members do not exist for a page.

use crate::convert;
use crate::style::tokenized;
use renderer_css::supports;
use renderer_heap::Value;
use renderer_js::builtins::{self, Constant, Made, Native, Role, Run, Tables};
use renderer_js::machine::native::{A, B};
use renderer_js::machine::{Next, Step};
use renderer_js::object::Class;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{CONFIGURABLE, HIDDEN, PLAIN};
use renderer_js::text;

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
