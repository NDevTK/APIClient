//! MIME Sniffing (WHATWG living standard), for the trusted zone, which runs it over a reply it fetched, and for the renderer: §4.4 Parsing a
//! MIME type, §4.5 Serializing a MIME type, §5.1 Interpreting the resource metadata, §5.2 Reading the resource
//! header, §6 Matching a MIME type pattern and §7 Determining the computed MIME type of a resource. Whether
//! bytes may become a program goes by the computed type, so the zone that read them is the one that computes it.
//!
//! Named residual. Not covered: §6.2's three signature algorithms (§6.2.1 MP4, §6.2.2 WebM, §6.2.3 MP3
//! without ID3); §6.2's table rows are matched. Next diff: those three algorithms. Their absence shows as a
//! media resource with no `Content-Type`, or labelled with another audio or video type, whose computed type is
//! `application/octet-stream` or its label where a browser computes `video/mp4`, `video/webm` or `audio/mpeg`.

/// §4.1 MIME type representation: a type, a subtype and an ordered parameter map, all lowercase but the values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MimeType {
    pub type_: String,
    pub subtype: String,
    pub parameters: Vec<(String, String)>,
}

/// Fetch §2.2 HTTP: HTTP whitespace.
fn http_ws(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' ')
}

/// MIME Sniffing §3: HTTP token code points (RFC 9110 tchar).
fn token_cp(c: char) -> bool {
    c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c)
}

/// §3: HTTP quoted-string token code points.
fn quoted_cp(c: char) -> bool {
    c == '\t' || (' '..='~').contains(&c) || ('\u{80}'..='\u{ff}').contains(&c)
}

/// Fetch §2.2.2 collect an HTTP quoted string, with the extract-value flag set: `chars[*pos]` is U+0022.
fn collect_quoted(chars: &[char], pos: &mut usize) -> String {
    debug_assert!(
        chars[*pos] == '"',
        "a quoted string is collected from its opening quote"
    );
    *pos += 1;
    let mut value = String::new();
    loop {
        while *pos < chars.len() && chars[*pos] != '"' && chars[*pos] != '\\' {
            value.push(chars[*pos]);
            *pos += 1;
        }
        if *pos >= chars.len() {
            break;
        }
        let quote_or_backslash = chars[*pos];
        *pos += 1;
        if quote_or_backslash == '\\' {
            if *pos >= chars.len() {
                value.push('\\');
                break;
            }
            value.push(chars[*pos]);
            *pos += 1;
        } else {
            break;
        }
    }
    value
}

impl MimeType {
    /// §4.4 Parsing a MIME type; None is failure.
    pub fn parse(input: &str) -> Option<MimeType> {
        let chars: Vec<char> = input.trim_matches(http_ws).chars().collect();
        let mut pos = 0;
        let collect = |pos: &mut usize, stop: &dyn Fn(char) -> bool| {
            let start = *pos;
            while *pos < chars.len() && !stop(chars[*pos]) {
                *pos += 1;
            }
            chars[start..*pos].iter().collect::<String>()
        };
        let type_ = collect(&mut pos, &|c| c == '/');
        if type_.is_empty() || !type_.chars().all(token_cp) || pos >= chars.len() {
            return None;
        }
        pos += 1;
        let subtype = collect(&mut pos, &|c| c == ';');
        let subtype = subtype.trim_end_matches(http_ws).to_owned();
        if subtype.is_empty() || !subtype.chars().all(token_cp) {
            return None;
        }
        let mut m = MimeType {
            type_: type_.to_ascii_lowercase(),
            subtype: subtype.to_ascii_lowercase(),
            parameters: Vec::new(),
        };
        while pos < chars.len() {
            pos += 1;
            collect(&mut pos, &|c| !http_ws(c));
            let name = collect(&mut pos, &|c| c == ';' || c == '=').to_ascii_lowercase();
            if pos < chars.len() {
                if chars[pos] == ';' {
                    continue;
                }
                pos += 1;
            }
            if pos >= chars.len() {
                break;
            }
            let value = if chars[pos] == '"' {
                let v = collect_quoted(&chars, &mut pos);
                collect(&mut pos, &|c| c == ';');
                v
            } else {
                let v = collect(&mut pos, &|c| c == ';');
                let v = v.trim_end_matches(http_ws).to_owned();
                if v.is_empty() {
                    continue;
                }
                v
            };
            if !name.is_empty()
                && name.chars().all(token_cp)
                && value.chars().all(quoted_cp)
                && !m.parameters.iter().any(|(n, _)| *n == name)
            {
                m.parameters.push((name, value));
            }
        }
        Some(m)
    }

