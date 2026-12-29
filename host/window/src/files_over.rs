//! Files of the person's that they drag over a window out of another program. winit says them one by one, as they come and as they are let go, and not
//! where the pointer is, which that program has meanwhile: the system is asked for it. A session of Wayland says all of it itself (wayland_selection.rs),
//! where winit has nothing of the kind.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::{Input, Modifiers};

/// How often the system is asked where the pointer is.
const AGAIN: Duration = Duration::from_millis(30);

/// What a session of Wayland says of one of its surfaces, by the address of that.
#[cfg(target_os = "linux")]
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub surface: usize,
    pub does: Does,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    Comes(Vec<PathBuf>),
    /// In the window's logical pixels.
    #[cfg(target_os = "linux")]
    Moves(f64, f64),
    Leaves,
    Falls,
}

#[derive(Default)]
pub struct FilesOver {
    comes: Vec<PathBuf>,
    /// They left the window before those came.
    left: bool,
    falls: bool,
    /// The shell knows of some.
    are_there: bool,
    /// Where the pointer is as somebody said last, where the shell heard that it is, and when that is asked again.
    at: Option<(f64, f64)>,
    told: Option<(f64, f64)>,
    due: Option<Instant>,
}

impl FilesOver {
    pub fn hears(&mut self, does: Does) {
        match does {
            Does::Comes(files) => self.comes.extend(files),
            #[cfg(target_os = "linux")]
            Does::Moves(x, y) => self.at = Some((x, y)),
            Does::Leaves => {
                self.comes.clear();
                self.left = true;
            }
            Does::Falls => self.falls = true,
        }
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
        if std::mem::take(&mut self.left) && std::mem::take(&mut self.are_there) {
            all.push(Input::Files(Vec::new()));
        }
        let is_new = !self.comes.is_empty();
        if is_new {
            self.are_there = true;
            all.push(Input::Files(std::mem::take(&mut self.comes)));
        }
        let falls = std::mem::take(&mut self.falls) && self.are_there;
        if !self.are_there {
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
            *self = FilesOver::default();
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_come_with_a_place_and_go_or_fall_once() {
        let mut over = FilesOver::default();
        let now = Instant::now();
        let goes_on = |over: &mut FilesOver, later, place| {
            over.goes_on(now + later, Modifiers::default(), || place)
        };
        let moved = |x, y| Input::PointerMoved {
            x,
            y,
            modifiers: Modifiers::default(),
        };
        let [a, b] = ["/a", "/b"].map(PathBuf::from);
        // They were there and gone again before anybody asked.
        over.hears(Does::Comes(vec![a.clone()]));
        over.hears(Does::Leaves);
        assert_eq!(goes_on(&mut over, AGAIN, Some((1.0, 1.0))), []);
        // One by one, as winit has it.
        over.hears(Does::Comes(vec![a.clone()]));
        over.hears(Does::Comes(vec![b.clone()]));
        let files = Input::Files(vec![a, b]);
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
