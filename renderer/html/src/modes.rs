//! HTML §13.2.6.4 The rules for parsing tokens in HTML content: the insertion modes but "in body".

use crate::kinds::TEMPLATE;
use crate::state::{Mode, State, Step, flag};
use crate::tree::{Next, Place, Token};
use renderer_content::store::Name;
use renderer_dom::{Kind, Node, QName, Tree as _, custom, flag as node_flag, node, shadow};
use renderer_heap::{List, Ref, Value};
use renderer_js::text::{self, PIECE};

/// HTML §13.2.6.4.1, the public identifiers whose documents are in quirks mode, in lowercase: a whole one, and beginnings.
const QUIRKY: [&str; 3] = [
    "-//w3o//dtd w3 html strict 3.0//en//",
    "-/w3c/dtd html 4.0 transitional/en",
    "html",
];
const QUIRKY_SYSTEM: &str = "http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd";
const QUIRKY_BEGINNINGS: [&str; 55] = [
    "+//silmaril//dtd html pro v0r11 19970101//",
    "-//as//dtd html 3.0 aswedit + extensions//",
    "-//advasoft ltd//dtd html 3.0 aswedit + extensions//",
    "-//ietf//dtd html 2.0 level 1//",
    "-//ietf//dtd html 2.0 level 2//",
    "-//ietf//dtd html 2.0 strict level 1//",
    "-//ietf//dtd html 2.0 strict level 2//",
    "-//ietf//dtd html 2.0 strict//",
    "-//ietf//dtd html 2.0//",
    "-//ietf//dtd html 2.1e//",
    "-//ietf//dtd html 3.0//",
    "-//ietf//dtd html 3.2 final//",
    "-//ietf//dtd html 3.2//",
    "-//ietf//dtd html 3//",
    "-//ietf//dtd html level 0//",
    "-//ietf//dtd html level 1//",
    "-//ietf//dtd html level 2//",
    "-//ietf//dtd html level 3//",
    "-//ietf//dtd html strict level 0//",
    "-//ietf//dtd html strict level 1//",
    "-//ietf//dtd html strict level 2//",
    "-//ietf//dtd html strict level 3//",
    "-//ietf//dtd html strict//",
    "-//ietf//dtd html//",
    "-//metrius//dtd metrius presentational//",
    "-//microsoft//dtd internet explorer 2.0 html strict//",
    "-//microsoft//dtd internet explorer 2.0 html//",
    "-//microsoft//dtd internet explorer 2.0 tables//",
    "-//microsoft//dtd internet explorer 3.0 html strict//",
    "-//microsoft//dtd internet explorer 3.0 html//",
    "-//microsoft//dtd internet explorer 3.0 tables//",
    "-//netscape comm. corp.//dtd html//",
    "-//netscape comm. corp.//dtd strict html//",
    "-//o'reilly and associates//dtd html 2.0//",
    "-//o'reilly and associates//dtd html extended 1.0//",
    "-//o'reilly and associates//dtd html extended relaxed 1.0//",
    "-//sq//dtd html 2.0 hotmetal + extensions//",
    "-//softquad software//dtd hotmetal pro 6.0::19990601::extensions to html 4.0//",
    "-//softquad//dtd hotmetal pro 4.0::19971010::extensions to html 4.0//",
    "-//spyglass//dtd html 2.0 extended//",
    "-//sun microsystems corp.//dtd hotjava html//",
    "-//sun microsystems corp.//dtd hotjava strict html//",
    "-//w3c//dtd html 3 1995-03-24//",
    "-//w3c//dtd html 3.2 draft//",
    "-//w3c//dtd html 3.2 final//",
    "-//w3c//dtd html 3.2//",
    "-//w3c//dtd html 3.2s draft//",
    "-//w3c//dtd html 4.0 frameset//",
    "-//w3c//dtd html 4.0 transitional//",
    "-//w3c//dtd html experimental 19960712//",
    "-//w3c//dtd html experimental 970421//",
    "-//w3c//dtd w3 html//",
    "-//w3o//dtd w3 html 3.0//",
    "-//webtechs//dtd mozilla html 2.0//",
    "-//webtechs//dtd mozilla html//",
];
/// Beginnings that make a document quirky without a system identifier and limited-quirky with one, and those that make it
/// limited-quirky either way.
const HTML_401: [&str; 2] = [
    "-//w3c//dtd html 4.01 frameset//",
    "-//w3c//dtd html 4.01 transitional//",
];
const XHTML_10: [&str; 2] = [
    "-//w3c//dtd xhtml 1.0 frameset//",
    "-//w3c//dtd xhtml 1.0 transitional//",
];

/// The elements that may be a shadow host beside custom ones: DOM §4.9 "valid shadow host name".
const HOSTS: [Name; 18] = [
    Name::ARTICLE,
    Name::ASIDE,
    Name::BLOCKQUOTE,
    Name::BODY,
    Name::DIV,
    Name::FOOTER,
    Name::H1,
    Name::H2,
    Name::H3,
    Name::H4,
    Name::H5,
    Name::H6,
    Name::HEADER,
    Name::MAIN,
    Name::NAV,
    Name::P,
    Name::SECTION,
    Name::SPAN,
];

