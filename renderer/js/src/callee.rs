//! What the source has where a value was called or iterated that cannot be, for the error's message: what V8's CallPrinter prints. A page
//! writes these texts of any depth, so what is left to print is kept in a list.

use crate::call::is_constructor;
use crate::interpret::{Interpreter, calls};
use crate::object::ObjectValue;
use crate::operate::{self, Kind};
use crate::unknown::as_unknown;

use renderer_content::code::{Compare, Math, Op};
use renderer_content::store::Name;
use renderer_content::tree::{At, Logical, Node, Tree, Unary};
use renderer_heap::{Mem, Stack, Value};
use std::fmt::Debug;
use std::ops::Range;

/// What it has no words for.
const VALUE: &str = "(intermediate value)";

/// What is still to be printed.
#[derive(Clone, Copy)]
enum Part {
    Word(&'static str),
    Name(Name),
    Node(At),
}

use Part::{Name as Named, Node as Of, Word};

fn sign(math: Math) -> &'static str {
    match math {
        Math::Add => " + ",
        Math::Sub => " - ",
        Math::Mul => " * ",
        Math::Div => " / ",
        Math::Mod => " % ",
        Math::Exp => " ** ",
        Math::And => " & ",
        Math::Or => " | ",
        Math::Xor => " ^ ",
        Math::Shl => " << ",
        Math::Sar => " >> ",
        Math::Shr => " >>> ",
    }
}

fn compared(compare: Compare) -> &'static str {
    match compare {
        Compare::Less => " < ",
        Compare::LessEqual => " <= ",
        Compare::Greater => " > ",
        Compare::GreaterEqual => " >= ",
        Compare::Equal | Compare::NotEqual => " == ",
        Compare::StrictEqual | Compare::StrictNotEqual => " === ",
    }
}

/// `a` and `b` with the operator in between, in parentheses. One that `a` is of as well is one row with it.
fn binary(tree: &Tree, sign: &'static str, [a, b]: [At; 2]) -> Vec<Part> {
    let mut row = vec![Word(")"), Of(b), Word(sign)];
    let mut at = a;
    loop {
        let (inner, [a, b]) = match tree.node(tree.bare(at)) {
            Node::Math { math, a, b } if math != Math::Exp => (self::sign(math), [a, b]),
            Node::Logical { logical, a, b } => (joined(logical), [a, b]),
            _ => break,
        };
        if inner != sign {
            break;
        }
        row.extend([Of(b), Word(sign)]);
        at = a;
    }
    row.extend([Of(at), Word("(")]);
    row.reverse();
    row
}

fn joined(logical: Logical) -> &'static str {
    match logical {
        Logical::And => " && ",
        Logical::Or => " || ",
        Logical::Nullish => " ?? ",
    }
}

fn unary(tree: &Tree, unary: Unary, a: At) -> Vec<Part> {
    // V8 reads these as the literals that they come to.
    let folded = match (unary, tree.node(tree.bare(a))) {
        (Unary::Not, Node::Number(v)) => Some(if v == 0.0 { "true" } else { "false" }),
        (Unary::Not, Node::Boolean(v)) => Some(if v { "false" } else { "true" }),
        _ => None,
    };
    if let Some(word) = folded {
        return vec![Word(word)];
    }
    let is_number = matches!(tree.node(tree.bare(a)), Node::Number(_));
    let sign = match unary {
        Unary::Negate if is_number => return vec![Word("-"), Of(a)],
        Unary::Not => "(!",
        Unary::Negate => "(-",
        Unary::Plus => "(+",
        Unary::BitNot => "(~",
        Unary::TypeOf => "(typeof ",
        Unary::Void => "(void ",
        Unary::Delete => "(delete ",
    };
    vec![Word(sign), Of(a), Word(")")]
}

