//! What the person's keys and `execCommand` do to what is edited: Input Events Level 2 §5 the events around it, the changes that a command
//! worked out as the tree has them, and the way back, Blink's UndoStack. The state of all of it lies in the page's own records, so a path has
//! its own.

use crate::character_data;
use crate::control;
use crate::data_transfer;
use crate::editing::commands::{Command, Separator};
use crate::editing::composition;
use crate::editing::draft::{Change, Draft, Id, New, Spot};
use crate::editing::frame_selection;
use crate::editing::replace::How;
use crate::editing::steps::{self, By, Place, Way};
use crate::editing::style::{Kinds, PROPS, Prop, Styles};
use crate::editing::undo;
use crate::element;
use crate::event;
use crate::focus;
use crate::keys;
use crate::markup;
use crate::member::web;
use crate::state::States;
use crate::target::OUTSIDE;
use crate::tree::{self, Mode};
use crate::typing;
use crate::view;
use crate::visit::Keys;
use crate::{node as nodes, platform, window};
use renderer_dom::node::{self, Node};
use renderer_dom::ranges::{self, Point};
use renderer_dom::{QName, Tree};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, C, Early, Next, OWN, Step};
use renderer_js::need;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::property;
use renderer_js::store::{Name, Store};
use renderer_js::text;

/// The commands. A number of one goes with a machine that does it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    InsertText,
    InsertParagraph,
    InsertLineBreak,
    DeleteBack,
    DeleteOn,
    DeleteWordBack,
    DeleteWordOn,
    DeleteLineBack,
    /// The text that an input method has under way takes the place of what is selected.
    Compose,
    Cut,
    Paste,
    Undo,
    Redo,
    /// What is dropped, and what goes from where it was dragged.
    Drop,
    DragOut,
    InsertHtml,
    InsertRule,
    InsertImage,
    Bold,
    Italic,
    Underline,
    StrikeThrough,
    Subscript,
    Superscript,
    ForeColor,
    BackColor,
    FontName,
    FontSize,
    RemoveFormat,
    CreateLink,
    Unlink,
}

const KINDS: [(Kind, &str); 31] = [
    (Kind::InsertText, "insertText"),
    (Kind::InsertParagraph, "insertParagraph"),
    (Kind::InsertLineBreak, "insertLineBreak"),
    (Kind::DeleteBack, "deleteContentBackward"),
    (Kind::DeleteOn, "deleteContentForward"),
    (Kind::DeleteWordBack, "deleteWordBackward"),
    (Kind::DeleteWordOn, "deleteWordForward"),
    (Kind::DeleteLineBack, "deleteSoftLineBackward"),
    (Kind::Compose, "insertCompositionText"),
    (Kind::Cut, "deleteByCut"),
    (Kind::Paste, "insertFromPaste"),
    (Kind::Undo, "historyUndo"),
    (Kind::Redo, "historyRedo"),
    (Kind::Drop, "insertFromDrop"),
    (Kind::DragOut, "deleteByDrag"),
    // Chrome 159 has no type for these.
    (Kind::InsertHtml, ""),
    (Kind::InsertRule, ""),
    (Kind::InsertImage, ""),
    (Kind::Bold, "formatBold"),
    (Kind::Italic, "formatItalic"),
    (Kind::Underline, "formatUnderline"),
    (Kind::StrikeThrough, "formatStrikeThrough"),
    (Kind::Subscript, "formatSubscript"),
    (Kind::Superscript, "formatSuperscript"),
    (Kind::ForeColor, ""),
    (Kind::BackColor, ""),
    (Kind::FontName, ""),
    (Kind::FontSize, ""),
    (Kind::RemoveFormat, "formatRemove"),
    (Kind::CreateLink, "insertLink"),
    (Kind::Unlink, ""),
];

impl Kind {
    pub fn of(number: i32) -> Kind {
        KINDS[number as usize].0
    }

    /// The one with this `inputType`.
    pub fn named(input_type: &str) -> Kind {
        let found = KINDS.iter().find(|of| of.1 == input_type);
        found.expect("the type of a command").0
    }

    /// Whether it is one of Blink's TypingCommand, of which many are one step to undo.
    pub fn is_typed(self) -> bool {
        (self as u8) < Kind::Cut as u8
    }

    fn gives_look(self) -> bool {
        self as u8 >= Kind::Bold as u8
    }

    /// Whether it is of a step that began and ended with these.
    pub fn goes_on(self, [_, last]: [Kind; 2]) -> bool {
        let is_back = |kind: Kind| matches!(kind.deletes(), Some((_, false)));
        match self {
            Kind::DeleteBack => is_back(last),
            Kind::InsertText
            | Kind::InsertParagraph
            | Kind::InsertLineBreak
            | Kind::DeleteOn
            | Kind::Compose => last.is_typed(),
            _ => false,
        }
    }

    /// The `inputType` of a command in a step that began with another: Blink says how far that one went.
    fn told(self, first: Kind) -> &'static str {
        let of = match (self, first.deletes().map(|of| of.0)) {
            (Kind::DeleteBack, Some(By::Word)) => Kind::DeleteWordBack,
            (Kind::DeleteBack, Some(By::LineEnd)) => Kind::DeleteLineBack,
            (Kind::DeleteOn, Some(By::Word)) => Kind::DeleteWordOn,
            _ => self,
        };
        of.input_type()
    }

    /// Input Events Level 2 §4.1.2 its `inputType`.
    fn input_type(self) -> &'static str {
        KINDS[self as usize].1
    }

    /// How far a deletion goes, and whether it goes on.
    fn deletes(self) -> Option<(By, bool)> {
        Some(match self {
            Kind::DeleteBack => (By::Character, false),
            Kind::DeleteOn => (By::Character, true),
            Kind::DeleteWordBack => (By::Word, false),
            Kind::DeleteWordOn => (By::Word, true),
            Kind::DeleteLineBack => (By::LineEnd, false),
            _ => return None,
        })
    }
}

