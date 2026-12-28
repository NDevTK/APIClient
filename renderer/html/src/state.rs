//! A parser between two steps: the record that holds all of it, and the same as a step works on it.

use crate::Rest;
use crate::entities::{LONGEST, Match};
use crate::gather::Gather;
use crate::names::Names;
use crate::tree::Place;
use renderer_content::store::Name;
use renderer_dom::{Node, QName};
use renderer_heap::{List, Mem, Moment, Ref, Value, record};
use renderer_js::object::ObjectValue;
use renderer_js::store::Store;

renderer_base::numbered! {
    /// HTML §13.2.5 Tokenization, its states. The three less-than sign states and end tag states of RCDATA, RAWTEXT and script
    /// data are one each, with the state they go back to beside them; so are the data and its likes.
    pub enum State {
        Data,
        RcData,
        RawText,
        ScriptData,
        PlainText,
        TagOpen,
        EndTagOpen,
        TagName,
        TextLess,
        TextEndTagOpen,
        TextEndTagName,
        ScriptLess,
        ScriptEscapeStart,
        ScriptEscapeStartDash,
        ScriptEscaped,
        ScriptEscapedDash,
        ScriptEscapedDashDash,
        ScriptEscapedLess,
        ScriptDoubleEscapeStart,
        ScriptDoubleEscaped,
        ScriptDoubleEscapedDash,
        ScriptDoubleEscapedDashDash,
        ScriptDoubleEscapedLess,
        ScriptDoubleEscapeEnd,
        BeforeAttributeName,
        AttributeName,
        AfterAttributeName,
        BeforeAttributeValue,
        ValueDoubleQuoted,
        ValueSingleQuoted,
        ValueUnquoted,
        AfterAttributeValue,
        SelfClosingStartTag,
        BogusComment,
        MarkupDeclarationOpen,
        CommentStart,
        CommentStartDash,
        Comment,
        CommentLess,
        CommentLessBang,
        CommentLessBangDash,
        CommentLessBangDashDash,
        CommentEndDash,
        CommentEnd,
        CommentEndBang,
        Doctype,
        BeforeDoctypeName,
        DoctypeName,
        AfterDoctypeName,
        AfterDoctypePublicKeyword,
        BeforeDoctypePublicIdentifier,
        PublicDoubleQuoted,
        PublicSingleQuoted,
        AfterDoctypePublicIdentifier,
        BetweenDoctypeIdentifiers,
        AfterDoctypeSystemKeyword,
        BeforeDoctypeSystemIdentifier,
        SystemDoubleQuoted,
        SystemSingleQuoted,
        AfterDoctypeSystemIdentifier,
        BogusDoctype,
        CDataSection,
        CDataSectionBracket,
        CDataSectionEnd,
        InstructionOpen,
        InstructionTarget,
        AfterInstructionTarget,
        InstructionData,
        InstructionQuestionable,
        CharacterReference,
        NamedCharacterReference,
        NumericCharacterReference,
        HexadecimalReferenceStart,
        HexadecimalReference,
        DecimalReference,
    }
}

renderer_base::numbered! {
    /// HTML §13.2.4.1 The insertion mode.
    pub enum Mode {
        Initial,
        BeforeHtml,
        BeforeHead,
        InHead,
        InHeadNoscript,
        AfterHead,
        InBody,
        Text,
        InTable,
        InTableText,
        InCaption,
        InColumnGroup,
        InTableBody,
        InRow,
        InCell,
        InTemplate,
        AfterBody,
        InFrameset,
        AfterFrameset,
        AfterAfterBody,
        AfterAfterFrameset,
    }
}