/// What stands for a node, in its order.
fn parts(tree: &Tree, at: At) -> Vec<Part> {
    // What a `?.` stands behind.
    let object = |at: At, dot, key: &[Part]| {
        let (object, dot) = match (tree.node(at), dot) {
            (Node::Optional(object), true) => (object, "?."),
            (Node::Optional(object), false) => (object, "?.["),
            (_, true) => (at, "."),
            (_, false) => (at, "["),
        };
        [&[Of(object), Word(dot)], key].concat()
    };
    match tree.node(tree.bare(at)) {
        Node::Text(name) => vec![Word("\""), Named(name), Word("\"")],
        Node::Undefined => vec![Word("undefined")],
        Node::Null => vec![Word("null")],
        Node::Boolean(v) => vec![Word(if v { "true" } else { "false" })],
        Node::Identifier { name, .. } => vec![Named(name)],
        Node::Regexp(at) => {
            let of = &tree.regexps[at as usize];
            vec![Word("/"), Named(of.pattern), Word("/"), Named(of.flags)]
        }
        Node::Template(list) => match *tree.items(list) {
            [only] => match tree.node(only) {
                Node::Piece {
                    cooked: Some(name), ..
                } => vec![Word("\""), Named(name), Word("\"")],
                _ => vec![Word(VALUE)],
            },
            ref items => {
                let is_text = |at: &&At| !matches!(tree.node(**at), Node::Piece { .. });
                items.iter().filter(is_text).map(|at| Of(*at)).collect()
            }
        },
        Node::Object(list) => {
            let all = tree.items(list).iter().map(|_| Word(VALUE));
            [Word("{")]
                .into_iter()
                .chain(all)
                .chain([Word("}")])
                .collect()
        }
        Node::Array(list) => {
            let mut row = vec![Word("[")];
            for (i, item) in tree.items(list).iter().enumerate() {
                if i > 0 {
                    row.push(Word(","));
                }
                if *item != 0 {
                    row.push(Of(*item));
                }
            }
            row.push(Word("]"));
            row
        }
        Node::Spread(of) => vec![Word("(..."), Of(of), Word(")")],
        Node::Member { object: of, name } => object(of, true, &[Named(name)]),
        Node::Index { object: of, key } => match tree.node(tree.bare(key)) {
            Node::Text(name) => object(of, true, &[Named(name)]),
            _ => object(of, false, &[Of(key), Word("]")]),
        },
        Node::PrivateMember {
            object: of, name, ..
        } => object(of, false, &[Word("#"), Named(name), Word("]")]),
        Node::Optional(of) => vec![Of(of)],
        Node::Call { callee, .. } | Node::Tagged { tag: callee, .. } => {
            vec![Of(callee), Word("(...)")]
        }
        Node::Eval(at) => vec![Of(tree.evals[at as usize].callee), Word("(...)")],
        Node::ImportCall { specifier, options } => {
            let mut row = vec![Word("import("), Of(specifier)];
            if options != 0 {
                row.extend([Word(", "), Of(options)]);
            }
            row.push(Word(")"));
            row
        }
        Node::Unary { unary: of, a } => unary(tree, of, a),
        Node::Update { target, by, prefix } => {
            let sign = if by > 0 { "++" } else { "--" };
            match prefix {
                true => vec![Word("("), Word(sign), Of(target), Word(")")],
                false => vec![Word("("), Of(target), Word(sign), Word(")")],
            }
        }
        Node::Math { math, a, b } => binary(tree, sign(math), [a, b]),
        Node::Logical { logical, a, b } => binary(tree, joined(logical), [a, b]),
        Node::Compare { compare, a, b } => {
            let row = [Word("("), Of(a), Word(compared(compare)), Of(b), Word(")")];
            match compare {
                Compare::NotEqual | Compare::StrictNotEqual => {
                    [&[Word("(!")], &row[..], &[Word(")")]].concat()
                }
                _ => row.to_vec(),
            }
        }
        Node::In { a, b } => vec![Word("("), Of(a), Word(" in "), Of(b), Word(")")],
        Node::InstanceOf { a, b } => {
            vec![Word("("), Of(a), Word(" instanceof "), Of(b), Word(")")]
        }
        Node::Comma(list) => {
            let mut row = vec![Word("(")];
            for (i, item) in tree.items(list).iter().enumerate() {
                if i > 0 {
                    row.push(Word(" , "));
                }
                row.push(Of(*item));
            }
            row.push(Word(")"));
            row
        }
        Node::Conditional { .. } => vec![Word(VALUE); 3],
        Node::Assign { target, .. }
        | Node::Compound { target, .. }
        | Node::LogicalAssign { target, .. } => vec![Of(target)],
        _ => vec![Word(VALUE)],
    }
}

/// What is found among the nodes of a function's own text, with those of the functions in it: a script of a page has a million others.
fn within<T: PartialEq + Debug>(tree: &Tree, function: u32, find: impl Fn(Range<usize>) -> T) -> T {
    let of = &tree.functions[function as usize];
    let last = of.body as usize;
    let all = 0..tree.nodes.len();
    if function == 0 || last == 0 {
        return find(all);
    }
    // A node is made behind those that it has, and a body behind the parameters.
    let before = tree.places[..last].iter().rev();
    let count = before
        .take_while(|place| (of.from..of.to).contains(place))
        .count();
    let found = find(last - count..last + 1);
    debug_assert_eq!(
        found,
        find(all),
        "what stands at a place of a function is among the nodes of its text"
    );
    found
}

