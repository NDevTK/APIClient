//! cssom-1 §6.1 CSS Style Sheets, §6.2 their collections and §6.4 CSS Rules, over the texts that the sheets are read from.
//!
//! A sheet is its text as long as nothing changed it, and then a text for each of its rules. The object of a rule says where the rule
//! stands: in a sheet or in another rule, and there by its place in the list of these. What it says is read from the text that it is
//! in, and a change of it writes that text anew, so the cascade reads a changed sheet as any other. A rule that was taken out keeps the
//! text that it stood in.
//!
//! Residual. Not covered: a declarations rule that a change puts beside other declarations, which one text cannot tell apart and which
//! ends the path by its name; what the rules say beside `cssText`, their names for one; and the error of
//! an array of adopted sheets that is given something else by a method of arrays, which is left out. The next diffs build: a mark
//! between such declarations; the members of each interface; and an observable array. Absence shows as: a
//! visit that states the declarations rule as what it lacks, `CSSKeyframesRule.name` that is undefined, and a sheet that a page pushes
//! to `adoptedStyleSheets` by mistake without an error.

use crate::given::Given;
use crate::member::{Built, NEW, attribute, does, web};
use crate::tree::is_connected;
use crate::{css, exception, imports, platform, sheets, window};
use renderer_base::Text;
use renderer_css::block::Block;
use renderer_css::rule_text::{self, Written};
use renderer_css::sheet::{Place, RuleKind, Sheet};
use renderer_dom::node::{Changes, Node};
use renderer_dom::{Kind, Tree, flag, shadow};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::operands;
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::property;
use renderer_js::store::{Name, Store};
use renderer_js::text;
use std::sync::Arc;

/// The cells of the state of a CSSStyleSheet.
mod sheet {
    /// The element whose sheet it is, or null.
    pub const OWNER: u32 = 0;
    /// All of its text, as long as no rule of it changed.
    pub const TEXT: u32 = 1;
    /// Then a `Row` with a text for each of its rules, else a hole.
    pub const PIECES: u32 = 2;
    /// The text of the `@namespace` rules among these, which the others are read behind.
    pub const NAMESPACES: u32 = 3;
    /// A `Row` with the object of each rule that a script has, or a hole for each or for all of them.
    pub const RULES: u32 = 4;
    /// The CSSRuleList of it.
    pub const LIST: u32 = 5;
    /// What its addresses are relative to, or a hole for the document's own.
    pub const ADDRESS: u32 = 6;
    pub const TITLE: u32 = 7;
    pub const IS_DISABLED: u32 = 8;
    /// The document whose script made it, or null for one of an element.
    pub const CONSTRUCTOR: u32 = 9;
    /// It is one of its document in quirks mode.
    pub const IS_QUIRKY: u32 = 10;
    /// cssom-1 §6.1: its "origin-clean flag" is unset.
    pub const IS_FAR: u32 = 11;
    pub const COUNT: usize = 12;
}

/// The cells of the state of a rule.
mod rule {
    /// The sheet that it is in, or null.
    pub const SHEET: u32 = 0;
    /// The rule that it is in, or null.
    pub const PARENT: u32 = 1;
    /// As those of a sheet.
    pub const RULES: u32 = 2;
    pub const LIST: u32 = 3;
    pub const STYLE: u32 = 4;
    /// For one that was taken out, the text that it stood in, else a hole.
    pub const TEXT: u32 = 5;
    /// A `Row` with its place in that text: the rule's place among those of the sheet, then among those of that one, and so on.
    pub const WAY: u32 = 6;
    pub const IS_QUIRKY: u32 = 7;
    pub const COUNT: usize = 8;
}

fn row(mem: &mut Mem, cells: impl IntoIterator<Item = Value>) -> Value {
    let cells: Vec<Value> = cells.into_iter().collect();
    let cells = List::default().extend(mem, cells);
    Row::value(Row::of(mem, cells))
}

fn cell(mem: &Mem, r: Ref<Object>, at: u32) -> Value {
    let cells = *mem.get(Row::at(platform::state(mem, r))).cells;
    cells.get(mem, at).expect("a state has each of its cells")
}

fn set(mem: &mut Mem, r: Ref<Object>, at: u32, v: Value) {
    mem.get(Row::at(platform::state(mem, r)))
        .cells
        .set(mem, at, v);
}

fn items(mem: &Mem, row: Value) -> Vec<Value> {
    let list = *mem.get(Row::at(row)).cells;
    (0..list.len()).filter_map(|i| list.get(mem, i)).collect()
}

fn is_sheet(store: &Store, mem: &Mem, r: Ref<Object>) -> bool {
    platform::implements(store, mem, r, Home::CSSStyleSheet)
}

/// Where a rule is read.
struct Spot {
    text: Text,
    sheet: Arc<Sheet>,
    /// Its number in that.
    at: u32,
    is_quirky: bool,
    held: Held,
}

/// What holds the text.
#[derive(Clone, Copy)]
enum Held {
    /// A sheet, and the place of the rule in it that is in no other.
    Sheet(Ref<Object>, u32),
    /// A rule that was taken out.
    Rule(Ref<Object>),
}

impl Spot {
    fn kind(&self) -> &RuleKind {
        &self.sheet.rules[self.at as usize].kind
    }