/// The parts of a change in the list of them.
const WIDE: u32 = 6;
const IN: i32 = 0;
const OUT: i32 = 1;
const TEXT: i32 = 2;
const SAYS: i32 = 3;
const FIELD: i32 = 4;

/// The host whose content the selection begins in.
pub fn host(interpreter: &Interpreter<'_>, mem: &Mem) -> Option<Ref<Node>> {
    let state = frame_selection::found(interpreter, mem)?;
    let places = frame_selection::places(interpreter, mem, state)?;
    let states = States {
        store: interpreter.store,
        mem,
    };
    let is_back = frame_selection::order(mem, places[0], places[1]).is_gt();
    host_of(states, places[usize::from(is_back)])
}

/// The host that a place is in, or the root of a document that is edited: Blink's RootEditableElement, which a body is for all in it even where
/// what is around it is edited too.
pub fn host_of(states: States<'_>, place: Place) -> Option<Ref<Node>> {
    let Place::Tree((r, _)) = place else {
        return None;
    };
    let mut path = std::iter::successors(Some(r), |r| states.parent(*r));
    let element = path.find(|r| states.mem.get(*r).is_a(renderer_dom::Kind::Element))?;
    if !states.is_edited(element) {
        return None;
    }
    let ends = |r: &Ref<Node>| states.is_host_of_edits(*r) || states.is_one(*r, &["body"]);
    let mut last = element;
    for r in std::iter::successors(Some(element), |r| states.parent(*r)) {
        last = r;
        if ends(&r) {
            break;
        }
    }
    Some(last)
}

/// Whether only a text is edited in a host, and none of its elements.
pub(super) fn is_plain(states: States<'_>, host: Ref<Node>) -> bool {
    states.keyword(host, "contenteditable") == "plaintext-only"
}

/// What the key does in what is edited, with the text that it writes.
pub fn of_key(key: &str, text: &str, keys: Keys) -> Option<(Kind, String)> {
    let none = String::new();
    let is_far = keys.control && !keys.alt && !keys.meta;
    if keys.meta || keys.alt && !keys.control {
        return None;
    }
    let kind = match key {
        "Backspace" if is_far && keys.shift => Kind::DeleteLineBack,
        "Backspace" if is_far => Kind::DeleteWordBack,
        "Backspace" => Kind::DeleteBack,
        "Delete" if is_far && keys.shift => return None,
        "Delete" if is_far => Kind::DeleteWordOn,
        "Delete" if !keys.shift => Kind::DeleteOn,
        "b" | "B" if is_far && !keys.shift => Kind::Bold,
        "i" | "I" if is_far && !keys.shift => Kind::Italic,
        "u" | "U" if is_far && !keys.shift => Kind::Underline,
        "Enter" if keys.shift => Kind::InsertLineBreak,
        "Enter" => Kind::InsertParagraph,
        _ if text.is_empty() || keys.control || text.chars().any(|c| c < ' ') => return None,
        _ => return Some((Kind::InsertText, text.to_owned())),
    };
    Some((kind, none))
}

fn point_of(place: Place) -> Point {
    match place {
        Place::Tree(at) => at,
        Place::Field(..) => unreachable!("a host is no field"),
    }
}

/// The ends of the selection in the order of the tree.
fn chosen(s: &Step<'_, '_>) -> Option<[Point; 2]> {
    let state = frame_selection::found(s.interpreter, s.mem)?;
    let [mut anchor, mut focus] = frame_selection::places(s.interpreter, s.mem, state)?;
    if frame_selection::order(s.mem, anchor, focus).is_gt() {
        (anchor, focus) = (focus, anchor);
    }
    matches!(anchor, Place::Tree(..)).then(|| [point_of(anchor), point_of(focus)])
}

/// Where a deletion of more than a character ends.
fn far(s: &mut Step<'_, '_>, kind: Kind, [start, end]: [Point; 2]) -> Early<Option<Point>> {
    let Some((by, is_on)) = kind.deletes().filter(|of| of.0 != By::Character) else {
        return Ok(None);
    };
    if start != end {
        return Ok(None);
    }
    let way = if is_on { Way::Forward } else { Way::Back };
    let found = steps::next(s, Place::Tree(start), by, way, None)?;
    Ok(found.map(|(to, _)| point_of(to)).filter(|to| *to != start))
}

/// What a command comes to: the nodes that it makes, its changes, and where the selection is then.
struct Plan {
    made: Vec<New>,
    changes: Vec<Change>,
    at: [(Id, u32); 2],
    /// Where it was before.
    from: [(Id, u32); 2],
    /// What was selected as the deletion of a key began.
    takes: [(Id, u32); 2],
    did: bool,
    /// How the next text there looks.
    typing: (Styles, Kinds),
}

/// What the three questions about a command give: see `Command::asked`.
pub fn asks(s: &mut Step<'_, '_>, kind: Kind) -> Early<(bool, bool, String)> {
    let Some((host, chosen)) = host(s.interpreter, s.mem).zip(chosen(s)) else {
        // Those that are on or off are off.
        let is_off = Kind::Bold as u8 <= kind as u8 && kind as u8 <= Kind::Superscript as u8;
        return Ok((false, false, if is_off { "false" } else { "" }.to_owned()));
    };
    let found = with(s, host, chosen, |command| command.asked(kind))?;
    Ok(found.unwrap_or_default())
}