/// The node of a call or a `new` at a place of the source, and what it calls.
fn called(tree: &Tree, nodes: Range<usize>, place: u32) -> Option<At> {
    nodes_at(tree, nodes, place).find_map(|at| callee_of(tree, at).or_else(|| made_by(tree, at)))
}

fn made_by(tree: &Tree, at: At) -> Option<At> {
    match tree.node(at) {
        Node::New { callee, .. } => Some(callee),
        _ => None,
    }
}

fn callee_of(tree: &Tree, at: At) -> Option<At> {
    match tree.node(at) {
        Node::Call { callee, .. } | Node::Tagged { tag: callee, .. } => Some(callee),
        Node::Eval(at) => Some(tree.evals[at as usize].callee),
        _ => None,
    }
}

/// Those at a place, the last made first.
fn nodes_at(tree: &Tree, nodes: Range<usize>, place: u32) -> impl Iterator<Item = At> {
    let nodes = nodes.rev();
    nodes.filter_map(move |at| (tree.places[at] == place).then_some(at as At))
}

/// Whether an expression stands at a place of the source.
fn stands(tree: &Tree, at: At, place: u32) -> bool {
    tree.places[tree.bare(at) as usize] == place
}

/// The expression whose value a loop or a declaration iterates at a place of the source.
fn iterated(tree: &Tree, nodes: Range<usize>, place: u32) -> Option<At> {
    tree.nodes[nodes].iter().find_map(|node| {
        let of = match *node {
            Node::ForOf { parts, .. } | Node::ForAwait { parts, .. } => {
                let of = tree.lists[parts as usize + 1];
                return stands(tree, of, place).then_some(of);
            }
            Node::Declare { target, value }
                if value != 0 && matches!(tree.node(target), Node::ArrayPattern(_)) =>
            {
                value
            }
            _ => return None,
        };
        (tree.begins(of) == place).then_some(of)
    })
}

/// Whether V8 names the expression that a declaration takes apart as an array.
fn is_named(node: Node) -> bool {
    matches!(
        node,
        Node::Identifier { .. }
            | Node::Undefined
            | Node::Null
            | Node::Number(_)
            | Node::Boolean(_)
            | Node::Text(_)
            | Node::Object(_)
            | Node::Call { .. }
            | Node::Tagged { .. }
            | Node::Eval(_)
    )
}

/// What a spread takes apart at a place of the source.
#[derive(PartialEq, Debug)]
enum Spread {
    /// The operand of one that stands in an array.
    InArray(At),
    /// That of the only one of a call's arguments, which is the last.
    LastOfCall(At),
}

fn spread(tree: &Tree, nodes: Range<usize>, place: u32) -> Option<Spread> {
    let operand = |at: &At| match tree.node(*at) {
        Node::Spread(of) => Some(of),
        _ => None,
    };
    let in_call = nodes_at(tree, nodes.clone(), place).find_map(|at| match tree.node(at) {
        Node::Call { arguments, .. } | Node::New { arguments, .. } => {
            let spreads = tree.items(arguments).iter().any(|at| operand(at).is_some());
            spreads.then_some(arguments)
        }
        _ => None,
    });
    if let Some(list) = in_call {
        let items = tree.items(list);
        let last = items.last().and_then(operand)?;
        return (items.iter().filter_map(operand).count() == 1).then_some(Spread::LastOfCall(last));
    }
    let mut all = tree.nodes[nodes].iter().filter_map(|node| match *node {
        Node::Spread(of) => Some(of),
        _ => None,
    });
    let of = all.find(|of| stands(tree, *of, place))?;
    Some(Spread::InArray(of))
}

