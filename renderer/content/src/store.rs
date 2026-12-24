//! The store of an instance: what a content names (docs/renderer-design.md section 1). Names and compiled code are written
//! once, found by what they are, and read by every world and thread without a lock.
//!
//! A number the store gives out depends on what other worlds stored first. It may therefore decide no order and no
//! result that a path can see: equality of numbers is equality of contents, and nothing else about a number is asked.

use crate::code::Code;
use crate::source::{Entry, Plan, Source};
use crate::tree::Tree;
use renderer_base::hash::Seeded;
use renderer_base::{Shelf, Text};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The number of a name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Name(pub u32);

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
    PROTOTYPE = "prototype",
    CONSTRUCTOR = "constructor",
    MESSAGE = "message",
    PRINT = "print",
    UNKNOWN = "unknown",
    WRITE = "write",
    FIRED = "fired",
    DECODE_URI_COMPONENT = "decodeURIComponent",
    CHAR_CODE_AT = "charCodeAt",
    SLICE = "slice",
    INDEX_OF = "indexOf",
    INCLUDES = "includes",
    STARTS_WITH = "startsWith",
    ENDS_WITH = "endsWith",
    SPLIT = "split",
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
}

#[derive(Default)]
struct Indexes {
    /// Each text is the shelf's own.
    names: HashMap<Arc<Text>, Name, Seeded>,
    /// The sources of each digest.
    digests: HashMap<u64, Vec<u32>>,
    /// The number of each source's first code, which grows with its own.
    first_codes: Vec<u32>,
    codes: u32,
    sites: u32,
}

pub struct Store {
    names: Shelf<Arc<Text>>,
    sources: Shelf<Source>,
    codes: Shelf<Code>,
    indexes: Mutex<Indexes>,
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
            sources: Shelf::new(),
            codes: Shelf::new(),
            indexes: Mutex::default(),
        };
        for (i, text) in KNOWN.iter().enumerate() {
            assert_eq!(
                store.name(text),
                Name(i as u32),
                "two known names have one text"
            );
        }
        store
    }

    fn indexes(&self) -> MutexGuard<'_, Indexes> {
        self.indexes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The name of a text the engine itself writes.
    pub fn name(&self, text: &str) -> Name {
        self.intern(Text::from(text))
    }

    pub fn intern(&self, text: Text) -> Name {
        let mut indexes = self.indexes();
        if let Some(&name) = indexes.names.get(&text) {
            return name;
        }
        let name = Name(u32::try_from(indexes.names.len()).expect("2^32 names"));
        let text = Arc::new(text);
        self.names.put(name.0, text.clone());
        indexes.names.insert(text, name);
        name
    }

    pub fn text(&self, name: Name) -> &Text {
        self.names.get(name.0)
    }

    /// The sources whose digest is this one, to be compared with.
    pub fn sources_of(&self, digest: u64) -> Vec<u32> {
        let indexes = self.indexes();
        indexes.digests.get(&digest).cloned().unwrap_or_default()
    }

    pub fn source(&self, source: u32) -> &Source {
        self.sources.get(source)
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
        let mut indexes = self.indexes();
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
        self.sources.put(
            number,
            Source {
                text,
                entry,
                tree,
                plan,
                first_code,
            },
        );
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
        self.codes.put(id, code);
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
