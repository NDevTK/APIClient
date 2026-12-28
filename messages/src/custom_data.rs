//! The types that a site gives what it copies beside a text and markup, all of them as one form of the system's clipboard: Chromium's
//! ui/base/clipboard/custom_data_helper.cc, 159.0.8154.112, whose browsers read here what is copied there. A base::Pickle has the size of what
//! is behind it, then how many types there are, and each with its data: the units of UTF-16, their number before them, filled up to a word.

/// The most bytes of all of them together.
pub const CUSTOM: usize = 1 << 23;

/// A type and its data, in units of UTF-16.
pub type Custom = [Vec<u16>; 2];

pub fn write(all: &[Custom]) -> Vec<u8> {
    let number = |n: usize| u32::try_from(n).expect("what a page has at once");
    let mut to = vec![0; 4];
    to.extend(number(all.len()).to_le_bytes());
    for text in all.as_flattened() {
        to.extend(number(text.len()).to_le_bytes());
        to.extend(text.iter().flat_map(|unit| unit.to_le_bytes()));
        to.resize(to.len().next_multiple_of(4), 0);
    }
    let size = number(to.len() - 4);
    to[..4].copy_from_slice(&size.to_le_bytes());
    to
}

/// None for bytes that are no such form. What stands behind it is none of it: the system may have more room for it than it has.
pub fn read(from: &[u8]) -> Option<Vec<Custom>> {
    let (size, rest) = from.split_first_chunk::<4>()?;
    let mut rest = rest.get(..u32::from_le_bytes(*size) as usize)?;
    let number = |rest: &mut &[u8]| {
        let (word, behind) = rest.split_first_chunk::<4>()?;
        *rest = behind;
        Some(u32::from_le_bytes(*word) as usize)
    };
    let text = |rest: &mut &[u8]| {
        let bytes = number(rest)?.checked_mul(2)?;
        let own = rest.get(..bytes)?;
        *rest = rest.get(bytes.next_multiple_of(4)..).unwrap_or_default();
        let units = own.as_chunks().0.iter().map(|of| u16::from_le_bytes(*of));
        Some(units.collect())
    };
    let count = {
        let (word, behind) = rest.split_first_chunk::<4>()?;
        rest = behind;
        u32::from_le_bytes(*word)
    };
    // Each takes some of the bytes that there are, whatever number is said of them.
    (0..count)
        .map(|_| Some([text(&mut rest)?, text(&mut rest)?]))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(all: &[[&str; 2]]) -> Vec<Custom> {
        let all = all.iter();
        all.map(|own| own.map(|text| text.encode_utf16().collect()))
            .collect()
    }

    #[test]
    fn what_is_written_is_read() {
        let mut all = of(&[["a/b", "漢🙂"], ["", ""], ["c", "\0x"]]);
        all[1][1] = vec![0xD800];
        let bytes = write(&all);
        assert_eq!(read(&bytes), Some(all));
        assert_eq!(
            read(&[&bytes[..], b"more"].concat()).map(|all| all.len()),
            Some(3)
        );
        assert_eq!(read(&write(&[])), Some(Vec::new()));
    }

    /// What Chrome 159 has on X11's clipboard after `setData("a/b", "x")`.
    #[test]
    fn the_bytes_are_those_of_chrome() {
        let bytes = b"\x18\0\0\0\x01\0\0\0\x03\0\0\0a\0/\0b\0\0\0\x01\0\0\0x\0\0\0";
        let bytes: &[u8] = bytes;
        assert_eq!(write(&of(&[["a/b", "x"]])), bytes);
    }

    #[test]
    fn what_is_no_such_form_is_none() {
        let whole = write(&of(&[["a/b", "x"]]));
        for end in 0..whole.len() - 2 {
            let mut cut = whole[..end].to_vec();
            assert_eq!(read(&cut), None, "{end}");
            if let Some(size) = end.checked_sub(4) {
                cut[..4].copy_from_slice(&(size as u32).to_le_bytes());
                assert_eq!(read(&cut), None, "{end} that says so");
            }
        }
        assert_eq!(read(&[&[8, 0, 0, 0][..], &[255; 8]].concat()), None);
    }
}
