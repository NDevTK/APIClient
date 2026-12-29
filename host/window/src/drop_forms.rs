//! The forms that what is dragged has on Linux, by the names that X11's targets and Wayland's types share, as Chromium's
//! ui/base/x/x11_os_exchange_data_provider.cc reads them.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use crate::clipboard::{MOST, MOST_CUSTOM, MOST_MARKUP, Markup, markup};
use crate::drag_over::Carried;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// RFC 2483 §5 The text/uri-list Internet Media Type.
    List,
    /// The address and the title of a link, a line each, in UTF-16.
    Link,
    Text,
    /// A text whose bytes are the characters themselves.
    Latin,
    Html,
    Custom,
}

/// The names that are asked for, the best of a form first.
pub const NAMES: [(&str, Form); 9] = [
    ("text/uri-list", Form::List),
    ("text/x-moz-url", Form::Link),
    ("text/plain;charset=utf-8", Form::Text),
    ("UTF8_STRING", Form::Text),
    ("text/plain", Form::Text),
    ("STRING", Form::Latin),
    ("TEXT", Form::Latin),
    ("text/html", Form::Html),
    ("chromium/x-web-custom-data", Form::Custom),
];

impl Form {
    fn is_text(self) -> bool {
        matches!(self, Form::Text | Form::Latin)
    }

    /// The most bytes that are read of it.
    pub fn most(self) -> usize {
        match self {
            Form::Html => MOST_MARKUP,
            Form::Custom => MOST_CUSTOM,
            _ => MOST,
        }
    }
}

/// Those of `NAMES` to ask for, by their places, of what is offered.
pub fn wanted(is_offered: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut all: Vec<usize> = Vec::new();
    for at in (0..NAMES.len()).filter(|at| is_offered(*at)) {
        let has_text = all.iter().any(|of| NAMES[*of].1.is_text());
        if !(has_text && NAMES[at].1.is_text()) {
            all.push(at);
        }
    }
    all
}

impl Carried {
    /// The bytes of a form came.
    pub fn takes(&mut self, form: Form, bytes: Vec<u8>) {
        match form {
            Form::List => {
                self.files = files(&bytes);
                self.address = address(&bytes);
            }
            Form::Link => {
                let units = bytes.as_chunks().0.iter().map(|of| u16::from_ne_bytes(*of));
                let text = String::from_utf16_lossy(&units.collect::<Vec<_>>());
                let line = text.trim_start_matches('\u{feff}').lines().next();
                let line = line.filter(|line| !line.is_empty() && !line.starts_with("file:"));
                self.address = line.map(str::to_owned).or(self.address.take());
            }
            Form::Text => self.contents.text = Some(String::from_utf8_lossy(&bytes).into_owned()),
            Form::Latin => self.contents.text = Some(bytes.into_iter().map(char::from).collect()),
            Form::Html => {
                let text = Some(markup(&bytes)).filter(|text| text.len() <= MOST_MARKUP);
                self.contents.html = text.map(|text| Markup { text, part: None });
            }
            Form::Custom => self.contents.custom = Some(bytes),
        }
    }

    /// Each name that a program may ask by, with the bytes of it.
    pub fn forms(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = Vec::new();
        if let Some(address) = &self.address {
            let title = self.contents.text.as_ref().unwrap_or(address);
            let both = format!("{address}\n{}", title.lines().next().unwrap_or_default());
            let units = both.encode_utf16().flat_map(u16::to_ne_bytes);
            all.push(("text/uri-list", format!("{address}\r\n").into_bytes()));
            all.push(("text/x-moz-url", units.collect()));
            all.push(("_NETSCAPE_URL", both.into_bytes()));
        }
        if let Some(html) = &self.contents.html {
            all.push(("text/html", html.text.clone().into_bytes()));
        }
        if let Some(text) = &self.contents.text {
            for name in ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"] {
                all.push((name, text.clone().into_bytes()));
            }
        }
        let custom = self.contents.custom.iter();
        all.extend(custom.map(|of| ("chromium/x-web-custom-data", of.clone())));
        all
    }

    /// All forms came. A file manager has the addresses of its files for a text too, which is none.
    pub fn is_whole(&mut self) {
        let text = &mut self.contents.text;
        *text = text.take().filter(|text| {
            let is_empty = text.trim_end_matches('\0').is_empty();
            !is_empty && self.files.is_empty() && text.len() <= MOST
        });
    }
}