/// Has a command of the host as it stands, with what is selected.
fn with<R>(
    s: &mut Step<'_, '_>,
    host: Ref<Node>,
    chosen: [Point; 2],
    does: impl FnOnce(Command<'_>) -> R,
) -> Early<Option<R>> {
    let store: &Store = s.interpreter.store;
    let document = window::document(s.interpreter, s.mem);
    let separator = separator(s.interpreter, s.mem);
    let (typing, kinds) = typing(s.interpreter, s.mem, chosen);
    let by_css = has_css(s.interpreter, s.mem);
    view::asked(s, document, |view| {
        let style = |r| view.style(r);
        let height = |r| view.rect(r)[3];
        let states = States {
            store,
            mem: view.mem(),
        };
        let mut draft = Draft::new(states, &style, &height, host);
        draft.is_plain_text = is_plain(states, host);
        let given = chosen.map(|at| draft.spot(at));
        let mut at = given.map(|at| draft.out_of_unseen(at));
        let is_unseen = at[0] != given[0];
        // A selection goes no further than the host that it begins in.
        if !draft.is_there(draft.holder(at[1])) {
            at[1] = draft.end_of(draft.host);
        }
        // What shows as a caret is one, between whatever nodes its ends are.
        if draft.is_same(at[0], at[1])
            && let Some(caret) = draft.canonical(at[0])
        {
            at = [caret; 2];
        } else {
            // One between nodes is at what is seen first or last in the selection.
            if let (Spot::Gap(..), Some(start), false) = (at[0], draft.canonical(at[0]), is_unseen)
            {
                at[0] = draft.downstream(start);
            }
            if let (Spot::Gap(..), Some(end)) = (at[1], draft.canonical(at[1])) {
                at[1] = draft.upstream(end);
            }
        }
        does(Command {
            draft,
            at,
            separator,
            typing,
            kinds,
            by_css,
            removes: &[],
            keeps_texts: false,
            is_exact: false,
            link: None,
        })
    })
}

/// What a command is given: a text, or the nodes of a fragment.
#[derive(Default)]
struct Given {
    text: Vec<u16>,
    nodes: Vec<Ref<Node>>,
    /// A paste is of the nodes, and not of the text.
    is_markup: bool,
}

/// Works a command out in the host.
fn plan(
    s: &mut Step<'_, '_>,
    kind: Kind,
    host: Ref<Node>,
    chosen: [Point; 2],
    given: &Given,
) -> Early<Option<Plan>> {
    let to = far(s, kind, chosen)?;
    let mut work = 0;
    let found = with(s, host, chosen, |mut command| {
        let to = to.map(|to| command.draft.spot(to));
        let takes = command.takes(kind.deletes().map(|of| of.1), to);
        let takes = takes.map(|at| command.draft.point(at));
        let from = command.at.map(|at| command.draft.point(at));
        let did = command.does(kind, given, to);
        command.rests();
        let Command {
            draft,
            at,
            typing,
            kinds,
            ..
        } = command;
        work = draft.work.get();
        Plan {
            at: at.map(|at: Spot| draft.point(at)),
            made: draft.made,
            changes: draft.changes,
            takes,
            from,
            did,
            typing: (typing, kinds),
        }
    });
    s.work.charge(work);
    found
}

impl Command<'_> {
    /// Has the caret be where one stands.
    fn rests(&mut self) {
        if self.is_caret()
            && !self.is_exact
            && let Some(at) = self.draft.canonical(self.at[0])
        {
            self.at = [at, at];
        }
    }

    /// Does one, and says whether there was anything to do it at.
    fn does(&mut self, kind: Kind, given: &Given, to: Option<Spot>) -> bool {
        let Given {
            text: given,
            nodes,
            is_markup,
        } = given;
        if self.draft.canonical(self.at[0]).is_none() {
            return false;
        }
        match kind {
            Kind::InsertText | Kind::Compose => self.insert_text(given),
            Kind::InsertParagraph => self.insert_paragraph(),
            Kind::InsertLineBreak => self.insert_line_break(),
            Kind::Bold => self.toggles(Prop::Weight, ["bold", "normal"]),
            Kind::Italic => self.toggles(Prop::Slant, ["italic", "normal"]),
            Kind::Subscript => self.toggles(Prop::Script, ["sub", "baseline"]),
            Kind::Superscript => self.toggles(Prop::Script, ["super", "baseline"]),
            Kind::Underline => self.toggles_line("underline"),
            Kind::StrikeThrough => self.toggles_line("line-through"),
            Kind::ForeColor => return self.sets(Prop::Color, given),
            Kind::BackColor => return self.sets(Prop::Ground, given),
            Kind::FontName => return self.sets(Prop::Family, given),
            Kind::FontSize => return self.sets(Prop::Size, given),
            Kind::RemoveFormat => self.remove_format(),
            Kind::CreateLink => return self.create_link(given),
            Kind::Unlink => return self.unlink(),
            Kind::Cut | Kind::DragOut => self.delete_selection(),
            Kind::Paste | Kind::Drop => {
                let fragment = match is_markup {
                    true => self.fragment_from(nodes),
                    false => self.fragment_of(given),
                };
                // Markup has its own look, and a text that of its place.
                let how = How {
                    matches: !is_markup,
                    is_paste: true,
                };
                self.replaces(fragment, how);
            }
            Kind::InsertHtml | Kind::InsertRule | Kind::InsertImage => {
                let fragment = match kind {
                    Kind::InsertHtml => self.fragment_from(nodes),
                    _ => self.fragment_with(kind == Kind::InsertRule, given),
                };
                let how = How {
                    matches: false,
                    is_paste: false,
                };
                self.replaces(fragment, how);
            }
            Kind::Undo | Kind::Redo => unreachable!("they are of `turns_back`"),
            _ => {
                match kind.deletes().expect("the others are above").1 {
                    true => self.delete_on(to),
                    false => self.delete_back(to),
                };
            }
        }
        true
    }
}

