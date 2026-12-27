//! HTML §13.2.6.5 The rules for parsing tokens in foreign content.

use crate::kinds::{self, TEMPLATE};
use crate::names::lower;
use crate::state::{Step, flag};
use crate::tree::{Next, Token};
use renderer_content::store::Name;
use renderer_dom::node;
use renderer_dom::{QName, Space, Tree as _, flag as node_flag};

/// The HTML start tags that end foreign content.
fn breaks_out(tag: Name) -> bool {
    type N = Name;
    #[rustfmt::skip]
    let breaks = matches!(tag,
        N::B | N::BIG | N::BLOCKQUOTE | N::BODY | N::BR | N::CENTER | N::CODE | N::DD | N::DIV | N::DL | N::DT | N::EM
        | N::EMBED | N::H1 | N::H2 | N::H3 | N::H4 | N::H5 | N::H6 | N::HEAD | N::HR | N::I | N::IMG | N::LI | N::LISTING
        | N::MENU | N::META | N::NOBR | N::OL | N::P | N::PRE | N::RUBY | N::S | N::SMALL | N::SPAN | N::STRONG | N::STRIKE
        | N::SUB | N::SUP | N::TABLE | N::TT | N::U | N::UL | N::VAR);
    breaks
}

impl Step<'_> {
    pub fn foreign(&mut self, token: Token) -> Next {
        match token {
            Token::Comment(_) | Token::Instruction(..) => self.insert_data(token, None),
            Token::Doctype => Next::Done,
            Token::Start(tag) => {
                let is_font = tag == Name::FONT
                    && [Name::COLOR, Name::FACE, Name::SIZE]
                        .iter()
                        .any(|name| self.token_value(*name).is_some());
                if breaks_out(tag) || is_font {
                    self.break_out();
                    return self.html_rules(token);
                }
                self.foreign_start(tag)
            }
            Token::End(Name::BR | Name::P) => {
                self.break_out();
                self.html_rules(token)
            }
            Token::End(tag) => self.foreign_end(tag),
            Token::Eof => unreachable!("the end of the file goes by the insertion mode"),
        }
    }

    /// Pops until the current node takes HTML.
    fn break_out(&mut self) {
        loop {
            let name = self.current_name;
            let takes_html = self.mem.get(self.current).has(node_flag::HTML_INSIDE);
            if name.is_html()
                || kinds::is_text_point(name)
                || kinds::is_svg_point(name)
                || takes_html
            {
                return;
            }
            self.pop();
        }
    }

    fn foreign_start(&mut self, tag: Name) -> Next {
        let context = if self.open.len() == 1 && !self.context.is_none() {
            self.context
        } else {
            self.current
        };
        let name = match self.mem.get(context).name().space() {
            Space::Svg => QName::svg(self.names.svg_element(tag)),
            space => QName::new(space, tag),
        };
        let node = self.insert_token(name);
        self.set(flag::TEXT_BEGINS, name == QName::svg(Name::SCRIPT));
        if self.has(flag::SELF_CLOSING) {
            self.pop();
            self.tell_style(node);
            if name == QName::svg(Name::SCRIPT) {
                self.stop_for_script(node);
            }
        }
        Next::Done
    }

    fn foreign_end(&mut self, tag: Name) -> Next {
        if tag == Name::SCRIPT && self.current_name == QName::svg(Name::SCRIPT) {
            let node = self.current;
            self.pop();
            self.stop_for_script(node);
            return Next::Done;
        }
        let mut at = self.open.len() - 1;
        loop {
            let name = self.name(at);
            self.walked += 1;
            if at < self.open.len() - 1 && name.is_html() {
                return self.html_rules(Token::End(tag));
            }
            if name == TEMPLATE {
                return if tag == Name::TEMPLATE {
                    self.end_template()
                } else {
                    Next::Done
                };
            }
            if at == 0 {
                return Next::Done;
            }
            if self.is_lowercase_of(tag, name.local()) {
                let own = self.open.get(self.mem, at).expect("it was just seen");
                while self.open.len() > at {
                    self.pop();
                }
                self.tell_style(node::of_value(own));
                return Next::Done;
            }
            at -= 1;
        }
    }

    /// Whether `name` in ASCII lowercase is `tag`.
    fn is_lowercase_of(&self, tag: Name, name: Name) -> bool {
        tag == name || {
            let (tag, name) = (self.store.text(tag), self.store.text(name));
            tag.len() == name.len() && tag.units().eq(name.units().map(lower))
        }
    }
}
