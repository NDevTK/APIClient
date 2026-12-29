//! The frame that the shell and Windows have together (src/windows_frame.rs): what the system is told of each place, and what comes of the messages that it
//! sends for a person's hand there.

use std::time::{Duration, Instant};

use apiclient_window::{FrameLaid, FramePart, Waker};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetClientRect, GetWindowRect, HTBOTTOM, HTCAPTION, HTCLIENT, HTCLOSE, HTLEFT,
    HTMAXBUTTON, HTMINBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT, IsIconic, IsZoomed, SW_RESTORE,
    SendMessageW, ShowWindow, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP,
};

use super::{Heard, Said};

/// What the shell of the test says that it drew.
pub fn laid() -> FrameLaid {
    vec![
        ([0, 0, 4000, 40], Some(FramePart::Grip)),
        ([0, 0, 60, 40], None),
        ([100, 0, 146, 29], Some(FramePart::Minimises)),
        ([146, 0, 192, 29], Some(FramePart::Enlarges)),
        ([192, 0, 238, 29], Some(FramePart::Closes)),
    ]
}

struct Window(HWND);

impl Window {
    /// Its bounds on the screen, and those of its inner area.
    fn stands(&self) -> [[i32; 4]; 2] {
        let (mut outer, mut inner, mut at) = (RECT::default(), RECT::default(), POINT::default());
        // SAFETY: a window and records of this function.
        unsafe {
            GetWindowRect(self.0, &mut outer);
            GetClientRect(self.0, &mut inner);
            ClientToScreen(self.0, &mut at);
        }
        let outer = [outer.left, outer.top, outer.right, outer.bottom];
        [outer, [at.x, at.y, at.x + inner.right, at.y + inner.bottom]]
    }

    /// The bounds of the screen that it is on, and what of that is for windows.
    fn screen(&self) -> [[i32; 4]; 2] {
        let mut of = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: a window, and a record of the size that it states.
        unsafe { GetMonitorInfoW(MonitorFromWindow(self.0, MONITOR_DEFAULTTONEAREST), &mut of) };
        [of.rcMonitor, of.rcWork].map(|of| [of.left, of.top, of.right, of.bottom])
    }

    fn says(&self, what: u32, w: u32, [x, y]: [i32; 2]) -> u32 {
        let [_, inner] = self.stands();
        let [x, y] = [inner[0] + x, inner[1] + y].map(|of| of as u16 as LPARAM);
        // SAFETY: a window of this process, which another thread has.
        unsafe { SendMessageW(self.0, what, w as WPARAM, y << 16 | x) as u32 }
    }

    fn hits(&self, at: [i32; 2]) -> u32 {
        self.says(WM_NCHITTEST, 0, at)
    }

    /// The system's messages of a press and of its end, each on what is there.
    fn drags(&self, [from, to]: [[i32; 2]; 2]) {
        self.says(WM_NCLBUTTONDOWN, self.hits(from), from);
        self.says(WM_NCLBUTTONUP, self.hits(to), to);
    }

    fn comes(&self, what: &str, is: impl Fn(&Window) -> bool) {
        let by = Instant::now() + Duration::from_secs(10);
        while !is(self) {
            let (outer, screen) = (self.stands(), self.screen());
            assert!(Instant::now() < by, "not {what}: {outer:?} on {screen:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
        println!("{what}");
    }

    fn is_large(&self) -> bool {
        // SAFETY: a window.
        unsafe { IsZoomed(self.0) != 0 }
    }
}

const FREE: [i32; 2] = [80, 20];
const LESS: [i32; 2] = [120, 14];
const LARGE: [i32; 2] = [170, 14];
const CLOSE: [i32; 2] = [215, 14];

fn found(title: &str) -> Window {
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    // SAFETY: a title that ends.
    let own = Window(unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) });
    assert!(!own.0.is_null(), "the window has its title");
    own
}

pub fn holds(title: &str, waker: &Waker, heard: &mut Heard) {
    let own = found(title);

    let first = own.stands();
    let [outer, inner] = first;
    let side = inner[0] - outer[0];
    let is_so = side > 0 && inner == [outer[0] + side, outer[1], outer[2] - side, outer[3] - side];
    assert!(is_so, "the inner area {inner:?} of {outer:?}");
    println!("the shell's part goes to the upper edge, and the sides are the system's");

    let (right, bottom) = (inner[2] - inner[0], inner[3] - inner[1]);
    for (at, is) in [
        ([30, 20], HTCLIENT),
        ([30, 100], HTCLIENT),
        (FREE, HTCAPTION),
        (LESS, HTMINBUTTON),
        (LARGE, HTMAXBUTTON),
        (CLOSE, HTCLOSE),
        ([LARGE[0], 1], HTMAXBUTTON),
        ([LARGE[0], 35], HTCAPTION),
        ([30, 2], HTTOP),
        ([300, 2], HTTOP),
        ([2, 2], HTTOPLEFT),
        ([right - 2, 2], HTTOPRIGHT),
        ([-3, 100], HTLEFT),
        ([200, bottom + 3], HTBOTTOM),
    ] {
        assert_eq!(own.hits(at), is, "what is at {at:?} of {inner:?}");
    }
    println!("the system knows what is at each place");

    own.drags([LARGE, LARGE]);
    own.comes(
        "enlarged by its button, as large as the screen lets it",
        |of| of.is_large() && of.stands()[1] == of.screen()[1],
    );
    assert_eq!(own.hits([300, 2]), HTCAPTION, "no edge to size it by");
    waker.fills_screen(true);
    own.comes("all of the screen of an enlarged one", |of| {
        of.stands() == [of.screen()[0]; 2]
    });
    waker.fills_screen(false);
    own.comes("which is enlarged again", |of| {
        of.is_large() && of.stands()[1] == of.screen()[1]
    });
    own.says(WM_NCLBUTTONDBLCLK, own.hits(FREE), FREE);
    own.comes("two presses have it as it was", |of| of.stands() == first);
    own.drags([LESS, LESS]);
    // SAFETY: a window.
    let is_less = |of: &Window| unsafe { IsIconic(of.0) != 0 };
    own.comes("small by its button", is_less);
    // SAFETY: a window.
    unsafe { ShowWindow(own.0, SW_RESTORE) };
    own.comes("and back", |of| of.stands() == first);

    waker.fills_screen(true);
    own.comes("all of the screen", |of| of.stands() == [of.screen()[0]; 2]);
    waker.fills_screen(false);
    own.comes("and back from that", |of| of.stands() == first);

    own.drags([CLOSE, FREE]);
    own.drags([LARGE, LESS]);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(own.stands(), first, "a button that is left does nothing");
    own.drags([CLOSE, CLOSE]);
    heard.until("closed by its button", |said| match said {
        Said::Closes('B') => Some(()),
        _ => None,
    });
    let closes = |of: &&String| of.contains("Closes");
    let count = heard.all.iter().filter(closes).count();
    assert_eq!(count, 1, "and by that alone");
}

/// The middle of the inner area of the window of this title, on the screen.
pub fn middle(title: &str) -> [i32; 2] {
    let [_, [left, top, right, bottom]] = found(title).stands();
    [(left + right) / 2, (top + bottom) / 2]
}
