//! Opaque-response blocking: which answers to a request without CORS go to no renderer, whatever the page wanted them for. Ported from Chrome 159's
//! services/network/public/cpp/orb, with what net/base/mime_sniffer.cc knows of images, sounds and videos. Fetch's own text has every answer that is
//! no such file parsed as a script; Chrome blocks what looks like HTML, XML, JSON or a text made to break scripts, and lets the rest go.

/// The most of a body that is looked at: net::kMaxBytesToSniff.
const SNIFFED: usize = 1024;

/// An answer whose last address is of another origin than who asked.
pub struct Opaque<'a> {
    pub status: u16,
    /// The essence of its MIME type in small letters, where it states one.
    pub essence: Option<&'a str>,
    pub is_nosniff: bool,
    pub content_range: Option<&'a [u8]>,
    pub body: &'a [u8],
}

impl Opaque<'_> {
    /// Why nobody gets it, where that is so.
    pub fn is_blocked(&self) -> Option<&'static str> {
        let body = &self.body[..self.body.len().min(SNIFFED)];
        if let Some(essence) = self.essence {
            if is_let_through(essence) {
                return None;
            }
            match kind(essence) {
                Kind::NeverSniffed => return Some("a type that no element shows"),
                Kind::Protected if self.is_nosniff => {
                    return Some("a type of data that is not to be sniffed");
                }
                _ => {}
            }
        }
        // Chrome lets a later part of what it saw to be a sound or a video go. Here no request asks for a part.
        if self.status == 206 && self.content_range.is_some_and(is_from_the_middle) {
            return Some("a part that nobody asked for");
        }
        if is_media(body) || self.essence.is_none() {
            return None;
        }
        if is_html(body) == Some(true) {
            return Some("a body of HTML");
        }
        if matches_one(skip_blank(without_mark(body)), &["<?xml"], false).is_some() {
            return Some("a body of XML");
        }
        is_data(body).then_some("a body of JSON")
    }
}

/// IsOpaqueSafelistedMimeType.
fn is_let_through(essence: &str) -> bool {
    essence.starts_with("audio/")
        || essence.starts_with("video/")
        || matches!(
            essence,
            "text/css"
                | "image/svg+xml"
                | "application/ogg"
                | "application/dash+xml"
                | "application/vnd.apple.mpegurl"
                | "text/vtt"
        )
}

/// GetCanonicalMimeType, as far as a decision goes by it.
enum Kind {
    /// HTML, JSON, XML and plain text.
    Protected,
    NeverSniffed,
    Other,
}

fn kind(essence: &str) -> Kind {
    const PROTECTED: [&str; 7] = [
        "text/html",
        "application/json",
        "text/json",
        "application/json+protobuf",
        "application/xml",
        "text/xml",
        "text/plain",
    ];
    if PROTECTED.contains(&essence) || essence.ends_with("+json") || essence.ends_with("+xml") {
        return Kind::Protected;
    }
    let mut parts = ["opendocument", "protobuf", "yaml"].iter();
    let is_never = NEVER_SNIFFED.contains(&essence)
        || parts.any(|part| essence.contains(part))
        || essence.ends_with("+proto");
    if is_never {
        Kind::NeverSniffed
    } else {
        Kind::Other
    }
}

/// kNeverSniffedMimeTypes.
const NEVER_SNIFFED: [&str; 42] = [
    "application/gzip",
    "application/x-gzip",
    "application/zip",
    "text/event-stream",
    "application/msexcel",
    "application/mspowerpoint",
    "application/msword",
    "application/msword-template",
    "application/pdf",
    "application/vnd.ces-quickpoint",
    "application/vnd.ces-quicksheet",
    "application/vnd.ces-quickword",
    "application/vnd.ms-excel",
    "application/vnd.ms-excel.sheet.macroenabled.12",
    "application/vnd.ms-powerpoint",
    "application/vnd.ms-powerpoint.presentation.macroenabled.12",
    "application/vnd.ms-word",
    "application/vnd.ms-word.document.12",
    "application/vnd.ms-word.document.macroenabled.12",
    "application/vnd.msword",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.openxmlformats-officedocument.presentationml.template",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.template",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.template",
    "application/vnd.presentation-openxml",
    "application/vnd.presentation-openxmlm",
    "application/vnd.spreadsheet-openxml",
    "application/vnd.wordprocessing-openxml",
    "text/csv",
    "text/pdf",
    "application/proto",
    "application/rtf",
    "application/x-7z-compressed",
    "text/calendar",
    "text/rtf",
    "text/tab-separated-values",
    "text/vcard",
    "text/x-vcard",
    "multipart/signed",
    "multipart/byteranges",
];

