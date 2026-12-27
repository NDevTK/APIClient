//! What CLDR says of each locale that Chrome has: a text by a name. `cldr.mjs` writes data.bin and says which names there are.

const DATA: &[u8] = include_bytes!("data.bin");

const TEXTS: usize = word(0);
const NAMES: usize = word(1);
const LOCALES: usize = word(2);
const ENTRIES: usize = word(3);

/// Where the parts begin: by the number of a text its start among the bytes, by that of a name its text, a row of three words by
/// that of a locale, then by the place of an entry its name in 16 bits and its text, and the bytes.
const STARTS: usize = 4;
const NAMED: usize = STARTS + TEXTS + 1;
const ROWS: usize = NAMED + NAMES;
const KEYS: usize = ROWS + 3 * LOCALES;
const VALUES: usize = KEYS + ENTRIES.div_ceil(2);
const BYTES: usize = 4 * (VALUES + ENTRIES);

const fn word(at: usize) -> usize {
    let at = 4 * at;
    u32::from_le_bytes([DATA[at], DATA[at + 1], DATA[at + 2], DATA[at + 3]]) as usize
}

fn text(number: usize) -> &'static str {
    let (from, to) = (word(STARTS + number), word(STARTS + number + 1));
    std::str::from_utf8(&DATA[BYTES + from..BYTES + to]).expect("cldr.mjs writes UTF-8")
}

/// The place of what `is` finds neither less nor greater among `count` in order.
fn find(count: usize, of: impl Fn(usize) -> &'static str, wanted: &str) -> Option<usize> {
    let (mut from, mut to) = (0, count);
    while from < to {
        let middle = (from + to) / 2;
        match of(middle).cmp(wanted) {
            std::cmp::Ordering::Equal => return Some(middle),
            std::cmp::Ordering::Less => from = middle + 1,
            std::cmp::Ordering::Greater => to = middle,
        }
    }
    None
}

/// A locale of the table.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Locale(u16);

/// A text with the rest of its name and with how many locales above says it.
#[derive(Clone, Copy, Debug)]
pub struct Named {
    pub name: &'static str,
    pub text: &'static str,
    pub above: u8,
}

/// What holds for all: under the locale of no name.
pub const ALL: Locale = Locale(0);

impl Locale {
    /// The one of exactly this tag.
    pub fn of(tag: &str) -> Option<Locale> {
        let row = find(LOCALES, |i| text(word(ROWS + 3 * i)), tag)?;
        Some(Locale(row as u16))
    }

    /// Whether Chrome says that it has it, where others are only what those have in common.
    pub fn is_available(self) -> bool {
        word(ROWS + 3 * usize::from(self.0) + 1) >> 16 == 1
    }

    pub fn tag(self) -> &'static str {
        text(word(ROWS + 3 * usize::from(self.0)))
    }

    /// The locale whose texts it has where it says nothing itself.
    fn above(self) -> Option<Locale> {
        let above = word(ROWS + 3 * usize::from(self.0) + 1) as u16;
        (above != u16::MAX).then_some(Locale(above))
    }

    /// The tag and those of the locales above it, but for the root.
    pub fn tags(self) -> Vec<&'static str> {
        let all = std::iter::successors(Some(self), |of| of.above());
        all.map(Locale::tag).filter(|tag| *tag != "und").collect()
    }

    /// The text of a name, of its own or of those above.
    pub fn text(self, name: &str) -> Option<&'static str> {
        self.nearest(name).map(|(text, _)| text)
    }

    /// The same with how many locales above has it.
    fn nearest(self, name: &str) -> Option<(&'static str, u8)> {
        let name = find(NAMES, |i| text(word(NAMED + i)), name)?;
        let key = |i: usize| {
            usize::from(u16::from_le_bytes([
                DATA[4 * KEYS + 2 * i],
                DATA[4 * KEYS + 2 * i + 1],
            ]))
        };
        let mut of = Some(self);
        let mut above = 0;
        while let Some(locale) = of {
            let row = ROWS + 3 * usize::from(locale.0) + 2;
            let end = match usize::from(locale.0) + 1 {
                LOCALES => ENTRIES,
                _ => word(row + 3),
            };
            let (mut from, mut to) = (word(row), end);
            while from < to {
                let middle = (from + to) / 2;
                match key(middle).cmp(&name) {
                    std::cmp::Ordering::Equal => return Some((text(word(VALUES + middle)), above)),
                    std::cmp::Ordering::Less => from = middle + 1,
                    std::cmp::Ordering::Greater => to = middle,
                }
            }
            of = locale.above();
            above += 1;
        }
        None
    }

    /// The texts whose names begin so, by the rest of the names in order: of each name the nearest one.
    pub fn all(self, begin: &str) -> Vec<Named> {
        let name = |i: usize| text(word(NAMED + i));
        let (mut from, mut to) = (0, NAMES);
        while from < to {
            let middle = (from + to) / 2;
            match name(middle) < begin {
                true => from = middle + 1,
                false => to = middle,
            }
        }
        let names = (from..NAMES)
            .map(name)
            .take_while(|name| name.starts_with(begin));
        let named = |name: &'static str| {
            let (text, above) = self.nearest(name)?;
            let name = &name[begin.len()..];
            Some(Named { name, text, above })
        };
        names.filter_map(named).collect()
    }

    /// The same where the table is sure to have it.
    pub fn say(self, name: &str) -> &'static str {
        self.text(name)
            .unwrap_or_else(|| panic!("{} has {name}", self.tag()))
    }
}