    /// Asks the rule as it is written.
    fn written<R>(&self, store: &Store, ask: impl FnOnce(&Written<'_, u16>) -> R) -> R {
        let units: Vec<u16> = self.text.units().collect();
        ask(&Written {
            store,
            sheet: &self.sheet,
            units: &units,
            quirks: self.is_quirky,
        })
    }
}

/// How many rules of the text a piece is read behind.
fn before(interpreter: &mut Interpreter<'_>, names: &Text, quirks: bool) -> u32 {
    match names.is_empty() {
        true => 0,
        false => rule_text::kids(&sheets::parsed(interpreter, names, quirks), None).count() as u32,
    }
}

fn is_namespace(piece: &Text) -> bool {
    let start = piece
        .units()
        .skip_while(|unit| matches!(unit, 0x20 | 0x9 | 0xA | 0xC | 0xD));
    let word: Vec<u16> = start.take(10).collect();
    String::from_utf16_lossy(&word).eq_ignore_ascii_case("@namespace")
}

/// Whether a rule stands before those that the names of the sheet are for, and is read without them.
fn is_alone(piece: &Text) -> bool {
    is_namespace(piece) || starts(piece, "@import")
}

fn joined(one: &Text, other: &Text) -> Text {
    match one.is_empty() {
        true => other.clone(),
        false => Text::from_units(&one.units().chain(other.units()).collect::<Vec<u16>>()),
    }
}

/// The texts of a sheet that a script changed, each to be read by itself, or none where its own text holds.
pub fn pieces(store: &Store, mem: &Mem, r: Ref<Object>) -> Option<Vec<Text>> {
    let pieces = cell(mem, r, sheet::PIECES);
    if pieces == Value::HOLE {
        return None;
    }
    let names = text::whole(store, mem, cell(mem, r, sheet::NAMESPACES));
    let all = items(mem, pieces).into_iter().map(|piece| {
        let piece = text::whole(store, mem, piece);
        match is_alone(&piece) {
            true => piece,
            false => joined(&names, &piece),
        }
    });
    Some(all.collect())
}

pub fn is_disabled(mem: &Mem, r: Ref<Object>) -> bool {
    cell(mem, r, sheet::IS_DISABLED) == Value::TRUE
}

/// The text of a sheet that no script changed, and what its addresses are relative to, a hole for the document's.
pub fn source(mem: &Mem, r: Ref<Object>) -> [Value; 2] {
    [cell(mem, r, sheet::TEXT), cell(mem, r, sheet::ADDRESS)]
}

/// The rule of a sheet that is in no other, by its place.
fn spot_in(interpreter: &mut Interpreter<'_>, mem: &Mem, r: Ref<Object>, at: u32) -> Option<Spot> {
    let store = interpreter.store;
    let is_quirky = cell(mem, r, sheet::IS_QUIRKY) == Value::TRUE;
    let pieces = cell(mem, r, sheet::PIECES);
    let (text, nth) = if pieces == Value::HOLE {
        (text::whole(store, mem, cell(mem, r, sheet::TEXT)), at)
    } else {
        let piece = mem.get(Row::at(pieces)).cells.get(mem, at)?;
        let piece = text::whole(store, mem, piece);
        if is_alone(&piece) {
            (piece, 0)
        } else {
            let names = text::whole(store, mem, cell(mem, r, sheet::NAMESPACES));
            (
                joined(&names, &piece),
                before(interpreter, &names, is_quirky),
            )
        }
    };
    let read = sheets::parsed(interpreter, &text, is_quirky);
    let at_rule = rule_text::kids(&read, None).nth(nth as usize)?;
    Some(Spot {
        text,
        sheet: read,
        at: at_rule,
        is_quirky,
        held: Held::Sheet(r, at),
    })
}

/// Where the rule of an object stands.
fn spot(interpreter: &mut Interpreter<'_>, mem: &Mem, r: Ref<Object>) -> Spot {
    // Its place and those of the ones around it, its own first.
    let (mut way, mut now) = (Vec::new(), r);
    let mut spot = loop {
        let text = cell(mem, now, rule::TEXT);
        if text != Value::HOLE {
            let mut own = items(mem, cell(mem, now, rule::WAY)).into_iter();
            let mut next = || own.next().and_then(Value::as_int);
            let first = next().expect("a place in the text");
            let inner: Vec<u32> = std::iter::from_fn(next).map(|at| at as u32).collect();
            way.extend(inner.into_iter().rev());
            let text = text::whole(interpreter.store, mem, text);
            let is_quirky = cell(mem, now, rule::IS_QUIRKY) == Value::TRUE;
            let read = sheets::parsed(interpreter, &text, is_quirky);
            let at = rule_text::kids(&read, None).nth(first as usize);
            break Spot {
                text,
                at: at.expect("the rule stands in its text"),
                sheet: read,
                is_quirky,
                held: Held::Rule(now),
            };
        }
        let parent = cell(mem, now, rule::PARENT).as_object();
        let (of, rules) = match parent {
            Some(parent) => (parent, rule::RULES),
            None => {
                let sheet = cell(mem, now, rule::SHEET).as_object();
                (
                    sheet.expect("a rule is in a sheet or has its text"),
                    sheet::RULES,
                )
            }
        };
        let rules = *mem.get(Row::at(cell(mem, of, rules))).cells;
        let own = Value::object(now);
        let at = (0..rules.len()).find(|at| rules.get(mem, *at) == Some(own));
        let at = at.expect("a rule is among those of what it is in");
        if parent.is_none() {
            let found = spot_in(interpreter, mem, of, at);
            break found.expect("a rule with an object is there");
        }
        way.push(at);
        now = of;
    };
    for nth in way.into_iter().rev() {
        let at = rule_text::kids(&spot.sheet, Some(spot.at)).nth(nth as usize);
        spot.at = at.expect("the rule stands in its text");
    }
    spot
}

/// The interface of a rule.
fn home(kind: &RuleKind) -> Home {
    match kind {
        RuleKind::Style(_) => Home::CSSStyleRule,
        RuleKind::NestedDeclarations(_) => Home::CSSNestedDeclarations,
        RuleKind::Import(_) => Home::CSSImportRule,
        RuleKind::Namespace => Home::CSSNamespaceRule,
        RuleKind::Media(_) => Home::CSSMediaRule,
        RuleKind::Supports(..) => Home::CSSSupportsRule,
        RuleKind::Container(_) => Home::CSSContainerRule,
        RuleKind::Layer(_) => Home::CSSLayerBlockRule,
        RuleKind::LayerNames(_) => Home::CSSLayerStatementRule,
        RuleKind::Scope(..) => Home::CSSScopeRule,
        RuleKind::StartingStyle => Home::CSSStartingStyleRule,
        RuleKind::Keyframes(_) => Home::CSSKeyframesRule,
        RuleKind::Keyframe(_) => Home::CSSKeyframeRule,
        RuleKind::FontFace => Home::CSSFontFaceRule,
        RuleKind::FontFeatureValues(_) => Home::CSSFontFeatureValuesRule,
        RuleKind::FontPaletteValues(_) => Home::CSSFontPaletteValuesRule,
        RuleKind::CounterStyle(_) => Home::CSSCounterStyleRule,
        RuleKind::Property(..) => Home::CSSPropertyRule,
        RuleKind::PositionTry(_) => Home::CSSPositionTryRule,
        RuleKind::ViewTransition => Home::CSSViewTransitionRule,
        RuleKind::Page(_) => Home::CSSPageRule,
        RuleKind::Margin(_) => Home::CSSMarginRule,
        RuleKind::Function(_) => Home::CSSFunctionRule,
        RuleKind::FunctionDeclarations => Home::CSSFunctionDeclarations,
        RuleKind::FontFeatures(_) | RuleKind::PageDeclarations => {
            unreachable!("the CSSOM has no such rule")
        }
    }
}

/// A sheet or a rule that has rules in it.
fn rules_cell(store: &Store, mem: &Mem, of: Ref<Object>) -> u32 {
    if is_sheet(store, mem, of) {
        sheet::RULES
    } else {
        rule::RULES
    }
}

/// How many rules are in a sheet or a rule.
fn count(interpreter: &mut Interpreter<'_>, mem: &Mem, of: Ref<Object>) -> u32 {
    let store = interpreter.store;
    if !is_sheet(store, mem, of) {
        let spot = spot(interpreter, mem, of);
        return rule_text::kids(&spot.sheet, Some(spot.at)).count() as u32;
    }
    let pieces = cell(mem, of, sheet::PIECES);
    if pieces != Value::HOLE {
        return mem.get(Row::at(pieces)).cells.len();
    }
    let whole = text::whole(store, mem, cell(mem, of, sheet::TEXT));
    let quirks = cell(mem, of, sheet::IS_QUIRKY) == Value::TRUE;
    rule_text::kids(&sheets::parsed(interpreter, &whole, quirks), None).count() as u32
}

/// The object of a rule in a sheet or a rule, by its place.
fn item(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    of: Ref<Object>,
    at: u32,
) -> Option<Value> {
    let store = interpreter.store;
    let place = rules_cell(store, mem, of);
    let mut rules = cell(mem, of, place);
    if rules == Value::HOLE {
        let count = count(interpreter, mem, of);
        let holes = List::of_defaults(mem, 0).extend(mem, (0..count).map(|_| Value::HOLE));
        rules = Row::value(Row::of(mem, holes));
        set(mem, of, place, rules);
    }
    let found = mem.get(Row::at(rules)).cells.get(mem, at)?;
    if found != Value::HOLE {
        return Some(found);
    }
    let is_sheet = place == sheet::RULES;
    let (home, is_quirky) = if is_sheet {
        let spot = spot_in(interpreter, mem, of, at).expect("so many rules are there");
        (home(spot.kind()), spot.is_quirky)
    } else {
        let spot = spot(interpreter, mem, of);
        let kid = rule_text::kids(&spot.sheet, Some(spot.at)).nth(at as usize);
        let kid = kid.expect("so many rules are there");
        (home(&spot.sheet.rules[kid as usize].kind), spot.is_quirky)
    };
    let mut cells = [Value::HOLE; rule::COUNT];
    let (sheet, parent) = match is_sheet {
        true => (Value::object(of), Value::NULL),
        false => (cell(mem, of, rule::SHEET), Value::object(of)),
    };
    cells[rule::SHEET as usize] = sheet;
    cells[rule::PARENT as usize] = parent;
    cells[rule::IS_QUIRKY as usize] = Value::boolean(is_quirky);
    let state = row(mem, cells);
    let made = Value::object(platform::make(interpreter, mem, home, state));
    mem.get(Row::at(rules)).cells.set(mem, at, made);
    Some(made)
}

/// The CSSRuleList of a sheet or a rule.
fn list(interpreter: &mut Interpreter<'_>, mem: &mut Mem, of: Ref<Object>) -> Value {
    let place = match is_sheet(interpreter.store, mem, of) {
        true => sheet::LIST,
        false => rule::LIST,
    };
    let kept = cell(mem, of, place);
    if kept != Value::HOLE {
        return kept;
    }
    let made = platform::make(interpreter, mem, Home::CSSRuleList, Value::object(of));
    set(mem, of, place, Value::object(made));
    Value::object(made)
}

fn owner_of_list(mem: &Mem, r: Ref<Object>) -> Ref<Object> {
    let owner = platform::state(mem, r).as_object();
    owner.expect("a list is of a sheet or a rule")
}

pub const RULE_LIST: &[Built] = &[
    does("length", |call| {
        let of = owner_of_list(call.mem, call.this_node());
        Ok(Value::number(count(call.interpreter, call.mem, of).into()))
    }),
    does("item", |call| {
        let (of, at) = (
            owner_of_list(call.mem, call.this_node()),
            call.number(0) as u32,
        );
        let found = item(call.interpreter, call.mem, of, at);
        Ok(found.unwrap_or(Value::NULL))
    }),
];

/// What a CSSRuleList or a StyleSheetList has at an index.
pub fn at(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    index: u32,
) -> Option<Value> {
    match platform::interface_of(interpreter.store, mem, r)? {
        Home::CSSRuleList => {
            let of = owner_of_list(mem, r);
            item(interpreter, mem, of, index)
        }
        _ => {
            let scope = platform::state(mem, r).as_object().expect("a scope");
            all(interpreter, mem, scope).get(index as usize).copied()
        }
    }
}

pub fn length(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) -> u32 {
    match platform::interface_of(interpreter.store, mem, r) {
        Some(Home::CSSRuleList) => {
            let of = owner_of_list(mem, r);
            count(interpreter, mem, of)
        }
        _ => {
            let scope = platform::state(mem, r).as_object().expect("a scope");
            all(interpreter, mem, scope).len() as u32
        }
    }
}

/// A rule of the sheet changed.
fn changed(mem: &mut Mem, r: Ref<Object>) {
    let owner = cell(mem, r, sheet::OWNER).as_object();
    let of = owner.or_else(|| cell(mem, r, sheet::CONSTRUCTOR).as_object());
    if let Some(of) = of {
        Changes::note(mem, of);
    }
}

/// Gives each rule of a sheet a text of its own.
fn split(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) {
    if cell(mem, r, sheet::PIECES) != Value::HOLE {
        return;
    }
    let whole = text::whole(interpreter.store, mem, cell(mem, r, sheet::TEXT));
    let quirks = cell(mem, r, sheet::IS_QUIRKY) == Value::TRUE;
    let read = sheets::parsed(interpreter, &whole, quirks);
    let units: Vec<u16> = whole.units().collect();
    let pieces: Vec<Value> = rule_text::kids(&read, None)
        .map(|at| {
            let place = &read.rules[at as usize].place;
            text::of_units(mem, &units[place.start as usize..place.end as usize])
        })
        .collect();
    let pieces = row(mem, pieces);
    set(mem, r, sheet::PIECES, pieces);
    name(interpreter, mem, r);
}

/// Puts together what the rules of a sheet are read behind.
fn name(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) {
    let store = interpreter.store;
    let mut names = Vec::new();
    // They stand before all rules but those that import or name layers.
    for piece in items(mem, cell(mem, r, sheet::PIECES)) {
        let piece = text::whole(store, mem, piece);
        if is_namespace(&piece) {
            names.extend(piece.units());
        } else if !starts(&piece, "@import") && !starts(&piece, "@layer") {
            break;
        }
    }
    let names = text::of_units(mem, &names);
    set(mem, r, sheet::NAMESPACES, names);
}

fn starts(piece: &Text, word: &str) -> bool {
    let start = piece
        .units()
        .skip_while(|unit| matches!(unit, 0x20 | 0x9 | 0xA | 0xC | 0xD));
    let start: Vec<u16> = start.take(word.len()).collect();
    String::from_utf16_lossy(&start).eq_ignore_ascii_case(word)
}

/// The `Row` with one more item before the index, or without the one at it.
fn insert(mem: &mut Mem, r: Value, at: u32, v: Value) {
    let list = *mem.get(Row::at(r)).cells;
    let list = if at == list.len() {
        std::mem::take(&mut mem.edit(Row::at(r)).cells).push(mem, v)
    } else {
        let mut all = items(mem, r);
        all.insert(at as usize, v);
        List::default().extend(mem, all)
    };
    mem.edit(Row::at(r)).cells = list;
}

fn remove(mem: &mut Mem, r: Value, at: u32) {
    let mut all = items(mem, r);
    all.remove(at as usize);
    let list = List::default().extend(mem, all);
    mem.edit(Row::at(r)).cells = list;
}

/// Lets go of the object of a rule, which keeps the text that the rule stood in.
fn let_go(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) {
    let own = spot(interpreter, mem, r);
    let mut way = Vec::new();
    let (mut around, mut at) = (own.sheet.rules[own.at as usize].around, own.at);
    loop {
        let of = (around != u32::MAX).then_some(around);
        let nth = rule_text::kids(&own.sheet, of).position(|kid| kid == at);
        way.push(Value::int(nth.expect("it is among them") as i32));
        let Some(next) = of else { break };
        (at, around) = (next, own.sheet.rules[next as usize].around);
    }
    way.reverse();
    let units: Vec<u16> = own.text.units().collect();
    let text = text::of_units(mem, &units);
    let way = row(mem, way);
    for (at, v) in [
        (rule::TEXT, text),
        (rule::WAY, way),
        (rule::SHEET, Value::NULL),
        (rule::PARENT, Value::NULL),
    ] {
        set(mem, r, at, v);
    }
    // Those in it are in no sheet either.
    let mut open = vec![r];
    while let Some(r) = open.pop() {
        set(mem, r, rule::SHEET, Value::NULL);
        let rules = cell(mem, r, rule::RULES);
        if rules != Value::HOLE {
            open.extend(items(mem, rules).into_iter().filter_map(|v| v.as_object()));
        }
    }
}

/// Writes other units where some stand in the text of a rule.
fn splice(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    own: &Spot,
    place: &Place,
    new: &[u16],
) {
    let units: Vec<u16> = own.text.units().collect();
    let whole = [
        &units[..place.start as usize],
        new,
        &units[place.end as usize..],
    ]
    .concat();
    match own.held {
        Held::Sheet(r, at) => {
            let store = interpreter.store;
            let pieces = cell(mem, r, sheet::PIECES);
            // What it is read behind is not its own.
            let start = match own.kind() {
                RuleKind::Import(_) | RuleKind::Namespace => 0,
                _ => text::whole(store, mem, cell(mem, r, sheet::NAMESPACES)).len(),
            };
            let piece = text::of_units(mem, &whole[start..]);
            mem.get(Row::at(pieces)).cells.set(mem, at, piece);
            changed(mem, r);
        }
        Held::Rule(r) => {
            let whole = text::of_units(mem, &whole);
            set(mem, r, rule::TEXT, whole);
        }
    }
}

/// Where a rule stands, in a text of its own in which all blocks are closed, so that something can be written into it.
fn open(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>) -> Spot {
    let own = spot(interpreter, mem, r);
    if let Held::Sheet(of, _) = own.held {
        split(interpreter, mem, of);
    }
    let own = spot(interpreter, mem, r);
    let mut top = own.at;
    while own.sheet.rules[top as usize].around != u32::MAX {
        top = own.sheet.rules[top as usize].around;
    }
    if own.sheet.rules[top as usize].is_closed {
        return own;
    }
    let text = own.written(interpreter.store, |written| written.rule(top));
    let place = own.sheet.rules[top as usize].place.clone();
    splice(interpreter, mem, &own, &place, &text);
    spot(interpreter, mem, r)
}

const BESIDE: &str = "cssom-1 §6.4.5 a CSSNestedDeclarations beside other declarations";

/// Whether as many rules are in the one that was written to as there should be.
fn stands(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    r: Ref<Object>,
    expected: u32,
) -> Result<(), Stop> {
    match count(interpreter, mem, r) == expected {
        true => Ok(()),
        false => Err(Stop::Gap(BESIDE)),
    }
}

/// `style` of a rule: its declarations.
pub fn block(interpreter: &mut Interpreter<'_>, mem: &Mem, r: Ref<Object>) -> Block {
    let own = spot(interpreter, mem, r);
    own.written(interpreter.store, |written| written.block(own.at))
}

/// The declarations of a rule are these from now on.
pub fn declare(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
    block: &Block,
) -> Result<(), Stop> {
    let store = interpreter.store;
    let own = open(interpreter, mem, r);
    let parent = cell(mem, r, rule::PARENT).as_object();
    let siblings = parent.map(|parent| (parent, count(interpreter, mem, parent)));
    let place = own.written(store, |written| written.declared(own.at));
    let mut new = vec![0x20];
    new.extend(block.kept_text(store));
    new.push(0x20);
    splice(interpreter, mem, &own, &place, &new);
    siblings.map_or(Ok(()), |(parent, count)| {
        stands(interpreter, mem, parent, count)
    })
}

pub fn is_quirky(mem: &Mem, r: Ref<Object>) -> bool {
    cell(mem, r, rule::IS_QUIRKY) == Value::TRUE
}

fn style(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = call.this_node();
    let kept = cell(call.mem, this, rule::STYLE);
    if kept != Value::HOLE {
        return Ok(kept);
    }
    let made = crate::style::of_rule(call.interpreter, call.mem, this);
    set(call.mem, this, rule::STYLE, made);
    Ok(made)
}

fn this_text(
    call: &mut Call<'_, '_>,
    ask: impl FnOnce(&Written<'_, u16>, &Spot) -> Vec<u16>,
) -> Value {
    let this = call.this_node();
    let own = spot(call.interpreter, call.mem, this);
    let text = own.written(call.interpreter.store, |written| ask(written, &own));
    text::of_units(call.mem, &text)
}

pub const RULE: &[Built] = &[
    attribute(
        "cssText",
        |call| Ok(this_text(call, |written, own| written.rule(own.at))),
        |_| Ok(Value::UNDEFINED),
    ),
    does("parentRule", |call| {
        Ok(cell(call.mem, call.this_node(), rule::PARENT))
    }),
    does("parentStyleSheet", |call| {
        Ok(cell(call.mem, call.this_node(), rule::SHEET))
    }),
    does("type", |call| {
        let of = platform::interface_of(call.interpreter.store, call.mem, call.this_node());
        Ok(Value::int(match of.expect("a rule") {
            Home::CSSStyleRule => 1,
            Home::CSSImportRule => 3,
            Home::CSSMediaRule => 4,
            Home::CSSFontFaceRule => 5,
            Home::CSSPageRule => 6,
            Home::CSSKeyframesRule => 7,
            Home::CSSKeyframeRule => 8,
            Home::CSSMarginRule => 9,
            Home::CSSNamespaceRule => 10,
            Home::CSSCounterStyleRule => 11,
            Home::CSSSupportsRule => 12,
            Home::CSSFontFeatureValuesRule => 14,
            _ => 0,
        }))
    }),
];

fn css_rules(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = call.this_node();
    Ok(list(call.interpreter, call.mem, this))
}

/// cssom-1 §6.1.2: the rules of a sheet are for the scripts that may read it, with the words of Chrome 159.
fn is_near(call: &mut Call<'_, '_>, why: &str) -> Result<(), Stop> {
    match cell(call.mem, call.this_node(), sheet::IS_FAR) == Value::TRUE {
        true => Err(exception::throw(call, "SecurityError", why)),
        false => Ok(()),
    }
}

fn read_rules(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    is_near(call, "Cannot access rules")?;
    css_rules(call)
}

pub const GROUP: &[Built] = &[
    does("cssRules", css_rules),
    does("insertRule", insert_nested),
    does("deleteRule", delete_nested),
];

pub const CONDITION: &[Built] = &[does("conditionText", |call| {
    Ok(this_text(call, |written, own| written.condition(own.at)))
})];

pub const CONTAINER: &[Built] = &[
    does("containerName", |call| {
        Ok(this_text(call, |written, own| {
            let [name, _] = written.container(own.at);
            name
        }))
    }),
    does("containerQuery", |call| {
        Ok(this_text(call, |written, own| {
            let [_, query] = written.container(own.at);
            query
        }))
    }),
];

pub const STYLE_RULE: &[Built] = &[
    attribute(
        "selectorText",
        |call| {
            Ok(this_text(call, |written, own| {
                let RuleKind::Style(list) = own.kind() else {
                    unreachable!("a style rule is one");
                };
                written.selectors(*list)
            }))
        },
        select,
    ),
    does("style", style),
];

pub const DECLARATIONS: &[Built] = &[does("style", style)];

/// The setter of `selectorText`: a text that is no list of selectors changes nothing.
fn select(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let this = call.this_node();
    let own = spot(call.interpreter, call.mem, this);
    let given = text::whole(call.store(), call.mem, call.given(0));
    let Some((read, at, whole)) = nested(call.interpreter, &own, true, &format!("{given}{{}}"))
    else {
        return Ok(Value::UNDEFINED);
    };
    let RuleKind::Style(list) = read.rules[at as usize].kind else {
        return Ok(Value::UNDEFINED);
    };
    let units: Vec<u16> = whole.units().collect();
    let written = Written {
        store: call.interpreter.store,
        sheet: &read,
        units: &units,
        quirks: own.is_quirky,
    };
    let mut new = written.selectors(list);
    new.push(0x20);
    let own = open(call.interpreter, call.mem, this);
    let rule = &own.sheet.rules[own.at as usize];
    let place = rule.place.start..rule.block.start - 1;
    splice(call.interpreter, call.mem, &own, &place, &new);
    Ok(Value::UNDEFINED)
}

/// Reads a text as what stands in the block of a rule, or beside it: the sheet that it makes, the one rule that it is, and the text of
/// that sheet. None where it is not one rule and nothing else.
fn nested(
    interpreter: &mut Interpreter<'_>,
    own: &Spot,
    is_beside: bool,
    given: &str,
) -> Option<(Arc<Sheet>, u32, Text)> {
    let units: Vec<u16> = own.text.units().collect();
    let mut around = Vec::new();
    let mut at = own.at;
    loop {
        let rule = &own.sheet.rules[at as usize];
        if at != own.at || !is_beside {
            around.push(&units[rule.place.start as usize..rule.block.start as usize]);
        }
        if rule.around == u32::MAX {
            // The names that it is read behind.
            around.push(&units[..rule.place.start as usize]);
            break;
        }
        at = rule.around;
    }
    let depth = around.len() - 1;
    let mut whole: Vec<u16> = around.into_iter().rev().flatten().copied().collect();
    let begins = whole.len();
    whole.extend(given.encode_utf16());
    let text = Text::from_units(&whole);
    let read = sheets::parsed(interpreter, &text, own.is_quirky);
    let first = rule_text::kids(&own.sheet, None).position(|kid| kid == at)?;
    let mut kids: Vec<u32> = rule_text::kids(&read, None).skip(first).collect();
    for _ in 0..depth {
        let [one] = kids[..] else { return None };
        if !matches!(read.rules[one as usize].declarations, Place { start, end } if start == end) {
            return None;
        }
        kids = rule_text::kids(&read, Some(one)).collect();
    }
    let [one] = kids[..] else { return None };
    let rule = &read.rules[one as usize];
    let is_blank = |unit: &u16| matches!(unit, 0x20 | 0x9 | 0xA | 0xC | 0xD);
    let is_whole = whole[begins..rule.place.start as usize]
        .iter()
        .all(is_blank)
        && (!rule.is_closed || whole[rule.place.end as usize..].iter().all(is_blank));
    is_whole.then_some((read, one, text))
}

/// §6.4 "insert a CSS rule" into another one.
fn insert_nested(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, at) = (call.this_node(), call.number(1) as u32);
    let own = open(call.interpreter, call.mem, this);
    let kids: Vec<u32> = rule_text::kids(&own.sheet, Some(own.at)).collect();
    if at as usize > kids.len() {
        let why =
            format!("the index {at} must be less than or equal to the length of the rule list.");
        return Err(exception::throw(call, "IndexSizeError", &why));
    }
    let given = text::whole(call.store(), call.mem, call.given(0));
    let refused = |call: &mut Call<'_, '_>| {
        let why = format!("the rule '{given}' is invalid and cannot be parsed.");
        exception::throw(call, "SyntaxError", &why)
    };
    if starts(&given, "@import") {
        let why = "'@import' rules cannot be inserted inside a group rule.";
        return Err(exception::throw(call, "HierarchyRequestError", why));
    }
    if starts(&given, "@namespace") {
        let why = "'@namespace' rules cannot be inserted inside a group rule.";
        return Err(exception::throw(call, "HierarchyRequestError", why));
    }
    let Some((read, one, whole)) = nested(call.interpreter, &own, false, &given.to_string()) else {
        // Declarations are a rule of their own where a style rule is around.
        let mut around = std::iter::successors(Some(own.at), |at| {
            let next = own.sheet.rules[*at as usize].around;
            (next != u32::MAX).then_some(next)
        });
        let is_nested =
            around.any(|at| matches!(own.sheet.rules[at as usize].kind, RuleKind::Style(_)));
        let block = renderer_css::block::read(call.interpreter.store, &given, own.is_quirky);
        if is_nested && !block.declarations.is_empty() {
            return Err(Stop::Gap(BESIDE));
        }
        let alone = sheets::parsed(call.interpreter, &given, own.is_quirky);
        let mut alone = alone.rules.iter();
        let is_other = is_nested
            && alone.next().is_some_and(|rule| {
                !matches!(rule.kind, RuleKind::LayerNames(_) | RuleKind::Style(_))
            });
        if is_other && alone.all(|rule| rule.around != u32::MAX) {
            let why = "Only conditional nested group rules, style rules, @scope rules,@apply rules, @private rules, and nested \
                       declaration rules may be nested.";
            return Err(exception::throw(call, "HierarchyRequestError", why));
        }
        return Err(refused(call));
    };
    let units: Vec<u16> = whole.units().collect();
    let store = call.interpreter.store;
    let written = Written {
        store,
        sheet: &read,
        units: &units,
        quirks: own.is_quirky,
    };
    let mut new = vec![0x20];
    new.extend(written.rule(one));
    new.push(0x20);
    let place = match kids.get(at as usize) {
        Some(kid) => own.sheet.rules[*kid as usize].place.start,
        None => own.sheet.rules[own.at as usize].block.end,
    };
    splice(call.interpreter, call.mem, &own, &(place..place), &new);
    let rules = cell(call.mem, this, rule::RULES);
    if rules != Value::HOLE {
        insert(call.mem, rules, at, Value::HOLE);
    }
    stands(call.interpreter, call.mem, this, kids.len() as u32 + 1)?;
    Ok(Value::number(at.into()))
}

fn delete_nested(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (this, at) = (call.this_node(), call.number(0) as u32);
    let own = open(call.interpreter, call.mem, this);
    let kids: Vec<u32> = rule_text::kids(&own.sheet, Some(own.at)).collect();
    let Some(kid) = kids.get(at as usize) else {
        let why = format!("the index {at} is greater than the length of the rule list.");
        return Err(exception::throw(call, "IndexSizeError", &why));
    };
    let rules = cell(call.mem, this, rule::RULES);
    if rules != Value::HOLE {
        let gone = mem_item(call.mem, rules, at);
        if let Some(gone) = gone.as_object() {
            let_go(call.interpreter, call.mem, gone);
        }
        remove(call.mem, rules, at);
    }
    let next = kids.get(at as usize + 1);
    let rule = &own.sheet.rules[*kid as usize];
    let end = match rule.kind {
        RuleKind::NestedDeclarations(_) | RuleKind::FunctionDeclarations => next
            .map_or(own.sheet.rules[own.at as usize].block.end, |next| {
                own.sheet.rules[*next as usize].place.start
            }),
        _ => rule.place.end,
    };
    let place = rule.place.start..end;
    splice(call.interpreter, call.mem, &own, &place, &[]);
    stands(call.interpreter, call.mem, this, kids.len() as u32 - 1)?;
    Ok(Value::UNDEFINED)
}

fn mem_item(mem: &Mem, row: Value, at: u32) -> Value {
    let found = mem.get(Row::at(row)).cells.get(mem, at);
    found.expect("it has so many")
}

/// Where a rule may stand in a sheet: css-cascade-5 §2 and css-namespaces-3 §2.
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Stage {
    Imports,
    Namespaces,
    Rules,
}

/// None for `@layer` statements, which may stand before all of these too.
fn stage(piece: &Text, kind: &RuleKind) -> Option<Stage> {
    debug_assert!(!piece.is_empty(), "a rule has a text");
    Some(match kind {
        RuleKind::LayerNames(_) => return None,
        RuleKind::Import(_) => Stage::Imports,
        RuleKind::Namespace => Stage::Namespaces,
        _ => Stage::Rules,
    })
}

/// §6.1.2 insertRule().
fn insert_rule(call: &mut Call<'_, '_>, given: &Text, at: u32) -> Result<Value, Stop> {
    let this = call.this_node();
    let count = count(call.interpreter, call.mem, this);
    if at > count {
        let why = format!("The index provided ({at}) is larger than the maximum index ({count}).");
        return Err(exception::throw(call, "IndexSizeError", &why));
    }
    split(call.interpreter, call.mem, this);
    let store = call.interpreter.store;
    let quirks = cell(call.mem, this, sheet::IS_QUIRKY) == Value::TRUE;
    let names = text::whole(store, call.mem, cell(call.mem, this, sheet::NAMESPACES));
    let is_early = starts(given, "@import") || is_namespace(given);
    let whole = match is_early {
        true => given.clone(),
        false => joined(&names, given),
    };
    let skipped = match is_early {
        true => 0,
        false => before(call.interpreter, &names, quirks),
    };
    let read = sheets::parsed(call.interpreter, &whole, quirks);
    let kids: Vec<u32> = rule_text::kids(&read, None)
        .skip(skipped as usize)
        .collect();
    let units: Vec<u16> = whole.units().collect();
    let is_blank = |unit: &u16| matches!(unit, 0x20 | 0x9 | 0xA | 0xC | 0xD);
    let start = if is_early { 0 } else { names.len() };
    let one = match kids[..] {
        [one] => Some(one).filter(|one| {
            let rule = &read.rules[*one as usize];
            units[start..rule.place.start as usize].iter().all(is_blank)
                && (!rule.is_closed || units[rule.place.end as usize..].iter().all(is_blank))
        }),
        _ => None,
    };
    let Some(one) = one else {
        let why = format!("Failed to parse the rule '{given}'.");
        return Err(exception::throw(call, "SyntaxError", &why));
    };
    let kind = &read.rules[one as usize].kind;
    let is_made = cell(call.mem, this, sheet::CONSTRUCTOR) != Value::NULL;
    if is_made && matches!(kind, RuleKind::Import(_)) {
        let why = "Can't insert @import rules into a constructed stylesheet.";
        return Err(exception::throw(call, "SyntaxError", why));
    }
    let own = stage(given, kind);
    if own != Some(Stage::Rules) || at < count {
        // Those before the first of the rules, as none of the first two stages is behind one.
        let mut stages = Vec::new();
        for nth in 0..count {
            let spot = spot_in(call.interpreter, call.mem, this, nth).expect("so many are there");
            match stage(&spot.text, spot.kind()) {
                Some(Stage::Rules) => break,
                of => stages.push(of),
            }
        }
        // As in Chrome 159 a statement with none of the first two behind it is one of the rules.
        while stages.last() == Some(&None) {
            stages.pop();
        }
        let has_rules = stages.len() < count as usize;
        // One of the rules stands for all of them that are on the same side of the new one.
        if at as usize > stages.len() {
            stages.push(Some(Stage::Rules));
        }
        stages.insert(stages.len().min(at as usize), own);
        if at < count && has_rules {
            stages.push(Some(Stage::Rules));
        }
        let stages: Vec<Stage> = stages.into_iter().flatten().collect();
        let is_namespace = own == Some(Stage::Namespaces);
        if !stages.is_sorted() || is_namespace && has_rules {
            let (name, why) = match is_namespace {
                true => ("InvalidStateError", "Failed to insert the rule"),
                false => ("HierarchyRequestError", "Failed to insert the rule."),
            };
            return Err(exception::throw(call, name, why));
        }
    }
    let piece = &units[read.rules[one as usize].place.start as usize..];
    let piece = text::of_units(call.mem, piece);
    let pieces = cell(call.mem, this, sheet::PIECES);
    insert(call.mem, pieces, at, piece);
    let rules = cell(call.mem, this, sheet::RULES);
    if rules != Value::HOLE {
        insert(call.mem, rules, at, Value::HOLE);
    }
    if own == Some(Stage::Namespaces) {
        name(call.interpreter, call.mem, this);
    }
    changed(call.mem, this);
    let owner = cell(call.mem, this, sheet::OWNER).as_object();
    if own == Some(Stage::Imports)
        && let Some(owner) = owner.filter(|owner| is_connected(call.mem, *owner))
    {
        imports::put_in(call.interpreter, call.mem, owner);
    }
    Ok(Value::number(at.into()))
}

fn delete_rule(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    is_near(call, "Cannot access StyleSheet to deleteRule")?;
    let (this, at) = (call.this_node(), call.number(0) as u32);
    let count = count(call.interpreter, call.mem, this);
    if at >= count {
        let why = match count {
            0 => "Style sheet is empty (length 0).".to_owned(),
            _ => {
                let most = count - 1;
                format!("The index provided ({at}) is larger than the maximum index ({most}).")
            }
        };
        return Err(exception::throw(call, "IndexSizeError", &why));
    }
    split(call.interpreter, call.mem, this);
    let rules = cell(call.mem, this, sheet::RULES);
    if rules != Value::HOLE {
        if let Some(gone) = mem_item(call.mem, rules, at).as_object() {
            let_go(call.interpreter, call.mem, gone);
        }
        remove(call.mem, rules, at);
    }
    let pieces = cell(call.mem, this, sheet::PIECES);
    remove(call.mem, pieces, at);
    name(call.interpreter, call.mem, this);
    changed(call.mem, this);
    Ok(Value::UNDEFINED)
}

/// §6.1.2 "synchronously replace the rules of a CSSStyleSheet", or why not.
fn replace(call: &mut Call<'_, '_>, member: &str) -> Result<(), String> {
    let this = call.this_node();
    if cell(call.mem, this, sheet::CONSTRUCTOR) == Value::NULL {
        return Err(format!(
            "Can't call {member} on non-constructed CSSStyleSheets."
        ));
    }
    let rules = cell(call.mem, this, sheet::RULES);
    if rules != Value::HOLE {
        for gone in items(call.mem, rules)
            .into_iter()
            .filter_map(|v| v.as_object())
        {
            let_go(call.interpreter, call.mem, gone);
        }
    }
    let given = call.given(0);
    replaced(call.interpreter, call.mem, this, given);
    Ok(())
}

/// Has a sheet that a script made these rules, of which its imports are left out.
fn replaced(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Object>, given: Value) {
    for (at, v) in [
        (sheet::TEXT, given),
        (sheet::PIECES, Value::HOLE),
        (sheet::RULES, Value::HOLE),
    ] {
        set(mem, r, at, v);
    }
    let whole = text::whole(interpreter.store, mem, given);
    let quirks = cell(mem, r, sheet::IS_QUIRKY) == Value::TRUE;
    let read = sheets::parsed(interpreter, &whole, quirks);
    let imports: Vec<usize> = rule_text::kids(&read, None)
        .enumerate()
        .filter(|(_, at)| matches!(read.rules[*at as usize].kind, RuleKind::Import(_)))
        .map(|(nth, _)| nth)
        .collect();
    if !imports.is_empty() {
        split(interpreter, mem, r);
        let pieces = cell(mem, r, sheet::PIECES);
        for nth in imports.into_iter().rev() {
            remove(mem, pieces, nth as u32);
        }
    }
    changed(mem, r);
}

/// The sheet of a module, as a script makes one, and what its addresses are relative to.
pub fn of_module(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    text: Value,
    address: Value,
) -> Ref<Object> {
    let document = window::document(interpreter, mem);
    let with = [
        (sheet::CONSTRUCTOR, Value::object(document)),
        (sheet::ADDRESS, address),
        (sheet::OWNER, Value::NULL),
        (sheet::TITLE, Value::NULL),
    ];
    let empty = Value::name(Name::EMPTY.0);
    let r = make(interpreter, mem, empty, &with);
    replaced(interpreter, mem, r, text);
    r
}

/// A new sheet with the text.
fn make(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    text: Value,
    with: &[(u32, Value)],
) -> Ref<Object> {
    let mut cells = [Value::HOLE; sheet::COUNT];
    let empty = Value::name(Name::EMPTY.0);
    for (at, v) in [
        (sheet::OWNER, Value::NULL),
        (sheet::TEXT, text),
        (sheet::NAMESPACES, empty),
        (sheet::TITLE, Value::NULL),
        (sheet::IS_DISABLED, Value::FALSE),
        (sheet::CONSTRUCTOR, Value::NULL),
        (sheet::IS_QUIRKY, Value::FALSE),
        (sheet::IS_FAR, Value::FALSE),
    ]
    .iter()
    .chain(with)
    {
        cells[*at as usize] = *v;
    }
    let state = row(mem, cells);
    platform::make(interpreter, mem, Home::CSSStyleSheet, state)
}

pub const STYLE_SHEET: &[Built] = &[
    does("type", |call| {
        Ok(Value::name(call.store().name("text/css").0))
    }),
    does("href", |call| {
        let this = call.this_node();
        let owner = cell(call.mem, this, sheet::OWNER);
        let link = owner.as_object().filter(|r| sheets::is_link(call.mem, *r));
        let href = link.and_then(|r| sheets::asked(call.interpreter, call.mem, r));
        Ok(href.unwrap_or(Value::NULL))
    }),
    // It is no longer the sheet of an element that left its tree.
    does("ownerNode", |call| {
        let owner = cell(call.mem, call.this_node(), sheet::OWNER);
        let stands = owner.as_object().is_some_and(|r| is_connected(call.mem, r));
        Ok(if stands { owner } else { Value::NULL })
    }),
    does("parentStyleSheet", |_| Ok(Value::NULL)),
    does("title", |call| {
        Ok(cell(call.mem, call.this_node(), sheet::TITLE))
    }),
    attribute(
        "disabled",
        |call| Ok(cell(call.mem, call.this_node(), sheet::IS_DISABLED)),
        |call| {
            let (this, to) = (call.this_node(), call.given(0));
            set(call.mem, this, sheet::IS_DISABLED, to);
            changed(call.mem, this);
            Ok(Value::UNDEFINED)
        },
    ),
];

pub const CSS_STYLE_SHEET: &[Built] = &[
    does(NEW, |call| {
        // The members of CSSStyleSheetInit in the order of their names: baseURL, disabled, media.
        let is_disabled = call.given_field(0, 1);
        let document = window::document(call.interpreter, call.mem);
        let with = [
            (sheet::CONSTRUCTOR, Value::object(document)),
            (sheet::IS_DISABLED, is_disabled),
            (sheet::OWNER, Value::NULL),
            (sheet::TITLE, Value::NULL),
        ];
        let empty = Value::name(Name::EMPTY.0);
        let r = make(call.interpreter, call.mem, empty, &with);
        platform::made(call, r)
    }),
    does("ownerRule", |_| Ok(Value::NULL)),
    does("cssRules", read_rules),
    does("rules", read_rules),
    does("insertRule", |call| {
        is_near(call, "Cannot access StyleSheet to insertRule")?;
        let given = text::whole(call.store(), call.mem, call.given(0));
        let at = call.number(1) as u32;
        insert_rule(call, &given, at)
    }),
    does("deleteRule", delete_rule),
    does("removeRule", delete_rule),
    does("addRule", |call| {
        is_near(call, "Cannot access StyleSheet to insertRule")?;
        let [selector, block] = [0, 1].map(|i| text::whole(call.store(), call.mem, call.given(i)));
        let this = call.this_node();
        let at = match call.given(2) {
            Value::HOLE => count(call.interpreter, call.mem, this),
            at => at.as_number().expect("a number") as u32,
        };
        let block = if block.is_empty() {
            String::new()
        } else {
            format!("{block} ")
        };
        let rule = Text::from(format!("{selector} {{ {block}}}").as_str());
        insert_rule(call, &rule, at)?;
        Ok(Value::int(-1))
    }),
    does("replaceSync", |call| match replace(call, "replaceSync") {
        Ok(()) => Ok(Value::UNDEFINED),
        Err(why) => Err(exception::throw(call, "NotAllowedError", &why)),
    }),
    // Chrome 159 has the new rules at once, and only its answer comes later.
    does("replace", |call| {
        let (what, throws) = match replace(call, "replace") {
            Ok(()) => (call.this, Value::FALSE),
            Err(why) => {
                let store = call.interpreter.store;
                let context = web(store).context_of(store, call.mem, call.callee);
                let why = web(store).refusal(context, &why);
                let error = exception::object(call.interpreter, call.mem, "NotAllowedError", &why);
                (Value::object(error), Value::TRUE)
            }
        };
        let promise = call.interpreter.new_promise(call.mem);
        let given = operands([promise, what, throws, promise]);
        Err(Stop::Run(web(call.interpreter.store).settled, given))
    }),
];

/// CSSKeyframesRule, which is no group: css-animations-1 §4.4.
pub const KEYFRAMES: &[Built] = &[does("cssRules", css_rules)];

/// The object of the sheet that an element has now, or null.
pub fn of(interpreter: &mut Interpreter<'_>, mem: &mut Mem, r: Ref<Node>) -> Value {
    let Some([text, address, _, is_far]) = sheets::own(interpreter, mem, r) else {
        return Value::NULL;
    };
    if let Some(kept) = kept(interpreter.store, mem, r, text) {
        return Value::object(kept);
    }
    let store: &Store = interpreter.store;
    let is_shadow = shadow::tree_of(mem, r).is_some();
    let title = sheets::said(store, mem, r, "title").filter(|_| !is_shadow);
    let title = title.filter(|v| text::len(store, mem, *v) > 0);
    let quirks = mem.get(mem.get(r).owner()).has(flag::QUIRKS);
    let with = [
        (sheet::OWNER, Value::object(r)),
        (sheet::ADDRESS, address),
        (sheet::TITLE, title.unwrap_or(Value::NULL)),
        (sheet::IS_QUIRKY, Value::boolean(quirks)),
        (sheet::IS_FAR, is_far),
    ];
    let document = mem.get(r).owner();
    let made = crate::frames::within_that_of(interpreter, mem, document, |interpreter, mem| {
        make(interpreter, mem, text, &with)
    });
    let made = Value::object(made);
    forget(interpreter.store, mem, r);
    let key = platform::own_name(interpreter.store, KEPT);
    match property::kept(interpreter.store, mem, r, key) {
        Some(holder) => mem.get(Row::at(holder)).cells.set(mem, 0, made),
        None => {
            let holder = row(mem, [made]);
            platform::keep(interpreter, mem, r, key, holder);
        }
    }
    made
}

/// The own name under which an element has a `Row` with the object of its sheet, or with a hole.
const KEPT: &str = "sheet";

/// The element has another sheet from now on, be it one that says the same: it was put into a tree.
pub fn forget(store: &Store, mem: &mut Mem, r: Ref<Node>) {
    let key = platform::own_name(store, KEPT);
    let Some(holder) = property::kept(store, mem, r, key) else {
        return;
    };
    if let Some(old) = mem_item(mem, holder, 0).as_object() {
        set(mem, old, sheet::OWNER, Value::NULL);
        mem.get(Row::at(holder)).cells.set(mem, 0, Value::HOLE);
    }
}

/// HTML §4.2.6 "update a style block": a child of a `style` element comes, leaves or has other data, be that the same, and with that the
/// element has another sheet.
pub fn child_changes(store: &Store, mem: &mut Mem, child: Ref<Node>) {
    let parent = mem.get(child).parent();
    if !parent.is_none() && sheets::is_style(mem, parent) {
        forget(store, mem, parent);
    }
}

/// The object that the element has for a sheet of this text, if a script asked for it.
pub fn kept(store: &Store, mem: &Mem, r: Ref<Node>, text: Value) -> Option<Ref<Object>> {
    let key = platform::own_name(store, KEPT);
    let kept = mem_item(mem, property::kept(store, mem, r, key)?, 0).as_object()?;
    let same =
        |a: Value, b: Value| a == b || text::whole(store, mem, a) == text::whole(store, mem, b);
    same(cell(mem, kept, sheet::TEXT), text).then_some(kept)
}

/// The sheets of a document or a shadow root that its elements have, in the order of the tree.
fn all(interpreter: &mut Interpreter<'_>, mem: &mut Mem, scope: Ref<Node>) -> Vec<Value> {
    let owners = sheets::owners(mem, scope);
    let all = owners.into_iter().map(|r| of(interpreter, mem, r));
    all.filter(|sheet| *sheet != Value::NULL).collect()
}

pub const SHEET_LIST: &[Built] = &[
    does("length", |call| {
        let this = call.this_node();
        Ok(Value::number(
            length(call.interpreter, call.mem, this).into(),
        ))
    }),
    does("item", |call| {
        let (this, index) = (call.this_node(), call.number(0) as u32);
        let found = at(call.interpreter, call.mem, this, index);
        Ok(found.unwrap_or(Value::NULL))
    }),
];

/// §6.3.2 The LinkStyle Interface.
pub const LINK_STYLE: &[Built] = &[does("sheet", |call| {
    let this = call.this_node();
    Ok(match is_connected(call.mem, this) {
        true => of(call.interpreter, call.mem, this),
        false => Value::NULL,
    })
})];

/// HTML §4.2.6 The style element, `disabled`: that of its sheet, if it has one.
pub const STYLE: &[Built] = &[attribute(
    "disabled",
    |call| {
        let this = call.this_node();
        let is_there = is_connected(call.mem, this);
        let own = sheets::own(call.interpreter, call.mem, this).filter(|_| is_there);
        let kept = own.and_then(|[text, ..]| kept(call.store(), call.mem, this, text));
        let is_disabled = kept.is_some_and(|r| is_disabled(call.mem, r));
        Ok(Value::boolean(is_disabled))
    },
    |call| {
        let (this, to) = (call.this_node(), call.given(0));
        if is_connected(call.mem, this)
            && let Some(sheet) = of(call.interpreter, call.mem, this).as_object()
        {
            set(call.mem, sheet, sheet::IS_DISABLED, to);
            changed(call.mem, sheet);
        }
        Ok(Value::UNDEFINED)
    },
)];

/// The members of DocumentOrShadowRoot that cssom-1 §6.2.3 adds, with the document or the root as `this`.
pub const SCOPE: &[Built] = &[
    does("styleSheets", |call| {
        let this = call.this_node();
        let key = platform::own_name(call.store(), "styleSheets");
        if let Some(kept) = call.interpreter.own_name(call.mem, this, key) {
            return Ok(kept.value);
        }
        let state = Value::object(this);
        let made = platform::make(call.interpreter, call.mem, Home::StyleSheetList, state);
        platform::keep(call.interpreter, call.mem, this, key, Value::object(made));
        Ok(Value::object(made))
    }),
    attribute(
        "adoptedStyleSheets",
        |call| {
            let this = call.this_node();
            Ok(array(call.interpreter, call.mem, this))
        },
        |call| {
            let this = call.this_node();
            let given = items(call.mem, call.given(0));
            // Web IDL §3.10: the array is emptied first, and gets one after the other.
            let refused = given.iter().enumerate().find_map(|(at, one)| {
                let one = one.as_object().expect("a sheet");
                refusal(call.mem, this, one).map(|why| (at, why))
            });
            let count = refused.map_or(given.len(), |(at, _)| at);
            let array = array(call.interpreter, call.mem, this);
            let array = array.as_object().expect("an array");
            let list = List::default().extend(call.mem, given[..count].iter().copied());
            let elements = property::array_elements(call.mem.get(array));
            let of = call.mem.edit(elements);
            (of.length, of.list, of.sparse) = (list.len(), list, Ref::NONE);
            if let Some((_, why)) = refused {
                return Err(exception::throw(call, "NotAllowedError", why));
            }
            Changes::note(call.mem, this);
            Ok(Value::UNDEFINED)
        },
    ),
];

/// Why a scope cannot adopt a sheet, if it cannot.
fn refusal(mem: &Mem, scope: Ref<Node>, r: Ref<Object>) -> Option<&'static str> {
    let document = match mem.get(scope).is_a(Kind::Document) {
        true => scope,
        false => mem.get(scope).owner(),
    };
    match cell(mem, r, sheet::CONSTRUCTOR) {
        Value::NULL => Some("Can't adopt non-constructed stylesheets."),
        of if of != Value::object(document) => {
            Some("Sharing constructed stylesheets in multiple documents is not allowed")
        }
        _ => None,
    }
}