/// Where the value that an object pattern takes apart comes from.
#[derive(PartialEq, Debug)]
enum Apart {
    Value(At),
    /// The head of a loop, or a `catch`.
    Word(&'static str),
    /// A parameter's own.
    Given,
    /// Another pattern.
    Inside,
}

/// The object pattern that takes something apart at a place of the source, and where that comes from.
fn apart(tree: &Tree, nodes: Range<usize>, place: u32) -> (At, Apart) {
    let is_it = |at: &usize| {
        matches!(tree.nodes[*at], Node::ObjectPattern(_)) && tree.apart_place(*at as At) == place
    };
    let pattern = nodes.clone().find(is_it).expect("a pattern") as At;
    (pattern, apart_from(tree, nodes, pattern))
}

fn apart_from(tree: &Tree, nodes: Range<usize>, pattern: At) -> Apart {
    let mut at = pattern;
    for i in nodes.clone() {
        match tree.nodes[i] {
            Node::Declare { target, value } if target == pattern => {
                return match value {
                    0 => Apart::Word(".for"),
                    value => Apart::Value(value),
                };
            }
            Node::Assign { target, value } if tree.bare(target) == pattern => {
                return Apart::Value(value);
            }
            Node::Catch { target, .. } if target == pattern => return Apart::Word(".catch"),
            Node::Default { target, .. } if target == pattern => at = i as At,
            _ => {}
        }
    }
    let holds = |list| tree.items(list).contains(&at);
    let is_inside = tree.nodes[nodes].iter().any(|node| match *node {
        Node::Property { value, .. } => value == at,
        Node::ArrayPattern(list) => holds(list),
        Node::Rest(target) => target == at,
        _ => false,
    });
    match is_inside {
        true => Apart::Inside,
        false if at != pattern => {
            Apart::Word("(intermediate value)(intermediate value)(intermediate value)")
        }
        false => Apart::Given,
    }
}

impl Interpreter<'_> {
    fn printed(&self, tree: &Tree, at: At) -> String {
        let (mut text, mut left) = (String::new(), vec![Of(at)]);
        while let Some(part) = left.pop() {
            match part {
                Word(word) => text.push_str(word),
                // The compiler's own names begin with a space.
                Named(Name::NEW_TARGET) => text.push_str(".new.target"),
                Named(name) => text.push_str(self.store.text(name).to_string().trim_start()),
                Of(at) => match tree.node(tree.bare(at)) {
                    Node::Number(v) => text.push_str(&crate::number::text(v)),
                    _ => left.extend(parts(tree, at).into_iter().rev()),
                },
            }
        }
        text
    }

    /// The message of the TypeError of a value that the instruction `op` calls, or constructs with, and cannot: none where it can, or where
    /// that is seen as it is called, as it is of an unknown.
    pub fn refuses_call(
        &self,
        mem: &Mem,
        (code, op): (u32, u32),
        callee: Value,
        constructs: bool,
    ) -> Option<String> {
        let can = match constructs {
            true => is_constructor(self, mem, callee),
            false => operate::is_callable(mem, callee),
        };
        if can || as_unknown(callee).is_some() {
            return None;
        }
        let (source, number) = self.store.source_of(code);
        let (tree, place) = (&source.tree, self.store.code(code).place(op));
        let name = match within(tree, number, |nodes| called(tree, nodes, place)) {
            Some(at) => self.printed(tree, at),
            None => self.show(mem, callee),
        };
        let what = if constructs {
            "constructor"
        } else {
            "function"
        };
        Some(format!("{name} is not a {what}"))
    }

    /// The value with its type in front, as V8 shows one that the source has no words for. An unknown is shown without one, since nothing said yet
    /// which it has.
    pub fn described(&self, mem: &Mem, v: Value) -> String {
        if as_unknown(v).is_some() {
            return self.show(mem, v);
        }
        let kind = self.show(mem, operate::type_of(mem, v));
        match operate::kind(v) {
            Kind::Text(_) => format!("{kind} \"{}\"", self.show(mem, v)),
            Kind::Null | Kind::Boolean(_) | Kind::Number(_) => {
                format!("{kind} {}", self.show(mem, v))
            }
            _ => kind,
        }
    }

    /// The message of the TypeError of a value that is not iterable, where the machine that runs would iterate it.
    pub fn not_iterable(&self, mem: &Mem, stack: &Stack, v: Value) -> String {
        let called = calls(mem, stack).next();
        let said = called.and_then(|call| self.not_iterated(mem, call, v));
        said.unwrap_or_else(|| {
            let v = self.described(mem, v);
            format!("{v} is not iterable (cannot read property Symbol(Symbol.iterator))")
        })
    }

