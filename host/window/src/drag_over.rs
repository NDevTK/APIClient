//! What the person drags over a window out of another program, as each system says it (x11_drops.rs, wayland_selection.rs, windows_drops.rs), and what
//! the shell hears of that. winit says files alone, one by one and with no place: of it macOS has them, where the system is asked for the pointer.
//!
//! Residual. Not covered: macOS, where a text and a link are not taken, and every source hears that a copy was made. The next diff builds: the
//! `NSDraggingDestination` of a view of our own in place of winit's. Absence shows as: a link that is dragged over the window from Safari does nothing.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::clipboard::Contents;
use crate::{Input, Modifiers};

/// How often the system is asked where the pointer is, where it does not say so.
const AGAIN: Duration = Duration::from_millis(30);

/// What becomes of what is dragged, as bits.
pub mod effect {
    pub const COPY: u32 = 1;
    pub const LINK: u32 = 2;
    pub const MOVE: u32 = 4;
    pub const EVERY: u32 = COPY | LINK | MOVE;
}

/// What another program has the person drag, in each form that it gave: untrusted bytes, of which lengths and encodings alone were checked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carried {
    pub contents: Contents,
    /// Of a link.
    pub address: Option<String>,
    pub files: Vec<PathBuf>,
    /// Of `effect`, what that program allows.
    pub allowed: u32,
}

/// What a system says of one of its windows, by the number or the address that it has there.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub window: usize,
    pub does: Does,
}

/// Tells the loop of the windows.
pub type Tells = Arc<dyn Fn(Said) + Send + Sync>;

#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    Comes(Carried),
    /// In the pixels that the system has the window in.
    Moves(f64, f64),
    Leaves,
    Falls,
    /// What `Waker::drags` said is over a window of another program, which would do this with it by now, or over none any more. OLE says none of it.
    #[cfg(target_os = "linux")]
    Outside(Option<u32>),
    /// It was let go over one, which did this with it, or the system had it and that is over.
    #[cfg(not(target_os = "macos"))]
    Took(u32),
}

/// What the drag does where it is, as the shell said last: one of `effect`, or 0. A person has one pointer, and so there is one.
static DOES: AtomicU32 = AtomicU32::new(0);

pub fn does() -> u32 {
    DOES.load(Ordering::Relaxed)
}

/// Another drag begins, of which nobody said anything yet.
pub fn begins() {
    DOES.store(0, Ordering::Relaxed);
}

/// The shell says what it does now, which the other program shows the person.
pub fn says(effect: u32) {
    if DOES.swap(effect, Ordering::Relaxed) != effect {
        #[cfg(target_os = "linux")]
        match crate::clipboard::wayland_link() {
            Some(link) => link.is_answered(),
            None => crate::x11_drops::is_answered(),
        }
    }
}

#[derive(Default)]
pub struct DragOver {
    comes: Option<Carried>,
    /// The one before left the window.
    left: bool,
    falls: bool,
    /// The shell knows of it.
    is_there: bool,
    /// Where the pointer is as somebody said last, where the shell heard that it is, and when that is asked again.
    at: Option<(f64, f64)>,
    told: Option<(f64, f64)>,
    due: Option<Instant>,
}

impl DragOver {
    pub fn hears(&mut self, does: Does) {
        match does {
            Does::Comes(of) => match &mut self.comes {
                Some(comes) => comes.files.extend(of.files),
                None => self.comes = Some(of),
            },
            Does::Moves(x, y) => self.at = Some((x, y)),
            Does::Leaves => {
                self.comes = None;
                self.left = true;
            }
            Does::Falls => self.falls = true,
            #[cfg(target_os = "linux")]
            Does::Outside(_) => unreachable!("the shell's own goes out by it"),
            #[cfg(not(target_os = "macos"))]
            Does::Took(_) => unreachable!("the shell's own goes out by it"),
        }
    }

    pub fn is_there(&self) -> bool {
        self.is_there
    }

    /// When `goes_on` has something to do that nobody says.
    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    /// What the shell is to hear by now. `place`: where the pointer is in the window, of a system that says so only where it is asked.
    pub fn goes_on(
        &mut self,
        now: Instant,
        modifiers: Modifiers,
        place: impl FnOnce() -> Option<(f64, f64)>,
    ) -> Vec<Input> {
        let mut all = Vec::new();
        if std::mem::take(&mut self.left) && std::mem::take(&mut self.is_there) {
            all.push(Input::Carries(None));
        }
        let comes = self.comes.take();
        let is_new = comes.is_some();
        if is_new {
            self.is_there = true;
            all.push(Input::Carries(comes.map(Box::new)));
        }
        let falls = std::mem::take(&mut self.falls) && self.is_there;
        if !self.is_there {
            self.due = None;
            return all;
        }
        if is_new || falls || self.due.is_some_and(|due| due <= now) {
            let asked = place();
            self.at = asked.or(self.at);
            self.due = asked.map(|_| now + AGAIN);
        }
        if let Some((x, y)) = self.at.filter(|at| is_new || Some(*at) != self.told) {
            self.told = self.at;
            all.push(Input::PointerMoved { x, y, modifiers });
        }
        if falls {
            all.push(Input::Falls);
            *self = DragOver::default();
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_with_a_place_and_goes_or_falls_once() {
        let mut over = DragOver::default();
        let now = Instant::now();
        let goes_on = |over: &mut DragOver, later, place| {
            over.goes_on(now + later, Modifiers::default(), || place)
        };
        let moved = |x, y| Input::PointerMoved {
            x,
            y,
            modifiers: Modifiers::default(),
        };
        let of = |files: &[&str]| Carried {
            files: files.iter().map(PathBuf::from).collect(),
            ..Carried::default()
        };
        // They were there and gone again before anybody asked.
        over.hears(Does::Comes(of(&["/a"])));
        over.hears(Does::Leaves);
        assert_eq!(goes_on(&mut over, AGAIN, Some((1.0, 1.0))), []);
        // One by one, as winit has it.
        over.hears(Does::Comes(of(&["/a"])));
        over.hears(Does::Comes(of(&["/b"])));
        let files = Input::Carries(Some(Box::new(of(&["/a", "/b"]))));
        assert_eq!(
            goes_on(&mut over, AGAIN, Some((1.0, 1.0))),
            [files, moved(1.0, 1.0)]
        );
        // The pointer is asked for no more often than that, and says nothing where it stands.
        assert_eq!(goes_on(&mut over, AGAIN, Some((2.0, 1.0))), []);
        assert_eq!(
            goes_on(&mut over, AGAIN * 2, Some((2.0, 1.0))),
            [moved(2.0, 1.0)]
        );
        assert_eq!(goes_on(&mut over, AGAIN * 3, Some((2.0, 1.0))), []);
        over.hears(Does::Falls);
        assert_eq!(
            goes_on(&mut over, AGAIN * 3, Some((3.0, 1.0))),
            [moved(3.0, 1.0), Input::Falls]
        );
        assert_eq!(over.due(), None);
        over.hears(Does::Leaves);
        assert_eq!(goes_on(&mut over, AGAIN * 9, None), []);
    }
}
