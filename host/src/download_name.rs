//! What a download is called: net::GenerateSafeFileName (net/base/filename_util_internal.cc) with net::HttpContentDisposition
//! (net/http/http_content_disposition.cc) and base::i18n::ReplaceIllegalCharactersInPath, 159.0.8154.112. What comes of it is one component of
//! a path that no page chooses further.

use apiclient_net_stack::base::base64::{Base64DecodePolicy, base64_decode};
use url::{Url, percent};

/// What a download says of itself.
pub struct Asked<'a> {
    pub url: &'a Url,
    /// The value of `Content-Disposition`, where there is one.
    pub disposition: Option<&'a [u8]>,
    /// HTML §4.6.6 "Downloading resources", the `download` attribute of a link to the page's own origin.
    pub suggested: &'a str,
    /// The essence of its type.
    pub kind: &'a str,
}

/// Where nothing names it.
const DEFAULT: &str = "download";

/// The name of the file, by what the machine's system allows.
pub fn of(asked: &Asked<'_>, is_windows: bool) -> String {
    let stated = asked.disposition.and_then(stated).unwrap_or_default();
    let (is_stated, mut is_generated) = (!stated.is_empty(), false);
    let mut name = match (is_stated, asked.suggested) {
        (true, _) => stated,
        (false, "") => {
            // One with a query comes of a program, whose own extension says nothing of what it makes.
            is_generated = asked.url.query().is_some();
            in_address(asked.url)
        }
        (false, suggested) => suggested.to_owned(),
    };
    name = sanitized(&name, is_windows);
    if name.is_empty() {
        DEFAULT.clone_into(&mut name);
    }
    if !is_stated && (is_generated || extension(&name).is_none()) {
        name = extended(name, asked.kind);
    }
    if is_windows {
        name = harmless(name);
    }
    ends(&name)
}

/// The last part of the address's path, where that is text.
fn in_address(url: &Url) -> String {
    if matches!(url.scheme(), "about" | "data") {
        return String::new();
    }
    let path = url.path().to_string();
    let last = path.rsplit('/').next().unwrap_or_default();
    String::from_utf8(percent::decode(last.as_bytes(), false)).unwrap_or_default()
}

/// Neither dots at an end nor what parts a path. A name that ends in dots or spaces is another one to Windows.
fn sanitized(name: &str, is_windows: bool) -> String {
    let mut name = name.to_owned();
    if is_windows {
        let rest = name.trim_end_matches([' ', '.']).len();
        let more = name.len() - rest;
        name.truncate(rest);
        name.extend(std::iter::repeat_n('_', more));
    }
    name.trim_matches('.').replace(['/', '\\'], "_")
}

/// What stands behind the last dot, of a name that does not begin with it.
fn extension(name: &str) -> Option<&str> {
    let (before, after) = name.rsplit_once('.')?;
    (!before.is_empty() && !after.is_empty()).then_some(after)
}

/// The type that a file of this name has, or nothing where its extension says none: net/base/mime_util.cc's GetMimeTypeFromExtension.
///
/// Residual. Not covered: what the machine's own list says, which Chrome asks first for what it does not know itself. The next diff builds: the
/// reading of that (globs2 of the shared MIME-info database, the registry, uniform type identifiers). Absence shows as: a `File` without a `type`.
pub fn kind_of(name: &str) -> &'static str {
    let own = extension(name).map(str::to_ascii_lowercase);
    let own = own.as_deref().unwrap_or_default();
    match own {
        "crt" => return "application/x-x509-ca-cert",
        "js" | "mjs" => return "text/javascript",
        "m4a" => return "audio/x-m4a",
        "xml" => return "text/xml",
        _ => {}
    }
    // A type whose usual extension it is comes before those that have it among others.
    let found = EXTENSIONS.iter().find(|(_, all)| all[0] == own);
    let found = found.or_else(|| EXTENSIONS.iter().find(|(_, all)| all.contains(&own)));
    found.map_or("", |(kind, _)| *kind)
}