    fn not_iterated(&self, mem: &Mem, (code, op): (u32, u32), v: Value) -> Option<String> {
        let is_nullish = v == Value::UNDEFINED || v == Value::NULL;
        let code_of = self.store.code(code);
        let (source, number) = self.store.source_of(code);
        let (tree, place) = (&source.tree, code_of.place(op));
        let is_async = matches!(code_of.ops[op as usize], Op::Iterate { is_async: true, .. });
        let (of, is) = match code_of.ops[op as usize] {
            Op::Iterate { is_async: true, .. } if is_nullish => {
                let (v, key) = (self.show(mem, v), "Symbol(Symbol.asyncIterator)");
                return Some(format!("Cannot read properties of {v} (reading '{key}')"));
            }
            Op::Iterate { .. } => {
                let of = within(tree, number, |nodes| iterated(tree, nodes, place))?;
                let declares =
                    |node: &Node| matches!(node, Node::Declare { value, .. } if *value == of);
                let is_declared = |nodes: Range<usize>| tree.nodes[nodes].iter().any(declares);
                if within(tree, number, is_declared) && !is_named(tree.node(tree.bare(of))) {
                    return None;
                }
                let is = if is_async {
                    "is not async iterable"
                } else {
                    "is not iterable"
                };
                (of, is)
            }
            Op::AppendAll { .. } => match within(tree, number, |nodes| spread(tree, nodes, place))?
            {
                Spread::InArray(of) => (of, "is not iterable"),
                Spread::LastOfCall(of) if is_nullish => {
                    let (of, v) = (self.printed(tree, of), self.show(mem, v));
                    return Some(format!("{of} is not iterable (cannot read property {v})"));
                }
                Spread::LastOfCall(_) => {
                    let text =
                        "Spread syntax requires ...iterable[Symbol.iterator] to be a function";
                    return Some(text.to_owned());
                }
            },
            _ => return None,
        };
        Some(match callee_of(tree, tree.bare(of)) {
            Some(callee) => {
                // V8 finds the call itself of what is iterated asynchronously, and not what it calls.
                let of = if is_async { of } else { callee };
                let of = self.printed(tree, of);
                format!("{of} is not a function or its return value {is}")
            }
            None => format!("{} {is}", self.printed(tree, of)),
        })
    }

    /// The message of the TypeError of undefined or null that an object pattern would take apart.
    pub fn not_apart(&self, mem: &Mem, (code, op): (u32, u32), v: Value) -> String {
        let (source, number) = self.store.source_of(code);
        let (tree, place) = (&source.tree, self.store.code(code).place(op));
        let shown = self.show(mem, v);
        let (pattern, from) = within(tree, number, |nodes| apart(tree, nodes, place));
        let Node::ObjectPattern(list) = tree.node(pattern) else {
            unreachable!("found as one");
        };
        let first = tree.items(list).first().map(|at| tree.node(*at));
        let (key, value) = match first {
            Some(Node::Property { key, value, .. }) => match tree.node(key) {
                Node::Text(name) => (Some(self.store.text(name).to_string()), value),
                Node::Number(v) => (Some(crate::number::text(v)), value),
                _ => (None, value),
            },
            _ => (None, 0),
        };
        let is_plain = matches!(
            tree.node(value),
            Node::Identifier { .. } | Node::ArrayPattern(_) | Node::ObjectPattern(_)
        );
        let of = match from {
            Apart::Value(at) => self.printed(tree, at),
            Apart::Word(word) => word.to_owned(),
            Apart::Given | Apart::Inside => self.described(mem, v),
        };
        match key {
            Some(key) if !is_plain || matches!(from, Apart::Inside) => {
                format!("Cannot read properties of {shown} (reading '{key}')")
            }
            Some(key) => format!("Cannot destructure property '{key}' of '{of}' as it is {shown}."),
            None => format!("Cannot destructure '{of}' as it is {shown}."),
        }
    }

    /// The message of the TypeError of a `super()` whose constructor is none.
    pub fn not_super(&self, mem: &Mem, code: u32, callee: Value) -> String {
        let of = callee.as_object().filter(|r| mem.get(*r).is_callable());
        let name = match of {
            Some(r) if r == mem.get(self.realm).function_prototype => "null".to_owned(),
            Some(r) => self.function_name(mem, r),
            None => self.show(mem, callee),
        };
        let (source, number) = self.store.source_of(code);
        let mut class = source.tree.functions[number as usize].name;
        if class == Name::EMPTY {
            class = self.store.code(code).name;
        }
        let class = match class {
            Name::EMPTY => "anonymous class".to_owned(),
            name => self.store.text(name).to_string(),
        };
        format!("Super constructor {name} of {class} is not a constructor")
    }
}