/// `defaultParagraphSeparator` of the page.
pub fn separator(interpreter: &Interpreter<'_>, mem: &Mem) -> Separator {
    let page = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, "paragraphs");
    match property::kept(interpreter.store, mem, page, key) {
        Some(Value::TRUE) => Separator::Paragraph,
        _ => Separator::Div,
    }
}

pub fn set_separator(interpreter: &mut Interpreter<'_>, mem: &mut Mem, to: Separator) {
    let page = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, "paragraphs");
    let is_paragraph = Value::boolean(to == Separator::Paragraph);
    platform::keep(interpreter, mem, page, key, is_paragraph);
}

const TYPING: &str = "typing";
const CSS: &str = "style with css";

/// How what is typed at the caret looks, unless that went elsewhere since.
fn typing(interpreter: &Interpreter<'_>, mem: &Mem, [start, end]: [Point; 2]) -> (Styles, Kinds) {
    let store = interpreter.store;
    let page = window::document(interpreter, mem);
    let kept = property::kept(store, mem, page, platform::own_name(store, TYPING));
    let Some(kept) = kept.filter(|kept| *kept != Value::NULL) else {
        return Default::default();
    };
    let cells = *mem.get(Row::at(kept)).cells;
    let at = |i: u32| cells.get(mem, i).expect("inside the list");
    let is_here = at(0) == Value::object(start.0) && at(1) == Value::int(start.1 as i32);
    if start != end || !is_here {
        return Default::default();
    }
    let (mut styles, mut kinds) = (Styles::new(), Kinds::new());
    for i in (2..cells.len()).step_by(2) {
        let of = at(i).as_int().expect("a number") as usize;
        match text::is_text(at(i + 1)) {
            true => {
                let value = text::whole(store, mem, at(i + 1)).to_string();
                styles.push((PROPS[of].0, value));
            }
            false => kinds.push(of),
        }
    }
    (styles, kinds)
}

fn set_typing(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    at: Point,
    typing: &(Styles, Kinds),
) {
    let (styles, kinds) = typing;
    let page = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, TYPING);
    if styles.is_empty() {
        if property::kept(interpreter.store, mem, page, key).is_some() {
            platform::keep(interpreter, mem, page, key, Value::NULL);
        }
        return;
    }
    let mut cells = vec![Value::object(at.0), Value::int(at.1 as i32)];
    for (prop, value) in styles {
        cells.extend([Value::int(*prop as i32), text::of_str(mem, value)]);
    }
    for kind in kinds {
        cells.extend([Value::int(*kind as i32), Value::NULL]);
    }
    let cells = List::default().extend(mem, cells);
    let row = Row::value(Row::of(mem, cells));
    platform::keep(interpreter, mem, page, key, row);
}

/// `styleWithCSS`.
pub fn has_css(interpreter: &Interpreter<'_>, mem: &Mem) -> bool {
    let page = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, CSS);
    property::kept(interpreter.store, mem, page, key) == Some(Value::TRUE)
}

pub fn set_css(interpreter: &mut Interpreter<'_>, mem: &mut Mem, is_on: bool) {
    let page = window::document(interpreter, mem);
    let key = platform::own_name(interpreter.store, CSS);
    platform::keep(interpreter, mem, page, key, Value::boolean(is_on));
}

/// Makes the nodes of a plan, and has the changes in a list of values.
fn written(s: &mut Step<'_, '_>, plan: &Plan) -> (Vec<Ref<Node>>, Ref<Row>) {
    let store: &Store = s.interpreter.store;
    let document = window::document(s.interpreter, s.mem);
    let mut made: Vec<Ref<Node>> = Vec::with_capacity(plan.made.len());
    for new in &plan.made {
        let r = match new {
            New::Text => node::text(s.mem, document, Value::name(Name::EMPTY.0)),
            New::Element {
                like: Some(like), ..
            } => {
                let like = real(&made, *like);
                nodes::cloned(s, like, document)
            }
            New::Element { name, .. } => {
                let name = QName::html(store.name(name));
                node::element(store, s.mem, document, name, Ref::NONE, 0)
            }
        };
        made.push(r);
    }
    let mut cells = List::default();
    let before = |id: &Option<Id>| id.map_or(Value::NULL, |id| Value::object(real(&made, id)));
    for change in &plan.changes {
        let row = match change {
            Change::In {
                node,
                parent,
                before: next,
            }
            | Change::Out {
                node,
                parent,
                before: next,
            } => {
                let kind = match change {
                    Change::In { .. } => IN,
                    _ => OUT,
                };
                [
                    Value::int(kind),
                    Value::object(real(&made, *node)),
                    Value::object(real(&made, *parent)),
                    before(next),
                    Value::HOLE,
                    Value::HOLE,
                ]
            }
            Change::Text { node, at, old, new } => [
                Value::int(TEXT),
                Value::object(real(&made, *node)),
                Value::int(*at as i32),
                text::of_units(s.mem, old),
                text::of_units(s.mem, new),
                Value::HOLE,
            ],
            Change::Says {
                node,
                name,
                old,
                new,
            } => {
                let mut said = |said: &Option<String>| match said {
                    Some(said) => text::of_str(s.mem, said),
                    None => Value::NULL,
                };
                let (old, new) = (said(old), said(new));
                [
                    Value::int(SAYS),
                    Value::object(real(&made, *node)),
                    Value::name(store.name(name).0),
                    old,
                    new,
                    Value::HOLE,
                ]
            }
        };
        cells = cells.extend(s.mem, row);
    }
    (made, Row::of(s.mem, cells))
}

fn real(made: &[Ref<Node>], id: Id) -> Ref<Node> {
    match id {
        Id::Own(r) => r,
        Id::New(at) => made[at as usize],
    }
}

