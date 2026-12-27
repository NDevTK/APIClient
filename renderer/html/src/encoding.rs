//! HTML §13.2.3.2 "Determining the character encoding" of the bytes that come, as Chrome 159 does it: the byte order mark, the header, what the
//! bytes say of themselves, the document around, and what is taken where nothing says it. A document's own `meta` counts as far as its head
//! goes, or in the first 1024 bytes, and nothing changes the encoding afterwards: §13.2.3.4 "Changing the encoding while parsing" is not in
//! Chrome.
//!
//! Residual: Chrome guesses the encoding of a text that says none and has bytes beyond ASCII by how often pairs of them come in each
//! (compact_enc_det), and names windows-1251 or Shift_JIS so. The diff that builds its tables and its scores answers in the place of
//! windows-1252; until then an old page without a charset shows Latin letters for its own.

use encoding::Encoding;
use mime_sniff::Comes;

/// What the bytes are of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Html,
    Xml,
    Css,
    Json,
    /// Any other text.
    Text,
}

impl From<Comes> for Kind {
    fn from(of: Comes) -> Kind {
        match of {
            Comes::Html => Kind::Html,
            Comes::Xml => Kind::Xml,
            Comes::Json => Kind::Json,
            Comes::Text => Kind::Text,
            Comes::Picture => unreachable!("a picture is no text"),
        }
    }
}

/// Bytes of a document that are looked at for its `meta` whatever stands in them.
const ALWAYS: usize = 1024;

/// The encoding of `bytes`, all of what came, and how many of them are its mark. `header`: the charset of the Content-Type, or of whoever asked.
/// `around`: that of the document around one of the same origin, or of the document that a sheet or a script is for.
pub fn of(
    bytes: &[u8],
    kind: Kind,
    header: Option<Encoding>,
    around: Option<Encoding>,
) -> (Encoding, usize) {
    if let Some(found) = Encoding::of_mark(bytes) {
        return found;
    }
    // Whatever names itself so in ASCII is not of units of two bytes.
    let said = |label: &str| Encoding::of_label(label).map(Encoding::output);
    let own = || match kind {
        Kind::Css => said(css(bytes)?),
        Kind::Html => meta(bytes).or_else(|| xml(bytes)),
        Kind::Xml => xml(bytes),
        Kind::Json | Kind::Text => None,
    };
    let otherwise = match kind {
        // Chrome 159 does not ask who is around these.
        Kind::Xml | Kind::Json => Encoding::UTF_8,
        _ => around.unwrap_or(Encoding::WINDOWS_1252),
    };
    (header.or_else(own).unwrap_or(otherwise), 0)
}

/// Whether `of` finds the same whatever comes behind these bytes. Chrome 159 waits for as much of a document before it shows any.
pub fn is_settled(bytes: &[u8], kind: Kind, header: Option<Encoding>) -> bool {
    // A mark has no more than three bytes.
    if bytes.len() < 3 {
        return false;
    }
    let is_said = header.is_some() || Encoding::of_mark(bytes).is_some();
    is_said
        || match kind {
            Kind::Html => {
                let mut tags = Tags::of(bytes);
                meta_of(&mut tags).is_some() || tags.is_over
            }
            Kind::Xml => !bytes.starts_with(b"<?x") || bytes.contains(&b'>'),
            Kind::Css => bytes.len() > ALWAYS,
            Kind::Json | Kind::Text => true,
        }
}

/// The text of the bytes in the encoding that `of` finds.
pub fn text(
    bytes: &[u8],
    kind: Kind,
    header: Option<Encoding>,
    around: Option<Encoding>,
) -> (Vec<u16>, Encoding) {
    let (encoding, mark) = of(bytes, kind, header, around);
    let mut units = Vec::with_capacity(bytes.len());
    encoding::Decoder::new(encoding).decode(&bytes[mark..], true, &mut units);
    (units, encoding)
}

/// css-syntax-3 §3.2 "determine the fallback encoding": the label of an `@charset` rule that is written in this one way.
fn css(bytes: &[u8]) -> Option<&str> {
    let rest = bytes.strip_prefix(b"@charset \"")?;
    let end = rest.iter().take(ALWAYS).position(|byte| *byte == b'"')?;
    (rest.get(end + 1) == Some(&b';')).then(|| std::str::from_utf8(&rest[..end]).ok())?
}

