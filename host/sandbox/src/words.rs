//! What a sandboxed program writes on its standard error. It holds the end of a pipe that is written to, and nothing of the spawner's own there: that
//! may be a terminal, which is read as well, and whose window is named and whose keys are set by what is written to it. The spawner writes on what
//! comes, as letters alone.

use std::io::{BufRead, BufReader, PipeWriter, Read, Write};

/// So many bytes of one program are written on.
const MOST: usize = 1 << 20;
/// A longer line is several.
const LINE: u64 = 1 << 14;

/// The end that a program is given, whose words this process writes on until nobody has it.
pub(crate) fn passes_on() -> PipeWriter {
    let (from, to) = std::io::pipe().expect("a pipe for the words of a process");
    let relay = std::thread::Builder::new().name("words".to_owned());
    let relay = relay.spawn(move || writes_on(from, std::io::stderr(), MOST));
    relay.expect("a thread for the words of a process");
    to
}

fn writes_on(from: impl Read, mut to: impl Write, most: usize) {
    let mut from = BufReader::new(from);
    let (mut line, mut left) = (Vec::new(), most);
    loop {
        line.clear();
        let read = from.by_ref().take(LINE).read_until(b'\n', &mut line);
        // An end that fails is one that nobody writes to any more.
        if read.unwrap_or(0) == 0 {
            return;
        }
        if left == 0 {
            // The program goes on as long as somebody reads.
            continue;
        }
        let is_last = line.len() >= left;
        line.truncate(left);
        left -= line.len();
        if line.last() == Some(&b'\n') {
            line.pop();
        }
        for byte in &mut line {
            if !matches!(byte, b' '..=b'~') {
                *byte = b'?';
            }
        }
        line.push(b'\n');
        if is_last {
            line.extend_from_slice(b"[host] what this process says from here on is not written\n");
        }
        // Where nobody reads this process's own there is nothing to do about it.
        let _ = to.write_all(&line);
    }
}

#[cfg(test)]
mod tests {
    use super::writes_on;

    fn written(words: &[u8], most: usize) -> String {
        let mut to = Vec::new();
        writes_on(words, &mut to, most);
        String::from_utf8(to).expect("they are letters")
    }

    #[test]
    fn letters_alone_are_written_on() {
        let words = b"@E {\"a\":1}\n\x1b]0;a name\x07\r\xc3\xa9\nno end";
        let to = "@E {\"a\":1}\n?]0;a name????\nno end\n";
        assert_eq!(written(words, 1000), to);
    }

    #[test]
    fn a_process_that_says_much_is_read_and_not_written() {
        let last = "[host] what this process says from here on is not written\n";
        let of = written("abc\n".repeat(10).as_bytes(), 10);
        assert_eq!(of, format!("abc\nabc\nab\n{last}"));
    }
}