/// Has the tree have the changes in `A`, a list of `WIDE` values each, or takes them back, the last first, where `B` is true. A change that a
/// script made impossible meanwhile is none, as in Blink.
pub fn applies(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN;
    const GOT: usize = OWN + 1;
    let is_back = s.at(B) == Value::TRUE;
    let cells = *s.mem.get(s.row(A)).cells;
    let count = cells.len() / WIDE;
    if s.stage() == 0 {
        return s.give(AT, Value::int(0), 1);
    }
    let at = s.at(AT).as_int().expect("a number") as u32;
    if at == count {
        return Next::Return(Value::UNDEFINED);
    }
    s.set(AT, Value::int(at as i32 + 1));
    let row = if is_back { count - 1 - at } else { at };
    let row: [Value; WIDE as usize] = std::array::from_fn(|i| {
        let at = row * WIDE + i as u32;
        cells.get(s.mem, at).expect("a change has each")
    });
    let store: &Store = s.interpreter.store;
    let r = node::of_value(row[1]);
    let kind = match (row[0].as_int().expect("a kind"), is_back) {
        (IN, true) => OUT,
        (OUT, true) => IN,
        (kind, _) => kind,
    };
    match kind {
        IN => {
            let (parent, before) = (node::of_value(row[2]), row[3]);
            let next = before.as_object().unwrap_or(Ref::NONE);
            let is_possible = s.mem.get(r).parent().is_none()
                && (next.is_none() || s.mem.get(next).parent() == parent)
                && !std::iter::successors(Some(parent), |r| s.mem.get(*r).parent().some())
                    .any(|of| of == r);
            if !is_possible {
                return Next::More;
            }
            let given = [
                Value::object(r),
                Value::object(parent),
                node::value(next),
                Value::UNDEFINED,
                Value::int(Mode::InsertUnchecked as i32),
            ];
            s.run(web(store).insert, given, GOT, 1)
        }
        OUT => {
            let parent = node::of_value(row[2]);
            if s.mem.get(r).parent() == parent {
                tree::remove(store, s.mem, r);
                crate::image::moved(s.interpreter, s.mem, parent, r);
            }
            Next::More
        }
        FIELD => {
            let at = row[2].as_int().expect("a place") as usize;
            let [old, new] = [row[3], row[4]].map(|text| text::units(store, s.mem, text));
            let (old, new) = if is_back { (new, old) } else { (old, new) };
            let states = States { store, mem: s.mem };
            let mut units = states.written_in(r);
            let end = units.len().min(at + old.len());
            units.splice(at.min(end)..end, new);
            let value = text::of_units(s.mem, &units);
            composition::put(s.interpreter, s.mem, None, [0; 2]);
            control::set_value(s.mem, r, value);
            Next::More
        }
        TEXT => {
            let at = row[2].as_int().expect("a place") as u32;
            let (old, new) = if is_back {
                (row[4], row[3])
            } else {
                (row[3], row[4])
            };
            let mut units = text::units(store, s.mem, s.mem.get(r).data());
            let (old, new) = (
                text::units(store, s.mem, old),
                text::units(store, s.mem, new),
            );
            let (from, to) = (at as usize, at as usize + old.len());
            if to <= units.len() {
                units.splice(from..to, new.iter().copied());
                let data = text::of_units(s.mem, &units);
                character_data::put(store, s.mem, r, data);
                ranges::replaced(s.mem, r, at, old.len() as u32, new.len() as u32);
            }
            s.work.charge(units.len() as u64 / 16);
            Next::More
        }
        _ => {
            let value = if is_back { row[3] } else { row[4] };
            let name = QName::plain(Name(row[2].as_name().expect("the name of an attribute")));
            let value = (value != Value::NULL).then_some(value);
            match value.filter(|_| name == QName::plain(store.name("style"))) {
                Some(style) => element::declares(s.interpreter, s.mem, r, style),
                None => element::change_of(s.interpreter, s.mem, r, name, value),
            }
            Next::More
        }
    }
}

/// The `data` and the `dataTransfer` of its events: Input Events Level 2 §4.1.3 and §4.1.4.
fn carried(
    s: &mut Step<'_, '_>,
    data: Value,
    pasted: Option<[Value; 5]>,
    is_plain: bool,
) -> [Value; 2] {
    let (Some(pasted), false) = (pasted, is_plain) else {
        return [data, Value::NULL];
    };
    let [text, html, _, picture, custom] = pasted;
    let forms = data_transfer::Forms {
        text,
        html,
        picture,
        custom,
    };
    let mode = data_transfer::Mode::Reads;
    let made = data_transfer::with(s.interpreter, s.mem, mode, forms);
    [Value::NULL, Value::object(made)]
}

/// An InputEvent of a command.
fn event(
    s: &mut Step<'_, '_>,
    name: &str,
    kind: &str,
    [data, transfer]: [Value; 2],
    flags: u16,
    of: Option<[Point; 2]>,
) -> Value {
    let store: &Store = s.interpreter.store;
    let is_composing = kind == Kind::Compose.input_type();
    let mut given = vec![
        ("inputType", Value::name(store.name(kind).0)),
        ("data", data),
        ("dataTransfer", transfer),
        ("isComposing", Value::boolean(is_composing)),
    ];
    if let Some([start, end]) = of {
        let state = Row::value(ranges::fixed(s.mem, start, end));
        let range = platform::make(s.interpreter, s.mem, Home::StaticRange, state);
        let all = List::default().push(s.mem, Value::object(range));
        given.push(("targetRanges", Row::value(Row::of(s.mem, all))));
    }
    let flags = flags | event::flag::BUBBLES | event::flag::COMPOSED;
    let home = Home::InputEvent;
    Value::object(event::create(
        s.interpreter,
        s.mem,
        home,
        name,
        flags,
        &given,
    ))
}

