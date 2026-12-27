//! HTML §8.1.5.2 Resolving module specifiers and §8.1.5.3 Import maps.

use crate::address::{self, Resolved};
use crate::convert;
use crate::tasks;
use crate::window;
use encoding::Encoding;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_js::interpret::Interpreter;
use renderer_js::keys;
use renderer_js::machine::{A, Machine, Next, OWN, Step, native};
use renderer_js::map::Map;
use renderer_js::object::{Class, ObjectValue, Row};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use url::Url;

record! {
    /// The import map of a window. A "module specifier map" is a `Row` of names by twos, the longer ones that begin alike first: the
    /// specifier and its address, or null.
    pub struct ImportMap = 66 {
        gap: u16,
        gap2: u32,
        imports: Ref<Row>,
        /// The prefixes and their specifier maps by turns, in the same order.
        scopes: List<Value>,
        /// "Integrity": addresses and what each must be, by twos.
        pub integrity: List<Value>,
        /// "Resolved module set": each specifier that was resolved, behind the base it was resolved from.
        resolved: Ref<Map>,
    }
}

fn of(interpreter: &Interpreter<'_>, mem: &mut Mem) -> Ref<ImportMap> {
    let all = tasks::of(interpreter, mem);
    if let Some(known) = mem.get(all).import_map.some() {
        return known;
    }
    let (imports, resolved) = (Row::of(mem, List::default()), Map::new(mem));
    let (r, new) = mem.make::<ImportMap>(0);
    (new.imports, new.resolved) = (imports, resolved);
    mem.edit(all).import_map = r;
    r
}

type Pairs = Vec<(String, Option<String>)>;

fn said(store: &Store, mem: &Mem, v: Value) -> String {
    text::whole(store, mem, v).to_string()
}

fn pairs(store: &Store, mem: &Mem, row: Ref<Row>) -> Pairs {
    let cells = *mem.get(row).cells;
    let at = |i| cells.get(mem, i).expect("both of a pair");
    let pair = |i| {
        let to = at(i + 1);
        (
            said(store, mem, at(i)),
            (to != Value::NULL).then(|| said(store, mem, to)),
        )
    };
    (0..cells.len()).step_by(2).map(pair).collect()
}

fn row(store: &Store, mem: &mut Mem, pairs: &Pairs) -> Ref<Row> {
    let name = |text: &str| Value::name(store.name(text).0);
    let cells = pairs
        .iter()
        .flat_map(|(key, to)| [name(key), to.as_ref().map_or(Value::NULL, |to| name(to))]);
    let cells = List::default().extend(mem, cells);
    Row::of(mem, cells)
}

fn href(url: &Url) -> String {
    url.as_str().to_owned()
}

/// "Resolve a URL-like module specifier".
fn url_like(specifier: &str, base: Option<&Url>) -> Option<Url> {
    let is_relative = ["/", "./", "../"]
        .iter()
        .any(|start| specifier.starts_with(start));
    Url::parse(specifier, base.filter(|_| is_relative))
}

/// Whether the key of a specifier map says something of this specifier.
fn fits(key: &str, specifier: &str, url: Option<&Url>) -> bool {
    key == specifier
        || key.ends_with('/') && specifier.starts_with(key) && url.is_none_or(Url::is_special)
}

/// "Resolve an imports match", or why a rule stands against it.
fn matched(rules: &Pairs, specifier: &str, url: Option<&Url>) -> Result<Option<String>, String> {
    let Some((key, to)) = rules.iter().find(|rule| fits(&rule.0, specifier, url)) else {
        return Ok(None);
    };
    let matches = format!("Import Map: \"{specifier}\" matches with \"{key}\"");
    let Some(to) = to else {
        return Err(format!("{matches} but is blocked by a null value"));
    };
    if key == specifier {
        return Ok(Some(to.clone()));
    }
    let behind = &specifier[key.len()..];
    let base = Url::parse(to, None);
    let Some(found) = Url::parse(behind, base.as_ref()) else {
        return Err(format!(
            "{matches} but is blocked due to relative URL parse failure"
        ));
    };
    let found = href(&found);
    if !found.starts_with(to) {
        return Err(format!("{matches} but is blocked due to backtracking"));
    }
    Ok(Some(found))
}

