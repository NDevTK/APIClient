//! css-values-4 §10 Mathematical Expressions: a calculation is parsed into a tree, whose nodes are simplified (§10.10.1) as they
//! are made. The parser keeps its own stack.
//!
//! The order of a sum's terms, and what of a product is folded, are Chrome 159's, by asking it.
//!
//! Residual. Not covered: `random()`, `env()` within a calculation where the property reads no tokens. The next diff builds:
//! random(), whose name per element css-values-5 §9 gives. Absence shows as: such a value is refused.

use crate::keywords::{Keyword, kw};
use crate::numeric::{Measure, Unit};
use crate::parser::{Span, Text};
use crate::token::{Kind, Token};
use crate::unit::Unit as CodeUnit;
use crate::value::{Item, Values};
use renderer_base::Work;
use renderer_content::store::{Name, Store};
use std::task::Poll;

/// §10.9 Type Checking: the power of each measure in it.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Type {
    powers: [i8; 7],
    /// A percentage is in it.
    percent: bool,
}

impl Type {
    fn of(measure: Measure) -> Type {
        let mut powers = [0; 7];
        if measure != Measure::Number {
            powers[measure as usize] = 1;
        }
        Type {
            powers,
            percent: false,
        }
    }

    fn times(self, other: Type, sign: i8) -> Option<Type> {
        let mut powers = self.powers;
        for (power, by) in powers.iter_mut().zip(other.powers) {
            *power = power.checked_add(by.checked_mul(sign)?)?;
        }
        let percent = self.percent || other.percent;
        Some(Type { powers, percent })
    }

    /// The type of a sum or a comparison of the two.
    fn with(self, other: Type) -> Option<Type> {
        let percent = self.percent || other.percent;
        (self.powers == other.powers).then_some(Type { percent, ..self })
    }

    fn is(self, measure: Measure) -> bool {
        self.powers == Type::of(measure).powers
    }
}

/// What a value may be made of where it stands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Allowed {
    pub measure: Measure,
    /// Percentages are of the measure.
    pub percent: bool,
    pub anchor: bool,
    pub anchor_size: bool,
    /// The letters of the channels that can stand in it, the index in `CHANNELS`.
    pub channels: Option<u8>,
    /// `size` can stand in it.
    pub size: bool,
    /// It is a calculation by its place, with no function around.
    pub sum: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Op {
    /// A number with a unit, canonical where it has a canonical one.
    Leaf(f64, Unit),
    /// A keyword: a channel, `size`, `none`, a strategy of rounding.
    Word(Keyword),
    Name(Name),
    Sum,
    Product,
    Negate,
    Invert,
    Call(Keyword),
}

#[derive(Clone, Copy, Debug)]
struct Node {
    op: Op,
    kind: Type,
    /// Its operands, by their place in `Calculation::kids`.
    first: u32,
    count: u32,
}

/// A bracket or a function that is open.
#[derive(Debug)]
struct Level {
    /// None for brackets.
    call: Option<Keyword>,
    end: u32,
    args: Vec<u32>,
    /// The terms of the sum so far.
    terms: Vec<u32>,
    negative: bool,
    product: Option<u32>,
    /// What stands before the next operand of the product.
    divides: bool,
    /// An operand is next.
    waits: bool,
}

impl Level {
    fn new(call: Option<Keyword>, end: u32) -> Level {
        Level {
            call,
            end,
            args: Vec::new(),
            terms: Vec::new(),
            negative: false,
            product: None,
            divides: false,
            waits: true,
        }
    }
}

/// A calculation being read: a plain value.
#[derive(Debug)]
pub struct Calculation {
    at: u32,
    allowed: Allowed,
    nodes: Vec<Node>,
    kids: Vec<u32>,
    levels: Vec<Level>,
    begun: bool,
}

/// What it was read as: whether percentages are in it, the items, and its number if it is one.
#[derive(Clone, Debug)]
pub struct Read {
    pub items: Vec<Item>,
    pub leaf: Option<(f64, Unit)>,
}

/// The functions of a calculation.
pub fn is_function(keyword: Keyword, allowed: &Allowed) -> bool {
    match keyword {
        kw::ANCHOR => allowed.anchor,
        kw::ANCHOR_SIZE => allowed.anchor_size,
        _ => (kw::CALC..=kw::WEBKIT_CALC).contains(&keyword),
    }
}

impl Calculation {
    /// `at` is a function's token.
    pub fn new(at: u32, call: Keyword, end: u32, allowed: Allowed) -> Calculation {
        Calculation {
            at: at + 1,
            allowed,
            nodes: Vec::new(),
            kids: Vec::new(),
            levels: vec![Level::new(Some(call), end)],
            begun: false,
        }
    }

    /// The sum of `span`, with no function around.
    pub fn of_sum(span: Span, allowed: Allowed) -> Calculation {
        Calculation::new(span.start.wrapping_sub(1), kw::CALC, span.end, allowed)
    }

