//! The store of an instance: what a content names (docs/renderer-design.md section 1). Names and compiled code are written
//! once, found by what they are, and read by every world and thread without a lock.
//!
//! A number the store gives out depends on what other worlds stored first. It may therefore decide no order and no
//! result that a path can see: equality of numbers is equality of contents, and nothing else about a number is asked.

use crate::code::{Code, Op};
use crate::source::{Entry, Plan, Source};
use crate::tree::{Node, Tree};
use renderer_base::hash::Seeded;
use renderer_base::text::hash_units;
use renderer_base::{Shelf, Text};
use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The number of a name: a text, or with the highest bit set a symbol. A key of a property is one or the other.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Name(pub u32);

/// In a `Name`: it is a symbol's.
const SYMBOL: u32 = 1 << 31;

impl Name {
    pub fn is_symbol(self) -> bool {
        self.0 & SYMBOL != 0
    }
}

/// ECMAScript §6.1.5 The Symbol Type. A symbol is found by what it says, and one a path makes says which of the path's it is,
/// so it is itself on that path and a content of the store all the same.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Symbol {
    /// The text of [[Description]], which is undefined without one.
    pub description: Option<Name>,
    pub sort: SymbolSort,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum SymbolSort {
    /// ECMAScript §6.1.5.1 Well-Known Symbols.
    Known,
    /// ECMAScript §20.4.2.2 Symbol.for ( key ).
    Registered,
    /// The path's symbol of this number.
    Made(u64),
    /// A key no script can name: ECMAScript §6.2.12 Private Names, the path's one of this number, and the engine's own
    /// fields of an object, which have none.
    Private(Option<u64>),
}

macro_rules! symbols {
    ($($sort:ident $id:ident = $text:literal,)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        enum KnownSymbol { $($id,)* }
        impl Name { $(pub const $id: Name = Name(SYMBOL | KnownSymbol::$id as u32);)* }
        const SYMBOLS: &[(&str, SymbolSort)] = &[$(($text, symbols!(@$sort)),)*];
    };
    (@known) => { SymbolSort::Known };
    (@own) => { SymbolSort::Private(None) };
}
/// The names of the texts of one unit that fits a byte: known ones, or those that stand behind the known ones.
const OF_UNITS: [Name; 256] = {
    let mut names = [Name(0); 256];
    let (mut unit, mut next) = (0, KNOWN.len());
    while unit < names.len() {
        let mut at = 0;
        while at < KNOWN.len() {
            let text = KNOWN[at].as_bytes();
            if text.len() == 1 && text[0] as usize == unit {
                break;
            }
            at += 1;
        }
        if at == KNOWN.len() {
            (at, next) = (next, next + 1);
        }
        names[unit] = Name(at as u32);
        unit += 1;
    }
    names
};

impl Name {
    /// The name of the text of this unit.
    #[inline]
    pub fn of_unit(unit: u8) -> Name {
        OF_UNITS[unit as usize]
    }
}

symbols! {
    known ASYNC_ITERATOR = "Symbol.asyncIterator",
    known HAS_INSTANCE = "Symbol.hasInstance",
    known IS_CONCAT_SPREADABLE = "Symbol.isConcatSpreadable",
    known ITERATOR = "Symbol.iterator",
    known MATCH = "Symbol.match",
    known MATCH_ALL = "Symbol.matchAll",
    known REPLACE = "Symbol.replace",
    known SEARCH_SYMBOL = "Symbol.search",
    known SPECIES = "Symbol.species",
    known SPLIT_SYMBOL = "Symbol.split",
    known TO_PRIMITIVE = "Symbol.toPrimitive",
    known TO_STRING_TAG = "Symbol.toStringTag",
    known UNSCOPABLES = "Symbol.unscopables",
    known DISPOSE = "Symbol.dispose",
    known ASYNC_DISPOSE = "Symbol.asyncDispose",
    // ECMAScript §10.2 ECMAScript Function Objects: [[HomeObject]], and the initializers of a class's fields.
    own HOME_OBJECT = "home object",
    own FIELDS = "fields",
    // The calls that an error was made in: `Trace`.
    own TRACE = "trace",
    // An error that nothing of WebAssembly catches: a trap, or a stack that is too deep.
    own UNCAUGHT = "uncaught",
    // The object that an element's `style` gives, and the names that it has of a realm.
    own OWN_STYLE = "style",
    own STYLE_ATTRIBUTES = "attributes",
    // What an element or a document keeps for its animations, which each picture asks every element for.
    own ANIMATIONS = "animations",
    own CSS_ANIMATIONS = "css animations",
    own CSS_TRANSITIONS = "css transitions",
    own LEFT_ANIMATIONS = "left behind",
    own ANIMATION_LISTENER = "animation listener",
    own TIMED = "timed",
    own SVG_CLOCK = "clock",
    own ANIMATED_PROPERTIES = "animated properties",
}