/// What a parser is or has seen, a bit each.
pub mod flag {
    /// The tag token is an end tag; its self-closing flag.
    pub const END: u32 = 1;
    pub const SELF_CLOSING: u32 = 1 << 1;
    /// The current attribute is on the token already, so its value goes nowhere.
    pub const DUPLICATE: u32 = 1 << 2;
    pub const FORCE_QUIRKS: u32 = 1 << 3;
    /// The unit before was a carriage return, which stands for the line feed that may follow.
    pub const AFTER_CR: u32 = 1 << 4;
    /// A line feed that comes next is not part of the element: HTML §13.2.6.4.7, for pre, listing and textarea.
    pub const SKIP_LF: u32 = 1 << 5;
    /// The text gathered has a U+0000.
    pub const NULS: u32 = 1 << 6;
    /// No more input comes.
    pub const CLOSED: u32 = 1 << 7;
    pub const DONE: u32 = 1 << 8;
    pub const FRAMESET_NOT_OK: u32 = 1 << 9;
    pub const FOSTER: u32 = 1 << 10;
    pub const SCRIPTING: u32 = 1 << 11;
    /// The pending table character tokens are not all whitespace.
    pub const TABLE_TEXT: u32 = 1 << 12;
    /// The document is an iframe srcdoc document or its mode is fixed: HTML §13.2.6.4.1.
    pub const KEEP_MODE: u32 = 1 << 13;
    /// HTML §13.2.4.5 "allow declarative shadow roots".
    pub const SHADOW_ROOTS: u32 = 1 << 14;
    /// It reads ahead of another: `Parser::looks_ahead`.
    pub const AHEAD: u32 = 1 << 15;
    /// The text of a script or a style begins behind the tag that was just read.
    pub const TEXT_BEGINS: u32 = 1 << 16;
    /// The tag has an attribute twice.
    pub const TWICE: u32 = 1 << 17;
    /// `Start::is_inert`.
    pub const INERT: u32 = 1 << 18;
}

record! {
    /// A parser that rests: its input and its tokenizer. The fields are those of `Step`, which says what they are.
        pub struct Parser = 24 {
        pub(crate) state: u8,
        pub(crate) back: u8,
        pub(crate) flags: u32,
        mode: u8,
        original: u8,
        reference_length: u8,
        gap: u8,
        paragraphs: u32,
        pub(crate) tag: u32,
        pub(crate) last_tag: u32,
        pub(crate) attribute: u32,
        code: u32,
        runs: [u32; 6],
        base: u32,
        at: u32,
        reference: [u64; 4],
        matched: u64,
        ropes: [Value; 3],
        name: Value,
        public: Value,
        system: Value,
        source: Value,
        laying: Value,
        attributes: List<Value>,
        more_attributes: List<Value>,
        ahead: List<Value>,
        coming: List<Value>,
                marks: List<u32>,
                tree: Ref<Tree>,
    }
}

record! {
    /// The tree builder's half of a parser that rests.
    pub struct Tree = 25 {
        gap: u16,
        next: u32,
        line: u32,
        column: u32,
        document: Ref<Node>,
        head_element: Ref<Node>,
        form: Ref<Node>,
        context: Ref<Node>,
        root: Ref<Node>,
        table_text: Value,
        made: List<Value>,
        ended: List<Value>,
        template_modes: List<u8>,
        open: List<Value>,
                formatting: List<Value>,
                /// HTML §13.2.8 "active speculative HTML parser".
        scout: Ref<Parser>,
        /// The element that stands for the custom one that `Rest::Custom` asks for, and where that goes: a node and what it stands before.
        held: Ref<Node>,
        held_in: Ref<Node>,
        held_before: Ref<Node>,
    }
}

/// How a parser begins.
#[derive(Clone, Copy)]
pub struct Start {
    pub document: Ref<Node>,
    /// HTML §13.2.4.5 "parser scripting disabled", turned round.
    pub scripting: bool,
    /// An iframe's srcdoc document, or one whose mode is fixed.
    pub keeps_mode: bool,
    /// HTML §13.2.4.5 "allow declarative shadow roots".
    pub shadow_roots: bool,
    /// Nothing in it can run a script: see `inert`.
    pub is_inert: bool,
}

impl Parser {
    /// A parser of a whole document, which has no input yet.
    pub fn new(mem: &mut Mem, start: Start) -> Ref<Parser> {
        let (tree, new) = mem.make::<Tree>(0);
        new.document = start.document;
        let (r, new) = mem.make::<Parser>(0);
        new.tree = tree;
        for (is_set, flag) in [
            (start.scripting, flag::SCRIPTING),
            (start.keeps_mode, flag::KEEP_MODE),
            (start.shadow_roots, flag::SHADOW_ROOTS),
            (start.is_inert, flag::INERT),
        ] {
            new.flags |= if is_set { flag } else { 0 };
        }
        r
    }

    /// Gives the parser one that reads the same input ahead of it, into a document that nobody sees: HTML §13.2.8 "start the
    /// speculative HTML parser". What it made is that of [`Parser::take_made`], with the scripts beside the rest.
    pub fn looks_ahead(mem: &mut Mem, r: Ref<Parser>, ahead: Ref<Parser>) {
        mem.edit(ahead).flags |= flag::AHEAD;
        let tree = mem.get(r).tree;
        mem.edit(tree).scout = ahead;
    }

