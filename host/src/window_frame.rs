//! The frame of a window that the system draws none for (`apiclient_window::Frame::Shell`), as Chrome 159 has it on such a system: its buttons stand
//! at the right end of the tab strip, or of a popup's address, and the rest of that is what the person takes the window by. On Windows the system does
//! what the person asks of these parts, by where they are (`Shell::frame_laid`); on the others the shell tells it.
//!
//! Residual. Not covered: a contrast theme of Windows, whose colours neither these buttons nor the strip and the toolbar have. The next diff builds: the
//! toolbar's colours from the system's for such a theme (GetSysColor), told anew with WM_SYSCOLORCHANGE. Absence shows as: a light toolbar in a black
//! theme.
//!
//! Residual. Not covered: which buttons the person's desktop has, and at which side (GNOME's `button-layout`, which is the closing one alone until
//! they chose others). The next diff builds: the settings portal of the desktop, asked over D-Bus. Absence shows as: three buttons beside Chrome's
//! one.

use std::time::{Duration, Instant};

pub use apiclient_window::FramePart as Part;
use apiclient_window::{Buttons, Frames};

/// How wide one of its buttons is and how high at the most, and how wide all are with what is free before them, in logical pixels. Those of Windows are
/// `WindowFrameUtil`'s, with the pixel between them.
pub fn button(of: Buttons) -> [f32; 2] {
    match of {
        Buttons::Own => [34.0, f32::INFINITY],
        Buttons::Windows { .. } => [46.0, 29.0],
    }
}

pub fn buttons(of: Buttons) -> f32 {
    3.0 * button(of)[0] + 4.0
}

/// How far the pointer goes before it takes the window along (`View::GetHorizontalDragThreshold`), and until when and how near a second press belongs
/// to the first (`ui::kDoubleClickTimeMs` and `MouseEvent::IsRepeatedClickEvent`).
const FAR: f64 = 8.0;
const TWICE: Duration = Duration::from_millis(500);
const NEAR: f64 = 2.0;

/// What comes of an act on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Came {
    Nothing,
    Does(Frames),
    Closes,
}

/// The pointer on a frame. Places are in logical pixels.
#[derive(Default)]
pub struct Hold {
    /// Where the primary button went down on which part, while it is.
    down: Option<((f64, f64), Part)>,
    /// The last press of the grip.
    last: Option<((f64, f64), Instant)>,
}

fn is_near(one: (f64, f64), other: (f64, f64), most: f64) -> bool {
    (one.0 - other.0).abs() <= most && (one.1 - other.1).abs() <= most
}

impl Hold {
    pub fn is_down(&self) -> bool {
        self.down.is_some()
    }

    pub fn presses(&mut self, at: (f64, f64), part: Part, now: Instant) -> Came {
        if part == Part::Grip {
            let is_second = |of: &((f64, f64), Instant)| {
                is_near(of.0, at, NEAR) && now.duration_since(of.1) < TWICE
            };
            if self.last.take().as_ref().is_some_and(is_second) {
                return Came::Does(Frames::Enlarges);
            }
            self.last = Some((at, now));
        }
        self.down = Some((at, part));
        Came::Nothing
    }

    pub fn moves(&mut self, at: (f64, f64)) -> Came {
        let is_taken = |of: &mut ((f64, f64), Part)| of.1 == Part::Grip && !is_near(of.0, at, FAR);
        match self.down.take_if(is_taken) {
            // The system has the pointer from now on, and tells of no release.
            Some(_) => Came::Does(Frames::Moves),
            None => Came::Nothing,
        }
    }

    /// `part`: what is there now.
    pub fn releases(&mut self, part: Option<Part>) -> Came {
        let pressed = self.down.take().map(|(_, part)| part);
        match pressed.filter(|_| pressed == part) {
            Some(Part::Minimises) => Came::Does(Frames::Minimises),
            Some(Part::Enlarges) => Came::Does(Frames::Enlarges),
            Some(Part::Closes) => Came::Closes,
            Some(Part::Grip) | None => Came::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_acts_where_it_is_let_go() {
        let now = Instant::now();
        let mut hold = Hold::default();
        assert_eq!(
            hold.presses((900.0, 10.0), Part::Closes, now),
            Came::Nothing
        );
        assert_eq!(hold.moves((700.0, 90.0)), Came::Nothing);
        assert_eq!(hold.releases(Some(Part::Grip)), Came::Nothing);
        hold.presses((900.0, 10.0), Part::Closes, now);
        assert_eq!(hold.releases(Some(Part::Closes)), Came::Closes);
        assert_eq!(hold.releases(Some(Part::Closes)), Came::Nothing);
    }

    #[test]
    fn a_grip_moves_the_window_and_two_presses_enlarge_it() {
        let now = Instant::now();
        let mut hold = Hold::default();
        hold.presses((500.0, 10.0), Part::Grip, now);
        assert_eq!(hold.moves((508.0, 10.0)), Came::Nothing);
        assert_eq!(hold.moves((509.0, 10.0)), Came::Does(Frames::Moves));
        assert_eq!(hold.moves((605.0, 10.0)), Came::Nothing);
        let later = now + Duration::from_secs(1);
        assert_eq!(
            hold.presses((500.0, 10.0), Part::Grip, later),
            Came::Nothing
        );
        hold.releases(Some(Part::Grip));
        let second = hold.presses((501.0, 10.0), Part::Grip, later + TWICE / 2);
        assert_eq!(second, Came::Does(Frames::Enlarges));
        // A third is no second one.
        let third = hold.presses((501.0, 10.0), Part::Grip, later + TWICE / 2);
        assert_eq!(third, Came::Nothing);
    }
}