    /// The value of the parameter that has this name, which is in lower case.
    pub fn parameter(&self, name: &str) -> Option<&str> {
        let found = self.parameters.iter().find(|(of, _)| of == name);
        found.map(|(_, value)| &value[..])
    }

    /// §4.2: the essence, `type/subtype`.
    pub fn essence(&self) -> String {
        format!("{}/{}", self.type_, self.subtype)
    }

    /// §4.5 Serializing a MIME type.
    pub fn serialize(&self) -> String {
        let mut s = self.essence();
        for (name, value) in &self.parameters {
            s.push(';');
            s.push_str(name);
            s.push('=');
            if value.is_empty() || !value.chars().all(token_cp) {
                s.push('"');
                for c in value.chars() {
                    if c == '"' || c == '\\' {
                        s.push('\\');
                    }
                    s.push(c);
                }
                s.push('"');
            } else {
                s.push_str(value);
            }
        }
        s
    }

    /// §4.6 MIME type groups: an XML MIME type.
    pub fn is_xml(&self) -> bool {
        self.subtype.ends_with("+xml")
            || matches!(self.essence().as_str(), "text/xml" | "application/xml")
    }

    /// §4.2 "minimize a supported MIME type", which is empty for one that the browser has no use for. Which it has one for is Chrome 159's, by
    /// what `PerformanceResourceTiming.contentType` is for each.
    pub fn minimized(&self) -> String {
        let essence = self.essence();
        let is_kept = match &self.type_[..] {
            _ if javascript_essence(&essence) => return "text/javascript".to_owned(),
            _ if essence == "text/json" || essence == "application/json" => {
                return "application/json".to_owned();
            }
            "image" => IMAGES.contains(&&self.subtype[..]),
            _ if self.subtype.ends_with("+json") => return "application/json".to_owned(),
            _ if self.is_xml() => return "application/xml".to_owned(),
            "text" => !TEXTS.contains(&&self.subtype[..]),
            _ => OTHERS.contains(&&essence[..]),
        };
        if is_kept { essence } else { String::new() }
    }

    /// §4.6: an HTML MIME type.
    pub fn is_html(&self) -> bool {
        self.essence() == "text/html"
    }
}

/// The images that Chrome 159 shows, the texts that it does not, and what else it has a use for: see `MimeType::minimized`.
const IMAGES: [&str; 15] = [
    "apng",
    "avif",
    "bmp",
    "gif",
    "jpeg",
    "jpg",
    "jxl",
    "pjpeg",
    "png",
    "svg+xml",
    "vnd.microsoft.icon",
    "webp",
    "x-icon",
    "x-png",
    "x-xbitmap",
];
const TEXTS: [&str; 21] = [
    "calendar",
    "comma-separated-values",
    "csv",
    "directory",
    "ldif",
    "ofx",
    "qif",
    "rtf",
    "tab-separated-values",
    "tsv",
    "vcalendar",
    "vcard",
    "vnd.sun.j2me.app-descriptor",
    "x-calendar",
    "x-csv",
    "x-ms-iqy",
    "x-ms-odc",
    "x-qif",
    "x-vcalendar",
    "x-vcard",
    "x-vcf",
];
const OTHERS: [&str; 25] = [
    "application/ogg",
    "application/vnd.apple.mpegurl",
    "application/x-mpegurl",
    "audio/aac",
    "audio/flac",
    "audio/mp3",
    "audio/mp4",
    "audio/mpeg",
    "audio/mpegurl",
    "audio/ogg",
    "audio/wav",
    "audio/webm",
    "audio/x-m4a",
    "audio/x-mp3",
    "audio/x-mpegurl",
    "audio/x-wav",
    "message/rfc822",
    "multipart/related",
    "multipart/x-mixed-replace",
    "video/3gpp",
    "video/mp4",
    "video/ogg",
    "video/webm",
    "video/x-m4v",
    "video/x-matroska",
];

