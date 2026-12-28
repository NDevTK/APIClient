//! ISO/IEC 18181-2: a file whose boxes have a codestream among them, whole or in parts, or that is one.

use super::Fault;
use std::collections::BTreeMap;

const SIGNATURE: &[u8] = b"\0\0\0\x0cJXL \r\n\x87\n";
const CODESTREAM: &[u8] = b"\xff\n";

const BROKEN: Fault = Fault::Broken("the boxes of a file");

/// Whether bytes are such a file (Blink's `MatchesJXLSignature`, which asks for twelve of them).
pub fn is(bytes: &[u8]) -> bool {
    bytes.len() >= SIGNATURE.len()
        && (bytes.starts_with(CODESTREAM) || bytes.starts_with(SIGNATURE))
}

/// The codestream of a file, and what is wrong for whoever needs more of it than there is.
pub fn codestream(bytes: &[u8]) -> (Vec<u8>, Fault) {
    if bytes.starts_with(CODESTREAM) {
        return (bytes.to_vec(), Fault::Cut);
    }
    let mut all = Vec::new();
    let end = gather(&bytes[SIGNATURE.len()..], &mut all);
    (all, end)
}

/// The next so many bytes, which the end of a file may cut.
fn take<'a>(rest: &mut &'a [u8], count: usize) -> Result<&'a [u8], Fault> {
    let (own, more) = rest.split_at_checked(count).ok_or(Fault::Cut)?;
    *rest = more;
    Ok(own)
}

fn number(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0, |sum, byte| sum << 8 | u32::from(*byte))
}

fn gather(mut rest: &[u8], all: &mut Vec<u8>) -> Fault {
    match go(&mut rest, all) {
        Err(fault) => fault,
        Ok(()) => Fault::Broken("a codestream that ends before its picture does"),
    }
}

fn go(rest: &mut &[u8], all: &mut Vec<u8>) -> Result<(), Fault> {
    let mut version = None;
    // The last part of the codestream that was there.
    let mut seen: Option<u32> = None;
    let mut has_level = false;
    // Parts that came before those that they follow.
    let mut early: BTreeMap<u32, (&[u8], bool)> = BTreeMap::new();
    loop {
        let start = take(rest, 8)?;
        let name: [u8; 4] = *start[4..].first_chunk().expect("a name");
        if version.is_none() && name != *b"ftyp" {
            return Err(BROKEN);
        }
        let len = match number(&start[..4]) {
            0 => None,
            1 => {
                let long = take(rest, 8)?;
                let long = u64::from(number(&long[..4])) << 32 | u64::from(number(&long[4..]));
                Some(long.checked_sub(16).ok_or(BROKEN)?)
            }
            len => Some(u64::from(len).checked_sub(8).ok_or(BROKEN)?),
        };
        let own: usize = match &name {
            b"jxlp" | b"brob" => 4,
            b"ftyp" => 8,
            b"jxll" => 1,
            _ => 0,
        };
        let head = take(rest, own)?;
        let len = match len {
            None => None,
            Some(len) => Some(len.checked_sub(own as u64).ok_or(BROKEN)?),
        };
        let has = rest.len();
        let is_whole = len.is_some_and(|len| len <= has as u64);
        let content = take(rest, len.map_or(has, |len| len.min(has as u64) as usize))?;
        // One that is cut, or that has no end.
        let end = |fault: Result<(), Fault>| if is_whole { fault } else { Err(Fault::Cut) };
        match &name {
            b"ftyp" => {
                let number = number(&head[4..]);
                if version.is_some() || &head[..4] != b"jxl " || number > 1 {
                    return Err(BROKEN);
                }
                version = Some(number);
            }
            b"jxlc" => {
                if seen.is_some() {
                    return Err(BROKEN);
                }
                all.extend(content);
                return end(Ok(()));
            }
            b"jxlp" => {
                let (is_last, at) = (head[0] >= 0x80, number(head) & 0x7fff_ffff);
                let wanted = seen.map_or(0, |last| last + 1);
                if at < wanted
                    || (at > wanted
                        && (version != Some(1) || early.contains_key(&at) || len.is_none()))
                {
                    return Err(BROKEN);
                }
                if at > wanted {
                    early.insert(at, (content, is_last));
                } else {
                    let (mut next, mut is_end) = (at, is_last);
                    all.extend(content);
                    end(Ok(()))?;
                    while let Some((content, is_last)) =
                        early.remove(&(next + 1)).filter(|_| !is_end)
                    {
                        all.extend(content);
                        (next, is_end) = (next + 1, is_last);
                    }
                    seen = Some(next);
                    if is_end {
                        return Ok(());
                    }
                }
            }
            b"brob" => {
                if head == b"brob" || head == b"jbrd" || head.starts_with(b"jxl") {
                    return Err(BROKEN);
                }
            }
            b"jxll" => {
                if seen.is_some() || has_level || len != Some(0) || !matches!(head[0], 5 | 10) {
                    return Err(BROKEN);
                }
                has_level = true;
            }
            _ => {}
        }
        end(Ok(()))?;
    }
}
