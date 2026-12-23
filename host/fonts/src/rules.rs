//! The settings' rules, and what they make of a pattern (fccfg.c's FcConfigSubstituteWithPat): a rule tests the pattern's values and,
//! where every test holds, edits them beside the value a test marked.

use std::sync::Arc;

use crate::languages::{LangSet, Near};
use crate::pattern::{Binding, Item, Object, Pattern, Truth, Value};
use crate::text::Text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compare {
    Equal,
    NotEqual,
    Less,
    LessEqual,
    More,
    MoreEqual,
    Contains,
    NotContains,
    /// FcOpListing: as Contains, and for strings Equal. A font selector's.
    Listing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Or,
    And,
    Plus,
    Minus,
    Times,
    Divide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Not,
    Floor,
    Ceil,
    Round,
    Trunc,
}

#[derive(Clone, Debug)]
pub enum Expr {
    Is(Value),
    /// The first value the pattern has for an object.
    Of(Object),
    Compare(Compare, Box<(Expr, Expr)>),
    Join(Join, Box<(Expr, Expr)>),
    Change(Change, Box<Expr>),
    If(Box<(Expr, Expr, Expr)>),
}

/// Which of the object's values a test asks (FcQual).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Any,
    All,
    First,
    NotFirst,
}

#[derive(Clone, Debug)]
pub struct Test {
    pub object: Object,
    pub which: Which,
    pub compare: Compare,
    pub ignore_blanks: bool,
    pub values: Vec<Expr>,
    /// Whether the value it finds is what an edit of its object is made beside: its target is its rule's.
    pub marks: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Assign,
    AssignReplace,
    Prepend,
    PrependFirst,
    Append,
    AppendLast,
    Delete,
    DeleteAll,
}

#[derive(Clone, Debug)]
pub struct Edit {
    pub object: Object,
    pub mode: Mode,
    pub values: Vec<Expr>,
    pub binding: Binding,
}

#[derive(Clone, Debug)]
pub enum Step {
    Test(Test),
    Edit(Edit),
}

pub type Rule = Vec<Step>;

/// FcConfigPromote: `v` as a value of `other`'s type, where it can be one.
fn promoted(v: &Value, other: &Value) -> Value {
    match (v, other) {
        (Value::Integer(_) | Value::Double(_), Value::Range(..)) => {
            let n = v.number().expect("a number");
            Value::Range(n, n)
        }
        (Value::Integer(i), _) => Value::Double(f64::from(*i)),
        (Value::Void, Value::Languages(_)) => Value::Languages(Arc::default()),
        (Value::Void, Value::Coverage(_)) => Value::Coverage(Arc::default()),
        (Value::Text(t), Value::Languages(_)) => {
            Value::Languages(Arc::new(LangSet::of(t.as_str())))
        }
        _ => v.clone(),
    }
}

/// An ordering question over the ends of two ranges, or of two numbers.
fn compare_ends(op: Compare, a: (f64, f64), b: (f64, f64)) -> bool {
    match op {
        Compare::Equal => a == b,
        Compare::NotEqual => a != b,
        Compare::Contains | Compare::Listing => a.0 >= b.0 && a.1 <= b.1,
        Compare::NotContains => !(a.0 >= b.0 && a.1 <= b.1),
        Compare::Less => a.1 < b.0,
        Compare::LessEqual => a.1 <= b.0,
        Compare::More => a.0 > b.1,
        Compare::MoreEqual => a.0 >= b.1,
    }
}

fn compare_text(op: Compare, ignore_blanks: bool, a: &Text, b: &Text) -> bool {
    let same = || match ignore_blanks {
        true => a.tight() == b.tight(),
        false => a.folded() == b.folded(),
    };
    match op {
        Compare::Equal | Compare::Listing => same(),
        Compare::NotEqual => !same(),
        Compare::Contains => a.folded().contains(b.folded()),
        Compare::NotContains => !a.folded().contains(b.folded()),
        _ => false,
    }
}

fn compare_truth(op: Compare, a: Truth, b: Truth) -> bool {
    let either = |t| t == Truth::DontCare;
    match op {
        Compare::Equal => a == b,
        Compare::NotEqual => a != b,
        Compare::Contains | Compare::Listing | Compare::MoreEqual => a == b || either(a),
        Compare::NotContains => a != b && !either(a),
        Compare::Less => a != b && either(b),
        Compare::LessEqual => a == b || either(b),
        Compare::More => a != b && either(a),
    }
}