    /// The one that reads ahead is at the end of the input: "stop the speculative HTML parser".
    pub fn looks_no_more(mem: &mut Mem, r: Ref<Parser>) {
        let tree = mem.get(r).tree;
        mem.edit(tree).scout = Ref::NONE;
    }

    /// The element in whose place the custom element goes that `Rest::Custom` asks for: it has the name, the attributes and the
    /// document.
    pub fn held(mem: &Mem, r: Ref<Parser>) -> Ref<Node> {
        mem.get(mem.get(r).tree).held
    }

    /// The one that reads ahead, or none.
    pub fn scout(mem: &Mem, r: Ref<Parser>) -> Ref<Parser> {
        mem.get(mem.get(r).tree).scout
    }

    /// Adds `text` to the end of the input, as it comes from the decoder.
    pub fn feed(mem: &mut Mem, r: Ref<Parser>, text: Value) {
        if let Some(scout) = Parser::scout(mem, r).some() {
            let coming = std::mem::take(&mut mem.edit(scout).coming).push(mem, text);
            mem.edit(scout).coming = coming;
        }
        debug_assert!(
            mem.get(r).flags & flag::CLOSED == 0,
            "input behind the input's end"
        );
        let coming = std::mem::take(&mut mem.edit(r).coming).push(mem, text);
        mem.edit(r).coming = coming;
    }

    /// No more input comes.
    pub fn close(mem: &mut Mem, r: Ref<Parser>) {
        mem.edit(r).flags |= flag::CLOSED;
        if let Some(scout) = Parser::scout(mem, r).some() {
            mem.edit(scout).flags |= flag::CLOSED;
        }
    }

    /// Throws away what it has not read, and reads nothing more. A script that it met keeps its insertion point, where nothing is read.
    pub fn stops(mem: &mut Mem, r: Ref<Parser>) {
        Parser::looks_no_more(mem, r);
        let of = mem.edit(r);
        of.flags |= flag::CLOSED | flag::DONE;
        (of.coming, of.ahead) = (List::default(), List::default());
        (of.source, of.laying) = (Value::HOLE, Value::HOLE);
        let (tree, marks) = (of.tree, *of.marks);
        mem.edit(tree).next = 0;
        (0..marks.len()).for_each(|at| marks.set(mem, at, 0));
    }

    /// Puts `text` at the insertion point (HTML §13.2.3.5), while the script that `Rest::Script` named runs: before what
    /// the parser had not read when it met the script, and behind what the script wrote before.
    pub fn write(mem: &mut Mem, r: Ref<Parser>, text: Value) {
        let marks = *mem.get(r).marks;
        let mark = marks.len().checked_sub(1).and_then(|i| marks.get(mem, i));
        let mark =
            mark.expect("a write asks for an insertion point, which a script's end tag makes");
        let ahead = std::mem::take(&mut mem.edit(r).ahead).push(mem, text);
        // What comes next lies last, so the text goes under what was written before it and is still to be read.
        for i in (mark..ahead.len() - 1).rev() {
            let written = ahead.get(mem, i).expect("inside the list");
            ahead.set(mem, i + 1, written);
        }
        ahead.set(mem, mark, text);
        mem.edit(r).ahead = ahead;
    }

    /// The script that `Rest::Script` named has run, or is to run later without a claim to the insertion point.
    pub fn script_ran(mem: &mut Mem, r: Ref<Parser>) {
        let marks = std::mem::take(&mut mem.edit(r).marks);
        let left = marks.len().checked_sub(1).expect("no script runs");
        let marks = marks.cut(mem, left);
        mem.edit(r).marks = marks;
    }

    /// The script that made the parser wait runs now, behind the scripts that had their turn meanwhile: what it writes goes before
    /// the next unit of the input. `script_ran` ends it.
    pub fn script_runs(mem: &mut Mem, r: Ref<Parser>) {
        let ahead = mem.get(r).ahead.len();
        let marks = std::mem::take(&mut mem.edit(r).marks).push(mem, ahead);
        mem.edit(r).marks = marks;
    }