/// The array that a scope has its adopted sheets in, made when it is first asked for.
fn array(interpreter: &mut Interpreter<'_>, mem: &mut Mem, scope: Ref<Node>) -> Value {
    let key = platform::own_name(interpreter.store, "adoptedStyleSheets");
    if let Some(kept) = interpreter.own_name(mem, scope, key) {
        return kept.value;
    }
    let array = interpreter.array(mem, List::default());
    platform::keep(interpreter, mem, scope, key, array);
    // Who has read what is adopted asks the array from now on: see `Adopted`.
    Changes::note(mem, scope);
    array
}

/// The sheets that a document or a shadow root has adopted, in their order, as they were read. A script writes to the array as to any other,
/// without a change of the document, so who keeps this asks whether it `is_now`.
#[derive(Clone, PartialEq, Default)]
pub struct Adopted {
    array: Option<Ref<Object>>,
    elements: Vec<Value>,
    pub sheets: Vec<Ref<Object>>,
    /// The properties that a script registered: see `css::registered`.
    pub registered: Vec<Value>,
}

impl Adopted {
    pub fn of(store: &Store, mem: &Mem, scope: Ref<Node>) -> Adopted {
        let registered = css::registered(store, mem, scope);
        let key = platform::own_name(store, "adoptedStyleSheets");
        let array = property::kept(store, mem, scope, key).and_then(Value::as_object);
        let Some(array) = array else {
            return Adopted {
                registered,
                ..Adopted::default()
            };
        };
        let elements: Vec<Value> = elements(mem, array).collect();
        // What is no sheet made by a script is left out.
        let is_one = |r: &Ref<Object>| {
            is_sheet(store, mem, *r) && cell(mem, *r, sheet::CONSTRUCTOR) != Value::NULL
        };
        let sheets = elements.iter().filter_map(|of| of.as_object());
        Adopted {
            array: Some(array),
            sheets: sheets.filter(is_one).collect(),
            elements,
            registered,
        }
    }

    /// Whether the array is as it was, of a scope that did not change.
    pub fn is_now(&self, mem: &Mem) -> bool {
        let is_so = |array| elements(mem, array).eq(self.elements.iter().copied());
        self.array.is_none_or(is_so)
    }
}

fn elements(mem: &Mem, array: Ref<Object>) -> impl Iterator<Item = Value> + '_ {
    let list = *mem.get(property::array_elements(mem.get(array))).list;
    (0..list.len()).map(move |at| list.get(mem, at).unwrap_or(Value::HOLE))
}