macro_rules! known {
    ($($id:ident = $text:literal,)*) => {
        /// Names the engine itself asks for, numbered by their order here.
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        enum Known { $($id,)* }
        impl Name { $(pub const $id: Name = Name(Known::$id as u32);)* }
        const KNOWN: &[&str] = &[$($text,)*];
        impl Name {
            /// Names from this number on are not the engine's own.
            pub const KNOWN: usize = KNOWN.len();
        }
    };
}
known! {
    EMPTY = "",
    // ECMAScript §12.7.2 Keywords and Reserved Words: those reserved everywhere, then those in strict code.
    BREAK = "break",
    CASE = "case",
    CATCH = "catch",
    CLASS = "class",
    CONST = "const",
    CONTINUE = "continue",
    DEBUGGER = "debugger",
    DEFAULT = "default",
    DELETE = "delete",
    DO = "do",
    ELSE = "else",
    ENUM = "enum",
    EXPORT = "export",
    EXTENDS = "extends",
    FINALLY = "finally",
    FOR = "for",
    IF = "if",
    IMPORT = "import",
    IN = "in",
    INSTANCEOF = "instanceof",
    NEW = "new",
    RETURN = "return",
    SUPER = "super",
    SWITCH = "switch",
    THROW = "throw",
    TRY = "try",
    TYPEOF = "typeof",
    VAR = "var",
    VOID = "void",
    WHILE = "while",
    WITH = "with",
    NULL = "null",
    TRUE = "true",
    FALSE = "false",
    FUNCTION = "function",
    THIS_WORD = "this",
    IMPLEMENTS = "implements",
    INTERFACE = "interface",
    LET = "let",
    PACKAGE = "package",
    PRIVATE = "private",
    PROTECTED = "protected",
    PUBLIC = "public",
    STATIC = "static",
    YIELD = "yield",
    AWAIT = "await",
    ASYNC = "async",
    OF = "of",
    GET = "get",
    SET = "set",
    TARGET = "target",
    META = "meta",
    EVAL = "eval",
    ARGUMENTS = "arguments",
    AS = "as",
    FROM = "from",
    USING = "using",
    USE_STRICT = "use strict",
    // The binding of a default export that has no name.
    STAR_DEFAULT = "*default*",
    LENGTH = "length",
    NAME = "name",
    ID = "id",
    PROTOTYPE = "prototype",
    CONSTRUCTOR = "constructor",
    MESSAGE = "message",
    PRINT = "print",
    UNKNOWN = "unknown",
    WRITE = "write",
    MODE = "mode",
    PADDING = "padding",
    ALPHABET = "alphabet",
    LAST_CHUNK_HANDLING = "lastChunkHandling",
    OMIT_PADDING = "omitPadding",
    MAX_BYTE_LENGTH = "maxByteLength",
    TO_ISO_STRING = "toISOString",
    RAW_JSON = "rawJSON",
    HAS_INDICES = "hasIndices",
    GLOBAL = "global",
    IGNORE_CASE = "ignoreCase",
    MULTILINE = "multiline",
    DOT_ALL = "dotAll",
    UNICODE = "unicode",
    UNICODE_SETS = "unicodeSets",
    STICKY = "sticky",
    DECODE_URI_COMPONENT = "decodeURIComponent",
    CHAR_CODE_AT = "charCodeAt",
    SLICE = "slice",
    SUBSTRING = "substring",
    SUBSTR = "substr",
    CHAR_AT = "charAt",
    CODE_POINT_AT = "codePointAt",
    FROM_CHAR_CODE = "fromCharCode",
    FROM_CODE_POINT = "fromCodePoint",
    AT = "at",
    INDEX_OF = "indexOf",
    INCLUDES = "includes",
    STARTS_WITH = "startsWith",
    ENDS_WITH = "endsWith",
    SPLIT = "split",
    REPLACE_TEXT = "replace",
    CONCAT = "concat",
    UNDEFINED = "undefined",
    OBJECT = "object",
    NUMBER = "number",
    STRING = "string",
    BOOLEAN = "boolean",
    PROTO = "__proto__",
    // What a function has beside its declarations, under texts no identifier has.
    THIS = " this",
    NEW_TARGET = " new.target",
    CALLEE = " function",
    HOME = " home",
    TYPE_ERROR = "TypeError",
    REFERENCE_ERROR = "ReferenceError",
    ERROR = "Error",
    CALLEE_WORD = "callee",
    NEXT = "next",
    DONE = "done",
    VALUE = "value",
    THEN = "then",
    TO_STRING = "toString",
    VALUE_OF = "valueOf",
    TO_JSON = "toJSON",
    SYMBOL = "symbol",
    BIGINT = "bigint",
    WRITABLE = "writable",
    ENUMERABLE = "enumerable",
    CONFIGURABLE = "configurable",
    INDEX = "index",
    GROUPS = "groups",
    INDICES = "indices",
    LAST_INDEX = "lastIndex",
    FLAGS = "flags",
    EXEC = "exec",
    RAW = "raw",
    CAUSE = "cause",
    ERRORS = "errors",
    ERROR_OF = "error",
    SUPPRESSED = "suppressed",
    JOIN = "join",
    ADD = "add",
    HAS = "has",
    KEYS = "keys",
    RESOLVE = "resolve",
    REJECT = "reject",
    PROMISE = "promise",
    STATUS = "status",
    REASON = "reason",
    STACK = "stack",
    STACK_TRACE_LIMIT = "stackTraceLimit",
    // HTML §13.2.6 Tree construction asks for these: elements, then attributes.
    SPAN = "span",
    A = "a",
    ADDRESS = "address",
    ANNOTATION_XML = "annotation-xml",
    APPLET = "applet",
    AREA = "area",
    ARTICLE = "article",
    ASIDE = "aside",
    B = "b",
    BASE = "base",
    BASEFONT = "basefont",
    BGSOUND = "bgsound",
    BIG = "big",
    BLOCKQUOTE = "blockquote",
    BODY = "body",
    BR = "br",
    BUTTON = "button",
    CAPTION = "caption",
    CENTER = "center",
    CODE = "code",
    COL = "col",
    COLGROUP = "colgroup",
    DD = "dd",
    DESC = "desc",
    DETAILS = "details",
    DIALOG = "dialog",
    DIR = "dir",
    DIV = "div",
    DL = "dl",
    DT = "dt",
    EM = "em",
    EMBED = "embed",
    FIELDSET = "fieldset",
    FIGCAPTION = "figcaption",
    FIGURE = "figure",
    FONT = "font",
    FOOTER = "footer",
    FOREIGN_OBJECT = "foreignObject",
    FORM = "form",
    FRAME = "frame",
    FRAMESET = "frameset",
    H1 = "h1",
    H2 = "h2",
    H3 = "h3",
    H4 = "h4",
    H5 = "h5",
    H6 = "h6",
    HEAD = "head",
    HEADER = "header",
    HGROUP = "hgroup",
    HR = "hr",
    HREF = "href",
    HTML = "html",
    I = "i",
    IFRAME = "iframe",
    IMAGE = "image",
    IMG = "img",
    INPUT = "input",
    KEYGEN = "keygen",
    LI = "li",
    LINK = "link",
    LISTING = "listing",
    MAIN = "main",
    MALIGNMARK = "malignmark",
    MARQUEE = "marquee",
    MATH = "math",
    MENU = "menu",
    MGLYPH = "mglyph",
    MI = "mi",
    MN = "mn",
    MO = "mo",
    MS = "ms",
    MTEXT = "mtext",
    NAV = "nav",
    NOBR = "nobr",
    NOEMBED = "noembed",
    NOFRAMES = "noframes",
    NOSCRIPT = "noscript",
    OL = "ol",
    OPTGROUP = "optgroup",
    OPTION = "option",
    P = "p",
    PARAM = "param",
    PLAINTEXT = "plaintext",
    PRE = "pre",
    RB = "rb",
    RP = "rp",
    RT = "rt",
    RTC = "rtc",
    RUBY = "ruby",
    S = "s",
    SCRIPT = "script",
    SEARCH = "search",
    SECTION = "section",
    SELECT = "select",
    SMALL = "small",
    SOURCE = "source",
    SRC = "src",
    STRIKE = "strike",
    STRONG = "strong",
    STYLE = "style",
    SUB = "sub",
    SUMMARY = "summary",
    SUP = "sup",
    SVG = "svg",
    TABLE = "table",
    TBODY = "tbody",
    TD = "td",
    TEMPLATE = "template",
    TEXTAREA = "textarea",
    TFOOT = "tfoot",
    TH = "th",
    THEAD = "thead",
    TITLE = "title",
    TR = "tr",
    TRACK = "track",
    TT = "tt",
    U = "u",
    UL = "ul",
    WBR = "wbr",
    XMP = "xmp",
    TYPE = "type",
    ENCODING = "encoding",
    COLOR = "color",
    FACE = "face",
    SIZE = "size",
    XMLNS = "xmlns",
        SHADOWROOTMODE = "shadowrootmode",
    AUTOFOCUS = "autofocus",
    // The other elements that HTML gives an interface of their own, or HTMLElement.
    AUDIO = "audio",
    Q = "q",
    CANVAS = "canvas",
    DATA = "data",
    DATALIST = "datalist",
    DEL = "del",
    INS = "ins",
    LABEL = "label",
    LEGEND = "legend",
    MAP = "map",
    METER = "meter",
    OUTPUT = "output",
    PICTURE = "picture",
    PROGRESS = "progress",
    SELECTEDCONTENT = "selectedcontent",
    SLOT = "slot",
    TIME = "time",
    VIDEO = "video",
    ABBR = "abbr",
    ACRONYM = "acronym",
    BDI = "bdi",
    BDO = "bdo",
    CITE = "cite",
    DFN = "dfn",
    KBD = "kbd",
    LAYER = "layer",
    MARK = "mark",
    NOLAYER = "nolayer",
    SAMP = "samp",
    // Attributes whose value holds for what is in the element.
    LANG = "lang",
    CONTENTEDITABLE = "contenteditable",
}