    /// Goes on. Ready with none where it is no calculation, or one of another type.
    pub fn step<U: CodeUnit>(
        &mut self,
        text: Text<'_, U>,
        store: &Store,
        values: &mut Values,
        work: &mut Work,
    ) -> Poll<Option<Read>> {
        if !std::mem::replace(&mut self.begun, true)
            && let Some(Level {
                call: Some(call @ (kw::ANCHOR | kw::ANCHOR_SIZE)),
                end,
                ..
            }) = self.levels.last()
            && self.anchor(text, store, *call, *end).is_none()
        {
            return Poll::Ready(None);
        }
        while !work.is_done() {
            work.charge(1);
            let level = self.levels.last().expect("the outermost one is open");
            let spaced = text
                .get(self.at)
                .is_some_and(|t| t.kind == Kind::Whitespace);
            self.at = text.skip_spaces(self.at);
            if self.at >= level.end {
                let Some(node) = self.close() else {
                    return Poll::Ready(None);
                };
                if self.levels.is_empty() {
                    return Poll::Ready(self.finish(node, values));
                }
                if self.operand(node).is_none() {
                    return Poll::Ready(None);
                }
                self.at += 1;
                continue;
            }
            let token = text.tokens[self.at as usize];
            let read = if level.waits {
                self.value(text, store, token)
            } else {
                self.operator(text, token, spaced)
            };
            if read.is_none() {
                return Poll::Ready(None);
            }
        }
        Poll::Pending
    }

    fn level(&mut self) -> &mut Level {
        self.levels.last_mut().expect("the outermost one is open")
    }

    /// §10.1 Basic Arithmetic: calc(): `+` and `-` have white space on both sides.
    fn operator<U: CodeUnit>(
        &mut self,
        text: Text<'_, U>,
        token: Token,
        spaced: bool,
    ) -> Option<()> {
        self.at += 1;
        if token.kind == Kind::Comma {
            let sum = self.sum()?;
            let level = self.level();
            level.args.push(sum);
            level.waits = true;
            // A calculation and brackets have one argument.
            return level
                .call
                .filter(|c| *c != kw::CALC && *c != kw::WEBKIT_CALC)
                .map(|_| ());
        }
        let is = |c| text.source.is_delim(token, c);
        if is(b'*') || is(b'/') {
            let level = self.level();
            level.divides = is(b'/');
            level.waits = true;
            return Some(());
        }
        let behind = text.get(self.at)?;
        if !(is(b'+') || is(b'-')) || !spaced || behind.kind != Kind::Whitespace {
            return None;
        }
        self.term()?;
        let level = self.level();
        level.negative = is(b'-');
        level.waits = true;
        Some(())
    }

    fn value<U: CodeUnit>(&mut self, text: Text<'_, U>, store: &Store, token: Token) -> Option<()> {
        self.at += 1;
        if self.alone(text, token).is_some() {
            return Some(());
        }
        match token.kind {
            Kind::Number => self.number(text.source.number(token), Unit::Number),
            Kind::Percentage => self.number(text.source.number(token), Unit::Percent),
            Kind::Dimension => {
                let unit = unit_of(text, token)?;
                self.number(text.source.number(token), unit)
            }
            Kind::OpenRound => {
                self.levels
                    .push(Level::new(None, token.link.min(text.end())));
                Some(())
            }
            Kind::Function => {
                let call = keyword_of(text, token)?;
                if !is_function(call, &self.allowed) {
                    return None;
                }
                let end = token.link.min(text.end());
                self.levels.push(Level::new(Some(call), end));
                if call == kw::ANCHOR || call == kw::ANCHOR_SIZE {
                    self.anchor(text, store, call, end)?;
                }
                Some(())
            }
            Kind::Ident => {
                let word = keyword_of(text, token)?;
                self.word(word)
            }
            _ => None,
        }
    }

    fn word(&mut self, word: Keyword) -> Option<()> {
        let number = match word {
            kw::E => Some(std::f64::consts::E),
            kw::PI => Some(std::f64::consts::PI),
            kw::INFINITY => Some(f64::INFINITY),
            kw::MINUS_INFINITY => Some(f64::NEG_INFINITY),
            kw::NAN => Some(f64::NAN),
            _ => None,
        };
        if let Some(number) = number {
            return self.number(number, Unit::Number);
        }
        let level = self.levels.last()?;
        let begins = level.terms.is_empty() && level.product.is_none();
        let strategy = level.call == Some(kw::ROUND)
            && level.args.is_empty()
            && begins
            && matches!(word, kw::NEAREST | kw::UP | kw::DOWN | kw::TO_ZERO);
        let open =
            level.call == Some(kw::CLAMP) && level.args.len() != 1 && begins && word == kw::NONE;
        let size = self.allowed.size && word == kw::SIZE;
        let kind = if size {
            Type::of(self.allowed.measure)
        } else {
            Type::default()
        };
        if !(strategy || open || size || self.is_channel(word)) {
            return None;
        }
        let node = self.put(Op::Word(word), kind, &[]);
        self.operand(node)
    }

