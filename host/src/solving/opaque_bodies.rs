//! Fetch §2.2.6 "opaque filtered response": the bodies that a page's scripts may not read, and may have a cache keep. The zone has them for that, by the
//! request that each came to, until the page is over or later ones need the room: the page is told neither that nor how long one is.

use std::collections::BTreeMap;

/// How many bytes a page has of them at most.
const MOST: usize = 64 << 20;

#[derive(Default)]
pub struct OpaqueBodies {
    all: BTreeMap<u32, Body>,
    size: usize,
}

#[derive(Default)]
struct Body {
    bytes: Vec<u8>,
    is_whole: bool,
}

/// What there is of one.
#[derive(PartialEq, Eq, Debug)]
pub enum Has<'b> {
    Is(&'b [u8]),
    /// More is to come of it.
    Comes,
    /// It failed, or is gone.
    Nothing,
}

impl OpaqueBodies {
    pub fn begins(&mut self, request: u32) {
        self.all.insert(request, Body::default());
    }

    /// The next bytes of one that begun, of which the oldest go where they are too many: that one with them, where it is so long itself.
    pub fn goes_on(&mut self, request: u32, bytes: &[u8]) {
        let Some(of) = self.all.get_mut(&request) else {
            return;
        };
        of.bytes.extend_from_slice(bytes);
        self.size += bytes.len();
        while self.size > MOST {
            let (_, gone) = self.all.pop_first().expect("some have bytes");
            self.size -= gone.bytes.len();
        }
    }

    pub fn ends(&mut self, request: u32, is_whole: bool) {
        if is_whole {
            if let Some(of) = self.all.get_mut(&request) {
                of.is_whole = true;
            }
        } else if let Some(gone) = self.all.remove(&request) {
            self.size -= gone.bytes.len();
        }
    }

    pub fn of(&self, request: u32) -> Has<'_> {
        match self.all.get(&request) {
            Some(of) if of.is_whole => Has::Is(&of.bytes),
            Some(_) => Has::Comes,
            None => Has::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_has_so_many_of_the_last() {
        let mut all = OpaqueBodies::default();
        for request in 1..4 {
            all.begins(request);
            all.goes_on(request, &[request as u8; 9]);
        }
        assert_eq!(all.of(1), Has::Comes);
        all.ends(1, true);
        all.ends(2, false);
        assert_eq!((all.of(1), all.of(2)), (Has::Is(&[1; 9]), Has::Nothing));
        all.goes_on(3, &vec![0; MOST - 9]);
        assert_eq!((all.of(1), all.of(3)), (Has::Nothing, Has::Comes));
        // One that is longer than all may be goes itself, and what still comes of it is nobody's.
        all.goes_on(3, &[0]);
        all.goes_on(3, &[0]);
        all.ends(3, true);
        assert_eq!((all.of(3), all.size), (Has::Nothing, 0));
    }
}