/// A text of the store, and what is asked of it often.
struct Named {
    text: Arc<Text>,
    /// From its units alone, so it is the same in every instance.
    hash: u32,
    /// The array index it writes, or `NO_INDEX`.
    index: u32,
}

/// ECMAScript §6.1.7 The Object Type: an array index is less than 2^32 - 1.
const NO_INDEX: u32 = u32::MAX;
/// Numbers of texts end here: the DOM keeps a namespace in the bits above.
const NAMES_END: u32 = 1 << 29;

impl Named {
    fn new(text: Arc<Text>) -> Named {
        let hash = Units::of(&text).hashed(Seeded::ALIKE) as u32;
        let index = index_of(text.len(), text.units()).unwrap_or(NO_INDEX);
        Named { text, hash, index }
    }
}

/// How long the text of an array index is at most.
pub const LONGEST_INDEX: usize = 10;

/// The array index whose Number::toString is the text of so many units.
pub fn index_of(len: usize, units: impl IntoIterator<Item = u16>) -> Option<u32> {
    if len == 0 || len > LONGEST_INDEX {
        return None;
    }
    let mut value = 0u64;
    for (at, unit) in units.into_iter().enumerate() {
        let digit = unit.checked_sub(u16::from(b'0'))?;
        if digit > 9 || at == 0 && digit == 0 && len > 1 {
            return None;
        }
        value = value * 10 + u64::from(digit);
    }
    u32::try_from(value).ok().filter(|index| *index != NO_INDEX)
}