    fn is_channel(&self, word: Keyword) -> bool {
        let Some(space) = self.allowed.channels else {
            return false;
        };
        is_channel(word, space)
    }

    /// css-anchor-position-1 §3.2 The anchor() Function and §4.1 The anchor-size() Function: what stands before the comma.
    fn anchor<U: CodeUnit>(
        &mut self,
        text: Text<'_, U>,
        store: &Store,
        call: Keyword,
        end: u32,
    ) -> Option<()> {
        let comma = text.find(self.at..end, |kind| kind == Kind::Comma);
        let (mut name, mut side) = (None, None);
        let mut at = text.skip_spaces(self.at);
        while at < comma {
            let token = text.tokens[at as usize];
            let node = match token.kind {
                Kind::Ident if text.is_custom(token) => {
                    let ident = store.intern(text.source.name_text(token));
                    (name.is_none(), true, Op::Name(ident))
                }
                Kind::Ident => {
                    let word = keyword_of(text, token)?;
                    let known = if call == kw::ANCHOR {
                        kw::INSIDE..=kw::CENTER
                    } else {
                        kw::WIDTH..=kw::SELF_INLINE
                    };
                    let is = known.contains(&word);
                    (is && side.is_none(), false, Op::Word(word))
                }
                Kind::Percentage if call == kw::ANCHOR => {
                    let value = text.source.number(token);
                    (side.is_none(), false, Op::Leaf(value, Unit::Percent))
                }
                _ => return None,
            };
            let (true, is_name, op) = node else {
                return None;
            };
            let node = self.put(op, Type::default(), &[]);
            *(if is_name { &mut name } else { &mut side }) = Some(node);
            at = text.skip_spaces(at + 1);
        }
        // Something stands before a comma.
        let some = name.is_some() || side.is_some() || comma == end;
        if !some || call == kw::ANCHOR && side.is_none() {
            return None;
        }
        self.at = comma + u32::from(comma < end);
        let level = self.level();
        level.args.extend(name.into_iter().chain(side));
        // Nothing may stand behind the comma, and nothing need where there is none.
        level.waits = comma < end;
        Some(())
    }

    /// §4.2: the units that have one are canonical in a calculation.
    fn number(&mut self, value: f64, unit: Unit) -> Option<()> {
        let mut kind = Type::of(unit.measure());
        if unit == Unit::Percent {
            if self.allowed.percent {
                kind = Type::of(self.allowed.measure);
            }
            kind.percent = true;
        }
        let (value, unit) = canonical(value, unit);
        let node = self.put(Op::Leaf(value, unit), kind, &[]);
        self.operand(node)
    }

    /// What stands for an anchor that is not there, where it is a number by itself: a value of its own, whose unit stays and
    /// whose zero needs none.
    fn alone<U: CodeUnit>(&mut self, text: Text<'_, U>, token: Token) -> Option<()> {
        let level = self.levels.last()?;
        let anchor =
            matches!(level.call, Some(kw::ANCHOR | kw::ANCHOR_SIZE)) && level.product.is_none();
        if !anchor || text.skip_spaces(self.at) < level.end {
            return None;
        }
        if !matches!(token.kind, Kind::Number | Kind::Dimension) {
            return None;
        }
        let value = text.source.number(token);
        let unit = match token.kind {
            Kind::Number if value == 0.0 => Unit::Px,
            Kind::Dimension => unit_of(text, token)?,
            _ => return None,
        };
        let node = self.put(Op::Leaf(value, unit), Type::of(unit.measure()), &[]);
        self.operand(node)
    }

    fn put(&mut self, op: Op, kind: Type, kids: &[u32]) -> u32 {
        let first = self.kids.len() as u32;
        self.kids.extend_from_slice(kids);
        self.nodes.push(Node {
            op,
            kind,
            first,
            count: kids.len() as u32,
        });
        self.nodes.len() as u32 - 1
    }

    fn node(&self, at: u32) -> Node {
        self.nodes[at as usize]
    }

    fn kids(&self, at: u32) -> &[u32] {
        let node = self.node(at);
        &self.kids[node.first as usize..][..node.count as usize]
    }

    fn leaf(&self, at: u32) -> Option<(f64, Unit)> {
        match self.node(at).op {
            Op::Leaf(value, unit) => Some((value, unit)),
            _ => None,
        }
    }

    fn operand(&mut self, node: u32) -> Option<()> {
        let level = self.level();
        level.waits = false;
        let divides = std::mem::take(&mut level.divides);
        let product = match level.product {
            None => node,
            Some(product) => self.product(product, node, divides)?,
        };
        self.level().product = Some(product);
        Some(())
    }