/// IsRangeResponseWithMiddleOfResource: whether a `Content-Range` begins behind the first byte.
fn is_from_the_middle(value: &[u8]) -> bool {
    let is_range = |value: &str| {
        let (unit, range) = value.trim().split_once(' ')?;
        let (part, whole) = range.split_once('/')?;
        let (first, last) = part.split_once('-')?;
        let number = |of: &str| of.trim().parse::<i64>().ok();
        let (first, last, whole) = (number(first)?, number(last)?, number(whole)?);
        let is_one = unit.eq_ignore_ascii_case("bytes") && first <= last && last < whole;
        (is_one && first > 0).then_some(())
    };
    std::str::from_utf8(value).ok().and_then(is_range).is_some()
}

/// What a file begins with, where a `.` stands for any byte, of each kind of an image, a sound and a video that `SniffMimeTypeFromLocalData` tells.
const BEGINNINGS: [&[u8]; 34] = [
    b"#define",
    b"\0\0\x01\0",
    b"RIFF....WAVEfmt ",
    b"RIFF....AVI LIST",
    b"OggS\0",
    b"....ftyp",
    b"....moov",
    b"FLV",
    b"fLaC",
    b"#!AMR\n",
    b"II\x2a\0\x10\0\0\0CR",
    b"II\x1a\0\0\0HEAPCCDR",
    b"\0MRM",
    b"MMOR",
    b"IIRO",
    b"IIRS",
    b"FUJIFILMCCD-RAW ",
    b"IIU\0\x08\0\0\0",
    b"IIU\0\x18\0\0\0",
    b"MMMMRaw",
    b"FOVb",
    b"GIF87a",
    b"GIF89a",
    b"\x89PNG\r\n\x1a\n",
    b"\xff\xd8\xff",
    b"BM",
    b"\x2eRMF",
    b"\x30\x26\xb2\x75\x8e\x66\xcf\x11\xa6\xd9\0\xaa\0\x62\xce\x6c",
    b"I I",
    b"II*",
    b"MM\0*",
    b"ID3",
    b"RIFF....WEBPVP",
    b"\x1a\x45\xdf\xa3",
];

fn is_media(body: &[u8]) -> bool {
    let begins = |with: &&[u8]| {
        body.len() >= with.len()
            && with
                .iter()
                .zip(body)
                .all(|(of, byte)| *of == b'.' || of == byte)
    };
    // MPEG video and MPEG audio have bits that are any.
    let is_masked = match body {
        [0, 0, 1, byte, ..] => byte & 0xf0 == 0xb0,
        [0xff, byte, ..] => byte & 0xe0 == 0xe0,
        _ => false,
    };
    is_masked || BEGINNINGS.iter().any(begins)
}

const BLANK: [u8; 5] = *b"\t\n\x0c\r ";

fn skip_blank(data: &[u8]) -> &[u8] {
    let count = data.iter().take_while(|byte| BLANK.contains(byte)).count();
    &data[count..]
}

fn without_mark(data: &[u8]) -> &[u8] {
    data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data)
}

/// What stands behind the first of these that the data begins with.
fn matches_one<'a>(data: &'a [u8], all: &[&str], in_any_case: bool) -> Option<&'a [u8]> {
    all.iter().find_map(|of| {
        let (head, rest) = data.split_at_checked(of.len())?;
        let is_it = match in_any_case {
            true => head.eq_ignore_ascii_case(of.as_bytes()),
            false => head == of.as_bytes(),
        };
        is_it.then_some(rest)
    })
}

/// SniffForHTML: whether it begins with one of its tags, behind comments that a script may have too. None: more of it would tell.
fn is_html(body: &[u8]) -> Option<bool> {
    const TAGS: [&str; 14] = [
        "<!doctype html",
        "<script",
        "<html",
        "<head",
        "<iframe",
        "<h1",
        "<div",
        "<font",
        "<table",
        "<a",
        "<style",
        "<title",
        "<b",
        "<p",
    ];
    let mut data = without_mark(body);
    while !data.is_empty() {
        data = skip_blank(data);
        if matches_one(data, &TAGS, true).is_some() {
            return Some(true);
        }
        let Some(inner) = data.strip_prefix(b"<!--") else {
            return Some(false);
        };
        let end = inner.windows(3).position(|of| of == b"-->")?;
        // A script has a comment go on to the end of its line.
        data = &inner[end + 3..];
        let ends = |at: &usize| {
            let rest = &data[*at..];
            matches!(rest[0], b'\n' | b'\r')
                || rest.starts_with("\u{2028}".as_bytes())
                || rest.starts_with("\u{2029}".as_bytes())
        };
        data = &data[(0..data.len()).find(ends)?..];
    }
    None
}

