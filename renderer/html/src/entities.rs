//! HTML §13.5 Named character references: the standard's own table, sorted by the names' bytes.

/// A line for each name: the name, a tab, and its code points in hexadecimal.
const TABLE: &str = include_str!("entities.txt");
const COUNT: usize = 2231;
/// The longest name, its semicolon included.
pub const LONGEST: usize = 32;

/// Where each line begins, and the end of the last.
const LINES: [u16; COUNT + 1] = {
    let bytes = TABLE.as_bytes();
    let mut lines = [0; COUNT + 1];
    let (mut at, mut line) = (0, 0);
    while at < bytes.len() {
        if bytes[at] == b'\n' {
            line += 1;
            lines[line] = (at + 1) as u16;
        }
        at += 1;
    }
    assert!(line == COUNT, "the table has another number of lines");
    lines
};

fn line(index: usize) -> &'static str {
    &TABLE[LINES[index] as usize..LINES[index + 1] as usize - 1]
}

/// The length of each name.
const NAMES: [u8; COUNT] = {
    let bytes = TABLE.as_bytes();
    let mut lengths = [0; COUNT];
    let mut line = 0;
    while line < COUNT {
        while bytes[LINES[line] as usize + lengths[line] as usize] != b'\t' {
            lengths[line] += 1;
        }
        line += 1;
    }
    lengths
};

fn name(index: usize) -> &'static [u8] {
    let from = LINES[index] as usize;
    &TABLE.as_bytes()[from..from + NAMES[index] as usize]
}

/// How far a name was matched: the lines whose names begin with the characters so far, and the longest whole name met.
#[derive(Clone, Copy, Default)]
pub struct Match {
    from: u16,
    to: u16,
    /// The line of that name, plus one.
    found: u16,
    /// Its length.
    pub length: u8,
}

impl Match {
    pub fn new() -> Match {
        Match {
            to: COUNT as u16,
            ..Match::default()
        }
    }

    /// Whether some name begins with the `at` characters matched before and `c` behind them. If not, nothing changed.
    pub fn take(&mut self, at: usize, c: u8) -> bool {
        let lines = |from: usize, to: usize, below: &dyn Fn(u8) -> bool| {
            let (mut low, mut high) = (from, to);
            while low < high {
                let middle = (low + high) / 2;
                // A name that ends here sorts before every longer one.
                if name(middle).get(at).is_none_or(|c| below(*c)) {
                    low = middle + 1;
                } else {
                    high = middle;
                }
            }
            low
        };
        let from = lines(self.from as usize, self.to as usize, &|other| other < c);
        let to = lines(from, self.to as usize, &|other| other <= c);
        if from == to {
            return false;
        }
        (self.from, self.to) = (from as u16, to as u16);
        if name(from).len() == at + 1 {
            (self.found, self.length) = (from as u16 + 1, at as u8 + 1);
        }
        true
    }

    /// The characters of the longest name met.
    pub fn characters(self) -> impl Iterator<Item = char> {
        let line = self.found.checked_sub(1).map_or("\t", |i| line(i as usize));
        let codes = line.split('\t').nth(1).unwrap_or_default();
        codes.split_ascii_whitespace().map(|code| {
            u32::from_str_radix(code, 16)
                .ok()
                .and_then(char::from_u32)
                .expect("the table holds code points")
        })
    }

    pub fn is_found(self) -> bool {
        self.found != 0
    }

    pub fn number(self) -> u64 {
        u64::from(self.from)
            | u64::from(self.to) << 16
            | u64::from(self.found) << 32
            | u64::from(self.length) << 48
    }

    pub fn of(number: u64) -> Match {
        Match {
            from: number as u16,
            to: (number >> 16) as u16,
            found: (number >> 32) as u16,
            length: (number >> 48) as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn longest(text: &str) -> (usize, String) {
        let mut matched = Match::new();
        for (at, c) in text.bytes().enumerate() {
            if !matched.take(at, c) {
                break;
            }
        }
        (matched.length as usize, matched.characters().collect())
    }

    #[test]
    fn the_longest_name_is_found() {
        assert_eq!(longest("notit;"), (3, "\u{ac}".into()));
        assert_eq!(longest("notin;"), (6, "\u{2209}".into()));
        assert_eq!(longest("noti"), (3, "\u{ac}".into()));
        assert_eq!(longest("nope"), (0, String::new()));
        assert_eq!(longest("NotEqualTilde;"), (14, "\u{2242}\u{338}".into()));
        assert_eq!(
            longest("CounterClockwiseContourIntegral;"),
            (LONGEST, "\u{2233}".into())
        );
        assert_eq!(longest("zwnj;x"), (5, "\u{200c}".into()));
    }

    #[test]
    fn every_name_finds_its_own_line() {
        for i in 0..COUNT {
            let name = std::str::from_utf8(name(i)).unwrap();
            assert_eq!(longest(name).0, name.len(), "{name}");
        }
    }
}