/// "Resolve a module specifier" against a base, or why there is no address, which `not_resolved` makes the message of the TypeError.
pub fn resolve(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    base: Value,
    specifier: Value,
) -> Result<Value, String> {
    let store: &Store = interpreter.store;
    let (given, from) = (said(store, mem, specifier), said(store, mem, base));
    let url = url_like(&given, Url::parse(&from, None).as_ref());
    let all = tasks::of(interpreter, mem);
    let Some(map) = mem.get(all).import_map.some() else {
        let result = plain(interpreter, mem, base, specifier, &given)?;
        note(interpreter, mem, &from, &given, url.as_ref());
        return Ok(result);
    };
    let normal = url.as_ref().map_or(given.clone(), href);
    let (imports, scopes) = (mem.get(map).imports, *mem.get(map).scopes);
    let mut found = None;
    for i in (0..scopes.len()).step_by(2) {
        let [prefix, rules] = [i, i + 1].map(|i| scopes.get(mem, i).expect("both of a pair"));
        let prefix = said(store, mem, prefix);
        if prefix == from || prefix.ends_with('/') && from.starts_with(&prefix) {
            found = matched(&pairs(store, mem, Row::at(rules)), &normal, url.as_ref())?;
            if found.is_some() {
                break;
            }
        }
    }
    if found.is_none() {
        found = matched(&pairs(store, mem, imports), &normal, url.as_ref())?;
    }
    let result = match found {
        Some(found) => Value::name(store.name(&found).0),
        None => plain(interpreter, mem, base, specifier, &given)?,
    };
    note(interpreter, mem, &from, &given, url.as_ref());
    Ok(result)
}

/// The message for a module that names what `resolve` refuses.
pub fn not_resolved(store: &Store, mem: &Mem, specifier: Value, why: &str) -> String {
    let specifier = said(store, mem, specifier);
    format!("Failed to resolve module specifier \"{specifier}\". {why}")
}

/// HTML §8.1.6.7.3 HostGetImportMetaProperties, `import.meta.resolve`, which was made with the address of its module.
pub fn meta_resolve(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 0 {
        return convert::text_in(s, native::A, 1);
    }
    let base = s.mem.get(s.object(native::CALLEE)).own_cell(1);
    let specifier = s.at(native::A);
    match resolve(s.interpreter, s.mem, base, specifier) {
        Ok(address) => Next::Return(address),
        Err(why) => {
            let specifier = said(s.interpreter.store, s.mem, specifier);
            s.type_error(&format!(
                "Failed to resolve module specifier {specifier}: {why}"
            ))
        }
    }
}

/// A specifier that no map says anything of.
fn plain(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    base: Value,
    specifier: Value,
    given: &str,
) -> Result<Value, String> {
    let is_relative = ["/", "./", "../"]
        .iter()
        .any(|start| given.starts_with(start));
    let base = if is_relative { base } else { Value::HOLE };
    match address::resolve_with(interpreter, mem, (base, Encoding::UTF_8), specifier) {
        Resolved::Is(address) => Ok(address),
        Resolved::Bad if is_relative => {
            Err("Invalid relative url or base scheme isn't hierarchical.".to_owned())
        }
        Resolved::Bad => {
            Err("Relative references must start with either \"/\", \"./\", or \"../\".".to_owned())
        }
    }
}

/// "Add module to resolved module set": the base, the specifier as it was looked for, and whether it is no address or one of a special
/// scheme, for which a key may stand that it begins with.
fn note(interpreter: &Interpreter<'_>, mem: &mut Mem, base: &str, given: &str, url: Option<&Url>) {
    let (store, map) = (interpreter.store, of(interpreter, mem));
    let resolved = mem.get(map).resolved;
    let normal = url.map_or(given.to_owned(), href);
    let may_be_part = url.is_none_or(Url::is_special);
    // No serialized address has a line feed.
    let key = Value::name(store.name(&format!("{base}\n{normal}")).0);
    if Map::find(store, mem, resolved, key).is_none() {
        Map::add(
            store,
            mem,
            resolved,
            key,
            Value::boolean(may_be_part),
            Value::HOLE,
        );
    }
}

