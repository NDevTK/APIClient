//! MIME Sniffing §4 MIME types, as far as their parameters are read.

/// §4.1 "MIME type record".
pub struct Mime {
    /// The type and the subtype, in lower case.
    pub essence: String,
    /// Their names in lower case.
    parameters: Vec<(String, String)>,
}

/// HTTP §5.6.2 Tokens.
fn is_token(text: &str) -> bool {
    let is_one = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
    !text.is_empty() && text.chars().all(is_one)
}

/// Fetch §2.2 "HTTP whitespace".
fn is_space(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\t' | ' ')
}

impl Mime {
    /// §4.4 "parse a MIME type".
    pub fn parse(text: &str) -> Option<Mime> {
        let text = text.trim_matches(is_space);
        let end = text.find(';').unwrap_or(text.len());
        let (essence, mut rest) = text.split_at(end);
        let essence = essence.trim_end_matches(is_space);
        let (kind, subkind) = essence.split_once('/')?;
        if !is_token(kind) || !is_token(subkind) {
            return None;
        }
        let mut parameters: Vec<(String, String)> = Vec::new();
        while let Some(behind) = rest.strip_prefix(';') {
            let behind = behind.trim_start_matches(is_space);
            let end = behind.find([';', '=']).unwrap_or(behind.len());
            let (name, behind) = behind.split_at(end);
            rest = behind;
            let Some(behind) = behind.strip_prefix('=') else {
                continue;
            };
            let value;
            (value, rest) = match behind.strip_prefix('"') {
                Some(quoted) => {
                    let (value, behind) = unquoted(quoted);
                    let end = behind.find(';').unwrap_or(behind.len());
                    (value, &behind[end..])
                }
                None => {
                    let end = behind.find(';').unwrap_or(behind.len());
                    let value = behind[..end].trim_end_matches(is_space);
                    if value.is_empty() {
                        rest = &behind[end..];
                        continue;
                    }
                    (value.to_owned(), &behind[end..])
                }
            };
            let name = name.to_ascii_lowercase();
            // "HTTP quoted-string token code points".
            let is_said = |c: char| matches!(c, '\t' | ' '..='~' | '\u{80}'..='\u{FF}');
            let is_new = parameters.iter().all(|of| of.0 != name);
            if is_token(&name) && value.chars().all(is_said) && is_new {
                parameters.push((name, value));
            }
        }
        Some(Mime {
            essence: essence.to_ascii_lowercase(),
            parameters,
        })
    }

    pub fn parameter(&self, name: &str) -> Option<&str> {
        let found = self.parameters.iter().find(|of| of.0 == name);
        found.map(|of| &of.1[..])
    }

    /// §4.6 "HTML MIME type" and "XML MIME type".
    pub fn is_html(&self) -> bool {
        self.essence == "text/html"
    }

    pub fn is_xml(&self) -> bool {
        self.essence.ends_with("+xml")
            || matches!(&self.essence[..], "text/xml" | "application/xml")
    }
}

/// Fetch §2.2 "collect an HTTP quoted string", behind its first quote: its value, and what stands behind it.
fn unquoted(text: &str) -> (String, &str) {
    let (mut value, mut all) = (String::new(), text.char_indices());
    while let Some((at, c)) = all.next() {
        match c {
            '"' => return (value, &text[at + 1..]),
            '\\' => value.push(all.next().map_or('\\', |next| next.1)),
            c => value.push(c),
        }
    }
    (value, "")
}