    /// The code of a custom element runs that lies in what a script wrote: what that code writes goes behind it, as in Chrome 159, and so
    /// to the end of an input that a script opened. `script_ran` ends it.
    pub fn element_runs(mem: &mut Mem, r: Ref<Parser>) {
        let marks = *mem.get(r).marks;
        let mark = marks.len().checked_sub(1).and_then(|i| marks.get(mem, i));
        let marks = std::mem::take(&mut mem.edit(r).marks).push(mem, mark.unwrap_or(0));
        mem.edit(r).marks = marks;
    }

    /// Whether a script may write into the input: HTML §13.2.3.5 "insertion point", which is not undefined.
    pub fn has_insertion_point(mem: &Mem, r: Ref<Parser>) -> bool {
        !mem.get(r).marks.is_empty()
    }

    /// The iframe elements, and of those with attributes the img, link, details, meta and base elements and any that has a style, a nonce or a
    /// handler, which were made since this was asked last:
    /// `made` of the web's element.rs is for each. Of a parser that reads ahead the base and script elements too.
    pub fn take_made(mem: &mut Mem, r: Ref<Parser>) -> Vec<Ref<Node>> {
        let tree = mem.get(r).tree;
        let made = *mem.get(tree).made;
        if made.is_empty() {
            return Vec::new();
        }
        mem.edit(tree).made = List::default();
        let get = |i| made.get(mem, i).and_then(ObjectValue::as_object);
        (0..made.len()).filter_map(get).collect()
    }

    /// The svg elements inside of others that the parser is behind since this was asked last, for each of which it rests.
    pub fn take_ended(mem: &mut Mem, r: Ref<Parser>) -> Vec<Ref<Node>> {
        let tree = mem.get(r).tree;
        let ended = *mem.get(tree).ended;
        if ended.is_empty() {
            return Vec::new();
        }
        mem.edit(tree).ended = List::default();
        let get = |i| ended.get(mem, i).and_then(ObjectValue::as_object);
        (0..ended.len()).filter_map(get).collect()
    }

    /// The node whose children the parser makes: the document, or HTML §13.4's root of a fragment.
    pub fn root(mem: &Mem, r: Ref<Parser>) -> Ref<Node> {
        let tree = mem.get(mem.get(r).tree);
        if tree.context.is_none() {
            tree.document
        } else {
            tree.root
        }
    }
}

/// A parser while a step works on it.
pub(crate) struct Step<'a> {
    pub store: &'a Store,
    pub names: &'a mut Names,
    pub mem: &'a mut Mem,
    pub parser: Ref<Parser>,
    /// Work done beside what the tokenizer counts: elements looked at, nodes made.
    pub walked: u64,
    /// Why the step ends before the input does.
    pub stopped: Option<Rest>,
    /// When the step began: nobody saw what was made since, so no document is told that it changed.
    pub began: Moment,
    /// The start tag token's markup, if an unknown lies in it.
    pub origin: Value,

    pub state: State,
    /// HTML §13.2.5 "return state", and what an end tag state of a content goes back to.
    pub back: State,
    pub flags: u32,
    /// The current tag token's name, and that of the last start tag emitted.
    pub tag: Name,
    pub last_tag: Name,
    /// The current attribute's name.
    pub attribute: Name,
    /// HTML §13.2.5.80 "character reference code".
    pub code: u32,
    /// Characters read ahead: of a character reference behind its ampersand, or of a keyword.
    pub reference: [u8; LONGEST],
    pub reference_length: usize,
    pub matched: Match,
    /// The character tokens not yet given to the tree builder.
    pub text: Gather,
    /// The name, the value or the data being read.
    pub part: Gather,
    /// The whole of the tag being read, kept only of a text with an unknown in it.
    pub raw: Gather,
    /// The current DOCTYPE token's name and identifiers, a hole where missing; a processing instruction's target.
    pub name: Value,
    pub public: Value,
    pub system: Value,
    /// The current tag token's attributes, names and values by turns: the first here, the rest in the list.
    pub attributes: Vec<Value>,
    pub more_attributes: List<Value>,

    /// The text being read, a hole between two; where the units a step has at hand begin in it, and how many of those were
    /// read. A text in pieces is laid flat first, by the state in `laying`.
    pub source: Value,
    pub base: u32,
    pub at: u32,
    /// How many lines of the document's own text were read, and how many units of the last.
    pub line: u32,
    pub column: u32,
    pub laying: Value,
    /// Texts that come next, the next one last: what a script wrote, and what it stands before.
    pub ahead: List<Value>,
    /// Texts from the decoder, of which the first `next` were taken.
    pub coming: List<Value>,
    /// The iframe elements, and the img, link, details and meta elements made with attributes, that nobody was told of.
    pub made: List<Value>,
    /// See `Parser::take_ended`.
    pub ended: List<Value>,
    pub next: u32,
    /// HTML §13.2.3.5 "insertion point", one for each script that runs: how many texts of `ahead` lie behind it.
    pub marks: List<u32>,

    pub mode: Mode,
    pub original: Mode,
    /// HTML §13.2.4.1 "stack of template insertion modes".
    pub template_modes: List<u8>,
    /// HTML §13.2.4.2 The stack of open elements, and the name of its last.
    pub open: List<Value>,
    pub current: Ref<Node>,
    pub current_name: QName,
    /// How many p elements are on it, since most questions about it ask for one.
    pub paragraphs: u32,
    /// HTML §13.2.4.3 The list of active formatting elements: an element and its token's attributes by turns; a marker is
    /// two holes.
    pub formatting: List<Value>,
    /// Whether it is known that nothing is to be reconstructed: its last entry is a marker or an open element.
    pub settled: bool,
    pub document: Ref<Node>,
    pub head: Ref<Node>,
    pub form: Ref<Node>,
    /// HTML §13.2.4.5 "fragment context element", and the root that stands for the html element then.
    pub context: Ref<Node>,
    pub root: Ref<Node>,
    /// HTML §13.2.6.4.9 "pending table character tokens".
    pub table_text: Value,
    /// See `Tree`.
    pub held: Ref<Node>,
    pub held_place: Place,
}