/// A text of the shelf, which is found by its units whoever has them: see `Sought`.
#[derive(PartialEq, Eq)]
struct Held {
    /// Of its units, so that no text is read again when the table grows.
    hash: u64,
    text: Arc<Text>,
}

/// The units of a text that is looked up, as bytes where each fits one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Units<'a> {
    Bytes(&'a [u8]),
    Wide(&'a [u16]),
}

/// What is found by its units, and their hash as this table has them.
trait Sought {
    fn sought(&self) -> (u64, Units<'_>);
}

impl Sought for (u64, Units<'_>) {
    fn sought(&self) -> (u64, Units<'_>) {
        *self
    }
}

impl Sought for Held {
    fn sought(&self) -> (u64, Units<'_>) {
        (self.hash, Units::of(&self.text))
    }
}

impl Units<'_> {
    fn of(text: &Text) -> Units<'_> {
        match text {
            Text::Latin1(bytes) => Units::Bytes(bytes),
            Text::Units(units) => Units::Wide(units),
        }
    }

    fn hashed(self, by: Seeded) -> u64 {
        let mut state = by.build_hasher();
        match self {
            Units::Bytes(units) => hash_units(units, &mut state),
            Units::Wide(units) => hash_units(units, &mut state),
        }
        state.finish()
    }
}