    /// Ends a product, a term of the sum.
    fn term(&mut self) -> Option<()> {
        let level = self.level();
        let product = level.product.take()?;
        let negative = std::mem::take(&mut level.negative);
        let product = if negative {
            self.negated(product)
        } else {
            product
        };
        self.level().terms.push(product);
        Some(())
    }

    fn scaled(&mut self, node: u32, by: f64) -> Option<u32> {
        let Node {
            op,
            kind,
            count: node_count,
            ..
        } = self.node(node);
        match op {
            Op::Leaf(value, unit) => Some(self.put(Op::Leaf(value * by, unit), kind, &[])),
            // A sum of two numbers; Chrome 159 leaves a longer one as it is.
            Op::Sum
                if node_count == 2
                    && self.kids(node).iter().all(|kid| self.leaf(*kid).is_some()) =>
            {
                let kids = self.kids(node).to_vec();
                let kids: Option<Vec<u32>> = kids.iter().map(|kid| self.scaled(*kid, by)).collect();
                Some(self.put(Op::Sum, kind, &kids?))
            }
            Op::Product => match *self.kids(node) {
                [first, second]
                    if self
                        .leaf(first)
                        .is_some_and(|(_, unit)| unit == Unit::Number) =>
                {
                    let first = self.scaled(first, by)?;
                    Some(self.put(Op::Product, kind, &[first, second]))
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn negated(&mut self, node: u32) -> u32 {
        let Node { op, kind, .. } = self.node(node);
        if op == Op::Negate {
            return self.kids(node)[0];
        }
        self.scaled(node, -1.0)
            .unwrap_or_else(|| self.put(Op::Negate, kind, &[node]))
    }

    fn product(&mut self, a: u32, b: u32, divides: bool) -> Option<u32> {
        let kind = self
            .node(a)
            .kind
            .times(self.node(b).kind, if divides { -1 } else { 1 })?;
        let plain = |leaf: Option<(f64, Unit)>| leaf.filter(|l| l.1 == Unit::Number).map(|l| l.0);
        if let Some(by) = plain(self.leaf(b)) {
            let by = if divides { 1.0 / by } else { by };
            if let Some(scaled) = self.scaled(a, by) {
                return Some(scaled);
            }
            let by = self.put(Op::Leaf(by, Unit::Number), Type::default(), &[]);
            return Some(self.put(Op::Product, kind, &[by, a]));
        }
        if !divides {
            if let Some(by) = plain(self.leaf(a))
                && let Some(scaled) = self.scaled(b, by)
            {
                return Some(scaled);
            }
            let call = matches!(self.node(a).op, Op::Call(_));
            let kids = if call && self.leaf(b).is_some() {
                [b, a]
            } else {
                [a, b]
            };
            return Some(self.put(Op::Product, kind, &kids));
        }
        let by = Type::default().times(self.node(b).kind, -1)?;
        let by = self.put(Op::Invert, by, &[b]);
        Some(self.put(Op::Product, kind, &[a, by]))
    }

    /// Ends the sum of the innermost level.
    fn sum(&mut self) -> Option<u32> {
        self.term()?;
        let terms = std::mem::take(&mut self.level().terms);
        if let [only] = *terms {
            return Some(only);
        }
        let mut kind = self.node(terms[0]).kind;
        let mut leaves: Vec<(f64, Unit, Type)> = Vec::new();
        let mut others = Vec::new();
        let mut number = false;
        let mut add = |calculation: &Calculation, term: u32| {
            let node = calculation.node(term);
            match node.op {
                Op::Leaf(value, unit) => {
                    number |= unit == Unit::Number;
                    match leaves.iter_mut().find(|leaf| leaf.1 == unit) {
                        Some(leaf) => leaf.0 += value,
                        None => leaves.push((value, unit, node.kind)),
                    }
                }
                _ => others.push(term),
            }
        };
        for term in &terms {
            let node = self.node(*term);
            kind = kind.with(node.kind)?;
            // What is subtracted from a sum is subtracted by its terms.
            if node.op == Op::Negate
                && let [within] = *self.kids(*term)
                && self.node(within).op == Op::Sum
            {
                for kid in self.kids(within).to_vec() {
                    let kid = self.negated(kid);
                    add(self, kid);
                }
                continue;
            }
            match node.op {
                Op::Sum => self.kids(*term).iter().for_each(|kid| add(self, *kid)),
                _ => add(self, *term),
            }
        }
        leaves.sort_by_key(|leaf| leaf.1);
        let leaves: Vec<u32> = (leaves.into_iter())
            .map(|(value, unit, kind)| self.put(Op::Leaf(value, unit), kind, &[]))
            .collect();
        // A sum of plain numbers keeps its order.
        let kids = match number && self.leaf(terms[0]).is_none() {
            true => [others, leaves].concat(),
            false => [leaves, others].concat(),
        };
        match *kids {
            [only] => Some(only),
            _ => Some(self.put(Op::Sum, kind, &kids)),
        }
    }

    /// Ends the innermost level: its node.
    fn close(&mut self) -> Option<u32> {
        let level = self.levels.last()?;
        // A function without arguments, and one of anchors without a second one.
        let empty = level.waits && level.product.is_none() && level.terms.is_empty();
        let none = matches!(level.call, Some(kw::SIBLING_INDEX | kw::SIBLING_COUNT));
        let anchor = matches!(level.call, Some(kw::ANCHOR | kw::ANCHOR_SIZE))
            && !level.waits
            && level.product.is_none();
        if !anchor && !(empty && none) {
            if level.waits {
                return None;
            }
            let sum = self.sum()?;
            self.level().args.push(sum);
        }
        let level = self.levels.pop()?;
        match level.call {
            None | Some(kw::CALC | kw::WEBKIT_CALC) => match *level.args {
                [only] => Some(only),
                _ => None,
            },
            Some(call) => self.call(call, level.args),
        }
    }

    /// §10.2 to §10.7: a function of its arguments, or its value where they are numbers.
    fn call(&mut self, call: Keyword, args: Vec<u32>) -> Option<u32> {
        let mut args = args;
        let leaves: Option<Vec<(f64, Unit)>> = args.iter().map(|arg| self.leaf(*arg)).collect();
        // Percentages are compared once what they are of is known.
        let leaves = leaves.filter(|leaves| {
            leaves.iter().all(|(_, unit)| {
                *unit == leaves[0].1
                    && (unit.canonical().is_some()
                        || *unit == Unit::Number
                        || *unit == Unit::Percent && !self.allowed.percent)
            })
        });
        let kinds: Vec<Type> = args.iter().map(|arg| self.node(*arg).kind).collect();
        let same = |kinds: &[Type]| {
            let first = *kinds.first()?;
            kinds[1..]
                .iter()
                .try_fold(first, |all, kind| all.with(*kind))
        };
        let count = |from: usize, to: usize| (from..=to).contains(&args.len()).then_some(());
        let number = Type::default();
        let is_word =
            |calculation: &Calculation, at: u32| matches!(calculation.node(at).op, Op::Word(_));
        let kind = match call {
            kw::MIN | kw::MAX if args.len() == 1 => return Some(args[0]),
            kw::MIN | kw::MAX | kw::HYPOT => same(&kinds)?,
            kw::CLAMP => {
                count(3, 3)?;
                let none = [is_word(self, args[0]), is_word(self, args[2])];
                let of: Vec<Type> = (0..3)
                    .filter(|i| *i == 1 || !none[*i / 2])
                    .map(|i| kinds[i])
                    .collect();
                let kind = same(&of)?;
                if none[0] || none[1] {
                    let rest: Vec<u32> = (0..3)
                        .filter(|i| *i == 1 || !none[*i / 2])
                        .map(|i| args[i])
                        .collect();
                    return match (none[0], none[1]) {
                        (true, true) => Some(args[1]),
                        (true, false) => self.call(kw::MIN, rest),
                        _ => self.call(kw::MAX, rest),
                    };
                }
                kind
            }
            kw::ROUND => {
                count(1, 3)?;
                let word = is_word(self, args[0]);
                let of = &kinds[usize::from(word)..];
                let kind = same(of)?;
                if of.len() > 2 || of.len() == 1 && kind != number {
                    return None;
                }
                if word && self.node(args[0]).op == Op::Word(kw::NEAREST) {
                    args.remove(0);
                    return self.call(kw::ROUND, args);
                }
                kind
            }
            kw::MOD | kw::REM => count(2, 2).and_then(|()| same(&kinds))?,
            kw::PROGRESS => count(3, 3).and_then(|()| same(&kinds)).map(|_| number)?,
            kw::SIN | kw::COS | kw::TAN => {
                count(1, 1)?;
                if kinds[0] != number && !kinds[0].is(Measure::Angle) {
                    return None;
                }
                number
            }
            kw::ASIN | kw::ACOS | kw::ATAN => {
                count(1, 1).filter(|()| kinds[0] == number)?;
                Type::of(Measure::Angle)
            }
            kw::ATAN2 => count(2, 2)
                .and_then(|()| same(&kinds))
                .map(|_| Type::of(Measure::Angle))?,
            kw::POW => count(2, 2)
                .filter(|()| kinds == [number; 2])
                .map(|()| number)?,
            kw::LOG => count(1, 2)
                .filter(|()| kinds.iter().all(|k| *k == number))
                .map(|()| number)?,
            kw::SQRT | kw::EXP => count(1, 1)
                .filter(|()| kinds[0] == number)
                .map(|()| number)?,
            kw::ABS => count(1, 1).map(|()| kinds[0])?,
            kw::SIGN => count(1, 1).map(|()| number)?,
            kw::SIBLING_INDEX | kw::SIBLING_COUNT => count(0, 0).map(|()| number)?,
            kw::ANCHOR | kw::ANCHOR_SIZE => {
                let kind = Type::of(Measure::Length);
                for arg in &args {
                    if !matches!(self.node(*arg).op, Op::Name(_) | Op::Word(_))
                        && self.node(*arg).kind != number
                    {
                        kind.with(self.node(*arg).kind)?;
                    }
                }
                kind
            }
            _ => return None,
        };
        let numbers: Option<Vec<f64>> =
            leaves.map(|leaves| leaves.iter().map(|leaf| leaf.0).collect());
        if let Some(numbers) = numbers.filter(|n| !n.is_empty() && call != kw::ANCHOR)
            && let Some((_, unit)) = self.leaf(args[0])
        {
            let value = compute(call, None, &numbers, unit)?;
            let unit = unit_after(call, unit);
            return Some(self.put(Op::Leaf(value, unit), kind, &[]));
        }
        if call == kw::ROUND
            && let Op::Word(strategy) = self.node(args[0]).op
            && let Some((a, unit)) = self.leaf(args[1])
        {
            let step = args.get(2).map_or(Some((1.0, unit)), |b| self.leaf(*b));
            if let Some((b, _)) =
                step.filter(|s| s.1 == unit && (unit.canonical().is_some() || unit == Unit::Number))
            {
                let value = compute(call, Some(strategy), &[a, b], unit)?;
                return Some(self.put(Op::Leaf(value, unit), kind, &[]));
            }
        }
        // The sign of a number does not ask what its unit is.
        if call == kw::SIGN
            && let Some((value, _)) = self
                .leaf(args[0])
                .filter(|_| !kinds[0].percent && value_known(self.leaf(args[0])))
        {
            return Some(self.put(Op::Leaf(sign(value), Unit::Number), kind, &[]));
        }
        Some(self.put(Op::Call(call), kind, &args))
    }

    /// The items of the whole, if it is of the type that is asked for.
    fn finish(&self, root: u32, values: &mut Values) -> Option<Read> {
        let kind = self.node(root).kind;
        if !kind.is(self.allowed.measure)
            || kind.percent && !self.allowed.percent && self.allowed.measure != Measure::Percent
        {
            return None;
        }
        let mut items = Vec::new();
        let leaf = self.leaf(root);
        let bare = match self.node(root).op {
            Op::Call(kw::ATAN2 | kw::ASIN | kw::ACOS | kw::ATAN) => false,
            Op::Call(_) => true,
            _ => false,
        };
        // The calculation of calc-size() is one by its place.
        let bare = bare || self.allowed.sum;
        if !bare {
            items.push(Item::Calc(0));
        }
        // Each function's item, whose number of items is known once all behind it are out.
        let mut rest = vec![(root, None)];
        while let Some((at, open)) = rest.pop() {
            if let Some(open) = open {
                let len = (items.len() - open as usize - 1) as u32;
                if let Item::Function(name, _) = items[open as usize] {
                    items[open as usize] = Item::Function(name, len);
                }
                continue;
            }
            let node = self.node(at);
            let place = items.len() as u32;
            items.push(match node.op {
                // §10.13 writes what is subtracted behind a minus, a zero too.
                Op::Leaf(value, unit) if value == 0.0 && value.is_sign_negative() => {
                    values.wide(value, unit)
                }
                Op::Leaf(value, unit) => values.numeric(value, unit),
                Op::Word(word) => Item::Keyword(word),
                Op::Name(name) => Item::Ident(name),
                Op::Sum => Item::Sum(node.count),
                Op::Product => Item::Product(node.count),
                Op::Negate => Item::Negate,
                Op::Invert => Item::Invert,
                Op::Call(call) => {
                    rest.push((at, Some(place)));
                    Item::Function(call, 0)
                }
            });
            rest.extend(self.kids(at).iter().rev().map(|kid| (*kid, None)));
        }
        if !bare {
            items[0] = Item::Calc(items.len() as u32 - 1);
        }
        Some(Read { items, leaf })
    }
}

/// Whether the sign of a number with this unit is that of what it is computed to: a font's or a viewport's size may be zero.
fn value_known(leaf: Option<(f64, Unit)>) -> bool {
    leaf.is_some_and(|(_, unit)| unit.canonical().is_some() || unit == Unit::Number)
}

pub fn canonical(value: f64, unit: Unit) -> (f64, Unit) {
    match unit.canonical() {
        Some((unit, 1.0)) => (value, unit),
        Some((unit, by)) => (value * by, unit),
        None => (value, unit),
    }
}

/// Whether the word is a channel of this space, by its index in `CHANNELS`.
pub fn is_channel(word: Keyword, space: u8) -> bool {
    let letters = match space {
        0 => [kw::R, kw::G, kw::B],
        1 => [kw::H, kw::S, kw::L],
        2 => [kw::H, kw::W, kw::B],
        3 => [kw::L, kw::A, kw::B],
        4 => [kw::L, kw::C, kw::H],
        5 => [kw::X, kw::Y, kw::Z],
        _ => [kw::ALPHA; 3],
    };
    word == kw::ALPHA || letters.contains(&word)
}

/// The unit of a dimension.
pub fn unit_of<U: CodeUnit>(text: Text<'_, U>, token: Token) -> Option<Unit> {
    let mut name = [0; 6];
    Unit::of(lower_case(text, token, &mut name)?)
}

/// The keyword that an ident or a function's name is.
pub fn keyword_of<U: CodeUnit>(text: Text<'_, U>, token: Token) -> Option<Keyword> {
    let mut name = [0; 48];
    let name = lower_case(text, token, &mut name)?;
    crate::grammar::Grammar::get().keywords.find(name)
}

/// A token's name in lower case, if it is an ASCII one that fits.
fn lower_case<'a, U: CodeUnit>(
    text: Text<'_, U>,
    token: Token,
    to: &'a mut [u8],
) -> Option<&'a str> {
    let mut len = 0;
    let mut put = |unit: u16| {
        let byte = u8::try_from(unit).ok().filter(u8::is_ascii)?;
        *to.get_mut(len)? = byte.to_ascii_lowercase();
        len += 1;
        Some(())
    };
    if token.has(crate::token::flag::ALTERED) {
        text.source.name(token).into_iter().try_for_each(&mut put)?;
    } else {
        let units = &text.source.units[token.name()];
        units.iter().try_for_each(|u| put(u.unit()))?;
    }
    std::str::from_utf8(&to[..len]).ok()
}

fn sign(value: f64) -> f64 {
    if value == 0.0 || value.is_nan() {
        value
    } else {
        value.signum()
    }
}

/// §10.3 to §10.7: the value of a function whose arguments are numbers of one unit.
pub fn compute(call: Keyword, strategy: Option<Keyword>, args: &[f64], unit: Unit) -> Option<f64> {
    use renderer_base::math;
    let first = *args.first()?;
    let angle = if unit == Unit::Deg {
        first.to_radians()
    } else {
        first
    };
    let nan = args.iter().any(|a| a.is_nan());
    Some(match (call, args) {
        (kw::MIN | kw::MAX | kw::CLAMP, _) if nan => f64::NAN,
        (kw::MIN, _) => args.iter().copied().fold(first, f64::min),
        (kw::MAX, _) => args.iter().copied().fold(first, f64::max),
        (kw::CLAMP, [low, value, high]) => low.max(value.min(*high)),
        (kw::ROUND, _) => round(strategy, first, args.get(1).copied().unwrap_or(1.0)),
        (kw::MOD, [a, b]) => {
            if b.is_infinite() && a.is_finite() {
                if (*a < 0.0) == (*b < 0.0) || *a == 0.0 {
                    *a
                } else {
                    f64::NAN
                }
            } else {
                a - b * (a / b).floor()
            }
        }
        (kw::REM, [a, b]) => a % b,
        (kw::SIN, _) => exact_turn(first, unit, 0).unwrap_or_else(|| math::sin(angle)),
        (kw::COS, _) => exact_turn(first, unit, 1).unwrap_or_else(|| math::cos(angle)),
        (kw::TAN, _) => match exact_turn(first, unit, 1) {
            Some(0.0) => f64::INFINITY.copysign(exact_turn(first, unit, 0)?),
            _ => math::tan(angle),
        },
        (kw::ASIN, _) => math::asin(first).to_degrees(),
        (kw::ACOS, _) => math::acos(first).to_degrees(),
        (kw::ATAN, _) => math::atan(first).to_degrees(),
        (kw::ATAN2, [y, x]) => math::atan2(*y, *x).to_degrees(),
        (kw::POW, [a, b]) => math::pow(*a, *b),
        (kw::SQRT, _) => first.sqrt(),
        (kw::HYPOT, _) => args.iter().map(|a| a * a).sum::<f64>().sqrt(),
        (kw::LOG, [a, b]) => math::log(*a) / math::log(*b),
        (kw::LOG, _) => math::log(first),
        (kw::EXP, _) => math::exp(first),
        (kw::ABS, _) => first.abs(),
        (kw::SIGN, _) => sign(first),
        (kw::PROGRESS, [value, from, to]) => {
            if from == to {
                0.0
            } else {
                ((value - from) / (to - from)).clamp(0.0, 1.0)
            }
        }
        _ => return None,
    })
}

/// The number that a calculation comes to, where all in it is known: `unit` gives what a number of a unit without a fixed length
/// is, and percentages stay ones among percentages alone.
pub fn evaluate(
    items: &[Item],
    values: &Values,
    unit: impl Fn(f64, Unit) -> Option<(f64, Unit)>,
) -> Option<(f64, Unit)> {
    let mut stack: Vec<Result<(f64, Unit), Keyword>> = Vec::new();
    // Each operator stands before its operands, so from behind they are there when it is met.
    for (at, item) in items.iter().enumerate().rev() {
        let number = |stack: &mut Vec<_>| match stack.pop() {
            Some(Ok(number)) => Some(number),
            _ => None,
        };
        let result = match *item {
            Item::Calc(_) => continue,
            Item::Keyword(keyword) => Err(keyword),
            Item::Sum(count) => {
                let mut sum = number(&mut stack)?;
                for _ in 1..count {
                    let (value, of) = number(&mut stack)?;
                    if of != sum.1 {
                        return None;
                    }
                    sum.0 += value;
                }
                Ok(sum)
            }
            Item::Product(count) => {
                let mut product = number(&mut stack)?;
                for _ in 1..count {
                    let (value, of) = number(&mut stack)?;
                    let of = match (product.1, of) {
                        (Unit::Number, of) => of,
                        (of, Unit::Number) => of,
                        // A length by another one is a number: the divisor carries its unit with it.
                        (a, b) if a == b => Unit::Number,
                        _ => return None,
                    };
                    product = (product.0 * value, of);
                }
                Ok(product)
            }
            Item::Negate => {
                let (value, of) = number(&mut stack)?;
                Ok((-value, of))
            }
            Item::Invert => {
                let (value, of) = number(&mut stack)?;
                Ok((1.0 / value, of))
            }
            Item::Function(call, len) => {
                let count = arguments(&items[at + 1..][..len as usize]);
                let mut strategy = None;
                let mut args = Vec::with_capacity(count);
                let mut of = None;
                for _ in 0..count {
                    match stack.pop()? {
                        Err(keyword) => strategy = Some(keyword),
                        Ok((value, unit)) => {
                            if *of.get_or_insert(unit) != unit {
                                return None;
                            }
                            args.push(value);
                        }
                    }
                }
                let of = of?;
                let value = compute(call, strategy, &args, of)?;
                Ok((value, unit_after(call, of)))
            }
            item => {
                let (value, of) = values.number(item)?;
                let known = of.canonical().is_some()
                    || matches!(of, Unit::Number | Unit::Integer | Unit::Percent);
                Ok(if known {
                    canonical(value, of)
                } else {
                    unit(value, of)?
                })
            }
        };
        stack.push(result);
    }
    match stack[..] {
        [Ok(number)] => Some(number),
        _ => None,
    }
}

/// How many arguments the items are.
fn arguments(items: &[Item]) -> usize {
    let (mut at, mut count) = (0, 0);
    while at < items.len() {
        at = crate::value_text::behind(items, at);
        count += 1;
    }
    count
}

/// The unit of a function's value, whose arguments have this one.
fn unit_after(call: Keyword, unit: Unit) -> Unit {
    match call {
        kw::ASIN | kw::ACOS | kw::ATAN | kw::ATAN2 => Unit::Deg,
        kw::MIN | kw::MAX | kw::CLAMP | kw::ROUND | kw::MOD | kw::REM | kw::HYPOT | kw::ABS => unit,
        _ => Unit::Number,
    }
}

/// The sine, or with a quarter more the cosine, of a multiple of 90 degrees.
fn exact_turn(value: f64, unit: Unit, quarters: i64) -> Option<f64> {
    if unit != Unit::Deg || value % 90.0 != 0.0 {
        return None;
    }
    let quarters = ((value / 90.0) as i64 + quarters).rem_euclid(4);
    Some([0.0, 1.0, 0.0, -1.0][quarters as usize])
}

/// §10.3.1 Rounding to a multiple.
fn round(strategy: Option<Keyword>, a: f64, b: f64) -> f64 {
    if b == 0.0 || a.is_nan() || b.is_nan() || a.is_infinite() && b.is_infinite() {
        return f64::NAN;
    }
    if a.is_infinite() {
        return a;
    }
    let b = b.abs();
    if b.is_infinite() {
        return match strategy {
            Some(kw::UP) if a > 0.0 => f64::INFINITY,
            Some(kw::DOWN) if a < 0.0 => f64::NEG_INFINITY,
            _ => 0.0f64.copysign(a),
        };
    }
    let (low, high) = ((a / b).floor() * b, (a / b).ceil() * b);
    match strategy {
        Some(kw::UP) => high,
        Some(kw::DOWN) => low,
        Some(kw::TO_ZERO) => {
            if a < 0.0 {
                high
            } else {
                low
            }
        }
        _ => {
            if a - low < high - a {
                low
            } else {
                high
            }
        }
    }
}