/// Reads and registers the import map whose text is in `A`: §8.1.4.8 "create an import map parse result" and "register an import map".
pub fn register(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN;
    /// What is to be read by threes: 0 for `imports`, 1 for `scopes`, 2 for `integrity` and 3 for a scope, whose prefix is behind it;
    /// then an object.
    const LEFT: usize = OWN + 1;
    const DONE: usize = OWN + 2;
    /// What was read by fours: the same two, a key and its value.
    const OUT: usize = OWN + 3;
    const PARSED: i32 = 1;
    const TURN: i32 = 2;
    const KEYS: i32 = 3;
    const THREW: i32 = 4;
    let store: &Store = s.interpreter.store;
    let fail = |s: &mut Step<'_, '_>, why: &str| {
        s.type_error(&format!("Failed to parse import map: {why}"))
    };
    let is_plain = |mem: &Mem, v: Value| v.as_object().filter(|r| mem.get(*r).is(Class::Ordinary));
    match s.stage() {
        0 => {
            for cell in [LEFT, OUT] {
                let row = Row::value(Row::of(s.mem, List::default()));
                s.set(cell, row);
            }
            s.set_number(DONE, 0.0);
            s.catch_at(THREW);
            s.run(Machine::ReadJson, [s.at(A)], NOW, PARSED)
        }
        THREW => {
            s.caught();
            s.catch_no_more();
            s.error(
                Intrinsic::SyntaxErrorPrototype,
                "Failed to parse import map: invalid JSON",
            )
        }
        PARSED => {
            s.catch_no_more();
            let Some(whole) = is_plain(s.mem, s.at(NOW)) else {
                return fail(s, "not an object");
            };
            for (kind, name) in ["imports", "scopes", "integrity"].into_iter().enumerate() {
                let found = s.interpreter.own(s.mem, whole, Key::Name(store.name(name)));
                let Some(found) = found else { continue };
                if is_plain(s.mem, found.value).is_none() {
                    return fail(
                        s,
                        &format!("\"{name}\" top-level key must be a JSON object."),
                    );
                }
                let left = s.row(LEFT);
                for v in [Value::int(kind as i32), Value::HOLE, found.value] {
                    Row::push(s.mem, left, v);
                }
            }
            s.to(TURN)
        }
        TURN => {
            let (left, done) = (*s.mem.get(s.row(LEFT)).cells, s.number(DONE) as u32);
            let Some(object) = left.get(s.mem, done * 3 + 2) else {
                let out = *s.mem.get(s.row(OUT)).cells;
                let out: Vec<Value> = (0..out.len()).filter_map(|i| out.get(s.mem, i)).collect();
                merge(s.interpreter, s.mem, &out);
                return Next::Return(Value::UNDEFINED);
            };
            let which = keys::TEXTS | keys::VISIBLE;
            s.run(Machine::Keys, [object, Value::int(which.into())], NOW, KEYS)
        }
        _ => {
            let (left, done) = (*s.mem.get(s.row(LEFT)).cells, s.number(DONE) as u32);
            let [kind, prefix, object] =
                [0, 1, 2].map(|i| left.get(s.mem, done * 3 + i).expect("each of the three"));
            let object = object.as_object().expect("asked before");
            let all = *s.mem.get(s.row(NOW)).cells;
            for i in 0..all.len() {
                let key = Key::from_kept(all.get(s.mem, i).expect("inside the list"));
                let found = s
                    .interpreter
                    .own(s.mem, object, key)
                    .expect("one of its keys");
                let name = key.value(s.mem);
                if kind != Value::int(1) {
                    let out = s.row(OUT);
                    for v in [kind, prefix, name, found.value] {
                        Row::push(s.mem, out, v);
                    }
                    continue;
                }
                if is_plain(s.mem, found.value).is_none() {
                    let name = said(store, s.mem, name);
                    let why = format!(
                        "the value of the scope with prefix \"{name}\" must be a JSON object."
                    );
                    return fail(s, &why);
                }
                let left = s.row(LEFT);
                for v in [Value::int(3), name, found.value] {
                    Row::push(s.mem, left, v);
                }
            }
            s.work.charge(u64::from(all.len()));
            s.set_number(DONE, f64::from(done + 1));
            s.to(TURN)
        }
    }
}