impl Hash for dyn Sought + '_ {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.sought().0);
    }
}

impl PartialEq for dyn Sought + '_ {
    fn eq(&self, other: &Self) -> bool {
        let ((hash, one), (other_hash, other)) = (self.sought(), other.sought());
        // The bytes of a reply are the store's own from the second path on that has it.
        let is_it = match (one, other) {
            (Units::Bytes(one), Units::Bytes(other)) => std::ptr::eq(one, other),
            _ => false,
        };
        hash == other_hash && (is_it || one == other)
    }
}

impl Eq for dyn Sought + '_ {}

impl Hash for Held {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (self as &dyn Sought).hash(state);
    }
}

impl<'a> Borrow<dyn Sought + 'a> for Held {
    fn borrow(&self) -> &(dyn Sought + 'a) {
        self
    }
}

#[derive(Default)]
struct Indexes {
    names: HashMap<Held, Name, Seeded>,
    /// What the hashes of the names' units begin with.
    seed: Seeded,
    symbols: HashMap<Symbol, Name>,
    /// The sources of each digest.
    digests: HashMap<u64, Vec<u32>>,
    /// The number of each source's first code, which grows with its own.
    first_codes: Vec<u32>,
    codes: u32,
    sites: u32,
    /// The texts and the numbers that are constants of the codes that were made, a number by its bits.
    written: HashSet<Name>,
    numbers: HashSet<u64>,
    /// The texts that stand in a source, whether or not the function that has them was called.
    literals: HashSet<Name>,
    /// The digests of each `name=value` that stands whole in one of these, or in an address in the markup, and of the values that the markup has
    /// for a form.
    pairs: HashSet<u64>,
    in_markup: HashSet<u64>,
    /// Those of the constants of the scripts that stand in the page's own markup.
    inline: HashSet<u64>,
}

impl Indexes {
    fn found(&self, text: &Text) -> Option<&Name> {
        let units = Units::of(text);
        let asked = (units.hashed(self.seed), units);
        self.names.get(&asked as &dyn Sought)
    }
}

fn literals(tree: &Tree) -> HashSet<Name> {
    let text = |node: &Node| match node {
        Node::Text(name)
        | Node::Piece {
            cooked: Some(name), ..
        } => Some(*name),
        _ => None,
    };
    tree.nodes.iter().filter_map(text).collect()
}