/// Attributes a step holds itself: what a rest writes again however little was read since the last.
const ATTRIBUTES: usize = 32;

impl<'a> Step<'a> {
    pub fn load(
        store: &'a Store,
        names: &'a mut Names,
        mem: &'a mut Mem,
        r: Ref<Parser>,
    ) -> Step<'a> {
        // The step has the lists until `save` gives them back.
        let parser = mem.edit(r);
        let [more_attributes, ahead, coming] = [
            &mut parser.more_attributes,
            &mut parser.ahead,
            &mut parser.coming,
        ]
        .map(std::mem::take);
        let (marks, tree) = (std::mem::take(&mut parser.marks), parser.tree);
        let tree = mem.edit(tree);
        let [made, ended, open, formatting] = [
            &mut tree.made,
            &mut tree.ended,
            &mut tree.open,
            &mut tree.formatting,
        ]
        .map(std::mem::take);
        let template_modes = std::mem::take(&mut tree.template_modes);
        let parser = mem.get(r);
        let tree = mem.get(parser.tree);
        let gather = |i: usize| {
            let [start, end] = [parser.runs[i * 2], parser.runs[i * 2 + 1]];
            Gather::resumed(store, mem, parser.ropes[i], start, end)
        };
        let mut reference = [0; 32];
        for (eight, word) in reference
            .as_chunks_mut::<8>()
            .0
            .iter_mut()
            .zip(parser.reference)
        {
            eight.copy_from_slice(&word.to_le_bytes());
        }
        let attributes = (0..parser.attributes.len())
            .filter_map(|i| parser.attributes.get(mem, i))
            .collect();
        let mut step = Step {
            store,
            names,
            parser: r,
            walked: 0,
            stopped: None,
            began: mem.now(),
            origin: Value::HOLE,
            state: State::of(parser.state),
            back: State::of(parser.back),
            flags: parser.flags,
            tag: Name(parser.tag),
            last_tag: Name(parser.last_tag),
            attribute: Name(parser.attribute),
            code: parser.code,
            reference,
            reference_length: parser.reference_length as usize,
            matched: Match::of(parser.matched),
            text: gather(0),
            part: gather(1),
            raw: gather(2),
            name: parser.name,
            public: parser.public,
            system: parser.system,
            attributes,
            more_attributes,
            source: parser.source,
            base: parser.base,
            at: parser.at,
            line: tree.line,
            column: tree.column,
            laying: parser.laying,
            ahead,
            coming,
            made,
            ended,
            next: tree.next,
            marks,
            mode: Mode::of(parser.mode),
            original: Mode::of(parser.original),
            template_modes,
            open,
            current: Ref::NONE,
            current_name: QName::plain(Name::EMPTY),
            paragraphs: parser.paragraphs,
            formatting,
            settled: false,
            document: tree.document,
            head: tree.head_element,
            form: tree.form,
            context: tree.context,
            root: tree.root,
            table_text: tree.table_text,
            held: tree.held,
            held_place: Place {
                parent: tree.held_in,
                before: tree.held_before,
            },
            mem,
        };
        step.find_current();
        step
    }

    /// Writes the parser back into its records.
    pub fn save(mut self) {
        for gather in [&mut self.text, &mut self.part, &mut self.raw] {
            gather.settle(self.store, self.mem);
        }
        let attributes = List::default().extend(self.mem, self.attributes.iter().copied());
        let mut reference = [0; 4];
        for (word, eight) in reference.iter_mut().zip(self.reference.as_chunks::<8>().0) {
            *word = u64::from_le_bytes(*eight);
        }
        let parser = self.mem.edit(self.parser);
        parser.state = self.state as u8;
        parser.back = self.back as u8;
        parser.flags = self.flags;
        parser.mode = self.mode as u8;
        parser.original = self.original as u8;
        parser.reference_length = self.reference_length as u8;
        parser.paragraphs = self.paragraphs;
        parser.tag = self.tag.0;
        parser.last_tag = self.last_tag.0;
        parser.attribute = self.attribute.0;
        parser.code = self.code;
        for (i, gather) in [&self.text, &self.part, &self.raw].into_iter().enumerate() {
            parser.ropes[i] = gather.rope;
            parser.runs[i * 2] = gather.start;
            parser.runs[i * 2 + 1] = gather.end;
        }
        parser.base = self.base;
        parser.at = self.at;
        parser.laying = self.laying;
        parser.reference = reference;
        parser.matched = self.matched.number();
        parser.name = self.name;
        parser.public = self.public;
        parser.system = self.system;
        parser.source = self.source;
        parser.attributes = attributes;
        parser.more_attributes = self.more_attributes;
        parser.ahead = self.ahead;
        parser.coming = self.coming;
        parser.marks = self.marks;
        let tree = parser.tree;
        let tree = self.mem.edit(tree);
        tree.next = self.next;
        (tree.line, tree.column) = (self.line, self.column);
        tree.head_element = self.head;
        tree.form = self.form;
        tree.context = self.context;
        tree.made = self.made;
        tree.root = self.root;
        tree.table_text = self.table_text;
        tree.held = self.held;
        tree.ended = self.ended;
        (tree.held_in, tree.held_before) = (self.held_place.parent, self.held_place.before);
        tree.template_modes = self.template_modes;
        tree.open = self.open;
        tree.formatting = self.formatting;
    }

    pub fn has(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }

    pub fn set(&mut self, flag: u32, on: bool) {
        self.flags = if on {
            self.flags | flag
        } else {
            self.flags & !flag
        };
    }

    /// Adds an attribute to the current tag token.
    pub fn push_attribute(&mut self, name: QName, value: Value) {
        let pair = [name.value(), value];
        if self.attributes.len() < ATTRIBUTES * 2 {
            self.attributes.extend(pair);
        } else {
            self.more_attributes = std::mem::take(&mut self.more_attributes).extend(self.mem, pair);
        }
    }

    /// Gives the attribute added last its value.
    pub fn set_value(&mut self, value: Value) {
        match self.more_attributes.len().checked_sub(1) {
            Some(last) => self.more_attributes.set(self.mem, last, value),
            None => *self.attributes.last_mut().expect("a value has a name") = value,
        }
    }

    /// Every name and value of the token, by turns.
    pub fn token_values(&self) -> impl Iterator<Item = Value> + '_ {
        let more = *self.more_attributes;
        let more = (0..more.len()).filter_map(move |i| more.get(self.mem, i));
        self.attributes.iter().copied().chain(more)
    }

    pub fn has_token_name(&self, name: QName) -> bool {
        let name = name.value();
        let mut names = self.attributes.iter().step_by(2);
        names.any(|other| *other == name)
            || !self.more_attributes.is_empty()
                && self.token_values().step_by(2).any(|other| other == name)
    }

    /// The value of the token's attribute `name`.
    pub fn token_value(&self, name: Name) -> Option<Value> {
        let name = QName::plain(name).value();
        let at = self.token_values().step_by(2).position(|v| v == name)?;
        self.token_values().nth(at * 2 + 1)
    }
}
