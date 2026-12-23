//! The part of XML 1.0 settings files are written in: elements, attributes, text, the five entities and character references.
//! A document type is passed over, its declarations unread, so an entity of its own is an error. The files are the person's
//! system's, and still input: a malformed one is refused with where and why.

/// The deepest an element may be in others: fontconfig's own files go nine deep.
const DEPTH_MAX: usize = 64;

#[derive(Debug, PartialEq, Eq)]
pub enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Element {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub inside: Vec<Node>,
}

impl Element {
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// The text directly in it, as it stands.
    pub fn text(&self) -> String {
        self.inside
            .iter()
            .filter_map(|n| match n {
                Node::Text(t) => Some(t.as_str()),
                Node::Element(_) => None,
            })
            .collect()
    }

    pub fn elements(&self) -> impl Iterator<Item = &Element> {
        self.inside.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
    }
}

struct Reader<'a> {
    s: &'a str,
    at: usize,
}

type Read<T> = Result<T, String>;

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

fn is_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | ':' | '-' | '.')
}

impl<'a> Reader<'a> {
    fn rest(&self) -> &'a str {
        &self.s[self.at..]
    }

    fn fail<T>(&self, why: &str) -> Read<T> {
        let line = self.s[..self.at].bytes().filter(|&b| b == b'\n').count() + 1;
        Err(format!("line {line}: {why}"))
    }

    fn take(&mut self, what: &str) -> bool {
        let here = self.rest().starts_with(what);
        if here {
            self.at += what.len();
        }
        here
    }

    fn take_while(&mut self, of: impl Fn(char) -> bool) -> &'a str {
        let rest = self.rest();
        let n = rest.find(|c| !of(c)).unwrap_or(rest.len());
        self.at += n;
        &rest[..n]
    }

    /// Up to `end`, which it passes.
    fn until(&mut self, end: &str, what: &str) -> Read<&'a str> {
        let rest = self.rest();
        match rest.find(end) {
            Some(n) => {
                self.at += n + end.len();
                Ok(&rest[..n])
            }
            None => self.fail(&format!("{what} that does not end")),
        }
    }

    /// Text with its references as what they stand for (§4.1 "Character and Entity References").
    fn resolved(&self, s: &str) -> Read<String> {
        let mut out = String::new();
        let mut rest = s;
        while let Some(n) = rest.find('&') {
            out.push_str(&rest[..n]);
            let Some((name, after)) = rest[n + 1..].split_once(';') else {
                return self.fail("a reference that does not end");
            };
            let c = match name {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "amp" => Some('&'),
                "apos" => Some('\''),
                "quot" => Some('"'),
                _ => name.strip_prefix('#').and_then(|n| {
                    let code = match n.strip_prefix('x') {
                        Some(hex) => u32::from_str_radix(hex, 16),
                        None => n.parse(),
                    };
                    code.ok().and_then(char::from_u32).filter(|c| *c != '\0')
                }),
            };
            match c {
                Some(c) => out.push(c),
                None => return self.fail("a reference to no character this reader has"),
            }
            rest = after;
        }
        out.push_str(rest);
        // §2.11 "End-of-Line Handling".
        Ok(out.replace("\r\n", "\n").replace('\r', "\n"))
    }

    /// Comments, instructions, blanks and a document type between elements.
    fn pass_misc(&mut self) -> Read<()> {
        loop {
            self.take_while(is_space);
            if self.take("<!--") {
                self.until("-->", "a comment")?;
            } else if self.take("<?") {
                self.until("?>", "an instruction")?;
            } else if self.take("<!DOCTYPE") {
                let mut inside = false;
                loop {
                    match self.rest().chars().next() {
                        Some('[') => inside = true,
                        Some(']') => inside = false,
                        Some('>') if !inside => {
                            self.at += 1;
                            break;
                        }
                        Some(q @ ('"' | '\'')) => {
                            self.at += 1;
                            self.until(&q.to_string(), "a string")?;
                            continue;
                        }
                        Some(_) => {}
                        None => return self.fail("a document type that does not end"),
                    }
                    self.at += self.rest().chars().next().map_or(0, char::len_utf8);
                }
            } else {
                return Ok(());
            }
        }
    }

    fn name(&mut self) -> Read<String> {
        let name = self.take_while(is_name);
        if name.is_empty() {
            return self.fail("no name where one stands");
        }
        Ok(name.to_owned())
    }

    /// An element past its `<`.
    fn element(&mut self, depth: usize) -> Read<Element> {
        if depth == DEPTH_MAX {
            return self.fail("elements in one another deeper than settings go");
        }
        let name = self.name()?;
        let mut attributes = Vec::new();
        loop {
            self.take_while(is_space);
            if self.take("/>") {
                return Ok(Element {
                    name,
                    attributes,
                    inside: Vec::new(),
                });
            }
            if self.take(">") {
                break;
            }
            let attribute = self.name()?;
            self.take_while(is_space);
            if !self.take("=") {
                return self.fail("an attribute with no value");
            }
            self.take_while(is_space);
            let quote = match self.rest().chars().next() {
                Some(q @ ('"' | '\'')) => q.to_string(),
                _ => return self.fail("an attribute's value with no quotes"),
            };
            self.at += 1;
            let value = self.until(&quote, "an attribute's value")?;
            attributes.push((attribute, self.resolved(value)?));
        }
        let mut inside = Vec::new();
        loop {
            let text = self.take_while(|c| c != '<');
            if !text.is_empty() {
                inside.push(Node::Text(self.resolved(text)?));
            }
            if self.take("</") {
                if self.name()? != name {
                    return self.fail(&format!("the end of another element than <{name}>"));
                }
                self.take_while(is_space);
                if !self.take(">") {
                    return self.fail("an end tag that does not end");
                }
                return Ok(Element {
                    name,
                    attributes,
                    inside,
                });
            }
            if self.take("<!--") {
                self.until("-->", "a comment")?;
            } else if self.take("<![CDATA[") {
                let text = self.until("]]>", "a CDATA section")?;
                inside.push(Node::Text(text.to_owned()));
            } else if self.take("<?") {
                self.until("?>", "an instruction")?;
            } else if self.take("<") {
                inside.push(Node::Element(self.element(depth + 1)?));
            } else {
                return self.fail(&format!("the file ends in <{name}>"));
            }
        }
    }
}