/// §3: a binary data byte.
fn binary_data_byte(b: u8) -> bool {
    matches!(b, 0x00..=0x08 | 0x0B | 0x0E..=0x1A | 0x1C..=0x1F)
}

/// §3: a whitespace byte.
const WS: &[u8] = &[0x09, 0x0A, 0x0C, 0x0D, 0x20];

/// One row of a §6 table: the pattern, its mask, the leading bytes ignored, and the MIME type it computes. A
/// pattern byte `TT` (a tag-terminating byte, §3) is written as `None` and matches 0x20 or 0x3E under mask 0xFF.
struct Row {
    pattern: &'static [Option<u8>],
    mask: &'static [u8],
    ignored: &'static [u8],
    computed: &'static str,
}

/// §6 the pattern matching algorithm, with the tag-terminating byte as the one pattern byte that is a set.
fn pattern_match(input: &[u8], row: &Row) -> bool {
    assert!(
        row.pattern.len() == row.mask.len(),
        "a byte pattern and its mask have one length (§6 step 1)"
    );
    if input.len() < row.pattern.len() {
        return false;
    }
    let mut s = 0;
    while s < input.len() && row.ignored.contains(&input[s]) {
        s += 1;
    }
    for (p, &want) in row.pattern.iter().enumerate() {
        let Some(&b) = input.get(s) else {
            return false;
        };
        let masked = b & row.mask[p];
        let ok = match want {
            Some(w) => masked == w,
            None => masked == 0x20 || masked == 0x3E,
        };
        if !ok {
            return false;
        }
        s += 1;
    }
    true
}

fn table(input: &[u8], rows: &[Row]) -> Option<&'static str> {
    rows.iter()
        .find(|r| pattern_match(input, r))
        .map(|r| r.computed)
}

macro_rules! b {
    (@ TT) => { None };
    (@ $x:literal) => { Some($x) };
    ($($x:tt)*) => { &[$(b!(@ $x)),*] };
}

/// A case-insensitive tag row of §7.1's first table: `<` then the letters, then a tag-terminating byte.
macro_rules! tag {
    ($pattern:expr, $mask:expr) => {
        Row {
            pattern: $pattern,
            mask: $mask,
            ignored: WS,
            computed: "text/html",
        }
    };
}