/// Of two sets: whether they are equal, and whether the first holds the second.
fn compare_sets(op: Compare, equal: bool, holds: impl Fn() -> bool) -> bool {
    match op {
        Compare::Equal => equal,
        Compare::NotEqual => !equal,
        Compare::Contains | Compare::Listing => holds(),
        Compare::NotContains => !holds(),
        _ => false,
    }
}

/// FcConfigCompareValue. Of two types that are not one another's, only the questions that ask for a difference hold.
pub fn compare(a: &Value, op: Compare, ignore_blanks: bool, b: &Value) -> bool {
    let a = &promoted(a, b);
    let b = &promoted(b, a);
    match (a, b) {
        (Value::Text(a), Value::Text(b)) => compare_text(op, ignore_blanks, a, b),
        (Value::Bool(a), Value::Bool(b)) => compare_truth(op, *a, *b),
        (Value::Coverage(a), Value::Coverage(b)) => compare_sets(op, a == b, || a.holds(b)),
        (Value::Languages(a), Value::Languages(b)) => compare_sets(op, a == b, || a.holds(b)),
        (Value::Void, Value::Void) => {
            matches!(op, Compare::Equal | Compare::Contains | Compare::Listing)
        }
        _ => match (a.ends(), b.ends()) {
            (Some(a), Some(b)) => compare_ends(op, a, b),
            _ => matches!(op, Compare::NotEqual | Compare::NotContains),
        },
    }
}

/// The integer a double with no fraction is, as fontconfig answers arithmetic.
fn whole(d: f64) -> Value {
    if d == f64::from(d as i32) {
        Value::Integer(d as i32)
    } else {
        Value::Double(d)
    }
}

fn join(op: Join, a: &Value, b: &Value) -> Value {
    let a = &promoted(a, b);
    let b = &promoted(b, a);
    let truth = |t: &Truth| *t != Truth::False;
    match (op, a, b) {
        (Join::Plus, Value::Double(a), Value::Double(b)) => whole(a + b),
        (Join::Minus, Value::Double(a), Value::Double(b)) => whole(a - b),
        (Join::Times, Value::Double(a), Value::Double(b)) => whole(a * b),
        (Join::Divide, Value::Double(a), Value::Double(b)) => whole(a / b),
        (Join::Or, Value::Bool(a), Value::Bool(b)) => Value::Bool((truth(a) || truth(b)).into()),
        (Join::And, Value::Bool(a), Value::Bool(b)) => Value::Bool((truth(a) && truth(b)).into()),
        (Join::Plus, Value::Text(a), Value::Text(b)) => {
            Value::text(&[a.as_str(), b.as_str()].concat())
        }
        (Join::Plus, Value::Coverage(a), Value::Coverage(b)) => {
            Value::Coverage(Arc::new(a.with(b)))
        }
        (Join::Minus, Value::Coverage(a), Value::Coverage(b)) => {
            Value::Coverage(Arc::new(a.without(b)))
        }
        (Join::Plus, Value::Languages(a), Value::Languages(b)) => {
            Value::Languages(Arc::new(a.with(b)))
        }
        (Join::Minus, Value::Languages(a), Value::Languages(b)) => {
            Value::Languages(Arc::new(a.without(b)))
        }
        _ => Value::Void,
    }
}

impl Expr {
    /// FcConfigEvaluate.
    fn value(&self, p: &Pattern) -> Value {
        match self {
            Expr::Is(v) => v.clone(),
            Expr::Of(object) => p.first(*object).cloned().unwrap_or(Value::Void),
            Expr::Compare(op, sides) => {
                Value::Bool(compare(&sides.0.value(p), *op, false, &sides.1.value(p)).into())
            }
            Expr::Join(op, sides) => join(*op, &sides.0.value(p), &sides.1.value(p)),
            Expr::Change(op, of) => match (op, of.value(p)) {
                (Change::Not, Value::Bool(t)) => Value::Bool((t == Truth::False).into()),
                (Change::Not, _) => Value::Void,
                (_, v @ Value::Integer(_)) => v,
                (Change::Floor, Value::Double(d)) => Value::Integer(d.floor() as i32),
                (Change::Ceil, Value::Double(d)) => Value::Integer(d.ceil() as i32),
                (Change::Round, Value::Double(d)) => Value::Integer((d + 0.5).floor() as i32),
                (Change::Trunc, Value::Double(d)) => Value::Integer(d.trunc() as i32),
                _ => Value::Void,
            },
            Expr::If(parts) => match parts.0.value(p) {
                Value::Bool(Truth::False) => parts.2.value(p),
                Value::Bool(_) => parts.1.value(p),
                _ => Value::Void,
            },
        }
    }
}

