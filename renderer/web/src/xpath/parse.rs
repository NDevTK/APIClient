//! XML Path Language 1.0 §2 Location Paths and §3 Expressions: the text of an expression as a program for a stack, read from its left to
//! its right without a call for each parenthesis.

use renderer_base::Text;

/// §2.2 Axes. The one for namespaces has no node in Chrome 159.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    Ancestor,
    AncestorOrSelf,
    Attribute,
    Child,
    Descendant,
    DescendantOrSelf,
    Following,
    FollowingSibling,
    Namespace,
    Parent,
    Preceding,
    PrecedingSibling,
    This,
    /// No axis: the nodes that a filter is given (§3.3), in the order of the document and as one list.
    Filter,
}

const AXES: [(&str, Axis); 13] = [
    ("ancestor", Axis::Ancestor),
    ("ancestor-or-self", Axis::AncestorOrSelf),
    ("attribute", Axis::Attribute),
    ("child", Axis::Child),
    ("descendant", Axis::Descendant),
    ("descendant-or-self", Axis::DescendantOrSelf),
    ("following", Axis::Following),
    ("following-sibling", Axis::FollowingSibling),
    ("namespace", Axis::Namespace),
    ("parent", Axis::Parent),
    ("preceding", Axis::Preceding),
    ("preceding-sibling", Axis::PrecedingSibling),
    ("self", Axis::This),
];

/// §2.3 Node Tests.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Test {
    Any,
    Text,
    Comment,
    /// With its target, if one is asked for.
    Instruction(Option<Text>),
    /// A name, or none for `*`, and the number of its prefix, if it has one.
    Name(Option<Text>, Option<u16>),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Walk {
    pub axis: Axis,
    pub test: Test,
    /// Where the code of each predicate begins, and where the program goes on.
    pub predicates: Vec<u32>,
    pub behind: u32,
    /// It gives what it is given, and the next one walks down in its place: `//a`, where no predicate asks for a place.
    pub is_joined: bool,
    /// One of its predicates asks where a node stands in the list.
    pub asks: bool,
}

/// §4 Core Function Library.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Function {
    Last,
    Position,
    Count,
    Id,
    LocalName,
    NamespaceUri,
    Name,
    String,
    Concat,
    StartsWith,
    Contains,
    SubstringBefore,
    SubstringAfter,
    Substring,
    StringLength,
    NormalizeSpace,
    Translate,
    Boolean,
    Not,
    True,
    False,
    Lang,
    Number,
    Sum,
    Floor,
    Ceiling,
    Round,
}
use Function as F;

/// Each with the fewest and the most arguments that it takes.
const FUNCTIONS: [(&str, Function, u32, u32); 27] = [
    ("last", F::Last, 0, 0),
    ("position", F::Position, 0, 0),
    ("count", F::Count, 1, 1),
    ("id", F::Id, 1, 1),
    ("local-name", F::LocalName, 0, 1),
    ("namespace-uri", F::NamespaceUri, 0, 1),
    ("name", F::Name, 0, 1),
    ("string", F::String, 0, 1),
    ("concat", F::Concat, 2, u32::MAX),
    ("starts-with", F::StartsWith, 2, 2),
    ("contains", F::Contains, 2, 2),
    ("substring-before", F::SubstringBefore, 2, 2),
    ("substring-after", F::SubstringAfter, 2, 2),
    ("substring", F::Substring, 2, 3),
    ("string-length", F::StringLength, 0, 1),
    ("normalize-space", F::NormalizeSpace, 0, 1),
    ("translate", F::Translate, 3, 3),
    ("boolean", F::Boolean, 1, 1),
    ("not", F::Not, 1, 1),
    ("true", F::True, 0, 0),
    ("false", F::False, 0, 0),
    ("lang", F::Lang, 1, 1),
    ("number", F::Number, 0, 1),
    ("sum", F::Sum, 1, 1),
    ("floor", F::Floor, 1, 1),
    ("ceiling", F::Ceiling, 1, 1),
    ("round", F::Round, 1, 1),
];