/// §7.1's first table, consulted only with the sniff-scriptable flag set.
const SCRIPTABLE: &[Row] = &[
    tag!(
        b!(0x3C 0x21 0x44 0x4F 0x43 0x54 0x59 0x50 0x45 0x20 0x48 0x54 0x4D 0x4C TT),
        &[
            0xFF, 0xFF, 0xDF, 0xDF, 0xDF, 0xDF, 0xDF, 0xDF, 0xDF, 0xFF, 0xDF, 0xDF, 0xDF, 0xDF,
            0xFF
        ]
    ),
    tag!(
        b!(0x3C 0x48 0x54 0x4D 0x4C TT),
        &[0xFF, 0xDF, 0xDF, 0xDF, 0xDF, 0xFF]
    ),
    tag!(
        b!(0x3C 0x48 0x45 0x41 0x44 TT),
        &[0xFF, 0xDF, 0xDF, 0xDF, 0xDF, 0xFF]
    ),
    tag!(
        b!(0x3C 0x53 0x43 0x52 0x49 0x50 0x54 TT),
        &[0xFF, 0xDF, 0xDF, 0xDF, 0xDF, 0xDF, 0xDF, 0xFF]
    ),
    tag!(
        b!(0x3C 0x49 0x46 0x52 0x41 0x4D 0x45 TT),
        &[0xFF, 0xDF, 0xDF, 0xDF, 0xDF, 0xDF, 0xDF, 0xFF]
    ),
    tag!(b!(0x3C 0x48 0x31 TT), &[0xFF, 0xDF, 0xFF, 0xFF]),
    tag!(b!(0x3C 0x44 0x49 0x56 TT), &[0xFF, 0xDF, 0xDF, 0xDF, 0xFF]),
    tag!(
        b!(0x3C 0x46 0x4F 0x4E 0x54 TT),
        &[0xFF, 0xDF, 0xDF, 0xDF, 0xDF, 0xFF]
    ),
    tag!(
        b!(0x3C 0x54 0x41 0x42 0x4C 0x45 TT),
        &[0xFF, 0xDF, 0xDF, 0xDF, 0xDF, 0xDF, 0xFF]
    ),
    tag!(b!(0x3C 0x41 TT), &[0xFF, 0xDF, 0xFF]),
    tag!(
        b!(0x3C 0x53 0x54 0x59 0x4C 0x45 TT),
        &[0xFF, 0xDF, 0xDF, 0xDF, 0xDF, 0xDF, 0xFF]
    ),
    tag!(
        b!(0x3C 0x54 0x49 0x54 0x4C 0x45 TT),
        &[0xFF, 0xDF, 0xDF, 0xDF, 0xDF, 0xDF, 0xFF]
    ),
    tag!(b!(0x3C 0x42 TT), &[0xFF, 0xDF, 0xFF]),
    tag!(
        b!(0x3C 0x42 0x4F 0x44 0x59 TT),
        &[0xFF, 0xDF, 0xDF, 0xDF, 0xDF, 0xFF]
    ),
    tag!(b!(0x3C 0x42 0x52 TT), &[0xFF, 0xDF, 0xDF, 0xFF]),
    tag!(b!(0x3C 0x50 TT), &[0xFF, 0xDF, 0xFF]),
    tag!(b!(0x3C 0x21 0x2D 0x2D TT), &[0xFF, 0xFF, 0xFF, 0xFF, 0xFF]),
    Row {
        pattern: b!(0x3C 0x3F 0x78 0x6D 0x6C),
        mask: &[0xFF; 5],
        ignored: WS,
        computed: "text/xml",
    },
    Row {
        pattern: b!(0x25 0x50 0x44 0x46 0x2D),
        mask: &[0xFF; 5],
        ignored: &[],
        computed: "application/pdf",
    },
];

/// §7.1's second table.
const TEXT_SIGNATURES: &[Row] = &[
    Row {
        pattern: b!(0x25 0x21 0x50 0x53 0x2D 0x41 0x64 0x6F 0x62 0x65 0x2D),
        mask: &[0xFF; 11],
        ignored: &[],
        computed: "application/postscript",
    },
    Row {
        pattern: b!(0xFE 0xFF 0x00 0x00),
        mask: &[0xFF, 0xFF, 0x00, 0x00],
        ignored: &[],
        computed: "text/plain",
    },
    Row {
        pattern: b!(0xFF 0xFE 0x00 0x00),
        mask: &[0xFF, 0xFF, 0x00, 0x00],
        ignored: &[],
        computed: "text/plain",
    },
    Row {
        pattern: b!(0xEF 0xBB 0xBF 0x00),
        mask: &[0xFF, 0xFF, 0xFF, 0x00],
        ignored: &[],
        computed: "text/plain",
    },
];