/// With an extension that its type has, where that is known and the name has none of these.
fn extended(name: String, kind: &str) -> String {
    let own = extension(&name).map(str::to_ascii_lowercase);
    let Some((_, all)) = EXTENSIONS.iter().find(|(of, _)| *of == kind) else {
        return name;
    };
    if own.as_deref().is_some_and(|own| all.contains(&own)) {
        return name;
    }
    let bare = match &own {
        Some(own) => &name[..name.len() - own.len() - 1],
        None => name.trim_end_matches('.'),
    };
    format!("{bare}.{}", all[0])
}

/// Neither a device of Windows nor what its shell runs as it only looks at the file.
fn harmless(name: String) -> String {
    const DEVICES: [&str; 7] = ["con", "prn", "aux", "nul", "clock$", "conin$", "conout$"];
    const SHELL: [&str; 6] = ["local", "lnk", "scf", "url", "library-ms", "search-ms"];
    let lower = name.to_ascii_lowercase();
    let first = lower.split('.').next().unwrap_or_default().trim_end();
    let number = first.strip_prefix("com").or(first.strip_prefix("lpt"));
    let is_port = number.is_some_and(|of| matches!(of.as_bytes(), [b'1'..=b'9']));
    let is_file = ["desktop.ini", "thumbs.db"].contains(&&lower[..]);
    let of = extension(&lower).unwrap_or_default();
    // A class id is one too.
    let name = match SHELL.contains(&of) || of.starts_with('{') && of.ends_with('}') {
        true => format!("{}.download", &name[..name.len() - of.len() - 1]),
        false => name,
    };
    match DEVICES.contains(&first) || is_port || is_file {
        true => format!("_{name}"),
        false => name,
    }
}

/// With another character for each that no name has, and for a blank or a dot at an end.
fn ends(name: &str) -> String {
    let last = name.chars().count().saturating_sub(1);
    let is_end = |c: char| c.is_whitespace() || c == '.';
    let all = name.chars().enumerate();
    let all = all.map(
        |(at, c)| match is_illegal(c) || (at == 0 || at == last) && is_end(c) {
            true => '_',
            false => c,
        },
    );
    all.collect()
}

/// What no name has: what a system or a shell reads as something else, and what is not seen, as a mark that turns the direction of the text and so
/// shows another extension.
fn is_illegal(c: char) -> bool {
    "\"*/:<>?\\|".contains(c) || c.is_control() || is_format(c)
}

/// Unicode's general category Cf but for the two that join letters.
fn is_format(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}' | '\u{890}' | '\u{891}' | '\u{8e2}' | '\u{180e}'
        | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{206f}' | '\u{feff}'
        | '\u{fff9}'..='\u{fffb}' | '\u{110bd}' | '\u{110cd}' | '\u{13430}'..='\u{1343f}' | '\u{1bca0}'..='\u{1bca3}'
        | '\u{1d173}'..='\u{1d17a}' | '\u{e0001}' | '\u{e0020}'..='\u{e007f}')
}

/// The name in a `Content-Disposition`: RFC 6266 §4.3 "Disposition Parameter: 'Filename'", that of `filename*` first.
fn stated(value: &[u8]) -> Option<String> {
    let (mut plain, mut extended) = (None, None);
    for (at, part) in parts(value).into_iter().enumerate() {
        let Some(is) = part.iter().position(|b| *b == b'=') else {
            continue;
        };
        // The type, unless a parameter stands in its place.
        debug_assert!(at == 0 || !part.is_empty(), "a part with a sign has a unit");
        let (name, value) = (part[..is].trim_ascii(), part[is + 1..].trim_ascii());
        let some = |of: String| Some(of).filter(|of| !of.is_empty());
        if plain.is_none() && name.eq_ignore_ascii_case(b"filename") {
            plain = words(&unquoted(value)).and_then(some);
        } else if extended.is_none() && name.eq_ignore_ascii_case(b"filename*") {
            extended = charset_text(value).and_then(some);
        }
    }
    extended.or(plain)
}