impl Function {
    fn is_number(self) -> bool {
        matches!(
            self,
            F::Last
                | F::Position
                | F::Count
                | F::StringLength
                | F::Number
                | F::Sum
                | F::Floor
                | F::Ceiling
                | F::Round
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Binary {
    Or,
    And,
    Equal,
    Unequal,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Union,
}
use Binary as Two;

impl Binary {
    /// How strongly it binds.
    fn strength(self) -> u8 {
        match self {
            Two::Or => 1,
            Two::And => 2,
            Two::Equal | Two::Unequal => 3,
            Two::Less | Two::LessOrEqual | Two::Greater | Two::GreaterOrEqual => 4,
            Two::Add | Two::Subtract => 5,
            Two::Multiply | Two::Divide | Two::Modulo => 6,
            Two::Union => 8,
        }
    }
}

/// Between `*` and `|`.
const NEGATES: u8 = 7;

#[derive(Clone, PartialEq, Debug)]
pub enum Op {
    Number(f64),
    Text(Text),
    /// §3.1 VariableReference: a page has none, and Chrome 159 has an empty text for each.
    Variable,
    /// The set of the root of the context node's tree, and that of the context node.
    Root,
    Context,
    /// The walk of this number begins with the set on the stack.
    Walk(u16),
    /// The value on the stack says whether the node of the walk stays.
    Keeps(u16),
    Two(Binary),
    Negate,
    /// §3.4: the operand on the stack says all of an `or` (true) or an `and`, whose other operand ends before this place.
    Settles(bool, u32),
    /// What is on the stack as a boolean, once both were asked.
    Truth,
    Call(Function, u32),
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Program {
    pub ops: Vec<Op>,
    pub walks: Vec<Walk>,
    /// The prefixes of names, each once.
    pub prefixes: Vec<Text>,
}

/// What waits for its end.
enum Open {
    /// A parenthesis, or the arguments of a call.
    Group,
    Call(Function, u32),
    /// The predicate of a walk. Whether it asks where its node stands.
    Predicate(u16, bool),
}

/// What an operator that waits for its second operand becomes.
#[derive(Clone, Copy)]
enum Waits {
    Two(Binary),
    Negate,
    /// An `or` or an `and`, with the place of its `Settles`.
    Settles(u32),
}

struct Reader<'a> {
    units: &'a [u16],
    at: usize,
    program: Program,
    /// The operators that wait, each with how strongly it binds.
    waits: Vec<(u8, Waits)>,
    /// What is open, each with how many operators waited where it began.
    open: Vec<(Open, usize)>,
}

fn is_space(unit: u16) -> bool {
    matches!(unit, 9 | 10 | 13 | 32)
}

/// XML §2.3 Common Syntactic Constructs, NameStartChar, of whose characters beyond a unit each half is one.
fn is_name_start(unit: u16) -> bool {
    let is_letter = u8::try_from(unit).is_ok_and(|c| c.is_ascii_alphabetic() || c == b'_');
    is_letter
        || matches!(unit, 0xC0..=0xD6 | 0xD8..=0xF6 | 0xF8..=0x2FF | 0x370..=0x37D | 0x37F..=0x1FFF)
        || matches!(unit, 0x200C | 0x200D | 0x2070..=0x218F | 0x2C00..=0x2FEF | 0x3001..=0xDFFF)
        || matches!(unit, 0xF900..=0xFDCF | 0xFDF0..=0xFFFD)
}

fn is_name(unit: u16) -> bool {
    let is_other = u8::try_from(unit).is_ok_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'.'));
    is_name_start(unit) || is_other || matches!(unit, 0xB7 | 0x300..=0x36F | 0x203F | 0x2040)
}

/// What is read next.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Operand,
    /// A step of a location path.
    Step,
    /// What may be behind a step or a predicate: a predicate, or a slash.
    Predicate,
    /// What may be behind an operand that is no path, which predicates make a filter.
    Path,
    Operator,
}

/// Reads an expression, or none where it is no such.
pub fn parse(units: &[u16]) -> Option<Program> {
    let mut reader = Reader {
        units,
        at: 0,
        program: Program::default(),
        waits: Vec::new(),
        open: Vec::new(),
    };
    let mut state = State::Operand;
    loop {
        reader.space();
        state = match state {
            State::Operand => reader.operand()?,
            State::Step => reader.step()?,
            State::Predicate => reader.behind_step(),
            State::Path => reader.path_goes_on(),
            State::Operator => match reader.units.get(reader.at) {
                Some(unit) => match u8::try_from(*unit) {
                    Ok(end @ (b')' | b']' | b',')) => reader.ends(end)?,
                    _ => reader.operator()?,
                },
                None if reader.open.is_empty() => {
                    reader.reduce(0);
                    return Some(reader.program);
                }
                None => return None,
            },
        };
    }
}