/// Does the command whose number is in `A`, with the text in `B` if it has one. `C`: a script asks for it, whom no `beforeinput` tells; or of a
/// text under way what `composition::units` reads, or a hole where it is written with that. Whether there was a place for it.
pub fn does(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const HOST: usize = OWN + 1;
    const NODES: usize = OWN + 2;
    const PART: usize = OWN + 3;
    const BEGINS: i32 = 1;
    const PLANS: i32 = 2;
    const CHOOSES: i32 = 3;
    const TELLS: i32 = 4;
    const DONE: i32 = 5;
    const STARTS: i32 = 6;
    const HEARS: i32 = 7;
    const LINE_FEED: u16 = 0x0A;
    let store: &Store = s.interpreter.store;
    let kind = Kind::of(s.at(A).as_int().expect("a command"));
    let by_script = s.at(C) == Value::TRUE;
    let is_composed = kind == Kind::Compose;
    // The units of what is under way behind this.
    let under_way = Some(s.at(C)).filter(|units| is_composed && *units != Value::HOLE);
    let under_way = under_way.map(|units| composition::units(s.mem, units));
    let is_last = under_way.is_none();
    let data = match s.at(B) {
        Value::HOLE => Value::NULL,
        data => data,
    };
    let mut nodes = Vec::new();
    // What a paste brings: the text, the markup as it came, what goes in of that, the bytes of a picture and the types of a site's
    // own, or null for what there is none of.
    let pasted = matches!(kind, Kind::Paste | Kind::Drop).then(|| {
        let cells = *s.mem.get(Row::at(data)).cells;
        [0, 1, 2, 3, 4].map(|at| cells.get(s.mem, at).expect("each form"))
    });
    let data = pasted.map_or(data, |forms| forms[0]);
    let mut given = match (data, kind) {
        (Value::NULL, _) => Vec::new(),
        (data, Kind::InsertHtml) => {
            nodes = node::children(s.mem, node::of_value(data)).collect();
            Vec::new()
        }
        (data, _) => text::units(store, s.mem, data),
    };
    let (mut kind, mut data) = (kind, data);
    let input_type = kind.input_type();
    // TypingCommand::InsertTextInternal: each line of a text is a paragraph, and each is told of.
    let part = match s.stage() {
        0 | BEGINS | HEARS | STARTS => 0,
        _ => s.at(PART).as_int().expect("a number") as usize,
    };
    let count = match kind {
        Kind::InsertText => given.iter().filter(|unit| **unit == LINE_FEED).count() * 2 + 1,
        _ => 1,
    };
    if count > 1 && s.stage() != 0 {
        if part % 2 == 1 {
            (kind, data, given) = (Kind::InsertParagraph, Value::NULL, Vec::new());
        } else {
            let line = given.split(|unit| *unit == LINE_FEED).nth(part / 2);
            given = line.expect("it was counted").to_vec();
            data = text::of_units(s.mem, &given);
        }
    }
    let dispatch = web(store).dispatch;
    match s.stage() {
        0 if by_script => s.to(STARTS),
        BEGINS if s.at(GOT) == Value::FALSE => Next::Return(Value::FALSE),
        // What is written has an event of its own, and that for a text of nothing comes once what was there is gone.
        BEGINS if is_last && !(is_composed && given.is_empty()) => {
            let host = host(s.interpreter, s.mem);
            let is_plain = host.is_some_and(|r| is_plain(States { store, mem: s.mem }, r));
            let said = match kind {
                Kind::InsertText | Kind::Compose => data,
                Kind::InsertParagraph | Kind::InsertLineBreak => text::of_str(s.mem, "\n"),
                Kind::Paste if is_plain && data != Value::NULL => data,
                // What a site has a type of its own for is nothing for a host.
                Kind::Paste
                    if !is_plain && pasted.is_some_and(|of| [of[0], of[2]] == [Value::NULL; 2]) =>
                {
                    return Next::Return(Value::TRUE);
                }
                Kind::Paste => Value::name(Name::EMPTY.0),
                _ => return s.to(STARTS),
            };
            let event = typing::text_event(s, said);
            let at = keys::target(s);
            let given = [event, Value::object(at), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, HEARS)
        }
        BEGINS => s.to(STARTS),
        HEARS if s.at(GOT) == Value::FALSE => {
            // MoveCaret of what is composed, as if it had been written.
            let end = chosen(s).filter(|_| is_composed).map(|of| of[1]);
            if let Some(end) = end {
                let state = frame_selection::of_page(s.interpreter, s.mem);
                frame_selection::put(s.interpreter, s.mem, state, [Place::Tree(end); 2]);
            }
            Next::Return(Value::FALSE)
        }
        HEARS | STARTS => {
            s.set(PART, Value::int(0));
            s.set(NODES, Value::HOLE);
            match pasted.map_or(Value::NULL, |forms| forms[2]) {
                Value::NULL => s.to(PLANS),
                markup => {
                    let page = window::document(s.interpreter, s.mem);
                    let context = markup::body_of(s, page);
                    let given = [
                        context,
                        Value::object(page),
                        markup,
                        Value::NULL,
                        Value::FALSE,
                    ];
                    s.run(web(store).parse, given, NODES, PLANS)
                }
            }
        }
        PLANS if count > 1 && part % 2 == 0 && given.is_empty() => s.to(DONE),
        0 | PLANS => {
            let Some((host, chosen)) = host(s.interpreter, s.mem).zip(chosen(s)) else {
                return Next::Return(Value::FALSE);
            };
            let is_plain = is_plain(States { store, mem: s.mem }, host);
            if is_plain && kind.gives_look() {
                return Next::Return(Value::FALSE);
            }
            if is_plain && kind == Kind::InsertParagraph && !by_script {
                kind = Kind::InsertLineBreak;
            }
            let fragment = node::of_value(s.at(NODES)).some();
            let fragment = fragment.filter(|_| pasted.is_some() && s.stage() == PLANS);
            if let Some(fragment) = fragment {
                nodes = node::children(s.mem, fragment).collect();
            }
            let given = Given {
                text: given,
                nodes,
                is_markup: fragment.is_some(),
            };
            let Some(plan) = need!(plan(s, kind, host, chosen, &given)) else {
                return Next::Return(Value::FALSE);
            };
            if s.stage() == 0 {
                let takes = match kind.deletes() {
                    Some(_) => plan.takes.map(|(id, at)| Place::Tree((real(&[], id), at))),
                    None => chosen.map(Place::Tree),
                };
                // Ends between which nothing is seen are those of a caret.
                let takes = match plan.from {
                    [start, end] if start == end && kind.deletes().is_none() => {
                        [Place::Tree((real(&[], start.0), start.1)); 2]
                    }
                    _ => takes,
                };
                let is_caret = takes[0] == takes[1];
                let mut takes = need!(frame_selection::adjusted(s, takes)).map(point_of);
                if is_caret {
                    takes[0] = takes[1];
                }
                let cancelable = match is_composed {
                    true => 0,
                    false => event::flag::CANCELABLE,
                };
                let carried = carried(s, data, pasted, is_plain);
                let event = event(
                    s,
                    "beforeinput",
                    kind.input_type(),
                    carried,
                    cancelable,
                    // What has texts alone tells of no nodes.
                    (!is_plain).then_some(takes),
                );
                // A control in the host that has the keys hears of it.
                let page = window::document(s.interpreter, s.mem);
                let is_in = |r: &Ref<Node>| {
                    let states = States { store, mem: s.mem };
                    host_of(states, Place::Tree((*r, 0))) == Some(host)
                };
                let at = renderer_dom::focus::focused(s.mem, page).filter(is_in);
                let at = Value::object(at.unwrap_or(host));
                return s.run(dispatch, [event, at, Value::int(OUTSIDE)], GOT, BEGINS);
            }
            // A look that is given to a text is told of though the text had it, and a paste that brought a picture to a host of texts.
            let is_told = matches!(kind, Kind::InsertHtml | Kind::Paste | Kind::Drop)
                || kind.gives_look() && chosen[0] != chosen[1];
            let is_quiet = plan.changes.is_empty() && !is_told && !is_composed;
            if !plan.did || is_quiet {
                if plan.did {
                    set_typing(s.interpreter, s.mem, chosen[0], &plan.typing);
                }
                return Next::Return(Value::boolean(plan.did));
            }
            let (made, changes) = written(s, &plan);
            let [start, end] = plan.at.map(|(id, at)| (real(&made, id), at));
            let state = frame_selection::of_page(s.interpreter, s.mem);
            let before = frame_selection::places(s.interpreter, s.mem, state);
            let before = before.expect("it is in the host");
            // The ends of a caret are one.
            let before = match plan.from.map(|(id, at)| (real(&made, id), at)) {
                [start, end] if start == end => [Place::Tree(start); 2],
                _ => before,
            };
            // It goes on the way that it went.
            let is_back = frame_selection::is_back(s.interpreter, s.mem, state);
            let (start, end) = if is_back { (end, start) } else { (start, end) };
            let behind = [Place::Tree(start), Place::Tree(end)];
            set_typing(s.interpreter, s.mem, start, &plan.typing);
            let open = undo::open(s.interpreter, s.mem, (host, kind), before);
            let kinds = open.map(|open| undo::kinds(s.mem, open));
            let first = kinds
                .filter(|kinds| kind.goes_on(*kinds))
                .map(|kinds| kinds[0]);
            let told = kind.told(first.unwrap_or(kind)).to_owned();
            undo::note(
                s.interpreter,
                s.mem,
                (host, kind),
                changes,
                [before, behind],
            );
            let ends = [
                Value::object(start.0),
                Value::int(start.1 as i32),
                Value::object(end.0),
                Value::int(end.1 as i32),
                Value::name(store.name(&told).0),
            ];
            let ends = List::default().extend(s.mem, ends);
            let ends = Row::value(Row::of(s.mem, ends));
            s.set(NODES, ends);
            s.set(HOST, Value::object(host));
            let given = [Row::value(changes), Value::FALSE];
            s.run(web(store).edits, given, GOT, CHOOSES)
        }
        CHOOSES => {
            let cells = *s.mem.get(s.row(NODES)).cells;
            let at = |i: u32| cells.get(s.mem, i).expect("the ends of a selection");
            let point = |i: u32| {
                let (r, offset) = (node::of_value(at(i)), at(i + 1).as_int().expect("a place"));
                (r, offset as u32)
            };
            let ends = [point(0), point(2)];
            if ends.iter().all(|(r, at)| {
                node::is_connected(s.mem, *r) && *at <= ranges::length(store, s.mem, *r)
            }) {
                let state = frame_selection::of_page(s.interpreter, s.mem);
                let mut places = ends.map(Place::Tree);
                if let Some([chosen, now]) = under_way {
                    // The text is in one node, before the caret.
                    let (r, end) = ends[1];
                    let start = end.saturating_sub(given.len() as u32);
                    let ends = [(r, start), (r, end)].map(Place::Tree);
                    composition::put(s.interpreter, s.mem, Some(ends), now);
                    places = chosen.map(|of| Place::Tree((r, (start + of).min(end))));
                }
                frame_selection::put(s.interpreter, s.mem, state, places);
                // The changes moved it already, and a script hears of that.
                frame_selection::schedule(s.interpreter, s.mem, state);
            }
            if is_composed && is_last && given.is_empty() {
                let event = typing::text_event(s, data);
                let at = keys::target(s);
                let given = [event, Value::object(at), Value::int(OUTSIDE)];
                return s.run(dispatch, given, GOT, TELLS);
            }
            match focus::follows(s.interpreter, s.mem) {
                Some(given) => s.run(web(store).refocus, given, GOT, TELLS),
                None => s.to(TELLS),
            }
        }
        TELLS => {
            let cells = *s.mem.get(s.row(NODES)).cells;
            let told = cells.get(s.mem, 4).expect("what a script hears");
            let host = s.object(HOST);
            if !node::is_connected(s.mem, host) {
                return Next::Return(Value::TRUE);
            }
            let told = match count {
                1 => store
                    .text(Name(told.as_name().expect("a name")))
                    .to_string(),
                _ => input_type.to_owned(),
            };
            let is_plain = is_plain(States { store, mem: s.mem }, host);
            let carried = match kind {
                Kind::Compose if given.is_empty() => [Value::NULL; 2],
                Kind::InsertText | Kind::Compose | Kind::Paste | Kind::Drop | Kind::CreateLink => {
                    carried(s, data, pasted, is_plain)
                }
                _ => [Value::NULL; 2],
            };
            let event = event(s, "input", &told, carried, 0, None);
            let given = [event, Value::object(host), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, DONE)
        }
        _ if part + 1 < count => s.give(PART, Value::int(part as i32 + 1), PLANS),
        _ => Next::Return(Value::TRUE),
    }
}