impl Step<'_> {
    /// The start of an identifier in lowercase, long enough to tell apart those of the lists.
    fn identifier_start(&self, value: Value) -> Option<String> {
        if value == Value::HOLE {
            return None;
        }
        let length = text::len(self.store, self.mem, value) as usize;
        let mut units = [0; PIECE * 2];
        for (i, piece) in units[..length.min(PIECE * 2)].chunks_mut(PIECE).enumerate() {
            text::read(self.store, self.mem, value, (i * PIECE) as u32, piece);
        }
        let start = String::from_utf16_lossy(&units[..length.min(PIECE * 2)]);
        Some(start.to_ascii_lowercase())
    }

    fn set_mode_of_document(&mut self, mode: u8) {
        if !self.has(flag::KEEP_MODE) {
            self.mem.edit(self.document).set_flag(mode, true);
        }
    }

    fn doctype_token(&mut self) {
        let name = self.name.as_name().map_or(Name::EMPTY, Name);
        let public = self.identifier_start(self.public);
        let system = self.identifier_start(self.system);
        let empty = |value: Value| match value {
            Value::HOLE => Value::name(Name::EMPTY.0),
            value => value,
        };
        let (public_id, system_id) = (empty(self.public), empty(self.system));
        let node = node::doctype(self.mem, self.document, name, public_id, system_id);
        // The document has neither a doctype nor an element here, unless a script put one there.
        let mut child = self.mem.get(self.document).first();
        let mut is_first = true;
        while let Some(other) = child.some() {
            let other = self.mem.get(other);
            is_first &= !other.is_a(Kind::Doctype) && !other.is_a(Kind::Element);
            child = other.next();
        }
        if is_first {
            node::append(self.mem, self.document, node);
        }
        let begins = |list: &[&str]| {
            public
                .as_ref()
                .is_some_and(|public| list.iter().any(|begin| public.starts_with(begin)))
        };
        let no_system = system.as_ref().is_none_or(String::is_empty);
        let is_quirky = self.has(flag::FORCE_QUIRKS)
            || name != Name::HTML
            || public
                .as_ref()
                .is_some_and(|p| QUIRKY.contains(&p.as_str()))
            || system
                .as_ref()
                .is_some_and(|system| system == QUIRKY_SYSTEM)
            || begins(&QUIRKY_BEGINNINGS)
            || no_system && begins(&HTML_401);
        if is_quirky {
            self.set_mode_of_document(node_flag::QUIRKS);
        } else if begins(&XHTML_10) || !no_system && begins(&HTML_401) {
            self.set_mode_of_document(node_flag::LIMITED_QUIRKS);
        }
    }

    pub fn leave_initial(&mut self) {
        self.set_mode_of_document(node_flag::QUIRKS);
        self.mode = Mode::BeforeHtml;
    }

    /// HTML §13.2.6.4.1 The "initial" insertion mode
    #[inline(never)]
    pub fn initial(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => {
                self.insert_data(token, Some(self.document))
            }
            Token::Doctype => {
                self.doctype_token();
                self.mode = Mode::BeforeHtml;
                Next::Done
            }
            _ => {
                self.leave_initial();
                Next::Again
            }
        }
    }

    fn insert_root(&mut self, bare: bool) {
        let attributes = if bare {
            Ref::NONE
        } else {
            self.html_attributes(Name::HTML)
        };
        let html = QName::html(Name::HTML);
        let node = self.create(html, attributes, self.document);
        let place = Place {
            parent: self.document,
            before: Ref::NONE,
        };
        self.insert_at(node, place);
        self.push(node, html);
        self.mode = Mode::BeforeHead;
    }

    pub fn leave_before_html(&mut self) {
        self.insert_root(true);
    }

    /// HTML §13.2.6.4.2 The "before html" insertion mode
    #[inline(never)]
    pub fn before_html(&mut self, token: Token) -> Next {
        match token {
            Token::Doctype => Next::Done,
            Token::Comment(_) | Token::Instruction(..) => {
                self.insert_data(token, Some(self.document))
            }
            Token::Start(Name::HTML) => {
                self.insert_root(false);
                Next::Done
            }
            Token::End(tag) if !matches!(tag, Name::HEAD | Name::BODY | Name::HTML | Name::BR) => {
                Next::Done
            }
            _ => {
                self.leave_before_html();
                Next::Again
            }
        }
    }

    pub fn leave_before_head(&mut self) {
        self.head = self.insert_bare(Name::HEAD);
        self.mode = Mode::InHead;
    }

    /// HTML §13.2.6.4.3 The "before head" insertion mode
    #[inline(never)]
    pub fn before_head(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => self.insert_data(token, None),
            Token::Doctype => Next::Done,
            Token::Start(Name::HTML) => self.html_again(),
            Token::Start(Name::HEAD) => {
                self.head = self.insert_html(Name::HEAD);
                self.mode = Mode::InHead;
                Next::Done
            }
            Token::End(tag) if !matches!(tag, Name::HEAD | Name::BODY | Name::HTML | Name::BR) => {
                Next::Done
            }
            _ => {
                self.leave_before_head();
                Next::Again
            }
        }
    }

    /// HTML §13.2.6.2: "generic raw text element parsing algorithm" and its like, by the state the tokenizer switches to.
    pub fn insert_text_element(&mut self, tag: Name, state: State) -> Next {
        self.insert_html(tag);
        self.set(flag::TEXT_BEGINS, matches!(tag, Name::SCRIPT | Name::STYLE));
        self.state = state;
        self.original = self.mode;
        self.mode = Mode::Text;
        Next::Done
    }

    /// Leaves "in head" or "in head noscript" for a token they do not take.
    pub fn leave_head(&mut self) {
        self.pop();
        self.mode = if self.mode == Mode::InHead {
            Mode::AfterHead
        } else {
            Mode::InHead
        };
    }

    /// HTML §13.2.6.4.4 The "in head" insertion mode
    #[inline(never)]
    pub fn in_head(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => return self.insert_data(token, None),
            Token::Doctype => return Next::Done,
            Token::Start(tag) => match tag {
                Name::HTML => return self.html_again(),
                Name::HEAD => return Next::Done,
                _ if is_head_tag(tag) => return self.head_element(tag),
                Name::NOSCRIPT if self.has(flag::SCRIPTING) => {
                    return self.insert_text_element(tag, State::RawText);
                }
                Name::NOSCRIPT => {
                    self.insert_html(tag);
                    self.mode = Mode::InHeadNoscript;
                    return Next::Done;
                }
                _ => {}
            },
            Token::End(tag) => match tag {
                Name::HEAD => {
                    self.pop();
                    self.mode = Mode::AfterHead;
                    return Next::Done;
                }
                Name::TEMPLATE => return self.end_template(),
                Name::BODY | Name::HTML | Name::BR => {}
                _ => return Next::Done,
            },
            Token::Eof => {}
        }
        self.leave_head();
        Next::Again
    }

    /// The start tags that several modes give to the rules of "in head".
    ///
    /// A meta element that names an encoding changes nothing here: `encoding` looked at it before, as Chrome 159 does.
    pub fn head_element(&mut self, tag: Name) -> Next {
        match tag {
            Name::TITLE => self.insert_text_element(tag, State::RcData),
            Name::NOFRAMES | Name::STYLE => self.insert_text_element(tag, State::RawText),
            Name::SCRIPT => self.insert_text_element(tag, State::ScriptData),
            Name::TEMPLATE => self.start_template(),
            _ => {
                self.insert_void(tag);
                Next::Done
            }
        }
    }

    fn start_template(&mut self) -> Next {
        self.insert_marker();
        self.set(flag::FRAMESET_NOT_OK, true);
        self.mode = Mode::InTemplate;
        self.template_modes =
            std::mem::take(&mut self.template_modes).push(self.mem, Mode::InTemplate as u8);
        if self.has(flag::SHADOW_ROOTS) && self.start_shadow_root() {
            return Next::Done;
        }
        self.insert_html(Name::TEMPLATE);
        Next::Done
    }

    /// The template start tag with a shadowrootmode attribute: the current node becomes a shadow host, and what the template
    /// would hold goes into its shadow root. Whether it did.
    fn start_shadow_root(&mut self) -> bool {
        let mode = self.token_value(Name::SHADOWROOTMODE);
        let is = |word: &str| mode.is_some_and(|value| self.is_value(value, word));
        let (is_open, is_closed) = (is("open"), is("closed"));
        let is_mode = is_open || is_closed;
        let (host, name) = (self.current, self.current_name);
        let is_host = name.is_html()
            && (HOSTS.contains(&name.local()) || self.is_custom_name(name.local()))
            && node::shadow(self.mem, host).is_none();
        if !is_mode || !is_host || self.open.len() < 2 {
            return false;
        }
        let mut flags = shadow::flag::DECLARATIVE;
        flags |= if is_closed { shadow::flag::CLOSED } else { 0 };
        for (name, flag) in [
            ("shadowrootdelegatesfocus", shadow::flag::DELEGATES_FOCUS),
            ("shadowrootclonable", shadow::flag::CLONABLE),
            ("shadowrootserializable", shadow::flag::SERIALIZABLE),
        ] {
            if self.token_value(self.store.name(name)).is_some() {
                flags |= flag;
            }
        }
        let assignment = self.token_value(self.store.name("shadowrootslotassignment"));
        if assignment.is_some_and(|value| self.is_value(value, "manual")) {
            flags |= shadow::flag::MANUAL;
        }
        // DOM §4.9 "attach a shadow root" refuses where the definition does; then the template is one as others are.
        let is_value = custom::is(self.mem, host);
        let document = self.mem.get(host).owner();
        let found = custom::definition(self.store, self.mem, document, name, is_value);
        if found.is_some_and(|of| self.mem.get(of).flags & custom::flag::NO_SHADOW != 0) {
            return false;
        }
        if custom::state(self.mem, host) == custom::State::Custom {
            flags |= shadow::flag::INTERNALS;
        }
        let place = self.place(self.current);
        let attributes = self.html_attributes(Name::TEMPLATE);
        let template = self.create(TEMPLATE, attributes, place.parent);
        self.push(template, TEMPLATE);
        let shadow = node::shadow_root(self.mem, host, flags);
        node::set_contents(self.mem, template, shadow);
        true
    }

    /// HTML §4.13.3 Core concepts, "valid custom element name", of a name the parser made.
    fn is_custom_name(&self, name: Name) -> bool {
        const RESERVED: [&str; 8] = [
            "annotation-xml",
            "color-profile",
            "font-face",
            "font-face-src",
            "font-face-uri",
            "font-face-format",
            "font-face-name",
            "missing-glyph",
        ];
        let text = self.store.text(name);
        text.units().any(|unit| unit == u16::from(b'-'))
            && text.unit(0).is_some_and(crate::unit::is_alpha)
            && !RESERVED.contains(&text.to_string().as_str())
    }

    /// An end tag whose tag name is "template", by the rules of "in head".
    pub fn end_template(&mut self) -> Next {
        if self.has_template() {
            self.imply_all_end_tags();
            self.close_template();
        }
        Next::Done
    }

    fn close_template(&mut self) {
        self.pop_until(&[Name::TEMPLATE]);
        self.clear_formatting();
        self.pop_template_mode();
        self.reset_mode();
    }

    fn pop_template_mode(&mut self) {
        let last = self.template_modes.len() - 1;
        self.template_modes = std::mem::take(&mut self.template_modes).cut(self.mem, last);
    }

    /// HTML §13.2.6.4.5 The "in head noscript" insertion mode
    #[inline(never)]
    pub fn in_head_noscript(&mut self, token: Token) -> Next {
        match token {
            Token::Doctype => return Next::Done,
            Token::Comment(_) | Token::Instruction(..) => return self.insert_data(token, None),
            Token::Start(tag) => match tag {
                Name::HTML => return self.html_again(),
                Name::BASEFONT
                | Name::BGSOUND
                | Name::LINK
                | Name::META
                | Name::NOFRAMES
                | Name::STYLE => return self.head_element(tag),
                Name::HEAD | Name::NOSCRIPT => return Next::Done,
                _ => {}
            },
            Token::End(Name::NOSCRIPT) => {
                self.leave_head();
                return Next::Done;
            }
            Token::End(Name::BR) => {}
            Token::End(_) => return Next::Done,
            Token::Eof => {}
        }
        self.leave_head();
        Next::Again
    }

    pub fn leave_after_head(&mut self) {
        self.insert_bare(Name::BODY);
        self.set(flag::FRAMESET_NOT_OK, false);
        self.mode = Mode::InBody;
    }

    /// HTML §13.2.6.4.6 The "after head" insertion mode
    #[inline(never)]
    pub fn after_head(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => return self.insert_data(token, None),
            Token::Doctype => return Next::Done,
            Token::Start(tag) => match tag {
                Name::HTML => return self.html_again(),
                Name::BODY => {
                    self.insert_html(tag);
                    self.set(flag::FRAMESET_NOT_OK, true);
                    self.mode = Mode::InBody;
                    return Next::Done;
                }
                Name::FRAMESET => {
                    self.insert_html(tag);
                    self.mode = Mode::InFrameset;
                    return Next::Done;
                }
                Name::HEAD => return Next::Done,
                _ if is_head_tag(tag) => {
                    let head = self.head;
                    self.push(head, QName::html(Name::HEAD));
                    let next = self.head_element(tag);
                    let at = self.find_open(head).expect("the head was just pushed");
                    self.remove_open(at);
                    return next;
                }
                _ => {}
            },
            Token::End(tag) => match tag {
                Name::TEMPLATE => return self.end_template(),
                Name::BODY | Name::HTML | Name::BR => {}
                _ => return Next::Done,
            },
            Token::Eof => {}
        }
        self.leave_after_head();
        Next::Again
    }

    /// HTML §13.2.6.4.8 The "text" insertion mode
    #[inline(never)]
    pub fn in_text(&mut self, token: Token) -> Next {
        let node = self.current;
        self.pop();
        self.mode = self.original;
        self.tell_style(node);
        match token {
            Token::Eof => {
                if self.mem.get(node).name() == QName::html(Name::SCRIPT) {
                    self.mem.edit(node).set_flag(node_flag::STARTED, true);
                }
                Next::Again
            }
            Token::End(Name::SCRIPT) => {
                self.stop_for_script(node);
                Next::Done
            }
            _ => Next::Done,
        }
    }

    /// The script element `node` is whole: the page's own parser stops for it.
    ///
    /// Residual. Not covered: the text of an SVG script that is more than one node, as one with a CDATA section. The next diff builds: the
    /// text of them all, by what joins texts in `renderer_js`, moved below this crate. Absence shows as: a violation of
    /// `require-trusted-types-for` by such a script of `createContextualFragment`.
    pub fn stop_for_script(&mut self, node: Ref<Node>) {
        if !self.context.is_none() {
            // Trusted Types §4.1.2.3 "Setting slot values from parser". The page's own parser prepares it at once.
            let text = self.mem.get(node).first();
            if !text.is_none() {
                let text = self.mem.get(text).data();
                node::set_script_text(self.mem, node, text);
            }
        } else if self.has(flag::SCRIPTING) {
            self.stopped = Some(crate::Rest::Script(node));
        }
    }

    /// HTML §13.2.6.4.9 The "in table" insertion mode
    #[inline(never)]
    pub fn in_table(&mut self, token: Token) -> Next {
        const CONTEXT: [Name; 1] = [Name::TABLE];
        match token {
            Token::Comment(_) | Token::Instruction(..) => return self.insert_data(token, None),
            Token::Doctype => return Next::Done,
            Token::Start(tag) => match tag {
                Name::CAPTION => {
                    self.pop_to(&CONTEXT);
                    self.insert_marker();
                    self.insert_html(tag);
                    self.mode = Mode::InCaption;
                    return Next::Done;
                }
                Name::COLGROUP => {
                    self.pop_to(&CONTEXT);
                    self.insert_html(tag);
                    self.mode = Mode::InColumnGroup;
                    return Next::Done;
                }
                Name::COL => {
                    self.pop_to(&CONTEXT);
                    self.insert_bare(Name::COLGROUP);
                    self.mode = Mode::InColumnGroup;
                    return Next::Again;
                }
                Name::TBODY | Name::TFOOT | Name::THEAD => {
                    self.pop_to(&CONTEXT);
                    self.insert_html(tag);
                    self.mode = Mode::InTableBody;
                    return Next::Done;
                }
                Name::TD | Name::TH | Name::TR => {
                    self.pop_to(&CONTEXT);
                    self.insert_bare(Name::TBODY);
                    self.mode = Mode::InTableBody;
                    return Next::Again;
                }
                Name::TABLE => {
                    return if self.close_table() {
                        Next::Again
                    } else {
                        Next::Done
                    };
                }
                Name::STYLE | Name::SCRIPT | Name::TEMPLATE => return self.head_element(tag),
                Name::INPUT if self.is_hidden_input() => {
                    self.insert_void(tag);
                    return Next::Done;
                }
                Name::FORM => {
                    if self.form.is_none() || self.has_template() {
                        self.insert_form();
                        self.pop();
                    }
                    return Next::Done;
                }
                _ => {}
            },
            Token::End(tag) => match tag {
                Name::TABLE => {
                    self.close_table();
                    return Next::Done;
                }
                Name::BODY
                | Name::CAPTION
                | Name::COL
                | Name::COLGROUP
                | Name::HTML
                | Name::TBODY
                | Name::TD
                | Name::TFOOT
                | Name::TH
                | Name::THEAD
                | Name::TR => return Next::Done,
                Name::TEMPLATE => return self.end_template(),
                _ => {}
            },
            Token::Eof => return self.in_body(token),
        }
        self.set(flag::FOSTER, true);
        let next = self.in_body(token);
        self.set(flag::FOSTER, false);
        next
    }

    fn close_table(&mut self) -> bool {
        let has_table = self.has_in_table_scope(Name::TABLE);
        if has_table {
            self.pop_until(&[Name::TABLE]);
            self.reset_mode();
        }
        has_table
    }

    /// HTML §13.2.6.4.11 The "in caption" insertion mode
    #[inline(never)]
    pub fn in_caption(&mut self, token: Token) -> Next {
        let next = match token {
            Token::End(Name::CAPTION) => Next::Done,
            Token::Start(tag) if is_table_part(tag) => Next::Again,
            Token::End(Name::TABLE) => Next::Again,
            Token::End(tag) if is_table_part(tag) || matches!(tag, Name::BODY | Name::HTML) => {
                return Next::Done;
            }
            _ => return self.in_body(token),
        };
        if !self.has_in_table_scope(Name::CAPTION) {
            return Next::Done;
        }
        self.imply_end_tags(Name::EMPTY);
        self.pop_until(&[Name::CAPTION]);
        self.clear_formatting();
        self.mode = Mode::InTable;
        next
    }

    pub fn leave_column_group(&mut self) -> bool {
        let is_group = self.is_current(Name::COLGROUP);
        if is_group {
            self.pop();
            self.mode = Mode::InTable;
        }
        is_group
    }

    /// HTML §13.2.6.4.12 The "in column group" insertion mode
    #[inline(never)]
    pub fn in_column_group(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => return self.insert_data(token, None),
            Token::Doctype | Token::End(Name::COL) => return Next::Done,
            Token::Start(Name::HTML) => return self.html_again(),
            Token::Start(Name::COL) => {
                self.insert_void(Name::COL);
                return Next::Done;
            }
            Token::End(Name::COLGROUP) => {
                self.leave_column_group();
                return Next::Done;
            }
            Token::Start(Name::TEMPLATE) => return self.head_element(Name::TEMPLATE),
            Token::End(Name::TEMPLATE) => return self.end_template(),
            Token::Eof => return self.in_body(token),
            _ => {}
        }
        if self.leave_column_group() {
            Next::Again
        } else {
            Next::Done
        }
    }

    /// HTML §13.2.6.4.13 The "in table body" insertion mode
    #[inline(never)]
    pub fn in_table_body(&mut self, token: Token) -> Next {
        const CONTEXT: [Name; 3] = [Name::TBODY, Name::TFOOT, Name::THEAD];
        match token {
            Token::Start(Name::TR) => {
                self.pop_to(&CONTEXT);
                self.insert_html(Name::TR);
                self.mode = Mode::InRow;
                Next::Done
            }
            Token::Start(Name::TH | Name::TD) => {
                self.pop_to(&CONTEXT);
                self.insert_bare(Name::TR);
                self.mode = Mode::InRow;
                Next::Again
            }
            Token::End(tag) if CONTEXT.contains(&tag) => {
                if self.has_in_table_scope(tag) {
                    self.pop_to(&CONTEXT);
                    self.pop();
                    self.mode = Mode::InTable;
                }
                Next::Done
            }
            Token::Start(
                Name::CAPTION
                | Name::COL
                | Name::COLGROUP
                | Name::TBODY
                | Name::TFOOT
                | Name::THEAD,
            )
            | Token::End(Name::TABLE) => {
                if !self.has_one_in_table_scope(&CONTEXT) {
                    return Next::Done;
                }
                self.pop_to(&CONTEXT);
                self.pop();
                self.mode = Mode::InTable;
                Next::Again
            }
            Token::End(
                Name::BODY
                | Name::CAPTION
                | Name::COL
                | Name::COLGROUP
                | Name::HTML
                | Name::TD
                | Name::TH
                | Name::TR,
            ) => Next::Done,
            _ => self.in_table(token),
        }
    }

    fn close_row(&mut self) -> bool {
        let has_row = self.has_in_table_scope(Name::TR);
        if has_row {
            self.pop_to(&[Name::TR]);
            self.pop();
            self.mode = Mode::InTableBody;
        }
        has_row
    }

    /// HTML §13.2.6.4.14 The "in row" insertion mode
    #[inline(never)]
    pub fn in_row(&mut self, token: Token) -> Next {
        match token {
            Token::Start(tag @ (Name::TH | Name::TD)) => {
                self.pop_to(&[Name::TR]);
                self.insert_html(tag);
                self.mode = Mode::InCell;
                self.insert_marker();
                return Next::Done;
            }
            Token::End(Name::TR) => {
                self.close_row();
                return Next::Done;
            }
            Token::End(tag @ (Name::TBODY | Name::TFOOT | Name::THEAD)) => {
                if !self.has_in_table_scope(tag) {
                    return Next::Done;
                }
            }
            Token::End(Name::TABLE) => {}
            Token::Start(tag) if is_table_part(tag) => {}
            Token::End(
                Name::BODY
                | Name::CAPTION
                | Name::COL
                | Name::COLGROUP
                | Name::HTML
                | Name::TD
                | Name::TH,
            ) => return Next::Done,
            _ => return self.in_table(token),
        }
        if self.close_row() {
            Next::Again
        } else {
            Next::Done
        }
    }

    fn close_cell(&mut self) {
        self.imply_end_tags(Name::EMPTY);
        self.pop_until(&[Name::TD, Name::TH]);
        self.clear_formatting();
        self.mode = Mode::InRow;
    }

    /// HTML §13.2.6.4.15 The "in cell" insertion mode
    #[inline(never)]
    pub fn in_cell(&mut self, token: Token) -> Next {
        match token {
            Token::End(tag @ (Name::TD | Name::TH)) => {
                if self.has_in_table_scope(tag) {
                    self.imply_end_tags(Name::EMPTY);
                    self.pop_until(&[tag]);
                    self.clear_formatting();
                    self.mode = Mode::InRow;
                }
                Next::Done
            }
            Token::Start(tag) if is_table_part(tag) => {
                self.close_cell();
                Next::Again
            }
            Token::End(Name::BODY | Name::CAPTION | Name::COL | Name::COLGROUP | Name::HTML) => {
                Next::Done
            }
            Token::End(
                tag @ (Name::TABLE | Name::TBODY | Name::TFOOT | Name::THEAD | Name::TR),
            ) => {
                if !self.has_in_table_scope(tag) {
                    return Next::Done;
                }
                self.close_cell();
                Next::Again
            }
            _ => self.in_body(token),
        }
    }

    /// HTML §13.2.6.4.16 The "in template" insertion mode
    #[inline(never)]
    pub fn in_template(&mut self, token: Token) -> Next {
        let mode = match token {
            Token::Start(tag) => match tag {
                // Chrome 159 gives base, basefont, bgsound, noframes and title to "any other start tag", so that cells behind
                // them are ignored; the standard has them here.
                Name::LINK | Name::META | Name::SCRIPT | Name::STYLE | Name::TEMPLATE => {
                    return self.head_element(tag);
                }
                Name::CAPTION | Name::COLGROUP | Name::TBODY | Name::TFOOT | Name::THEAD => {
                    Mode::InTable
                }
                Name::COL => Mode::InColumnGroup,
                Name::TR => Mode::InTableBody,
                Name::TD | Name::TH => Mode::InRow,
                _ => Mode::InBody,
            },
            Token::End(Name::TEMPLATE) => return self.end_template(),
            Token::End(_) => return Next::Done,
            _ => return self.in_body(token),
        };
        self.pop_template_mode();
        self.template_modes = std::mem::take(&mut self.template_modes).push(self.mem, mode as u8);
        self.mode = mode;
        Next::Again
    }

    /// The end-of-file token by the rules of "in template".
    pub fn end_in_template(&mut self) -> Next {
        if !self.has_template() {
            self.stop();
            return Next::Done;
        }
        self.close_template();
        Next::Again
    }

    /// HTML §13.2.6.4.17 The "after body" insertion mode
    #[inline(never)]
    pub fn after_body(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => {
                let html = self.node(0);
                self.insert_data(token, Some(html))
            }
            Token::Doctype => Next::Done,
            Token::Start(Name::HTML) => self.html_again(),
            Token::End(Name::HTML) => {
                if self.context.is_none() {
                    self.mode = Mode::AfterAfterBody;
                }
                Next::Done
            }
            Token::Eof => {
                self.stop();
                Next::Done
            }
            _ => {
                self.mode = Mode::InBody;
                Next::Again
            }
        }
    }

    /// HTML §13.2.6.4.18 The "in frameset" insertion mode
    #[inline(never)]
    pub fn in_frameset(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => return self.insert_data(token, None),
            Token::Start(Name::HTML) => return self.html_again(),
            Token::Start(Name::FRAMESET) => {
                self.insert_html(Name::FRAMESET);
            }
            Token::End(Name::FRAMESET) if self.open.len() > 1 => {
                self.pop();
                if self.context.is_none() && !self.is_current(Name::FRAMESET) {
                    self.mode = Mode::AfterFrameset;
                }
            }
            Token::Start(Name::FRAME) => self.insert_void(Name::FRAME),
            Token::Start(Name::NOFRAMES) => return self.head_element(Name::NOFRAMES),
            Token::Eof => self.stop(),
            _ => {}
        }
        Next::Done
    }

    /// HTML §13.2.6.4.19 The "after frameset" insertion mode
    #[inline(never)]
    pub fn after_frameset(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => return self.insert_data(token, None),
            Token::Start(Name::HTML) => return self.html_again(),
            Token::End(Name::HTML) => self.mode = Mode::AfterAfterFrameset,
            Token::Start(Name::NOFRAMES) => return self.head_element(Name::NOFRAMES),
            Token::Eof => self.stop(),
            _ => {}
        }
        Next::Done
    }

    /// HTML §13.2.6.4.20 The "after after body" insertion mode
    #[inline(never)]
    pub fn after_after_body(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => {
                self.insert_data(token, Some(self.document))
            }
            Token::Doctype => Next::Done,
            Token::Start(Name::HTML) => self.html_again(),
            Token::Eof => {
                self.stop();
                Next::Done
            }
            _ => {
                self.mode = Mode::InBody;
                Next::Again
            }
        }
    }

    /// HTML §13.2.6.4.21 The "after after frameset" insertion mode
    #[inline(never)]
    pub fn after_after_frameset(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => {
                return self.insert_data(token, Some(self.document));
            }
            Token::Start(Name::HTML) => return self.html_again(),
            Token::Start(Name::NOFRAMES) => return self.head_element(Name::NOFRAMES),
            Token::Eof => self.stop(),
            _ => {}
        }
        Next::Done
    }

    /// HTML §13.2.4.1 "reset the insertion mode appropriately"
    #[inline(never)]
    pub fn reset_mode(&mut self) {
        for at in (0..self.open.len()).rev() {
            self.walked += 1;
            let is_last = at == 0;
            let name = if is_last && !self.context.is_none() {
                self.mem.get(self.context).name()
            } else {
                self.name(at)
            };
            let mode = match name.local() {
                _ if !name.is_html() => None,
                Name::TD | Name::TH if !is_last => Some(Mode::InCell),
                Name::TR => Some(Mode::InRow),
                Name::TBODY | Name::THEAD | Name::TFOOT => Some(Mode::InTableBody),
                Name::CAPTION => Some(Mode::InCaption),
                Name::COLGROUP => Some(Mode::InColumnGroup),
                Name::TABLE => Some(Mode::InTable),
                Name::TEMPLATE => {
                    let last = self.template_modes.len() - 1;
                    self.template_modes.get(self.mem, last).map(Mode::of)
                }
                Name::HEAD if !is_last => Some(Mode::InHead),
                Name::BODY => Some(Mode::InBody),
                Name::FRAMESET => Some(Mode::InFrameset),
                Name::HTML if self.head.is_none() => Some(Mode::BeforeHead),
                Name::HTML => Some(Mode::AfterHead),
                _ => None,
            };
            if let Some(mode) = mode {
                self.mode = mode;
                return;
            }
        }
        self.mode = Mode::InBody;
    }

    /// The document whose mode the parser goes by: in a fragment that of its context, though it go into a template's contents.
    pub fn mode_document(&self) -> Ref<Node> {
        let context = self.context.some();
        context.map_or(self.document, |context| self.mem.get(context).owner())
    }

    /// HTML §13.4 Parsing HTML fragments, from the step that sets the tokenizer's state on. The node that stands for the html
    /// element is a fragment that goes by its name, so what the parser makes need not be moved into one.
    pub fn begin_fragment(&mut self) {
        let name = self.mem.get(self.context).name();
        if name.is_html() {
            self.state = match name.local() {
                Name::TITLE | Name::TEXTAREA => State::RcData,
                Name::STYLE | Name::XMP | Name::IFRAME | Name::NOEMBED | Name::NOFRAMES => {
                    State::RawText
                }
                Name::SCRIPT => State::ScriptData,
                Name::NOSCRIPT if self.has(flag::SCRIPTING) => State::RawText,
                Name::PLAINTEXT => State::PlainText,
                _ => State::Data,
            };
        }
        let html = QName::html(Name::HTML);
        let document = self.document;
        self.root = node::fragment(self.mem, document, html);
        self.push(self.root, html);
        if name == TEMPLATE {
            self.template_modes =
                std::mem::take(&mut self.template_modes).push(self.mem, Mode::InTemplate as u8);
        }
        self.reset_mode();
        let mut form = self.context;
        while let Some(node) = form.some() {
            let node = self.mem.get(node);
            if node.name() == QName::html(Name::FORM) {
                break;
            }
            form = node.parent();
        }
        self.form = form;
    }

    /// HTML §13.2.6.4.7, a start tag whose tag name is "html", which every mode gives to these rules: the html element takes
    /// the attributes it has not.
    pub fn html_again(&mut self) -> Next {
        if !self.has_template() {
            let html = self.node(0);
            self.add_attributes(html);
        }
        Next::Done
    }

    pub fn add_attributes(&mut self, node: Ref<Node>) {
        // The root of a fragment is no element, and nobody sees it.
        if !self.mem.get(node).is_a(Kind::Element) {
            return;
        }
        let tag = self.mem.get(node).name().local();
        let new = self.html_attributes(tag);
        let new: Vec<_> = renderer_dom::Attributes::all(self.mem, new).collect();
        for (name, value) in new {
            let old = node::attributes(self.mem, node);
            // Chrome 159 leaves out a nonce, which markup that hangs open would have taken from the element behind it.
            let is_nonce = self.store.name("nonce") == name.local();
            if !is_nonce && renderer_dom::Attributes::find(self.mem, old, name).is_none() {
                renderer_dom::attributes::set(self.store, self.mem, node, name, value);
            }
        }
    }

    fn html_attributes(&mut self, tag: Name) -> Ref<renderer_dom::Attributes> {
        let all =
            renderer_dom::Attributes::of(self.mem, &self.attributes, *self.more_attributes, false);
        self.allowed(QName::html(tag), all, false)
    }

    /// Inserts a marker at the end of the list of active formatting elements.
    pub fn insert_marker(&mut self) {
        self.formatting =
            std::mem::take(&mut self.formatting).extend(self.mem, [Value::HOLE, Value::HOLE]);
    }

    /// HTML §13.2.4.3 "clear the list of active formatting elements up to the last marker"
    pub fn clear_formatting(&mut self) {
        self.settled = false;
        let mut length = self.formatting.len();
        while length > 0 {
            length -= 2;
            self.walked += 1;
            if self.formatting.get(self.mem, length) == Some(Value::HOLE) {
                break;
            }
        }
        self.formatting = if length == 0 {
            List::default()
        } else {
            std::mem::take(&mut self.formatting).cut(self.mem, length)
        };
    }
}

/// The start tags that "in body" and other modes give to the rules of "in head".
pub fn is_head_tag(tag: Name) -> bool {
    matches!(
        tag,
        Name::BASE
            | Name::BASEFONT
            | Name::BGSOUND
            | Name::LINK
            | Name::META
            | Name::NOFRAMES
            | Name::SCRIPT
            | Name::STYLE
            | Name::TEMPLATE
            | Name::TITLE
    )
}

fn is_table_part(tag: Name) -> bool {
    matches!(
        tag,
        Name::CAPTION
            | Name::COL
            | Name::COLGROUP
            | Name::TBODY
            | Name::TD
            | Name::TFOOT
            | Name::TH
            | Name::THEAD
            | Name::TR
    )
}