/// §6.1 Matching an image type pattern.
const IMAGE: &[Row] = &[
    Row {
        pattern: b!(0x00 0x00 0x01 0x00),
        mask: &[0xFF; 4],
        ignored: &[],
        computed: "image/x-icon",
    },
    Row {
        pattern: b!(0x00 0x00 0x02 0x00),
        mask: &[0xFF; 4],
        ignored: &[],
        computed: "image/x-icon",
    },
    Row {
        pattern: b!(0x42 0x4D),
        mask: &[0xFF; 2],
        ignored: &[],
        computed: "image/bmp",
    },
    Row {
        pattern: b!(0x47 0x49 0x46 0x38 0x37 0x61),
        mask: &[0xFF; 6],
        ignored: &[],
        computed: "image/gif",
    },
    Row {
        pattern: b!(0x47 0x49 0x46 0x38 0x39 0x61),
        mask: &[0xFF; 6],
        ignored: &[],
        computed: "image/gif",
    },
    Row {
        pattern: b!(0x52 0x49 0x46 0x46 0x00 0x00 0x00 0x00 0x57 0x45 0x42 0x50 0x56 0x50),
        mask: &[
            0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF,
        ],
        ignored: &[],
        computed: "image/webp",
    },
    Row {
        pattern: b!(0x89 0x50 0x4E 0x47 0x0D 0x0A 0x1A 0x0A),
        mask: &[0xFF; 8],
        ignored: &[],
        computed: "image/png",
    },
    Row {
        pattern: b!(0xFF 0xD8 0xFF),
        mask: &[0xFF; 3],
        ignored: &[],
        computed: "image/jpeg",
    },
];

/// §6.2 Matching an audio or video type pattern: the table's rows.
const AUDIO_VIDEO: &[Row] = &[
    Row {
        pattern: b!(0x46 0x4F 0x52 0x4D 0x00 0x00 0x00 0x00 0x41 0x49 0x46 0x46),
        mask: &[0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF],
        ignored: &[],
        computed: "audio/aiff",
    },
    Row {
        pattern: b!(0x49 0x44 0x33),
        mask: &[0xFF; 3],
        ignored: &[],
        computed: "audio/mpeg",
    },
    Row {
        pattern: b!(0x4F 0x67 0x67 0x53 0x00),
        mask: &[0xFF; 5],
        ignored: &[],
        computed: "application/ogg",
    },
    Row {
        pattern: b!(0x4D 0x54 0x68 0x64 0x00 0x00 0x00 0x06),
        mask: &[0xFF; 8],
        ignored: &[],
        computed: "audio/midi",
    },
    Row {
        pattern: b!(0x52 0x49 0x46 0x46 0x00 0x00 0x00 0x00 0x41 0x56 0x49 0x20),
        mask: &[0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF],
        ignored: &[],
        computed: "video/avi",
    },
    Row {
        pattern: b!(0x52 0x49 0x46 0x46 0x00 0x00 0x00 0x00 0x57 0x41 0x56 0x45),
        mask: &[0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF],
        ignored: &[],
        computed: "audio/wave",
    },
];

/// §6.4 Matching an archive type pattern.
const ARCHIVE: &[Row] = &[
    Row {
        pattern: b!(0x1F 0x8B 0x08),
        mask: &[0xFF; 3],
        ignored: &[],
        computed: "application/x-gzip",
    },
    Row {
        pattern: b!(0x50 0x4B 0x03 0x04),
        mask: &[0xFF; 4],
        ignored: &[],
        computed: "application/zip",
    },
    Row {
        pattern: b!(0x52 0x61 0x72 0x21 0x1A 0x07 0x00),
        mask: &[0xFF; 7],
        ignored: &[],
        computed: "application/x-rar-compressed",
    },
];

/// §5.2: how many bytes the resource header has at the most.
pub const HEADER: usize = 1445;

fn resource_header(body: &[u8]) -> &[u8] {
    &body[..body.len().min(HEADER)]
}