/// SniffForFetchOnlyResource: whether it begins as an object of JSON, or with what is put before data so that it is no script.
fn is_data(body: &[u8]) -> bool {
    const BREAKERS: [&str; 7] = [
        ")]}'",
        "{}&&",
        "{} &&",
        "for(;;);",
        "while(1);",
        "for (;;);",
        "while (1);",
    ];
    let data = without_mark(body);
    matches_one(data, &BREAKERS, false).is_some() || is_object(data).unwrap_or(false)
}

/// SniffForJSON: a brace, a string and a colon, which no script begins with.
fn is_object(data: &[u8]) -> Option<bool> {
    let data = skip_blank(skip_blank(data).strip_prefix(b"{")?);
    let mut data = data.strip_prefix(b"\"")?;
    loop {
        match data {
            [b'"', rest @ ..] => return Some(skip_blank(rest).first() == Some(&b':')),
            [b'\\', _, rest @ ..] | [_, rest @ ..] => data = rest,
            [] => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_blocked(essence: &str, is_nosniff: bool, body: &[u8]) -> bool {
        let of = Opaque {
            status: 200,
            essence: Some(essence).filter(|of| !of.is_empty()),
            is_nosniff,
            content_range: None,
            body,
        };
        of.is_blocked().is_some()
    }

    /// The scenarios of orb_impl_unittest.cc between two origins.
    #[test]
    fn as_chromium_has_it() {
        let html = "<html><head>this should sniff as HTML";
        let breaker = ")]}'\n[true, true, false, \"user@chromium.org\"]";
        let rows: [(&str, bool, &str, bool); 38] = [
            ("application/javascript", false, "var x=3;", false),
            ("text/html", false, html, true),
            ("text/html", true, html, true),
            ("text/html", true, "Wouldn't sniff as HTML", true),
            ("text/html", true, "", true),
            ("application/javascript", true, "{ \"key\": true }", true),
            ("image/png", false, "", false),
            ("image/png", true, "", false),
            ("text/html", false, "foo({\"x\" : 3})", false),
            ("text/plain", false, "var x = 3;", false),
            (
                "text/plain",
                false,
                "{    \nvar x = 3;\nconsole.log('hello');",
                false,
            ),
            ("text/json", false, "invoke({ \"key\": true });", false),
            (
                "text/plain",
                false,
                "[1, 2, {}, true, false, \"yay\"]",
                false,
            ),
            ("application/xml", false, "Won't sniff as XML", false),
            ("text/json", false, "Won't sniff as JSON", false),
            ("text/html", false, "<htm", false),
            ("text/html", false, "", false),
            (
                "application/xml",
                false,
                "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>",
                true,
            ),
            ("application/json", false, "{\"x\" : 3}", true),
            ("text/plain", false, "    \t{\"x\"   : 3}", true),
            ("text/plain", false, "    \t<?xml>", true),
            ("text/plain", false, "    <!--\t --->\n<script", true),
            ("text/plain", false, "    <!-- <?xml -->\n<head", true),
            ("text/plain", false, html, true),
            ("text/json", false, breaker, true),
            ("text/html", true, breaker, true),
            ("application/octet-stream", true, breaker, true),
            (
                "application/javascript",
                false,
                "for(;;);[true, true, false]",
                true,
            ),
            (
                "text/css",
                false,
                ")]}'\n{}\n#header { color: red; }",
                false,
            ),
            (
                "text/css",
                false,
                "<!--/*--><html><body><!--*/\n#header {}",
                false,
            ),
            ("application/octet-stream", false, "....ftypmp4....", false),
            ("application/pdf", false, "%PDF-1.5", true),
            ("application/x-protobuf", false, "\x08\x01", true),
            ("application/grpc-web+proto", false, "", true),
            (
                "image/svg+xml",
                true,
                "<?xml version=\"1.0\"?><svg/>",
                false,
            ),
            ("", false, html, false),
            ("text/html", false, "GIF89a", false),
            ("image/png", false, html, true),
        ];
        for (essence, is_nosniff, body, wanted) in rows {
            let is = is_blocked(essence, is_nosniff, body.as_bytes());
            assert_eq!(is, wanted, "{essence} {is_nosniff} {body}");
        }
        // What stands behind the first kilobyte is not looked at.
        let long = format!("<!--{}-->\n<html><head>", ".".repeat(SNIFFED));
        assert!(!is_blocked("text/html", false, long.as_bytes()));
    }

    #[test]
    fn a_part_from_the_middle() {
        let of = |status, range: &'static str| Opaque {
            status,
            essence: Some("application/octet-stream"),
            is_nosniff: false,
            content_range: Some(range.as_bytes()),
            body: b"unsniffable",
        };
        assert!(of(206, "bytes 200-1000/67589").is_blocked().is_some());
        assert!(of(206, "bytes 0-800/67589").is_blocked().is_none());
        assert!(of(200, "bytes 200-1000/67589").is_blocked().is_none());
    }
}