/// What stands between semicolons that no quotes are around.
fn parts(value: &[u8]) -> Vec<&[u8]> {
    let (mut all, mut from, mut is_quoted, mut is_escaped) = (Vec::new(), 0, false, false);
    for (at, b) in value.iter().enumerate() {
        match b {
            _ if is_escaped => is_escaped = false,
            b'\\' if is_quoted => is_escaped = true,
            b'"' => is_quoted = !is_quoted,
            b';' if !is_quoted => {
                all.push(&value[from..at]);
                from = at + 1;
            }
            _ => {}
        }
    }
    all.push(&value[from..]);
    all
}

fn unquoted(value: &[u8]) -> Vec<u8> {
    let inside = value.strip_prefix(b"\"");
    let Some(inside) = inside else {
        return value.to_vec();
    };
    let inside = inside.strip_suffix(b"\"").unwrap_or(inside);
    let (mut out, mut is_escaped) = (Vec::new(), false);
    for &b in inside {
        if b == b'\\' && !is_escaped {
            is_escaped = true;
        } else {
            out.push(b);
            is_escaped = false;
        }
    }
    out
}

/// `DecodeFilenameValue`: the words apart, each as RFC 2047 has it or with its percent signs decoded. None where one is no text.
fn words(value: &[u8]) -> Option<String> {
    let (mut out, mut was_encoded) = (String::new(), false);
    for run in value.chunk_by(|a, b| a.is_ascii_whitespace() == b.is_ascii_whitespace()) {
        if run[0].is_ascii_whitespace() {
            if !was_encoded {
                out.extend(std::iter::repeat_n(' ', run.len()));
            }
            continue;
        }
        let word = encoded_word(run);
        was_encoded = word.is_some();
        out += &match word {
            Some(word) => word,
            None if run.is_ascii() => String::from_utf8(percent::decode(run, false)).ok()?,
            None => String::from_utf8(run.to_vec()).ok()?,
        };
    }
    Some(out)
}

/// RFC 2047 §2 "Syntax of encoded-words", in the two charsets that names come in.
fn encoded_word(word: &[u8]) -> Option<String> {
    let inside = word.strip_prefix(b"=?")?.strip_suffix(b"?=")?;
    let mut parts = inside.splitn(3, |b| *b == b'?');
    let (charset, how, text) = (parts.next()?, parts.next()?, parts.next()?);
    let bytes = match how {
        b"B" | b"b" => base64_decode(text, Base64DecodePolicy::Forgiving)?,
        b"Q" | b"q" => {
            let text: Vec<u8> = text
                .iter()
                .map(|b| if *b == b'_' { b' ' } else { *b })
                .collect();
            let percent = text.iter().flat_map(|b| match b {
                b'=' => vec![b'%'],
                b'%' => b"%25".to_vec(),
                b => vec![*b],
            });
            percent::decode(&percent.collect::<Vec<_>>(), false)
        }
        _ => return None,
    };
    in_charset(charset, bytes)
}

/// RFC 8187 §3.2 "Parameter Value Character Encoding Information".
fn charset_text(value: &[u8]) -> Option<String> {
    let mut parts = value.splitn(3, |b| *b == b'\'');
    let (charset, _, text) = (parts.next()?, parts.next()?, parts.next()?);
    let is_plain = |b: &u8| b.is_ascii_graphic();
    if !text.iter().all(is_plain) {
        return None;
    }
    in_charset(charset, percent::decode(text, false))
}

fn in_charset(charset: &[u8], bytes: Vec<u8>) -> Option<String> {
    match charset {
        _ if charset.eq_ignore_ascii_case(b"utf-8") => String::from_utf8(bytes).ok(),
        _ if charset.eq_ignore_ascii_case(b"iso-8859-1") => {
            Some(bytes.into_iter().map(char::from).collect())
        }
        _ => None,
    }
}