/// The lines of such a list that are addresses.
fn lines(list: &[u8]) -> impl Iterator<Item = &[u8]> {
    let all = list.split(|byte| matches!(byte, b'\r' | b'\n' | 0));
    all.filter(|line| !line.is_empty() && !line.starts_with(b"#"))
}

/// The first address that is no file's.
fn address(list: &[u8]) -> Option<String> {
    let line = lines(list).find(|line| !line.starts_with(b"file:"))?;
    String::from_utf8(line.to_vec()).ok()
}

/// The files of this machine in a list, by their paths.
fn files(list: &[u8]) -> Vec<PathBuf> {
    let paths = lines(list).filter_map(|line| {
        let rest = line.strip_prefix(b"file://")?;
        // A host stands before the path, or none.
        let path = &rest[rest.iter().position(|byte| *byte == b'/')?..];
        let mut bytes = Vec::with_capacity(path.len());
        let mut all = path.iter();
        while let Some(byte) = all.next() {
            let hex = |at: usize| char::from(*all.as_slice().get(at)?).to_digit(16);
            match (*byte, hex(0), hex(1)) {
                (b'%', Some(high), Some(low)) => {
                    bytes.push((high * 16 + low) as u8);
                    all.nth(1);
                }
                _ => bytes.push(*byte),
            }
        }
        (!bytes.contains(&0)).then(|| PathBuf::from(OsString::from_vec(bytes)))
    });
    paths.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(all: &[(Form, &[u8])]) -> Carried {
        let mut of = Carried::default();
        all.iter()
            .for_each(|(form, bytes)| of.takes(*form, bytes.to_vec()));
        of.is_whole();
        of
    }

    #[test]
    fn a_list_has_the_files_of_this_machine() {
        let list = b"# from a manager\r\nfile:///a%20b/%c3%a9%2x\r\nhttp://a.test/c\r\nfile://localhost/d\r\nfile:///e%00\r\n";
        let paths = ["/a b/\u{e9}%2x", "/d"].map(PathBuf::from);
        let of = of(&[(Form::List, list), (Form::Text, b"file:///a%20b")]);
        assert_eq!(of.files, paths);
        assert_eq!(of.address.as_deref(), Some("http://a.test/c"));
        assert_eq!(of.contents.text, None, "no program has it for a text");
    }

    #[test]
    fn a_link_has_its_address_from_either_form() {
        let link: Vec<u8> = "https://a.test/\u{e9}\nA page"
            .encode_utf16()
            .flat_map(u16::to_ne_bytes)
            .collect();
        let both = of(&[(Form::List, b"https://a.test/"), (Form::Link, &link)]);
        assert_eq!(both.address.as_deref(), Some("https://a.test/\u{e9}"));
        let one = of(&[(Form::List, b"https://a.test/"), (Form::Link, b"")]);
        assert_eq!(one.address.as_deref(), Some("https://a.test/"));
        assert_eq!(
            of(&[(Form::Latin, b"\xe9")]).contents.text.as_deref(),
            Some("\u{e9}")
        );
    }

    #[test]
    fn one_text_is_asked_for() {
        let names = |offered: &[&str]| {
            let all = wanted(|at| offered.contains(&NAMES[at].0));
            all.into_iter().map(|at| NAMES[at].0).collect::<Vec<_>>()
        };
        let all = ["STRING", "text/html", "UTF8_STRING", "image/png"];
        assert_eq!(names(&all), ["UTF8_STRING", "text/html"]);
        assert_eq!(names(&["text/plain", "TEXT"]), ["text/plain"]);
    }
}
