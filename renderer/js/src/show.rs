//! How an error's message shows a value, without running anything of the page: what V8 calls NoSideEffectsToString.

use crate::bytes::Window;
use crate::interpret::Interpreter;
use crate::map::Map;
use crate::object::{Class, Object, ObjectValue, function};
use crate::operate::{self, Kind};
use crate::property::{attributes_of, names_of};
use crate::realm::{INTRINSICS, Intrinsic};
use crate::store::{ACCESSOR, DICTIONARY, Name};
use crate::text;
use crate::unknown;
use renderer_heap::{Mem, Ref, Value};

/// What V8 calls an object by its internal slots, where nothing about it says a name.
fn class_name(class: Class) -> &'static str {
    match class {
        Class::Array => "Array",
        Class::Arguments => "Arguments",
        Class::Error => "Error",
        Class::Text => "String",
        Class::Map => "Map",
        Class::Set => "Set",
        Class::WeakMap => "WeakMap",
        Class::WeakSet => "WeakSet",
        Class::Regexp => "RegExp",
        Class::Generator => "Generator",
        Class::AsyncGenerator => "AsyncGenerator",
        Class::Promise => "Promise",
        Class::Date => "Date",
        Class::Buffer => "ArrayBuffer",
        Class::SharedBuffer => "SharedArrayBuffer",
        Class::DataView => "DataView",
        Class::WeakRef => "WeakRef",
        _ => "Object",
    }
}