/// Types with the extensions that files of them have, the usual one first: net/base/mime_util.cc's mappings, and what the systems' own lists
/// have of the types that are sent most.
const EXTENSIONS: &[(&str, &[&str])] = &[
    ("application/epub+zip", &["epub"]),
    ("application/gzip", &["gz", "tgz"]),
    ("application/java-archive", &["jar"]),
    ("application/javascript", &["js", "mjs"]),
    ("application/json", &["json"]),
    ("application/msword", &["doc", "dot"]),
    ("application/pdf", &["pdf"]),
    ("application/pgp-keys", &["asc"]),
    ("application/pkcs10", &["p10"]),
    ("application/pkcs7-mime", &["p7m", "p7c", "p7z"]),
    ("application/pkcs7-signature", &["p7s"]),
    ("application/pkix-cert", &["cer", "crt"]),
    ("application/postscript", &["ps", "ai", "eps"]),
    ("application/rtf", &["rtf"]),
    ("application/vnd.android.package-archive", &["apk"]),
    ("application/vnd.ms-excel", &["xls"]),
    ("application/vnd.ms-powerpoint", &["ppt"]),
    (
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        &["pptx"],
    ),
    (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &["xlsx"],
    ),
    (
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        &["docx"],
    ),
    ("application/vnd.rar", &["rar"]),
    ("application/wasm", &["wasm"]),
    ("application/x-7z-compressed", &["7z"]),
    ("application/x-bzip2", &["bz2"]),
    ("application/x-gzip", &["gz", "tgz"]),
    ("application/x-sh", &["sh"]),
    ("application/x-shockwave-flash", &["swf", "swl"]),
    ("application/x-tar", &["tar"]),
    ("application/x-x509-ca-cert", &["cer", "crt"]),
    ("application/x-xz", &["xz"]),
    ("application/xhtml+xml", &["xhtml", "xht", "xhtm"]),
    ("application/xml", &["xml"]),
    ("application/zip", &["zip"]),
    ("audio/aac", &["aac"]),
    ("audio/flac", &["flac"]),
    ("audio/mp4", &["m4a"]),
    ("audio/mpeg", &["mp3"]),
    ("audio/ogg", &["ogg", "oga", "opus"]),
    ("audio/wav", &["wav"]),
    ("audio/webm", &["weba"]),
    ("audio/x-m4a", &["m4a"]),
    ("audio/x-wav", &["wav"]),
    ("font/otf", &["otf"]),
    ("font/ttf", &["ttf"]),
    ("font/woff", &["woff"]),
    ("image/apng", &["apng"]),
    ("image/avif", &["avif"]),
    ("image/bmp", &["bmp"]),
    ("image/gif", &["gif"]),
    ("image/heic", &["heic"]),
    ("image/jpeg", &["jpg", "jpeg", "jfif", "pjpeg", "pjp"]),
    ("image/png", &["png"]),
    ("image/svg+xml", &["svg", "svgz"]),
    ("image/tiff", &["tiff", "tif"]),
    ("image/webp", &["webp"]),
    ("image/x-icon", &["ico"]),
    ("message/rfc822", &["eml"]),
    ("multipart/related", &["mhtml", "mht"]),
    ("text/calendar", &["ics"]),
    ("text/css", &["css"]),
    ("text/csv", &["csv"]),
    ("text/html", &["html", "htm", "shtml", "shtm", "ehtml"]),
    ("text/javascript", &["js", "mjs"]),
    ("text/markdown", &["md", "markdown"]),
    ("text/plain", &["txt", "text"]),
    ("text/vcard", &["vcf"]),
    ("text/xml", &["xml"]),
    ("video/mp4", &["mp4", "m4v"]),
    ("video/mpeg", &["mpg", "mpeg"]),
    ("video/ogg", &["ogv", "ogm"]),
    ("video/quicktime", &["mov"]),
    ("video/webm", &["webm"]),
    ("video/x-msvideo", &["avi"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn named(
        address: &str,
        disposition: Option<&[u8]>,
        suggested: &str,
        kind: &str,
        is_windows: bool,
    ) -> String {
        let url = Url::parse(address, None).expect("an address");
        let asked = Asked {
            url: &url,
            disposition,
            suggested,
            kind,
        };
        of(&asked, is_windows)
    }

    /// The names that Chrome 159 gave under Linux.
    #[test]
    fn a_download_is_called_as_in_chrome() {
        type Row = (
            &'static str,
            Option<&'static [u8]>,
            &'static str,
            &'static str,
            &'static str,
        );
        let rows: &[Row] = &[
            ("https://a.test/a.zip", None, "", "application/zip", "a.zip"),
            ("https://a.test/a", None, "", "application/zip", "a.zip"),
            (
                "https://a.test/a.php?x=1",
                None,
                "",
                "application/zip",
                "a.zip",
            ),
            ("https://a.test/a.php", None, "", "application/zip", "a.php"),
            (
                "https://a.test/a.bin?x=1",
                None,
                "",
                "application/octet-stream",
                "a.bin",
            ),
            (
                "https://a.test/dir/",
                None,
                "",
                "application/octet-stream",
                "download",
            ),
            (
                "https://a.test/",
                None,
                "",
                "application/octet-stream",
                "download",
            ),
            (
                "https://a.test/a%20b%2Fc.zip",
                None,
                "",
                "application/zip",
                "a b_c.zip",
            ),
            (
                "https://a.test/%E4%BD%A0.zip",
                None,
                "",
                "application/zip",
                "你.zip",
            ),
            (
                "https://a.test/%FF.zip",
                None,
                "",
                "application/zip",
                "download.zip",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"r.txt\""),
                "",
                "application/octet-stream",
                "r.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=r.txt; filename*=UTF-8''%e2%82%ac.txt"),
                "",
                "",
                "€.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"../../e.txt\""),
                "",
                "",
                "_.._e.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"..\\\\..\\\\e.txt\""),
                "",
                "",
                "_.._e.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\".profile\""),
                "",
                "",
                "profile",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"...\""),
                "",
                "",
                "download",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"a b . \""),
                "",
                "",
                "a b ._",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"con.txt\""),
                "",
                "",
                "con.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"a:b*c?d<e>f|g\\\"h.txt\""),
                "",
                "",
                "a_b_c_d_e_f_g_h.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"x.lnk\""),
                "",
                "",
                "x.lnk",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=a b.txt"),
                "",
                "",
                "a b.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"%41.txt\""),
                "",
                "",
                "A.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"=?UTF-8?B?4oKsLnR4dA==?=\""),
                "",
                "",
                "€.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"\xe2\x82\xac.txt\""),
                "",
                "",
                "€.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"\xa4.txt\""),
                "",
                "",
                "x",
            ),
            ("https://a.test/x", Some(b"attachment"), "", "", "x"),
            (
                "https://a.test/x",
                Some(b"attachment; name=\"n.txt\""),
                "",
                "",
                "x",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"\""),
                "",
                "",
                "x",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"a\x09b.txt\""),
                "",
                "",
                "a b.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; FILENAME = up.txt"),
                "",
                "",
                "up.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"one.txt\"; filename=\"two.txt\""),
                "",
                "",
                "one.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename='q.txt'"),
                "",
                "",
                "'q.txt'",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"a/b/c.txt\""),
                "",
                "",
                "a_b_c.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename*=UTF-8''a%2Fb.txt"),
                "",
                "",
                "a_b.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"q\\\"x.txt\""),
                "",
                "",
                "q_x.txt",
            ),
            (
                "https://a.test/x",
                Some(b"x; filename=e.txt"),
                "",
                "",
                "e.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"\xe2\x80\x8eb.txt\""),
                "",
                "",
                "_b.txt",
            ),
            (
                "https://a.test/x.html",
                Some(b"attachment"),
                "",
                "text/html",
                "x.html",
            ),
            (
                "https://a.test/y.txt",
                Some(b"attachment"),
                "",
                "image/png",
                "y.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"a\""),
                "",
                "application/octet-stream",
                "a",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"a\""),
                "",
                "image/jpeg",
                "a",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"a\""),
                "",
                "text/html",
                "a",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=\"a.b\""),
                "",
                "application/pdf",
                "a.b",
            ),
            (
                "https://a.test/x",
                Some(b"inline; filename=\"i.zip\""),
                "",
                "application/zip",
                "i.zip",
            ),
            (
                "https://a.test/x",
                Some(b"filename=\"only.txt\""),
                "",
                "application/zip",
                "only.txt",
            ),
            (
                "https://a.test/x",
                Some(b"attachment; filename=token.tar.gz"),
                "",
                "application/gzip",
                "token.tar.gz",
            ),
            ("https://a.test/t", None, "", "application/x-unknown", "t"),
            ("https://a.test/t", None, "", "image/tiff", "t.tiff"),
            ("https://a.test/t", None, "", "text/csv", "t.csv"),
            ("https://a.test/t", None, "", "application/msword", "t.doc"),
            ("https://a.test/t", None, "", "text/calendar", "t.ics"),
            ("https://a.test/t", None, "", "application/wasm", "t.wasm"),
            ("https://a.test/t", None, "", "font/woff2", "t"),
            ("https://a.test/t", None, "", "message/rfc822", "t.eml"),
            ("https://a.test/t", None, "", "application/x-tar", "t.tar"),
            ("https://a.test/t", None, "", "", "t"),
            (
                "https://a.test/same/a.txt",
                None,
                "named.txt",
                "application/octet-stream",
                "named.txt",
            ),
            (
                "https://a.test/same/a.txt",
                None,
                "",
                "application/octet-stream",
                "a.txt",
            ),
            (
                "https://a.test/same/h",
                Some(b"attachment; filename=\"its.txt\""),
                "mine.txt",
                "",
                "its.txt",
            ),
            (
                "https://a.test/same/i",
                Some(b"inline; filename=\"its.txt\""),
                "mine.txt",
                "",
                "its.txt",
            ),
            (
                "https://a.test/same/j",
                None,
                "a/b\\c.txt",
                "application/octet-stream",
                "a_b_c.txt",
            ),
            (
                "https://a.test/same/k",
                None,
                "noext",
                "image/png",
                "noext.png",
            ),
            (
                "https://a.test/same/l",
                None,
                ".x",
                "application/octet-stream",
                "x",
            ),
            (
                "https://a.test/same/m",
                None,
                "x.exe",
                "application/octet-stream",
                "x.exe",
            ),
            ("data:text/plain,hi", None, "d.txt", "text/plain", "d.txt"),
            ("data:text/plain,hi", None, "", "text/plain", "download.txt"),
            (
                "data:image/png;base64,AAAA",
                None,
                "",
                "image/png",
                "download.png",
            ),
            (
                "blob:https://a.test/980b70ba",
                None,
                "b.csv",
                "application/octet-stream",
                "b.csv",
            ),
            (
                "https://a.test/same/n.html",
                None,
                "",
                "text/html",
                "n.html",
            ),
            (
                "https://a.test/same/e404",
                None,
                "",
                "application/octet-stream",
                "e404",
            ),
            (
                "https://a.test/same/e404b",
                None,
                "n.txt",
                "application/octet-stream",
                "n.txt",
            ),
            (
                "https://a.test/same/s204",
                None,
                "n.txt",
                "application/octet-stream",
                "n.txt",
            ),
            ("https://a.test/same/a", None, "", "text/plain", "a.txt"),
            ("https://a.test/same/b", None, ".x", "text/plain", "x.txt"),
            ("https://a.test/same/c", None, "n", "text/plain", "n.txt"),
            (
                "https://a.test/same/d.php?x",
                None,
                "",
                "text/plain",
                "d.txt",
            ),
        ];
        for (address, disposition, suggested, kind, name) in rows {
            let own = named(address, *disposition, suggested, kind, false);
            assert_eq!(
                own,
                *name,
                "{address} {suggested} {:?}",
                disposition.map(String::from_utf8_lossy)
            );
        }
    }

    #[test]
    fn a_name_harms_no_windows() {
        for (suggested, name) in [
            ("con.txt", "_con.txt"),
            ("COM1", "_COM1.txt"),
            ("x.lnk", "x.download"),
            ("a. .", "a___.txt"),
            ("desktop.ini", "_desktop.ini"),
            ("a.{0-1}", "a.download"),
            ("console.txt", "console.txt"),
            ("com.txt", "com.txt"),
        ] {
            assert_eq!(
                named("https://a.test/", None, suggested, "text/plain", true),
                name,
                "{suggested}"
            );
        }
    }
}