/// Of an XML declaration, which an HTML document may have too, and of the `<?x` of one in units of two bytes.
fn xml(bytes: &[u8]) -> Option<Encoding> {
    if bytes.starts_with(b"<\0?\0x\0") {
        return Some(Encoding::UTF_16LE);
    }
    if bytes.starts_with(b"\0<\0?\0x") {
        return Some(Encoding::UTF_16BE);
    }
    let rest = bytes.strip_prefix(b"<?xml")?;
    let rest = &rest[..rest.iter().position(|byte| *byte == b'>')?];
    let at = rest.windows(8).position(|word| word == b"encoding")?;
    let rest = past_spaces(&rest[at + 8..]).strip_prefix(b"=")?;
    let (quote, rest) = past_spaces(rest).split_first()?;
    if !matches!(quote, b'"' | b'\'') {
        return None;
    }
    let label = &rest[..rest.iter().position(|byte| byte == quote)?];
    Encoding::of_label(std::str::from_utf8(label).ok()?).map(Encoding::output)
}

fn past_spaces(bytes: &[u8]) -> &[u8] {
    let count = bytes.iter().take_while(|byte| **byte <= b' ').count();
    &bytes[count..]
}

/// The first `meta` element that names an encoding, among those of the head and of the first bytes.
fn meta(bytes: &[u8]) -> Option<Encoding> {
    meta_of(&mut Tags::of(bytes))
}

fn meta_of(tags: &mut Tags<'_>) -> Option<Encoding> {
    while let Some(tag) = tags.next() {
        let name = &tag.name[..];
        if name == b"meta" && !tag.is_end {
            // Chrome 159 and the standard have the same two exceptions.
            let found = named(&tag.attributes).and_then(|label| Encoding::of_label(&label));
            match found {
                Some(Encoding::X_USER_DEFINED) => return Some(Encoding::WINDOWS_1252),
                Some(found) => return Some(found.output()),
                None => {}
            }
        }
        tags.is_head &= matches!(
            name,
            b"script" | b"noscript" | b"style" | b"link" | b"meta" | b"object" | b"title" | b"base"
        ) || !tag.is_end && matches!(name, b"html" | b"head");
        if !tag.is_end {
            tags.skips_text_of(name);
        }
    }
    None
}

/// The label that the attributes of a `meta` give: that of `charset`, or the one in `content` beside the `http-equiv` that says it is one.
fn named(attributes: &[(Vec<u8>, Vec<u8>)]) -> Option<String> {
    let text = |bytes: &[u8]| {
        bytes
            .iter()
            .map(|byte| char::from(*byte))
            .collect::<String>()
    };
    let get = |name: &[u8]| {
        attributes
            .iter()
            .find(|of| of.0 == name)
            .map(|of| text(&of.1))
    };
    if let Some(charset) = get(b"charset") {
        return Some(charset);
    }
    let is_type = get(b"http-equiv")?.eq_ignore_ascii_case("content-type");
    is_type.then(|| extracted(&get(b"content")?))?
}

/// HTML §2.4.2 "extracting a character encoding from a meta element".
fn extracted(content: &str) -> Option<String> {
    let is_space = |c: char| matches!(c, '\t' | '\n' | '\x0C' | '\r' | ' ');
    let lower = content.to_ascii_lowercase();
    let mut from = 0;
    loop {
        from += lower.get(from..)?.find("charset")? + 7;
        let rest = content[from..].trim_start_matches(is_space);
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start_matches(is_space);
        return match rest.chars().next()? {
            quote @ ('"' | '\'') => rest[1..].split_once(quote).map(|of| of.0.to_owned()),
            _ => rest
                .split(|c| is_space(c) || c == ';')
                .next()
                .map(str::to_owned),
        };
    }
}

struct Tag {
    name: Vec<u8>,
    is_end: bool,
    /// The first of each name, in small letters.
    attributes: Vec<(Vec<u8>, Vec<u8>)>,
}

/// The tags of a document's bytes: HTML §13.2.5 Tokenization, as far as it says where they are.
struct Tags<'a> {
    bytes: &'a [u8],
    at: usize,
    /// Whether nothing came that no head has. Behind that only what starts in the first bytes is looked at.
    is_head: bool,
    /// Whether it came to that end, and not to the end of the bytes.
    is_over: bool,
}

const SPACES: &[u8] = b"\t\n\x0C\r ";