impl Reader<'_> {
    fn space(&mut self) {
        while self.units.get(self.at).is_some_and(|unit| is_space(*unit)) {
            self.at += 1;
        }
    }

    fn is_at(&self, text: &str) -> bool {
        let rest = &self.units[self.at..];
        rest.len() >= text.len() && text.bytes().zip(rest).all(|(a, b)| u16::from(a) == *b)
    }

    fn take(&mut self, text: &str) -> bool {
        self.space();
        let is_it = self.is_at(text);
        if is_it {
            self.at += text.len();
        }
        is_it
    }

    fn name(&mut self) -> Option<Text> {
        let from = self.at;
        self.units.get(from).filter(|unit| is_name_start(**unit))?;
        while self.units.get(self.at).is_some_and(|unit| is_name(*unit)) {
            self.at += 1;
        }
        Some(Text::from_units(&self.units[from..self.at]))
    }

    fn put(&mut self, op: Op) {
        self.program.ops.push(op);
    }

    fn here(&self) -> u32 {
        self.program.ops.len() as u32
    }

    /// The operators that bind as strongly or more, down to the last thing that is open, have their operands.
    fn reduce(&mut self, strength: u8) {
        let base = self.open.last().map_or(0, |(_, base)| *base);
        while self.waits.len() > base {
            let (own, waits) = self.waits[self.waits.len() - 1];
            if own < strength {
                break;
            }
            self.waits.pop();
            match waits {
                Waits::Two(two) => self.put(Op::Two(two)),
                Waits::Negate => self.put(Op::Negate),
                Waits::Settles(at) => {
                    self.put(Op::Truth);
                    let end = self.here();
                    if let Op::Settles(_, to) = &mut self.program.ops[at as usize] {
                        *to = end;
                    }
                }
            }
        }
    }

    fn operand(&mut self) -> Option<State> {
        loop {
            self.space();
            let unit = *self.units.get(self.at)?;
            let is_digit = |at: usize| {
                let unit = self.units.get(at);
                unit.is_some_and(|unit| u8::try_from(*unit).is_ok_and(|c| c.is_ascii_digit()))
            };
            match u8::try_from(unit).unwrap_or(0) {
                b'-' => {
                    self.at += 1;
                    self.waits.push((NEGATES, Waits::Negate));
                }
                b'(' => {
                    self.at += 1;
                    self.open.push((Open::Group, self.waits.len()));
                }
                quote @ (b'"' | b'\'') => {
                    let rest = &self.units[self.at + 1..];
                    let end = rest.iter().position(|unit| *unit == u16::from(quote))?;
                    let text = Text::from_units(&rest[..end]);
                    self.at += end + 2;
                    self.put(Op::Text(text));
                    return Some(State::Path);
                }
                b'$' => {
                    self.at += 1;
                    self.name()?;
                    if self.is_at(":") {
                        self.at += 1;
                        self.name()?;
                    }
                    self.put(Op::Variable);
                    return Some(State::Path);
                }
                b'0'..=b'9' => return self.number(),
                b'.' if is_digit(self.at + 1) => return self.number(),
                b'/' => {
                    self.at += 1;
                    self.put(Op::Root);
                    if self.is_at("/") {
                        self.at += 1;
                        self.down();
                        return Some(State::Step);
                    }
                    self.space();
                    return Some(match self.begins_step() {
                        true => State::Step,
                        false => State::Operator,
                    });
                }
                _ => {
                    if let Some(is_open) = self.call()? {
                        if is_open {
                            continue;
                        }
                        return Some(State::Path);
                    }
                    self.put(Op::Context);
                    return Some(State::Step);
                }
            }
        }
    }

    fn number(&mut self) -> Option<State> {
        let (number, len) = renderer_js::number::decimal(&self.units[self.at..])?;
        let own = &self.units[self.at..][..len];
        // It has no exponent here.
        let is_part =
            |unit: &u16| u8::try_from(*unit).is_ok_and(|c| c.is_ascii_digit() || c == b'.');
        let end = own.iter().position(|unit| !is_part(unit)).unwrap_or(len);
        let number = match end == len {
            true => number,
            false => renderer_js::number::decimal(&own[..end])?.0,
        };
        self.at += end;
        self.put(Op::Number(number));
        Some(State::Path)
    }

    /// A function's name with its parenthesis: whether its first argument comes. None within where there is no call.
    fn call(&mut self) -> Option<Option<bool>> {
        let from = self.at;
        let name = self.name();
        self.space();
        let name = name.map(|name| name.to_string());
        let is_type =
            |name: &str| matches!(name, "node" | "text" | "comment" | "processing-instruction");
        let Some(name) = name.filter(|name| self.is_at("(") && !is_type(name)) else {
            self.at = from;
            return Some(None);
        };
        self.at += 1;
        let (_, function, least, most) = *FUNCTIONS.iter().find(|of| of.0 == name)?;
        if matches!(function, F::Position | F::Last) {
            let innermost = self.open.iter_mut().rev();
            let mut innermost = innermost.filter_map(|(open, _)| match open {
                Open::Predicate(_, asks) => Some(asks),
                _ => None,
            });
            if let Some(asks) = innermost.next() {
                *asks = true;
            }
        }
        if self.take(")") {
            // §4: one without its argument is asked of the context node.
            let is_asked = least == 0 && most == 1;
            if is_asked {
                self.put(Op::Context);
            }
            self.put(Op::Call(function, u32::from(is_asked)));
            return (least == 0).then_some(Some(false));
        }
        self.open.push((Open::Call(function, 1), self.waits.len()));
        Some(Some(true))
    }

    /// Behind an operand that is no location path: predicates make it a filter, and a slash the start of a path.
    fn path_goes_on(&mut self) -> State {
        if self.is_at("[") {
            self.walk(Axis::Filter, Test::Any);
            return State::Predicate;
        }
        self.slash()
    }

    fn slash(&mut self) -> State {
        self.space();
        if !self.is_at("/") {
            return State::Operator;
        }
        self.at += 1;
        if self.is_at("/") {
            self.at += 1;
            self.down();
        }
        State::Step
    }

    /// §2.5 Abbreviated Syntax: `//` is `/descendant-or-self::node()/`.
    fn down(&mut self) {
        self.walk(Axis::DescendantOrSelf, Test::Any);
        self.ends_walk();
    }

    fn walk(&mut self, axis: Axis, test: Test) {
        let number = self.program.walks.len() as u16;
        self.program.walks.push(Walk {
            axis,
            test,
            predicates: Vec::new(),
            behind: 0,
            is_joined: false,
            asks: false,
        });
        self.put(Op::Walk(number));
    }

    fn ends_walk(&mut self) {
        let behind = self.here();
        let walks = &mut self.program.walks;
        let last = walks.iter().rposition(|walk| walk.behind == 0);
        let last = last.expect("a walk was begun");
        walks[last].behind = behind;
        let (before, own) = walks.split_at_mut(last);
        let (own, Some(before)) = (&mut own[0], before.last_mut()) else {
            return;
        };
        let is_down = before.axis == Axis::DescendantOrSelf
            && before.test == Test::Any
            && before.predicates.is_empty();
        let begins = Some(&Op::Walk(last as u16));
        let is_next = self.program.ops.get(before.behind as usize) == begins;
        if is_down && is_next && own.axis == Axis::Child && !own.asks {
            (own.axis, before.is_joined) = (Axis::Descendant, true);
        }
    }

    fn begins_step(&self) -> bool {
        let unit = self.units.get(self.at).copied().unwrap_or(0);
        matches!(u8::try_from(unit), Ok(b'.' | b'@' | b'*')) || is_name_start(unit)
    }

    /// §2.1 Location Steps.
    fn step(&mut self) -> Option<State> {
        if self.is_at("..") {
            self.at += 2;
            self.walk(Axis::Parent, Test::Any);
            self.ends_walk();
            return Some(self.slash());
        }
        if self.is_at(".") {
            self.at += 1;
            self.walk(Axis::This, Test::Any);
            self.ends_walk();
            return Some(self.slash());
        }
        let mut axis = Axis::Child;
        if self.is_at("@") {
            self.at += 1;
            axis = Axis::Attribute;
        } else {
            let from = self.at;
            let name = self.name().map(|name| name.to_string());
            match name.filter(|_| self.take("::")) {
                Some(name) => axis = AXES.iter().find(|of| of.0 == name)?.1,
                None => self.at = from,
            }
        }
        self.space();
        let test = self.test()?;
        self.walk(axis, test);
        Some(State::Predicate)
    }

    fn test(&mut self) -> Option<Test> {
        if self.take("*") {
            return Some(Test::Name(None, None));
        }
        let name = self.name()?;
        if self.is_at(":") && !self.is_at("::") {
            self.at += 1;
            let prefixes = &mut self.program.prefixes;
            let known = prefixes.iter().position(|of| *of == name);
            let known = known.unwrap_or_else(|| {
                prefixes.push(name);
                prefixes.len() - 1
            });
            let local = match self.is_at("*") {
                true => {
                    self.at += 1;
                    None
                }
                false => Some(self.name()?),
            };
            return Some(Test::Name(local, Some(known as u16)));
        }
        let from = self.at;
        if !self.take("(") {
            self.at = from;
            return Some(Test::Name(Some(name), None));
        }
        let test = match &name.to_string()[..] {
            "node" => Test::Any,
            "text" => Test::Text,
            "comment" => Test::Comment,
            "processing-instruction" => {
                self.space();
                let quote = self.units.get(self.at).copied();
                match quote.filter(|unit| matches!(*unit, 34 | 39)) {
                    Some(quote) => {
                        let rest = &self.units[self.at + 1..];
                        let end = rest.iter().position(|unit| *unit == quote)?;
                        let target = Text::from_units(&rest[..end]);
                        self.at += end + 2;
                        Test::Instruction(Some(target))
                    }
                    None => Test::Instruction(None),
                }
            }
            _ => return None,
        };
        self.take(")").then_some(test)
    }

    /// Behind the test of a step, or behind one of its predicates.
    fn behind_step(&mut self) -> State {
        if self.take("[") {
            let walks = &mut self.program.walks;
            let number = walks.iter().rposition(|walk| walk.behind == 0);
            let number = number.expect("a walk was begun");
            walks[number].predicates.push(self.program.ops.len() as u32);
            let open = Open::Predicate(number as u16, false);
            self.open.push((open, self.waits.len()));
            return State::Operand;
        }
        self.ends_walk();
        self.slash()
    }

    /// What is open ends with the unit, or goes on with the next argument.
    fn ends(&mut self, end: u8) -> Option<State> {
        self.at += 1;
        self.reduce(0);
        let (open, base) = self.open.pop()?;
        Some(match (open, end) {
            (Open::Group, b')') => State::Path,
            (Open::Call(function, count), b',') => {
                self.open.push((Open::Call(function, count + 1), base));
                State::Operand
            }
            (Open::Call(function, count), b')') => {
                let (.., least, most) = *FUNCTIONS.iter().find(|of| of.1 == function)?;
                if !(least..=most).contains(&count) {
                    return None;
                }
                self.put(Op::Call(function, count));
                State::Path
            }
            (Open::Predicate(number, asks), b']') => {
                // A number is a place in the list.
                let is_number = match self.program.ops.last() {
                    Some(Op::Number(_) | Op::Negate) => true,
                    Some(Op::Two(two)) => (5..=6).contains(&two.strength()),
                    Some(Op::Call(function, _)) => function.is_number(),
                    _ => false,
                };
                self.program.walks[usize::from(number)].asks |= asks || is_number;
                self.put(Op::Keeps(number));
                State::Predicate
            }
            _ => return None,
        })
    }

    fn operator(&mut self) -> Option<State> {
        const SIGNS: [(&str, Binary); 9] = [
            ("|", Two::Union),
            ("+", Two::Add),
            ("-", Two::Subtract),
            ("=", Two::Equal),
            ("!=", Two::Unequal),
            ("<=", Two::LessOrEqual),
            (">=", Two::GreaterOrEqual),
            ("<", Two::Less),
            (">", Two::Greater),
        ];
        let two = if self.take("*") {
            Two::Multiply
        } else if let Some((sign, two)) = SIGNS.iter().find(|of| self.is_at(of.0)) {
            self.at += sign.len();
            *two
        } else {
            match &self.name()?.to_string()[..] {
                "or" => Two::Or,
                "and" => Two::And,
                "div" => Two::Divide,
                "mod" => Two::Modulo,
                _ => return None,
            }
        };
        let strength = two.strength();
        self.reduce(strength);
        let waits = match two {
            Two::Or | Two::And => {
                let at = self.here();
                self.put(Op::Settles(two == Two::Or, 0));
                Waits::Settles(at)
            }
            two => Waits::Two(two),
        };
        self.waits.push((strength, waits));
        Some(State::Operand)
    }
}
