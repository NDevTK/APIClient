//! "HTML Format", the form of markup on the clipboard of Windows (Win32, "HTML Clipboard Format"): lines that say where the bytes of the markup
//! and those of the copied part of it begin and end, and the markup behind them, in UTF-8. As ui/base/clipboard/clipboard_util_win.cc of
//! Chromium 159.0.8154.112 writes and reads it.
//!
//! Chrome also writes `SourceURL`, the address of the page. That is left out by choice: every address in what a page copies is whole, so no reader
//! needs it, and where the person was is not for every program that reads their clipboard.

use super::Markup;

const HEAD: &str = "<html>\r\n<body>\r\n<!--StartFragment-->";
const TAIL: &str = "<!--EndFragment-->\r\n</body>\r\n</html>";

/// HtmlToCFHtml.
pub fn write(markup: &str) -> Vec<u8> {
    let lines = |[start, end, from, to]: [usize; 4]| {
        format!(
            "Version:0.9\r\nStartHTML:{start:010}\r\nEndHTML:{end:010}\r\nStartFragment:{from:010}\r\nEndFragment:{to:010}\r\n"
        )
    };
    let start = lines([0; 4]).len();
    let from = start + HEAD.len();
    let to = from + markup.len();
    let lines = lines([start, to + TAIL.len(), from, to]);
    [
        lines.as_bytes(),
        HEAD.as_bytes(),
        markup.as_bytes(),
        TAIL.as_bytes(),
    ]
    .concat()
}

fn find(of: &[u8], what: &str, from: usize) -> Option<usize> {
    let found = of.get(from..)?.windows(what.len());
    found
        .into_iter()
        .position(|at| at == what.as_bytes())
        .map(|at| from + at)
}

fn rfind(of: &[u8], what: &str) -> Option<usize> {
    of.windows(what.len()).rposition(|at| at == what.as_bytes())
}

/// CFHtmlExtractMetadata and ClipboardWin::ReadHTMLInternal, for the bytes of any program: the markup from its `html` tag on, and which of it was
/// copied. None where that is not said, or is nowhere in it.
pub fn read(bytes: &[u8]) -> Option<Markup> {
    let end = bytes.iter().position(|byte| *byte == 0);
    let bytes = &bytes[..end.unwrap_or(bytes.len())];
    let start = find(&bytes.to_ascii_lowercase(), "<html", 0)?;
    let said = |name: &str| -> Option<usize> {
        let line = &bytes[find(bytes, name, 0)? + name.len()..];
        let digits = line.iter().take_while(|byte| byte.is_ascii_digit());
        let number = String::from_utf8(digits.copied().collect()).ok()?;
        number.parse().ok()
    };
    let [from, to] = match find(bytes, "<!--StartFragment", start) {
        Some(tag) => {
            let tail = &bytes[..rfind(bytes, "<!--EndFragment")?];
            [find(bytes, ">", tag)? + 1, tail.len()]
        }
        None => [said("StartFragment:")?, said("EndFragment:")?],
    };
    if !(start <= from && from <= to && to <= bytes.len()) {
        return None;
    }
    let parts = [&bytes[start..from], &bytes[from..to], &bytes[to..]];
    let parts = parts.map(String::from_utf8_lossy);
    let units = |text: &str| u32::try_from(text.encode_utf16().count()).ok();
    let from = units(&parts[0])?;
    let part = [from, from.checked_add(units(&parts[1])?)?];
    Some(Markup {
        text: parts.concat(),
        part: Some(part),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meant(markup: &Markup) -> String {
        let units: Vec<u16> = markup.text.encode_utf16().collect();
        let [from, to] = markup.part.expect("it is said").map(|at| at as usize);
        String::from_utf16_lossy(&units[from..to])
    }

    #[test]
    fn what_is_written_is_read_again() {
        for text in ["<b>é漢😀</b>", "", "<!--EndFragment-->a"] {
            let bytes = write(text);
            let said = String::from_utf8(bytes.clone()).expect("UTF-8");
            let at = |name: &str| -> usize {
                let line = said.lines().find_map(|line| line.strip_prefix(name));
                line.expect("a line").parse().expect("a number")
            };
            assert_eq!(
                &bytes[at("StartFragment:")..at("EndFragment:")],
                text.as_bytes()
            );
            let html = &said[at("StartHTML:")..at("EndHTML:")];
            assert!(html.starts_with("<html>") && html.ends_with("</html>"));
            assert_eq!(meant(&read(&bytes).expect("markup")), text);
        }
    }

    #[test]
    fn another_program_is_read_by_its_tags_or_its_numbers_or_not_at_all() {
        let of = |text: &str| read(text.as_bytes()).map(|markup| meant(&markup));
        let tags = "StartFragment:9\r\n<HTML><p>é<!--StartFragment --><b>a</b><!--EndFragment--></HTML>\0rest";
        assert_eq!(of(tags).as_deref(), Some("<b>a</b>"));
        let numbers = "StartFragment:0000000057\r\nEndFragment:0000000058\r\n<html>abc</html>";
        assert_eq!(of(numbers).as_deref(), Some("b"));
        for wrong in [
            "",
            "<b>a</b>",
            "<html>a</html>",
            "StartFragment:1\nEndFragment:3\n<html>a</html>",
            "StartFragment:36\nEndFragment:99999999999999999999999\n<html>a</html>",
            "StartFragment:45\nEndFragment:40\n<html>aaaaaaaaaaaaaaaaaa</html>",
            "<html><!--StartFragment-->a",
            "<html><!--EndFragment--><!--StartFragment-->a",
            "<html><!--StartFragment",
        ] {
            assert_eq!(of(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_number_inside_of_a_letter_parts_no_letter() {
        let markup = read("StartFragment:42\nEndFragment:44\n<html>é漢</html>".as_bytes());
        let markup = markup.expect("markup");
        assert!(markup.text.starts_with("<html>") && markup.text.ends_with("</html>"));
        meant(&markup);
    }
}