/// §7.1 the rules for identifying an unknown MIME type.
fn unknown_type(header: &[u8], sniff_scriptable: bool) -> String {
    let found = (if sniff_scriptable {
        table(header, SCRIPTABLE)
    } else {
        None
    })
    .or_else(|| table(header, TEXT_SIGNATURES))
    .or_else(|| table(header, IMAGE))
    .or_else(|| table(header, AUDIO_VIDEO))
    .or_else(|| table(header, ARCHIVE));
    let computed = match found {
        Some(t) => t,
        None if !header.iter().any(|&b| binary_data_byte(b)) => "text/plain",
        None => "application/octet-stream",
    };
    computed.to_owned()
}

/// §7.2 the rules for distinguishing if a resource is text or binary.
fn text_or_binary(header: &[u8]) -> String {
    let text = header.starts_with(&[0xFE, 0xFF])
        || header.starts_with(&[0xFF, 0xFE])
        || header.starts_with(&[0xEF, 0xBB, 0xBF])
        || !header.iter().any(|&b| binary_data_byte(b));
    (if text {
        "text/plain"
    } else {
        "application/octet-stream"
    })
    .to_owned()
}

/// The supplied MIME type of an HTTP resource and its check-for-apache-bug flag, from §5.1: the last
/// `Content-Type` field value among `content_types` (in header-list order), parsed.
pub fn supplied(content_types: &[&[u8]]) -> (Option<MimeType>, bool) {
    let Some(&last) = content_types.last() else {
        return (None, false);
    };
    let apache = matches!(
        last,
        b"text/plain"
            | b"text/plain; charset=ISO-8859-1"
            | b"text/plain; charset=iso-8859-1"
            | b"text/plain; charset=UTF-8"
    );
    // A field value is a byte sequence; §4.4 is over its isomorphic decoding.
    let text: String = last.iter().map(|&b| char::from(b)).collect();
    (MimeType::parse(&text), apache)
}

/// §7: the computed MIME type of `body`, served with `supplied` and the check-for-apache-bug flag `apache`,
/// under the no-sniff flag `nosniff` (Fetch §3.6.1's determine nosniff), serialized by §4.5.
pub fn computed(supplied: Option<&MimeType>, apache: bool, nosniff: bool, body: &[u8]) -> String {
    let header = resource_header(body);
    let Some(m) = supplied else {
        return unknown_type(header, !nosniff);
    };
    if m.is_xml() || m.is_html() {
        return m.serialize();
    }
    if matches!(
        m.essence().as_str(),
        "unknown/unknown" | "application/unknown" | "*/*"
    ) {
        return unknown_type(header, !nosniff);
    }
    if nosniff {
        return m.serialize();
    }
    if apache {
        return text_or_binary(header);
    }
    // Steps 5 to 8. Every image and audio or video type a row names is one this user agent supports.
    let refine = if m.type_ == "image" {
        table(header, IMAGE)
    } else if m.type_ == "audio" || m.type_ == "video" || m.essence() == "application/ogg" {
        table(header, AUDIO_VIDEO)
    } else {
        None
    };
    match refine {
        Some(t) => t.to_owned(),
        None => m.serialize(),
    }
}

/// Whether `computed` looks into the body for these, so that the first [`HEADER`] bytes have to be there.
pub fn looks_inside(supplied: Option<&MimeType>, apache: bool, nosniff: bool) -> bool {
    let Some(m) = supplied else {
        return true;
    };
    let essence = m.essence();
    let is_unknown = matches!(
        &essence[..],
        "unknown/unknown" | "application/unknown" | "*/*"
    );
    let is_media = matches!(&m.type_[..], "image" | "audio" | "video");
    !m.is_xml()
        && !m.is_html()
        && (is_unknown || !nosniff && (apache || is_media || essence == "application/ogg"))
}

