//! Chrome's own list of the hosts that are never asked by plain HTTP, which has each of them safe from the first request on. hosts.txt is the list, and
//! build.rs says how it is packed.

static PACKED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/strict_hosts"));

/// TransportSecurityState::IsBuildTimely: how long behind its day the list holds, in seconds. A site may have left it since.
const HOLDS: u64 = 70 * 24 * 60 * 60;

fn number(place: usize) -> usize {
    let (all, _) = PACKED.as_chunks::<4>();
    u32::from_le_bytes(all[place]) as usize
}

/// Whether the host is one of these, or is below one with whose name those are meant too, at so many seconds since 1970. The longest name that is of its
/// labels decides: DecodeHSTSPreload.
pub fn has(host: &str, now: u64) -> bool {
    if now >= number(0) as u64 * 24 * 60 * 60 + HOLDS {
        return false;
    }
    let mut above = std::iter::successors(Some(host), |of| Some(of.split_once('.')?.1));
    let found = above.find_map(|of| Some((of, found(of)?)));
    found.is_some_and(|(of, has_subdomains)| has_subdomains || of == host)
}

/// Whether those below this host are meant with it, or none where it is not listed itself.
fn found(host: &str) -> Option<bool> {
    let name: Vec<u8> = host.bytes().rev().collect();
    let count = number(1);
    let blocks = &PACKED[4 * (2 + count)..];
    // The first of a block is written whole.
    let first = |block: usize| {
        let at = number(2 + block);
        let length = usize::from(blocks[at + 1] / 2);
        &blocks[at + 2..at + 2 + length]
    };
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = usize::midpoint(low, high);
        match first(middle) <= &name[..] {
            true => low = middle + 1,
            false => high = middle,
        }
    }
    let block = low.checked_sub(1)?;
    let end = if low < count {
        number(2 + low)
    } else {
        blocks.len()
    };
    let mut rest = &blocks[number(2 + block)..end];
    let mut own: Vec<u8> = Vec::new();
    while let [same, length, more @ ..] = rest {
        let (letters, more) = more.split_at(usize::from(length / 2));
        own.truncate(usize::from(*same));
        own.extend(letters);
        if own == name {
            return Some(length % 2 == 1);
        }
        rest = more;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::followed_chromium::this_os;

    #[test]
    fn each_host_of_the_list_is_found_as_it_stands_there() {
        let text = include_str!("hosts.txt");
        let mut lines = text.lines();
        let head = lines.next().expect("a first line");
        for line in lines {
            let name = line.strip_suffix(" +");
            assert_eq!(found(name.unwrap_or(line)), Some(name.is_some()), "{line}");
        }
        let day = number(0) as u64;
        assert!(day > 20_000, "{head}: {day}");
        // A roll of the followed Chromium takes the list along: tools/strict_hosts.mjs.
        let followed = &this_os().hints.full_version[..];
        assert_eq!(head.split(' ').nth(2), Some(followed), "{head}");
        for none in ["", "com", "a.test", "zz.zz", "example.com"] {
            assert_eq!(found(none), None, "{none}");
        }
    }

    #[test]
    fn it_holds_for_ten_weeks_and_for_those_below_a_host() {
        let day = number(0) as u64 * 24 * 60 * 60;
        assert!(has("pypi.org", day) && has("a.b.pypi.org", day));
        assert!(has("pypi.org", day + HOLDS - 1) && !has("pypi.org", day + HOLDS));
        assert!(!has("notpypi.org", day) && !has("org", day));
    }
}