impl Interpreter<'_> {
    pub fn show(&self, mem: &Mem, v: Value) -> String {
        match v.as_object() {
            Some(r) => self.show_object(mem, r),
            None => self.show_plain(mem, v),
        }
    }

    /// Of a value that is no object: one shows nothing here.
    fn show_plain(&self, mem: &Mem, v: Value) -> String {
        let Kind::Unknown(r) = operate::kind(v) else {
            return self.show_primitive(mem, v);
        };
        let source = mem.get(r).source();
        let source = source.map_or(String::new(), |name| self.store.text(name).to_string());
        let example = unknown::example(mem, v).map(|v| self.show_primitive(mem, v));
        let example = example.unwrap_or_default();
        format!("unknown({source}) {example}").trim_end().to_owned()
    }

    fn show_primitive(&self, mem: &Mem, v: Value) -> String {
        match operate::kind(v) {
            Kind::Undefined => "undefined".to_owned(),
            Kind::Null => "null".to_owned(),
            Kind::Boolean(v) => v.to_string(),
            Kind::Number(v) => crate::number::text(v),
            Kind::Text(v) => text::whole(self.store, mem, v).to_string(),
            Kind::BigInt(r) => crate::bigint::text(mem, r, 10),
            Kind::Symbol(name) => {
                let description = self.store.symbol(name).description;
                let text =
                    description.map_or(String::new(), |name| self.store.text(name).to_string());
                format!("Symbol({text})")
            }
            Kind::Object(_) | Kind::Unknown(_) => String::new(),
        }
    }

    fn show_object(&self, mem: &Mem, r: Ref<Object>) -> String {
        let mut r = r;
        while mem.get(r).is(Class::Proxy) {
            match mem.get(r).own_cell(0).as_object() {
                Some(target) => r = target,
                None => return "#<Object>".to_owned(),
            }
        }
        let object = mem.get(r);
        if object.is_callable() && !object.is_undetectable() {
            return self.function_text(mem, r);
        }
        let to_text = self.peek(mem, r, Name::TO_STRING);
        let is = |of| to_text == Some(Value::object(self.intrinsic(mem, of)));
        if object.is(Class::Error) || is(Intrinsic::ErrorToText) {
            let part = |name, default: &str| match self.peek(mem, r, name) {
                None | Some(Value::UNDEFINED) => default.to_owned(),
                Some(v) => self.show_plain(mem, v),
            };
            let (name, message) = (part(Name::NAME, "Error"), part(Name::MESSAGE, ""));
            return match (&name[..], &message[..]) {
                ("", _) => message,
                (_, "") => name,
                _ => format!("{name}: {message}"),
            };
        }
        if is(Intrinsic::ObjectToText)
            && let Some(name) = self.constructor_name(mem, r)
        {
            return format!("#<{name}>");
        }
        match self.peek(mem, r, Name::TO_STRING_TAG) {
            Some(tag) if text::is_text(tag) => format!("[object {}]", self.show_plain(mem, tag)),
            _ if mem.get(r).is(Class::TypedArray) => {
                format!("[object {}]", Window::of(mem, r).element.name())
            }
            _ => format!("[object {}]", class_name(mem.get(r).class())),
        }
    }

    /// The name of what an object says is its constructor.
    pub fn constructor_name(&self, mem: &Mem, r: Ref<Object>) -> Option<String> {
        let constructor = self.peek(mem, r, Name::CONSTRUCTOR)?.as_object()?;
        if !mem.get(constructor).is_callable() {
            return None;
        }
        let name = self.function_name(mem, constructor);
        Some(name).filter(|name| !name.is_empty())
    }

    /// The `name` of a function, where it is a text.
    pub fn function_name(&self, mem: &Mem, r: Ref<Object>) -> String {
        let name = self.peek(mem, r, Name::NAME);
        let name = name.filter(|name| text::is_text(*name));
        name.map_or(String::new(), |name| self.show_plain(mem, name))
    }

    /// The value of a data property of an object or of one above it, as far as no proxy is asked.
    pub fn peek(&self, mem: &Mem, r: Ref<Object>, name: Name) -> Option<Value> {
        let mut at = r;
        loop {
            let object = mem.get(at);
            if object.is(Class::Proxy) {
                return None;
            }
            let own = if object.shape() == DICTIONARY {
                let map = names_of(mem, at);
                let position = Map::find(self.store, mem, map, Value::name(name.0));
                let entry = position.and_then(|position| Map::entry(mem, map, position));
                entry.map(|entry| (entry.value, attributes_of(entry.beside)))
            } else {
                let own = self.store.find(object.shape(), name);
                own.map(|(cell, attributes)| (Object::cell(mem, at, cell), attributes))
            };
            match own {
                Some((_, attributes)) if attributes & ACCESSOR != 0 => return None,
                // A cell that is filled when it is asked for: of a function its name, and no other is shown.
                Some((Value::HOLE, _)) => {
                    return (name == Name::NAME).then(|| self.first_name(mem, at));
                }
                Some((v, _)) => return Some(v),
                None => at = object.prototype.some()?,
            }
        }
    }

    /// ECMAScript §10.2.9 SetFunctionName: the name that a function's text or the table of natives gives it.
    pub fn first_name(&self, mem: &Mem, r: Ref<Object>) -> Value {
        let object = mem.get(r);
        let number = object.own_cell(function::CODE).as_int();
        let number = number.expect("a function has its number") as u32;
        if object.is(Class::Native) {
            return Value::name(self.store.natives()[number as usize].0);
        }
        let (source, number) = self.store.source_of(number);
        Value::name(source.tree.functions[number as usize].name.0)
    }

    /// What V8 calls a built-in method: `Array.prototype.map`.
    pub fn method_name(&self, mem: &Mem, r: Value) -> String {
        let r = r.as_object().expect("a built-in function");
        let number = mem.get(r).own_cell(function::CODE).as_int();
        let native = self.store.tables.native(number.expect("its number") as u32);
        let home = match INTRINSICS.get(usize::from(native.home)) {
            Some((of, ..)) => format!("{of:?}"),
            None => String::new(),
        };
        let home = home.strip_suffix("Constructor").unwrap_or(&home);
        let home = match home.strip_suffix("Prototype") {
            Some("Text") => "String.prototype".to_owned(),
            Some(of) => format!("{of}.prototype"),
            None => home.to_owned(),
        };
        match native.name.strip_prefix("@@") {
            Some(symbol) => format!("{home}[Symbol.{symbol}]"),
            None => format!("{home}.{}", native.name),
        }
    }

    #[inline(always)]
    pub fn zz_called(&self, mem: &Mem, r: Ref<Object>) {
        let id = mem.get(r).own_cell(function::CODE).as_int().expect("its code") as u32;
        renderer_base::zz::code(id, || {
            let (source, number) = self.store.source_of(id);
            if number as usize >= source.tree.functions.len() { return (source.first_code, 0, 0); }
            let of = &source.tree.functions[number as usize];
            (source.first_code, of.from, of.to)
        });
    }

    /// ECMAScript §20.2.3.5 Function.prototype.toString ( ) of a function made of source text: that text.
    pub fn function_text(&self, mem: &Mem, r: Ref<Object>) -> String {
        let object = mem.get(r);
        match object.class() {
            Class::Function => {
                let id = object.own_cell(function::CODE).as_int().expect("its code");
                let (source, number) = self.store.source_of(id as u32);
                let of = &source.tree.functions[number as usize];
                let units = (of.from..of.to).filter_map(|at| source.text.unit(at as usize));
                String::from_utf16_lossy(&units.collect::<Vec<u16>>())
            }
            Class::Native => {
                let name = match crate::wasm::exported(mem, Value::object(r)) {
                    Some(of) => mem.get(of).index.to_string(),
                    None => self.show_plain(mem, self.first_name(mem, r)),
                };
                format!("function {name}() {{ [native code] }}")
            }
            _ => "function () { [native code] }".to_owned(),
        }
    }
}