/// MIME Sniffing §4.6: a JavaScript MIME type's essence.
pub fn javascript_essence(e: &str) -> bool {
    matches!(
        e,
        "application/ecmascript"
            | "application/javascript"
            | "application/x-ecmascript"
            | "application/x-javascript"
            | "text/ecmascript"
            | "text/javascript"
            | "text/javascript1.0"
            | "text/javascript1.1"
            | "text/javascript1.2"
            | "text/javascript1.3"
            | "text/javascript1.4"
            | "text/javascript1.5"
            | "text/jscript"
            | "text/livescript"
            | "text/x-ecmascript"
            | "text/x-javascript"
    )
}

/// HTML §7.5 "Document loading": the document that a navigation makes of what it brings. The zone asks it of a page, to which it gives a
/// renderer or not, and the renderer of a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Comes {
    Html,
    Xml,
    Text,
    /// A text that Chrome 159 has another tree for.
    Json,
    Picture,
}

impl Comes {
    /// That of a type's essence.
    ///
    /// Residual. Not covered: a sound and a film, for which none is said. The next diff builds: the documents of §7.5.6 for them. Absence
    /// shows as "A document of the type video/mp4 is not shown yet." in the window.
    ///
    /// None for one that is saved, or shown by a plug-in: as Chrome 159 has it, another `+xml` than those of
    /// XHTML and SVG, and `text/csv`, are such.
    pub fn of(essence: &str) -> Option<Comes> {
        let json =
            matches!(essence, "application/json" | "text/json") || essence.ends_with("+json");
        Some(match essence {
            "text/html" => Comes::Html,
            "application/xhtml+xml" | "image/svg+xml" | "text/xml" | "application/xml" => {
                Comes::Xml
            }
            _ if json => Comes::Json,
            "text/csv" => return None,
            _ if essence.starts_with("text/") || javascript_essence(essence) => Comes::Text,
            "image/png" | "image/jpeg" | "image/gif" | "image/webp" => Comes::Picture,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_type_that_the_browser_has_no_use_for_is_not_told() {
        for (of, is) in [
            ("text/jscript", "text/javascript"),
            ("application/ld+json", "application/json"),
            ("application/rss+xml", "application/xml"),
            ("image/svg+xml", "image/svg+xml"),
            ("image/foo+xml", ""),
            ("text/foo", "text/foo"),
            ("text/csv", ""),
            ("video/x-matroska", "video/x-matroska"),
            ("font/woff2", ""),
        ] {
            assert_eq!(MimeType::parse(of).expect("a type").minimized(), is);
        }
    }

    #[test]
    fn parse_and_serialize() {
        let m = MimeType::parse(" Text/HTML;Charset=\"shift_jis\"iso-2022-jp ").unwrap();
        assert_eq!(m.serialize(), "text/html;charset=shift_jis");
        assert!(MimeType::parse("text").is_none());
        assert!(MimeType::parse("/html").is_none());
        let m = MimeType::parse("text/plain;a=;b=\"x y\";a=2").unwrap();
        assert_eq!(m.serialize(), "text/plain;b=\"x y\";a=2");
    }

    #[test]
    fn computed_types() {
        let js = MimeType::parse("text/javascript").unwrap();
        assert_eq!(
            computed(Some(&js), false, false, b"var a"),
            "text/javascript"
        );
        assert_eq!(computed(None, false, false, b"  <html>"), "text/html");
        assert_eq!(computed(None, false, true, b"  <html>"), "text/plain");
        assert_eq!(
            computed(None, false, false, b"\x89PNG\r\n\x1a\n"),
            "image/png"
        );
        assert_eq!(
            computed(None, false, false, b"\x00\x01"),
            "application/octet-stream"
        );
        let (s, apache) = supplied(&[b"text/plain"]);
        assert!(apache);
        assert_eq!(
            computed(s.as_ref(), apache, false, b"\x00\x01"),
            "application/octet-stream"
        );
        let png = MimeType::parse("image/gif").unwrap();
        assert_eq!(
            computed(Some(&png), false, false, b"\x89PNG\r\n\x1a\n"),
            "image/png"
        );
        assert_eq!(
            computed(Some(&png), false, true, b"\x89PNG\r\n\x1a\n"),
            "image/gif"
        );
    }
}