/// "Sort and normalize a module specifier map" and its like, and "merge existing and new import maps".
fn merge(interpreter: &mut Interpreter<'_>, mem: &mut Mem, read: &[Value]) {
    let store: &Store = interpreter.store;
    let document = window::document(interpreter, mem);
    let base = address::base_of(interpreter, mem, document);
    let base = Url::parse(&said(store, mem, base), None);
    let base = base.as_ref();
    let is_text = |v: Value| text::is_text(v);
    let (mut imports, mut integrity): (Pairs, Pairs) = (Vec::new(), Vec::new());
    let mut scopes: Vec<(String, Pairs)> = Vec::new();
    let set = |rules: &mut Pairs, key: String, to: Option<String>| match rules
        .iter_mut()
        .find(|of| of.0 == key)
    {
        Some(rule) => rule.1 = to,
        None => rules.push((key, to)),
    };
    for four in read.as_chunks::<4>().0 {
        let key = said(store, mem, four[2]);
        let value = is_text(four[3]).then(|| said(store, mem, four[3]));
        let normal = url_like(&key, base).map(|url| href(&url));
        if four[0] == Value::int(2) {
            if let (Some(address), Some(value)) = (normal, value) {
                set(&mut integrity, address, Some(value));
            }
            continue;
        }
        let to = value.and_then(|value| url_like(&value, base));
        let to = to
            .map(|to| href(&to))
            .filter(|to| !key.ends_with('/') || to.ends_with('/'));
        let rules = if four[0] == Value::int(0) {
            &mut imports
        } else {
            let prefix = Url::parse(&said(store, mem, four[1]), base);
            let Some(prefix) = prefix.map(|url| href(&url)) else {
                continue;
            };
            let place = scopes
                .iter()
                .position(|of| of.0 == prefix)
                .unwrap_or_else(|| {
                    scopes.push((prefix, Vec::new()));
                    scopes.len() - 1
                });
            &mut scopes[place].1
        };
        // "Normalize a specifier key": the empty text is none.
        if !key.is_empty() {
            set(rules, normal.unwrap_or(key), to);
        }
    }
    let map = of(interpreter, mem);
    let resolved = mem.get(map).resolved;
    let known: Vec<(String, String, bool)> = (0..mem.get(resolved).end())
        .filter_map(|i| Map::entry(mem, resolved, i))
        .map(|entry| {
            let both = said(store, mem, entry.key);
            let (base, specifier) = both.split_once('\n').expect("a base before each");
            (
                base.to_owned(),
                specifier.to_owned(),
                entry.value == Value::TRUE,
            )
        })
        .collect();
    // What was resolved already stays as it was: a new rule that would say otherwise of it is left out. For the imports of the whole
    // window the standard leaves out each key that begins with what was resolved; Chrome 159 asks the same as for a scope.
    let says_otherwise = |key: &str, (_, specifier, may_be_part): &(String, String, bool)| {
        key == specifier || *may_be_part && key.ends_with('/') && specifier.starts_with(key)
    };
    for (prefix, rules) in &mut scopes {
        let is_in =
            |base: &str| prefix == base || prefix.ends_with('/') && base.starts_with(&prefix[..]);
        let inside: Vec<_> = known.iter().filter(|of| is_in(&of.0)).collect();
        rules.retain(|(key, _)| !inside.iter().any(|of| says_otherwise(key, of)));
    }
    imports.retain(|(key, _)| !known.iter().any(|of| says_otherwise(key, of)));
    let joined = |mut old: Pairs, new: Pairs| {
        for (key, to) in new {
            if !old.iter().any(|of| of.0 == key) {
                old.push((key, to));
            }
        }
        sort(&mut old, |of| &of.0);
        old
    };
    let of_map = mem.get(map);
    let (old_imports, old_scopes) = (of_map.imports, *of_map.scopes);
    let mut all: Vec<(String, Pairs)> = (0..old_scopes.len())
        .step_by(2)
        .map(|i| {
            let [prefix, rules] =
                [i, i + 1].map(|i| old_scopes.get(mem, i).expect("both of a pair"));
            (said(store, mem, prefix), pairs(store, mem, Row::at(rules)))
        })
        .collect();
    for (prefix, rules) in scopes {
        match all.iter_mut().find(|of| of.0 == prefix) {
            Some(of) => of.1 = joined(std::mem::take(&mut of.1), rules),
            None => all.push((prefix, joined(Vec::new(), rules))),
        }
    }
    sort(&mut all, |of| &of.0);
    let imports = joined(pairs(store, mem, old_imports), imports);
    let imports = row(store, mem, &imports);
    let mut scopes = List::default();
    for (prefix, rules) in &all {
        let rules = Row::value(row(store, mem, rules));
        scopes = scopes.extend(mem, [Value::name(store.name(prefix).0), rules]);
    }
    let old_integrity = std::mem::take(&mut mem.edit(map).integrity);
    let old_integrity = Row::of(mem, old_integrity);
    let integrity = joined(pairs(store, mem, old_integrity), integrity);
    let integrity = row(store, mem, &integrity);
    let integrity = std::mem::take(&mut mem.edit(integrity).cells);
    let of_map = mem.edit(map);
    (of_map.imports, of_map.scopes, of_map.integrity) = (imports, scopes, integrity);
}

/// In descending order of the code units, so that of two that begin alike the longer one comes first.
fn sort<T>(all: &mut [T], key: impl Fn(&T) -> &String) {
    all.sort_by(|a, b| key(b).encode_utf16().cmp(key(a).encode_utf16()));
}

/// "Integrity" that the map asks of the module at an address, or an empty text.
pub fn integrity(interpreter: &Interpreter<'_>, mem: &Mem, address: Value) -> Value {
    let (store, empty) = (interpreter.store, Value::name(Name::EMPTY.0));
    let all = tasks::of(interpreter, mem);
    let Some(map) = mem.get(all).import_map.some() else {
        return empty;
    };
    let list = *mem.get(map).integrity;
    let address = said(store, mem, address);
    let mut places = (0..list.len()).step_by(2);
    let found = places.find(|i| {
        list.get(mem, *i)
            .is_some_and(|key| said(store, mem, key) == address)
    });
    found.and_then(|i| list.get(mem, i + 1)).unwrap_or(empty)
}