impl Tags<'_> {
    fn of(bytes: &[u8]) -> Tags<'_> {
        Tags {
            bytes,
            at: 0,
            is_head: true,
            is_over: false,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    /// Goes behind the next of these bytes, or to the end.
    fn passes(&mut self, end: &[u8]) {
        let found = self.bytes[self.at..]
            .windows(end.len())
            .position(|of| of == end);
        self.at = found.map_or(self.bytes.len(), |found| self.at + found + end.len());
    }

    fn next(&mut self) -> Option<Tag> {
        loop {
            self.passes(b"<");
            if !self.is_head && self.at > ALWAYS {
                self.is_over = true;
                return None;
            }
            let is_end = self.peek()? == b'/';
            let rest = &self.bytes[self.at..];
            if rest.starts_with(b"!--") {
                // `<!-->` and `<!--->` are whole.
                self.at += 2;
                let is_whole = rest[3..].starts_with(b">") || rest[3..].starts_with(b"->");
                self.passes(if is_whole { b">" } else { b"-->" });
                continue;
            }
            self.at += usize::from(is_end);
            match self.peek()? {
                first if first.is_ascii_alphabetic() => {}
                b'!' | b'?' => {
                    self.passes(b">");
                    continue;
                }
                _ if is_end => {
                    self.passes(b">");
                    continue;
                }
                _ => continue,
            }
            let name = self.word(b"/>");
            let mut attributes: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            while let Some(attribute) = self.attribute()? {
                if attributes.iter().all(|of| of.0 != attribute.0) {
                    attributes.push(attribute);
                }
            }
            return Some(Tag {
                name,
                is_end,
                attributes,
            });
        }
    }

    /// The bytes up to a space or one of these, in small letters.
    fn word(&mut self, ends: &[u8]) -> Vec<u8> {
        let is_end = |byte: &u8| SPACES.contains(byte) || ends.contains(byte);
        let rest = &self.bytes[self.at..];
        let word = &rest[..rest.iter().position(is_end).unwrap_or(rest.len())];
        self.at += word.len();
        word.to_ascii_lowercase()
    }

    fn skips(&mut self, these: &[u8]) {
        while self
            .peek()
            .is_some_and(|byte| these.contains(&byte) || SPACES.contains(&byte))
        {
            self.at += 1;
        }
    }

    /// The next attribute of the tag, or none at its end, behind which it goes; and none of the tag where the bytes end inside it.
    #[allow(clippy::type_complexity)]
    fn attribute(&mut self) -> Option<Option<(Vec<u8>, Vec<u8>)>> {
        self.skips(b"/");
        if self.peek()? == b'>' {
            self.at += 1;
            return Some(None);
        }
        // A `=` at the front is part of the name.
        let first = self.at;
        self.at += 1;
        self.word(b"/>=");
        let name = self.bytes[first..self.at].to_ascii_lowercase();
        self.skips(b"");
        if self.peek()? != b'=' {
            return Some(Some((name, Vec::new())));
        }
        self.at += 1;
        self.skips(b"");
        let value = match self.peek()? {
            quote @ (b'"' | b'\'') => {
                self.at += 1;
                let from = self.at;
                self.passes(&[quote]);
                self.peek()?;
                self.bytes[from..self.at - 1].to_vec()
            }
            b'>' => Vec::new(),
            _ => {
                let from = self.at;
                self.word(b">");
                self.bytes[from..self.at].to_vec()
            }
        };
        Some(Some((name, value)))
    }

    /// Goes to the end tag of an element whose content is a text: §13.2.6.4.4 The "in head" insertion mode, and those of the body like it.
    fn skips_text_of(&mut self, name: &[u8]) {
        let is_text = matches!(
            name,
            b"title"
                | b"textarea"
                | b"style"
                | b"script"
                | b"xmp"
                | b"iframe"
                | b"noembed"
                | b"noframes"
        );
        if name == b"plaintext" {
            self.at = self.bytes.len();
        }
        while is_text && self.at < self.bytes.len() {
            self.passes(b"</");
            let rest = &self.bytes[self.at..];
            let is_it = rest
                .get(..name.len())
                .is_some_and(|of| of.eq_ignore_ascii_case(name));
            let is_ended = rest
                .get(name.len())
                .is_none_or(|byte| SPACES.contains(byte) || b"/>".contains(byte));
            if is_it && is_ended {
                self.at -= 2;
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Kind, is_settled, of};
    use encoding::Encoding;

    /// What is settled for the beginning of a text is so for all of it.
    #[test]
    fn what_is_settled_stays() {
        let far = "x".repeat(1100);
        for (bytes, settled) in [
            ("<meta charset=windows-1251><p>".to_owned(), Some(27)),
            ("<p>a<meta charset=windows-1251>".to_owned(), Some(31)),
            (
                format!("<title>{far}</title><meta charset=utf-8>"),
                Some(1135),
            ),
            (format!("<p>{far}<meta charset=utf-8>"), Some(1025)),
            ("<!doctype html><p>a".to_owned(), None),
        ] {
            let all = bytes.as_bytes();
            let first = (0..=all.len()).find(|end| is_settled(&all[..*end], Kind::Html, None));
            assert_eq!(first, settled, "{:.40}", bytes);
            for end in settled.into_iter().flat_map(|first| first..=all.len()) {
                assert!(is_settled(&all[..end], Kind::Html, None));
                let found = of(&all[..end], Kind::Html, None, None);
                assert_eq!(found, of(all, Kind::Html, None, None), "{end}");
            }
        }
        assert!(!is_settled(b"<?xml encodi", Kind::Xml, None));
        assert!(is_settled(b"<rss>", Kind::Xml, None));
        assert!(is_settled(b"abc", Kind::Text, None) && !is_settled(b"ab", Kind::Text, None));
    }

    /// What Chrome 159's `document.characterSet` is for these bytes without a charset in their header.
    #[test]
    fn a_document_says_its_encoding_as_in_chrome() {
        let far = "x".repeat(3000);
        for (bytes, expected) in [
            ("<!doctype html>".to_owned(), "windows-1252"),
            ("<meta charset=windows-1251>".to_owned(), "windows-1251"),
            ("<meta charset=utf-16>".to_owned(), "UTF-8"),
            ("<meta charset=x-user-defined>".to_owned(), "windows-1252"),
            (
                "<META Http-Equiv=content-type content=\"text/html; charset=windows-1251\">"
                    .to_owned(),
                "windows-1251",
            ),
            (
                "<meta content=\"text/html; charset=windows-1251\" http-equiv='Content-Type'>"
                    .to_owned(),
                "windows-1251",
            ),
            (
                "<meta content=\"text/html; charset=windows-1251\">".to_owned(),
                "windows-1252",
            ),
            (
                format!("<head><!--{far}--><meta charset=windows-1251>"),
                "windows-1251",
            ),
            (
                format!("<head><title>{far}</title><meta charset=windows-1251>"),
                "windows-1251",
            ),
            (
                format!("<body><!--{far}--><meta charset=windows-1251>"),
                "windows-1252",
            ),
            (
                format!("<body><p>{}</p><meta charset=windows-1251>", &far[..900]),
                "windows-1251",
            ),
            (
                format!("<body><p>{}</p><meta charset=windows-1251>", &far[..1100]),
                "windows-1252",
            ),
            (
                "<!-- <meta charset=windows-1251> -->".to_owned(),
                "windows-1252",
            ),
            (
                "<script>\"<meta charset=windows-1251>\"</script>".to_owned(),
                "windows-1252",
            ),
            (
                "<title><meta charset=windows-1251></title>".to_owned(),
                "windows-1252",
            ),
            (
                "<style><meta charset=windows-1251></style>".to_owned(),
                "windows-1252",
            ),
            (
                "<noscript><meta charset=windows-1251></noscript>".to_owned(),
                "windows-1251",
            ),
            (
                "<meta charset=nope><meta charset=windows-1251>".to_owned(),
                "windows-1251",
            ),
            (
                "<?xml version=\"1.0\" encoding=\"windows-1251\"?><html>".to_owned(),
                "windows-1251",
            ),
            ("<meta charset=\"windows-1251\"".to_owned(), "windows-1252"),
        ] {
            let found = of(bytes.as_bytes(), Kind::Html, None, None).0;
            assert_eq!(found.name(), expected, "{:.80}", bytes);
        }
    }

    #[test]
    fn what_says_an_encoding_first_is_followed() {
        let named = |label| Encoding::of_label(label);
        let of = |bytes: &[u8], kind, header, around| of(bytes, kind, header, around).0.name();
        let meta = b"<meta charset=koi8-r>";
        assert_eq!(
            of(
                b"\xEF\xBB\xBF<meta charset=koi8-r>",
                Kind::Html,
                named("gbk"),
                None
            ),
            "UTF-8"
        );
        assert_eq!(of(meta, Kind::Html, named("gbk"), named("big5")), "GBK");
        assert_eq!(of(meta, Kind::Html, None, named("big5")), "KOI8-R");
        assert_eq!(of(b"<p>", Kind::Html, None, named("big5")), "Big5");
        assert_eq!(of(b"<a/>", Kind::Xml, None, named("gbk")), "UTF-8");
        assert_eq!(
            of(
                b"<?xml version='1.0' encoding = 'euc-kr' ?>",
                Kind::Xml,
                None,
                None
            ),
            "EUC-KR"
        );
        assert_eq!(of(b"<\0?\0x\0m\0", Kind::Xml, None, None), "UTF-16LE");
        assert_eq!(
            of(b"@charset \"shift_jis\";a{}", Kind::Css, None, named("gbk")),
            "Shift_JIS"
        );
        assert_eq!(
            of(b"@charset 'shift_jis';a{}", Kind::Css, None, named("gbk")),
            "GBK"
        );
        assert_eq!(of(b"@charset \"utf-16\";", Kind::Css, None, None), "UTF-8");
        assert_eq!(of(b"{}", Kind::Json, None, None), "UTF-8");
    }
}