impl Test {
    /// FcConfigMatchValueList: the place of the value of `values` the test finds, the first it finds where it asks for several.
    /// A family that is not there undoes what those before it found, so of several families the last has to be there.
    fn finds(&self, p: &Pattern, values: &[Item]) -> Option<usize> {
        let mut found = None;
        for e in &self.values {
            let want = e.value(p);
            let holds = |i: &Item| compare(&i.value, self.compare, self.ignore_blanks, &want);
            if self.which == Which::All {
                found = values.iter().all(holds).then(|| found.unwrap_or(0));
                continue;
            }
            let at = values.iter().position(holds);
            found = match self.object == Object::FAMILY && self.compare == Compare::Equal {
                true => at.map(|at| found.unwrap_or(at)),
                false => found.or(at),
            };
        }
        found
    }
}

/// Where an edit of an object is made: the value a test of it marked.
struct Marks(Vec<(Object, Option<usize>)>);

impl Marks {
    fn of(&self, object: Object) -> Option<usize> {
        self.0.iter().find(|m| m.0 == object).and_then(|m| m.1)
    }

    fn set(&mut self, object: Object, at: Option<usize>) {
        match self.0.iter_mut().find(|m| m.0 == object) {
            Some(m) => m.1 = at,
            None => self.0.push((object, at)),
        }
    }
}

fn edit(p: &mut Pattern, e: &Edit, marks: &mut Marks) {
    let evaluated = e.values.iter().map(|x| x.value(p));
    let values: Vec<Value> = evaluated.filter(|v| *v != Value::Void).collect();
    // FcConfigAdd refuses a list with one value the object does not take, and what the mode removes is removed all the same.
    let values = match values.iter().all(|v| e.object.takes(v)) {
        true => values,
        false => Vec::new(),
    };
    let at = marks.of(e.object);
    let by_mark = matches!(e.mode, Mode::Assign | Mode::Prepend | Mode::Append);
    let beside = by_mark && at.is_some_and(|at| p.values(e.object)[at].strong);
    let strong = match e.binding {
        Binding::Weak => false,
        Binding::Strong => true,
        Binding::Same => beside,
    };
    let n = values.len();
    let new = values.into_iter().map(|value| Item { value, strong });
    p.change(e.object, |list| {
        let (range, mark) = match (e.mode, at) {
            (Mode::Assign, Some(at)) => (at..at + 1, (n > 0).then_some(at)),
            (Mode::Assign | Mode::AssignReplace, _) => (0..list.len(), None),
            (Mode::Prepend, Some(at)) => (at..at, Some(at + n)),
            (Mode::Prepend | Mode::PrependFirst, at) => (0..0, at.map(|at| at + n)),
            (Mode::Append, Some(at)) => (at + 1..at + 1, Some(at)),
            (Mode::Append | Mode::AppendLast, at) => (list.len()..list.len(), at),
            (Mode::Delete, Some(at)) => (at..at + 1, None),
            (Mode::Delete | Mode::DeleteAll, _) => (0..list.len(), None),
        };
        match e.mode {
            Mode::Delete | Mode::DeleteAll => {
                list.drain(range);
            }
            _ => {
                list.splice(range, new);
            }
        }
        marks.set(e.object, mark);
    });
}

fn apply(rule: &Rule, p: &mut Pattern) {
    let mut marks = Marks(Vec::new());
    for step in rule {
        match step {
            Step::Test(t) => {
                let values = p.values(t.object);
                if values.is_empty() {
                    // Of no value at all, everything asked of all of them holds.
                    if t.which == Which::All {
                        continue;
                    }
                    return;
                }
                let found = t.finds(p, values);
                if t.marks && marks.of(t.object).is_none() {
                    marks.set(t.object, found);
                }
                match (found, t.which) {
                    (None, _) => return,
                    (Some(0), Which::NotFirst) => return,
                    (Some(at), Which::First) if at > 0 => return,
                    _ => {}
                }
            }
            Step::Edit(e) => edit(p, e, &mut marks),
        }
    }
}

