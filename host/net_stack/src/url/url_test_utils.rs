//! Chromium url/url_test_utils.h at 159.0.8154.112: the 16-bit test inputs, written as UTF-16 constants as
//! TruncateWStringToUtf16 makes them from wchar_t literals.

/// The UTF-16 length of `s`.
pub const fn utf16_len(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut n = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let (width, units) = if b < 0x80 {
            (1, 1)
        } else if b < 0xe0 {
            (2, 1)
        } else if b < 0xf0 {
            (3, 1)
        } else {
            (4, 2)
        };
        i += width;
        n += units;
    }
    n
}

/// `s` as UTF-16. Precondition: N is utf16_len(s).
pub const fn utf16_array<const N: usize>(s: &str) -> [u16; N] {
    let bytes = s.as_bytes();
    let mut out = [0u16; N];
    let mut i = 0;
    let mut o = 0;
    while i < bytes.len() {
        let b = bytes[i] as u32;
        let (cp, width) = if b < 0x80 {
            (b, 1)
        } else if b < 0xe0 {
            (((b & 0x1f) << 6) | (bytes[i + 1] as u32 & 0x3f), 2)
        } else if b < 0xf0 {
            (
                ((b & 0x0f) << 12)
                    | ((bytes[i + 1] as u32 & 0x3f) << 6)
                    | (bytes[i + 2] as u32 & 0x3f),
                3,
            )
        } else {
            (
                ((b & 0x07) << 18)
                    | ((bytes[i + 1] as u32 & 0x3f) << 12)
                    | ((bytes[i + 2] as u32 & 0x3f) << 6)
                    | (bytes[i + 3] as u32 & 0x3f),
                4,
            )
        };
        if cp >= 0x10000 {
            out[o] = (0xd800 + ((cp - 0x10000) >> 10)) as u16;
            out[o + 1] = (0xdc00 + ((cp - 0x10000) & 0x3ff)) as u16;
            o += 2;
        } else {
            out[o] = cp as u16;
            o += 1;
        }
        i += width;
    }
    out
}

/// A string literal as a `&'static [u16]`.
macro_rules! w {
    ($s:expr) => {{
        const S: &str = $s;
        const N: usize = $crate::url::url_test_utils::utf16_len(S);
        const A: [u16; N] = $crate::url::url_test_utils::utf16_array::<N>(S);
        const W: &[u16] = &A;
        W
    }};
}
pub(crate) use w;

/// One test of WPT url/resources/urltestdata.json: input and base as a script's UTF-16 strings, lone surrogates
/// kept, and the expected href, protocol, username, password, host, hostname, port, pathname, search and hash.
pub struct WptCase {
    pub input: Vec<u16>,
    pub base: Option<Vec<u16>>,
    pub failure: bool,
    pub expected: [String; 10],
}

/// Reads RFC 8259 JSON text holding an array of comment strings and flat objects into its test cases. The
/// strings are kept as UTF-16, since the corpus has lone surrogates a UTF-8 string cannot hold.
pub fn json_cases(text: &str) -> Vec<WptCase> {
    let b = text.as_bytes();
    let mut i = 0;
    let ws = |i: &mut usize| {
        while *i < b.len() && matches!(b[*i], b' ' | b'\n' | b'\r' | b'\t') {
            *i += 1;
        }
    };
    let string = |i: &mut usize| -> Vec<u16> {
        assert_eq!(b[*i], b'"', "a string at {i}");
        *i += 1;
        let mut out = Vec::new();
        loop {
            match b[*i] {
                b'"' => {
                    *i += 1;
                    return out;
                }
                b'\\' => {
                    let e = b[*i + 1];
                    *i += 2;
                    match e {
                        b'u' => {
                            let hex = std::str::from_utf8(&b[*i..*i + 4]).unwrap();
                            out.push(u16::from_str_radix(hex, 16).unwrap());
                            *i += 4;
                        }
                        b'n' => out.push(10),
                        b't' => out.push(9),
                        b'r' => out.push(13),
                        b'b' => out.push(8),
                        b'f' => out.push(12),
                        c => out.push(u16::from(c)),
                    }
                }
                _ => {
                    let ch = text[*i..].chars().next().unwrap();
                    let mut buf = [0u16; 2];
                    out.extend_from_slice(ch.encode_utf16(&mut buf));
                    *i += ch.len_utf8();
                }
            }
        }
    };
    let mut cases = Vec::new();
    ws(&mut i);
    assert_eq!(b[i], b'[');
    i += 1;
    loop {
        ws(&mut i);
        match b[i] {
            b']' => break,
            b',' => i += 1,
            b'"' => {
                string(&mut i);
            }
            b'{' => {
                i += 1;
                let mut fields: Vec<(String, Option<Vec<u16>>)> = Vec::new();
                let mut failure = false;
                loop {
                    ws(&mut i);
                    if b[i] == b'}' {
                        i += 1;
                        break;
                    }
                    if b[i] == b',' {
                        i += 1;
                        continue;
                    }
                    let key = String::from_utf16(&string(&mut i)).unwrap();
                    ws(&mut i);
                    assert_eq!(b[i], b':');
                    i += 1;
                    ws(&mut i);
                    if b[i] == b'"' {
                        let value = string(&mut i);
                        fields.push((key, Some(value)));
                    } else if text[i..].starts_with("null") {
                        i += 4;
                        fields.push((key, None));
                    } else if text[i..].starts_with("true") {
                        i += 4;
                        failure |= key == "failure";
                    } else if text[i..].starts_with("false") {
                        i += 5;
                    } else {
                        panic!("an unexpected JSON value at {i}");
                    }
                }
                let get = |k: &str| {
                    fields
                        .iter()
                        .find(|(key, _)| key == k)
                        .and_then(|(_, v)| v.clone())
                };
                let text_of = |k: &str| {
                    get(k)
                        .map(|v| String::from_utf16_lossy(&v))
                        .unwrap_or_default()
                };
                cases.push(WptCase {
                    input: get("input").expect("every case has an input"),
                    base: get("base"),
                    failure,
                    expected: [
                        text_of("href"),
                        text_of("protocol"),
                        text_of("username"),
                        text_of("password"),
                        text_of("host"),
                        text_of("hostname"),
                        text_of("port"),
                        text_of("pathname"),
                        text_of("search"),
                        text_of("hash"),
                    ],
                });
            }
            c => panic!("an unexpected {c:#x} at {i}"),
        }
    }
    cases
}