/// Notes what is written in a field, for `undo`.
pub fn note_field(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    (field, input_type): (Ref<Node>, &str),
    (at, old, new): (usize, &[u16], &[u16]),
    [before, behind]: [[u32; 2]; 2],
) {
    let row = [
        Value::int(FIELD),
        Value::object(field),
        Value::int(at as i32),
        text::of_units(mem, old),
        text::of_units(mem, new),
        Value::HOLE,
    ];
    let changes = List::default().extend(mem, row);
    let changes = Row::of(mem, changes);
    let places = |ends: [u32; 2]| ends.map(|at| Place::Field(field, at));
    let ends = [places(before), places(behind)];
    undo::note(
        interpreter,
        mem,
        (field, Kind::named(input_type)),
        changes,
        ends,
    );
}

/// Undoes the last step, or where `A` is true does the last one again that was undone. `B`: a script asks for it. Whether there was one.
pub fn turns_back(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const ENTRY: usize = OWN + 1;
    const TOLD: i32 = 1;
    const CHOOSES: i32 = 2;
    const DONE: i32 = 3;
    let (is_again, by_script) = (s.at(A) == Value::TRUE, s.at(B) == Value::TRUE);
    let store: &Store = s.interpreter.store;
    let dispatch = web(store).dispatch;
    let kind = if is_again { Kind::Redo } else { Kind::Undo };
    match s.stage() {
        _ if s.stage() < CHOOSES && !undo::has(s.interpreter, s.mem, is_again) => {
            Next::Return(Value::FALSE)
        }
        0 if by_script => s.to(TOLD),
        0 => {
            let page = window::document(s.interpreter, s.mem);
            let host = host(s.interpreter, s.mem);
            let at = host.or_else(|| renderer_dom::focus::focused(s.mem, page));
            let ends = host.and_then(|_| chosen(s));
            let (name, flags) = (kind.input_type(), event::flag::CANCELABLE);
            let event = event(s, "beforeinput", name, [Value::NULL; 2], flags, ends);
            let given = [
                event,
                Value::object(at.unwrap_or(page)),
                Value::int(OUTSIDE),
            ];
            s.run(dispatch, given, GOT, TOLD)
        }
        TOLD if !by_script && s.at(GOT) == Value::FALSE => Next::Return(Value::FALSE),
        TOLD => {
            let entry = undo::takes(s.interpreter, s.mem, is_again).expect("there is one");
            s.set(ENTRY, Row::value(entry));
            let given = [undo::changes(s.mem, entry), Value::boolean(!is_again)];
            s.run(web(store).edits, given, GOT, CHOOSES)
        }
        CHOOSES => {
            let entry = s.row(ENTRY);
            let host = undo::host(s.mem, entry);
            let ends = undo::ends(s.mem, entry, is_again);
            let is_there = |mem: &Mem, (r, at): (Ref<Node>, u32)| {
                node::is_connected(mem, r) && at <= ranges::length(store, mem, r)
            };
            let states = States { store, mem: s.mem };
            if states.is_one(host, &["input", "textarea"]) {
                let (a, b) = (ends[0].1, ends[1].1);
                let at = (a.min(b), a.max(b));
                frame_selection::choose(s.interpreter, s.mem, host, at, a > b);
            } else if ends.iter().all(|end| is_there(s.mem, *end)) {
                let state = frame_selection::of_page(s.interpreter, s.mem);
                frame_selection::put(s.interpreter, s.mem, state, ends.map(Place::Tree));
                // The changes moved it already, and a script hears of that.
                frame_selection::schedule(s.interpreter, s.mem, state);
            }
            if !node::is_connected(s.mem, host) {
                return Next::Return(Value::TRUE);
            }
            let event = event(s, "input", kind.input_type(), [Value::NULL; 2], 0, None);
            let given = [event, Value::object(host), Value::int(OUTSIDE)];
            s.run(dispatch, given, GOT, DONE)
        }
        _ => Next::Return(Value::TRUE),
    }
}

/// Whether keys ask for the last step to be undone, or to be done again.
pub fn turns_of_key(key: &str, keys: Keys) -> Option<bool> {
    let is_one = (keys.control || keys.meta) && !keys.alt && key.eq_ignore_ascii_case("z");
    is_one.then_some(keys.shift)
}