/// Every rule, in the order the settings state them.
pub fn substitute(rules: &[Rule], p: &mut Pattern) {
    for rule in rules {
        apply(rule, p);
    }
}

/// FcConfigSubstituteWithPat's own step before the rules: the person's languages stand behind those asked for, unless one of them
/// is asked for or none is meant (`und`).
pub fn add_languages(p: &mut Pattern, langs: &[String]) {
    for lang in langs {
        let asked = |i: &Item| match &i.value {
            Value::Languages(s) => s.holds(&LangSet::of(lang)) || s.holds(&LangSet::of("und")),
            v => v
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(lang) || s.eq_ignore_ascii_case("und")),
        };
        if p.values(Object::LANG).iter().any(asked) {
            return;
        }
        p.change(Object::LANG, |v| {
            v.push(Item {
                value: Value::text(lang),
                strong: false,
            });
        });
    }
}

/// How near a font's languages are to one asked for, 0 for the same (FcCompareLang).
pub fn language_distance(asked: &Value, font: &Value) -> Option<f64> {
    let near = match (asked, font) {
        (Value::Languages(a), Value::Languages(b)) => a.near_set(b),
        (Value::Languages(a), Value::Text(b)) => a.near(b.as_str()),
        (Value::Text(a), Value::Languages(b)) => b.near(a.as_str()),
        (Value::Text(a), Value::Text(b)) => crate::languages::compare(a.as_str(), b.as_str()),
        _ => return None,
    };
    Some(match near {
        Near::Equal => 0.0,
        Near::OtherTerritory => 1.0,
        Near::OtherLanguage => 2.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn families(list: &[(&str, bool)]) -> Pattern {
        let mut p = Pattern::default();
        p.change(Object::FAMILY, |v| {
            v.extend(list.iter().map(|&(s, strong)| Item {
                value: Value::text(s),
                strong,
            }));
        });
        p
    }

    fn said(p: &Pattern) -> String {
        let of = |i: &Item| {
            let name = i.value.as_str().expect("a family");
            format!("{name}{}", if i.strong { "!" } else { "" })
        };
        let all: Vec<String> = p.values(Object::FAMILY).iter().map(of).collect();
        all.join(" ")
    }

    fn test(which: Which, compare: Compare, values: &[&str]) -> Step {
        Step::Test(Test {
            object: Object::FAMILY,
            which,
            compare,
            ignore_blanks: true,
            values: values.iter().map(|s| Expr::Is(Value::text(s))).collect(),
            marks: true,
        })
    }

    fn step(mode: Mode, binding: Binding, values: &[&str]) -> Step {
        Step::Edit(Edit {
            object: Object::FAMILY,
            mode,
            binding,
            values: values.iter().map(|s| Expr::Is(Value::text(s))).collect(),
        })
    }

    /// Each edit beside the value a test marked, and where none did.
    #[test]
    fn editing() {
        use Binding::*;
        let marked = || test(Which::Any, Compare::Equal, &["B b"]);
        for (steps, want) in [
            (
                vec![marked(), step(Mode::Prepend, Same, &["x", "y"])],
                "a x! y! bB! c",
            ),
            (
                vec![marked(), step(Mode::Append, Same, &["x"])],
                "a bB! x! c",
            ),
            (
                vec![marked(), step(Mode::AppendLast, Same, &["x"])],
                "a bB! c x",
            ),
            (
                vec![marked(), step(Mode::PrependFirst, Strong, &["x"])],
                "x! a bB! c",
            ),
            (
                vec![marked(), step(Mode::Assign, Weak, &["x", "y"])],
                "a x y c",
            ),
            (vec![marked(), step(Mode::AssignReplace, Weak, &["x"])], "x"),
            (vec![marked(), step(Mode::Delete, Weak, &[])], "a c"),
            (vec![marked(), step(Mode::DeleteAll, Weak, &[])], ""),
            (vec![step(Mode::Prepend, Same, &["x"])], "x a bB! c"),
            (vec![step(Mode::Assign, Strong, &["x"])], "x!"),
            // A mark stays on its value whatever is put before it, and on the first of what replaced it.
            (
                vec![
                    marked(),
                    step(Mode::Prepend, Weak, &["x"]),
                    step(Mode::Append, Weak, &["y"]),
                    step(Mode::Assign, Weak, &["z"]),
                    step(Mode::Prepend, Weak, &["w"]),
                ],
                "a x w z y c",
            ),
            (
                vec![
                    test(Which::First, Compare::Equal, &["bb"]),
                    step(Mode::DeleteAll, Weak, &[]),
                ],
                "a bB! c",
            ),
            (
                vec![
                    test(Which::NotFirst, Compare::Equal, &["bb"]),
                    step(Mode::Delete, Weak, &[]),
                ],
                "a c",
            ),
            (
                vec![
                    test(Which::All, Compare::NotEqual, &["d"]),
                    step(Mode::Append, Weak, &["d"]),
                ],
                "a d bB! c",
            ),
            (
                vec![
                    test(Which::All, Compare::NotEqual, &["c"]),
                    step(Mode::Append, Weak, &["d"]),
                ],
                "a bB! c",
            ),
            (
                vec![
                    test(Which::Any, Compare::Equal, &["d", "c"]),
                    step(Mode::Delete, Weak, &[]),
                ],
                "a bB!",
            ),
            (
                vec![
                    test(Which::Any, Compare::Equal, &["c", "d"]),
                    step(Mode::Delete, Weak, &[]),
                ],
                "a bB! c",
            ),
        ] {
            let mut p = families(&[("a", false), ("bB", true), ("c", false)]);
            apply(&steps, &mut p);
            assert_eq!(said(&p), want, "{steps:?}");
        }
    }

    #[test]
    fn no_value() {
        let mut p = Pattern::default();
        let any = vec![
            test(Which::Any, Compare::NotEqual, &["d"]),
            step(Mode::Append, Binding::Weak, &["d"]),
        ];
        apply(&any, &mut p);
        assert_eq!(said(&p), "");
        let all = vec![
            test(Which::All, Compare::Equal, &["d"]),
            step(Mode::Append, Binding::Weak, &["d"]),
        ];
        apply(&all, &mut p);
        assert_eq!(said(&p), "d");
        // A value the object does not take is not added.
        let bad = Step::Edit(Edit {
            object: Object::FAMILY,
            mode: Mode::Append,
            values: vec![Expr::Is(Value::text("e")), Expr::Is(Value::Integer(1))],
            binding: Binding::Weak,
        });
        apply(&vec![bad], &mut p);
        assert_eq!(said(&p), "d");
    }

    #[test]
    fn arithmetic() {
        let mut p = Pattern::default();
        p.add(Object::SIZE, Value::Range(8.0, 12.0));
        p.add(Object::WEIGHT, Value::Integer(80));
        let of = |op, a, b| Expr::Join(op, Box::new((a, b))).value(&p);
        let n = |i| Expr::Is(Value::Integer(i));
        assert_eq!(
            of(Join::Plus, Expr::Of(Object::WEIGHT), n(20)),
            Value::Integer(100)
        );
        assert_eq!(of(Join::Divide, n(5), n(2)), Value::Double(2.5));
        assert_eq!(
            of(Join::Plus, n(5), Expr::Is(Value::text("x"))),
            Value::Void
        );
        assert!(compare(
            &Value::Integer(10),
            Compare::Contains,
            false,
            &Value::Range(8.0, 12.0)
        ));
        assert!(compare(
            &Value::Integer(13),
            Compare::More,
            false,
            &Value::Range(8.0, 12.0)
        ));
        assert!(!compare(
            &Value::Integer(1),
            Compare::Equal,
            false,
            &Value::text("1")
        ));
        assert!(compare(
            &Value::Integer(1),
            Compare::NotEqual,
            false,
            &Value::text("1")
        ));
    }

    #[test]
    fn languages() {
        let langs = ["en".to_owned(), "de".to_owned()];
        let mut p = Pattern::default();
        p.add(Object::LANG, Value::text("ja"));
        add_languages(&mut p, &langs);
        assert_eq!(p.values(Object::LANG).len(), 3);
        for already in ["en", "und"] {
            let mut p = Pattern::default();
            p.add(Object::LANG, Value::text(already));
            add_languages(&mut p, &langs);
            assert_eq!(p.values(Object::LANG).len(), 1, "{already}");
        }
    }
}