/// The document's one element.
pub fn read(bytes: &[u8]) -> Result<Element, String> {
    let s = std::str::from_utf8(bytes).map_err(|_| "it is not UTF-8".to_owned())?;
    let mut r = Reader {
        s: s.strip_prefix('\u{feff}').unwrap_or(s),
        at: 0,
    };
    r.pass_misc()?;
    if !r.take("<") {
        return r.fail("no element");
    }
    let e = r.element(0)?;
    r.pass_misc()?;
    if !r.rest().is_empty() {
        return r.fail("more after the document's element");
    }
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settings_file() {
        let e = read(
            "\u{feff}<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"urn:>x\" [ <!ENTITY a '>'> ]>\n<!-- a > b -->\n\
             <fontconfig><a b=\"1 &amp; 2\" c='&#x41;'/><d>x&lt;<!-- y --><![CDATA[<z>]]>\r\n</d ></fontconfig>\n"
                .as_bytes(),
        )
        .expect("a document");
        assert_eq!(e.name, "fontconfig");
        let inside: Vec<&Element> = e.elements().collect();
        assert_eq!(inside[0].attribute("b"), Some("1 & 2"));
        assert_eq!(inside[0].attribute("c"), Some("A"));
        assert_eq!(inside[0].attribute("d"), None);
        assert_eq!(inside[1].text(), "x<<z>\n");
    }

    #[test]
    fn a_malformed_one_is_refused() {
        let deep = "<a>".repeat(DEPTH_MAX + 1);
        for (s, why) in [
            ("", "no element"),
            ("<a>", "ends in <a>"),
            ("<a></b>", "another element"),
            ("<a b></a>", "no value"),
            ("<a b=c></a>", "no quotes"),
            ("<a b='c></a>", "does not end"),
            ("<a>&own;</a>", "no character"),
            ("<a>&#0;</a>", "no character"),
            ("<a>&lt</a>", "does not end"),
            ("<a/><b/>", "more after"),
            ("<a><!-- </a>", "comment"),
            (&deep, "deeper"),
        ] {
            let refused = read(s.as_bytes()).expect_err(s);
            assert!(refused.contains(why), "{s}: {refused}");
        }
        assert!(read(&[b'<', 0xff]).is_err());
    }
}