fn digest(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

/// The digests of the pairs of a query, or a part of one, that the text has.
fn pairs(text: &str) -> Vec<u64> {
    let pairs = text.split(['?', '&', '#']);
    let has_value = |pair: &&str| {
        pair.split_once('=')
            .is_some_and(|(_, value)| !value.is_empty())
    };
    pairs.filter(has_value).map(digest).collect()
}

/// The longest constant that is looked for in the text of a script.
///
/// A placeholder.
const CONSTANT: usize = 200;

/// The digests of what stands between two quotes of a script's text without another between them, and of its numbers. A lexer would tell a quote of a
/// text from one of a comment: a digest more says no more than that.
fn constants(text: &str) -> HashSet<u64> {
    let mut all = HashSet::new();
    for quote in ['"', '\'', '`'] {
        let own = text.split(quote).filter(|of| of.len() <= CONSTANT);
        all.extend(own.map(digest));
    }
    let is_of_number = |c: char| c.is_ascii_digit() || c == '.';
    let numbers = text.split(|c: char| !is_of_number(c));
    all.extend(numbers.filter(|of| !of.is_empty()).map(digest));
    all
}

pub struct Store {
    names: Shelf<Named>,
    symbols: Shelf<Symbol>,
    sources: Shelf<Source>,
    codes: Shelf<Code>,
    indexes: Mutex<Indexes>,
    /// Whether the constants are asked for, so that `literals`, `pairs` and `in_markup` are kept.
    is_asked: AtomicBool,
}

impl Default for Store {
    fn default() -> Store {
        Store::new()
    }
}

impl Store {
    pub fn new() -> Store {
        let store = Store {
            names: Shelf::new(),
            symbols: Shelf::new(),
            sources: Shelf::new(),
            codes: Shelf::new(),
            indexes: Mutex::default(),
            is_asked: AtomicBool::new(false),
        };
        for (i, text) in KNOWN.iter().enumerate() {
            assert_eq!(
                store.name(text),
                Name(i as u32),
                "two known names have one text"
            );
        }
        for (unit, name) in OF_UNITS.iter().enumerate() {
            let is = store.name_of(&[unit as u16]);
            assert_eq!(is, *name, "the name of a text of one unit");
        }
        for (i, (text, sort)) in SYMBOLS.iter().enumerate() {
            let symbol = store.symbol_of(Symbol {
                description: Some(store.name(text)),
                sort: *sort,
            });
            debug_assert_eq!(symbol, Name(SYMBOL | i as u32), "two known symbols are one");
        }
        store
    }

    fn indexes(&self) -> MutexGuard<'_, Indexes> {
        self.indexes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The name of a text the engine itself writes.
    pub fn name(&self, text: &str) -> Name {
        match text.is_ascii() {
            true => self.called(Units::Bytes(text.as_bytes()), || Arc::new(Text::from(text))),
            false => self.intern(Text::from(text)),
        }
    }

    pub fn intern(&self, text: Text) -> Name {
        self.called(Units::of(&text), || Arc::new(text.clone()))
    }

    /// The same, of a text that somebody else holds too, and which is not copied.
    pub fn intern_shared(&self, text: &Arc<Text>) -> Name {
        self.called(Units::of(text), || text.clone())
    }

    /// The name of these units.
    pub fn name_of(&self, units: &[u16]) -> Name {
        const SHORT: usize = 64;
        let mut bytes = [0; SHORT];
        let is_wide = |unit: &u16| *unit > 0xFF;
        if units.len() > SHORT || units.iter().any(is_wide) {
            return self.intern(Text::from_units(units));
        }
        for (into, unit) in bytes.iter_mut().zip(units) {
            *into = *unit as u8;
        }
        let bytes = &bytes[..units.len()];
        self.called(Units::Bytes(bytes), || Arc::new(Text::Latin1(bytes.into())))
    }

    /// The name of the units, which are held by this text where nobody named them yet.
    fn called(&self, units: Units<'_>, text: impl FnOnce() -> Arc<Text>) -> Name {
        let mut indexes = self.indexes();
        let hash = units.hashed(indexes.seed);
        match indexes.names.get(&(hash, units) as &dyn Sought) {
            Some(&name) => name,
            None => self.named(&mut indexes, hash, text()),
        }
    }

    fn named(&self, indexes: &mut Indexes, hash: u64, text: Arc<Text>) -> Name {
        let name = Name(u32::try_from(indexes.names.len()).expect("2^32 names"));
        assert!(name.0 < NAMES_END, "2^29 names");
        self.names.put(name.0, Named::new(text.clone()));
        indexes.names.insert(Held { hash, text }, name);
        name
    }

    pub fn text(&self, name: Name) -> &Text {
        &self.names.get(name.0).text
    }

    /// The array index that a key is, if it is one.
    #[inline]
    pub fn index(&self, name: Name) -> Option<u32> {
        if name.is_symbol() {
            return None;
        }
        Some(self.names.get(name.0).index).filter(|index| *index != NO_INDEX)
    }

    /// A number that follows from what the name says and from nothing the instance did.
    pub fn hash(&self, name: Name) -> u32 {
        if !name.is_symbol() {
            return self.names.get(name.0).hash;
        }
        let symbol = self.symbol(name);
        let number = match symbol.sort {
            SymbolSort::Made(number) | SymbolSort::Private(Some(number)) => number as u32,
            _ => 0,
        };
        let text = symbol.description.map_or(0, |text| self.hash(text));
        (text ^ number).wrapping_mul(0x9E37_79B9)
    }

    /// The name of a symbol.
    pub fn symbol_of(&self, symbol: Symbol) -> Name {
        let mut indexes = self.indexes();
        if let Some(&name) = indexes.symbols.get(&symbol) {
            return name;
        }
        let number = u32::try_from(indexes.symbols.len()).expect("2^31 symbols");
        let name = Name(SYMBOL | number);
        self.symbols.put(number, symbol);
        indexes.symbols.insert(symbol, name);
        name
    }

    pub fn symbol(&self, name: Name) -> &Symbol {
        self.symbols.get(name.0 & !SYMBOL)
    }

    /// The sources whose digest is this one, to be compared with.
    pub fn sources_of(&self, digest: u64) -> Vec<u32> {
        let indexes = self.indexes();
        indexes.digests.get(&digest).cloned().unwrap_or_default()
    }

    pub fn source(&self, source: u32) -> &Source {
        self.sources.get(source)
    }

    /// The number of the source that a code is made from.
    pub fn source_number(&self, code: u32) -> u32 {
        let indexes = self.indexes();
        let after = indexes.first_codes.partition_point(|first| *first <= code);
        after.checked_sub(1).expect("a code of a source") as u32
    }

    /// The source a code is made from, and the number of its function in the tree.
    pub fn source_of(&self, code: u32) -> (&Source, u32) {
        let indexes = self.indexes();
        let after = indexes.first_codes.partition_point(|first| *first <= code);
        let source = after.checked_sub(1).expect("a code of a source");
        let first = indexes.first_codes[source];
        drop(indexes);
        let source = self
            .sources
            .get(u32::try_from(source).expect("2^32 sources"));
        (source, code - first)
    }

    /// Puts a text that was read, and gives its functions their codes' numbers. If another thread put the same one
    /// meanwhile, that is the answer.
    pub fn put_source(
        &self,
        digest: u64,
        text: Arc<Text>,
        entry: Entry,
        tree: Tree,
        plan: Plan,
    ) -> u32 {
        let literals = if self.is_asked_constants() {
            literals(&tree)
        } else {
            HashSet::new()
        };
        let own = literals.iter().map(|name| self.text(*name).to_string());
        let own: Vec<u64> = own.flat_map(|text| pairs(&text)).collect();
        let mut indexes = self.indexes();
        indexes.literals.extend(literals);
        indexes.pairs.extend(own);
        let known = indexes.digests.get(&digest).into_iter().flatten().copied();
        let same = known.into_iter().find(|source| {
            let source = self.sources.get(*source);
            source.entry == entry && source.text == text
        });
        if let Some(same) = same {
            return same;
        }
        let number = u32::try_from(indexes.first_codes.len()).expect("2^32 sources");
        let first_code = indexes.codes;
        let count = u32::try_from(tree.functions.len()).expect("2^32 functions");
        indexes.codes = first_code.checked_add(count).expect("2^32 functions");
        indexes.first_codes.push(first_code);
        indexes.digests.entry(digest).or_default().push(number);
        let source = Source::new(text, entry, tree, plan, first_code);
        self.sources.put(number, source);
        number
    }

    pub fn site_count(&self) -> usize {
        self.indexes().sites as usize
    }

    /// Puts the code of a function, unless another thread made it meanwhile.
    pub fn put_code(&self, id: u32, mut code: Code) {
        let mut indexes = self.indexes();
        assert!(id < indexes.codes, "a code has a source");
        if self.codes.find(id).is_some() {
            return;
        }
        let count = u32::try_from(code.sites.len()).expect("2^32 property sites");
        code.first_site = indexes.sites;
        indexes.sites = code
            .first_site
            .checked_add(count)
            .expect("2^32 property sites");
        let own = code.constants.iter();
        let names = own.clone().filter_map(|of| of.as_name().map(Name));
        indexes.written.extend(names);
        // A whole number may stand in the instruction.
        let whole = code.ops.iter().filter_map(|op| match op {
            Op::Int { value, .. } => Some(f64::from(*value)),
            _ => None,
        });
        let numbers = own.filter_map(|of| of.as_number()).chain(whole);
        indexes
            .numbers
            .extend(numbers.map(|number| number.abs().to_bits()));
        self.codes.put(id, code);
    }

    /// Whether a function that was called has the text as a constant.
    pub fn is_written(&self, text: &Text) -> bool {
        let indexes = self.indexes();
        let name = indexes.found(text);
        name.is_some_and(|name| indexes.written.contains(name))
    }

    /// The same of a number or its negation.
    pub fn is_written_number(&self, number: f64) -> bool {
        self.indexes().numbers.contains(&number.abs().to_bits())
    }

    /// Keeps from now on what [`Store::is_literal`], [`Store::is_written_pair`] and [`Store::is_in_markup`] answer by.
    pub fn asks_constants(&self) {
        self.is_asked.store(true, Ordering::Relaxed);
    }

    pub fn is_asked_constants(&self) -> bool {
        self.is_asked.load(Ordering::Relaxed)
    }

    /// The value of an attribute of the page's markup that a form or a link has it send.
    pub fn put_markup(&self, text: &str) {
        let mut indexes = self.indexes();
        indexes.in_markup.insert(digest(text));
        indexes.pairs.extend(pairs(text));
    }

    /// Whether the text stands so in a source: it does from when that came on, so that the answer goes by no path.
    pub fn is_literal(&self, text: &Text) -> bool {
        let indexes = self.indexes();
        let name = indexes.found(text);
        name.is_some_and(|name| indexes.literals.contains(name))
    }

    /// Whether `name=value` of a query stands so in a text of a source, or in the markup.
    pub fn is_written_pair(&self, pair: &str) -> bool {
        self.indexes().pairs.contains(&digest(pair))
    }

    /// The text of a script that stands in the page's own markup: what a server wrote for this page and not a file of the app.
    pub fn put_inline(&self, text: &str) {
        if self.is_asked_constants() {
            let all = constants(text);
            self.indexes().inline.extend(all);
        }
    }

    pub fn is_inline(&self, text: &str) -> bool {
        self.indexes().inline.contains(&digest(text))
    }

    pub fn is_in_markup(&self, text: &str) -> bool {
        self.indexes().in_markup.contains(&digest(text))
    }

    #[inline]
    pub fn code(&self, id: u32) -> &Code {
        self.codes.get(id)
    }

    /// The code of a function, if it was called before.
    #[inline]
    pub fn made(&self, id: u32) -> Option<&Code> {
        self.codes.find(id)
    }
}
