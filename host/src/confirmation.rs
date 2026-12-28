//! The zone's confirmation surface for an act that carries authority: a fixed layout the window's thread draws over everything
//! else, in the product's own type (lettering.rs), from text the session serialized or the surface's own. While it is
//! shown it takes all input: a click acts only on its two controls, Escape cancels, and the rest is dropped. As Chromium's
//! dialog buttons do (ui/views/window/dialog_client_view.cc's InputEventActivationProtector and
//! ui/views/input_protection/default_input_protection_policy.cc, 159.0.8154.112), an activation within
//! views::GetDoubleClickInterval of the surface showing, of the window moving, or of the previous activation
//! is ignored.

use std::time::{Duration, Instant};

use raster::path::Area;

use crate::lettering::{self, Sheet, Type, plain};

/// views::GetDoubleClickInterval on aura outside Windows (ui/views/metrics_aura.cc's kDefaultDoubleClickInterval).
/// Named residual. Not covered: the platform's own double-click time, which Chromium reads on Windows
/// (::GetDoubleClickTime) and macOS. Next diff hands it from the window crate's platform layer with the display.
/// Absence shows as the surface taking a click sooner or later after it shows than a dialog in Chrome there.
pub const PROTECTION: Duration = Duration::from_millis(500);

/// What the session asks the person to confirm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Confirmation {
    /// The session's number of this ask, which the answer names.
    pub ask: u64,
    pub kind: Ask,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// A grant of the egress policy.
    Grant {
        /// The origin the grant is at, in the URL serializer's ASCII form.
        origin: String,
        /// The signal values it permits there, as `signal=value` words.
        permits: Vec<String>,
        /// The recorded requests a trial of it releases, as `METHOD url`.
        released: Vec<String>,
    },
    /// The page of this address, which has it send these requests for the person, as `METHOD url`: what the solver ran and held back.
    Open { address: String, sends: Vec<String> },
    /// The person's send from the solver panel: one request, whose method, address, header fields and cookies' names are
    /// the lines before the body.
    Send { head: Vec<String>, body: Vec<u8> },
}

/// The person's answer to ask `ask`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub ask: u64,
    pub confirmed: bool,
}

/// A rectangle of window pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    fn holds(&self, (x, y): (f64, f64)) -> bool {
        x >= f64::from(self.x)
            && y >= f64::from(self.y)
            && x < f64::from(self.x + self.width)
            && y < f64::from(self.y + self.height)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Confirm,
    Cancel,
}

const INK: u32 = 0x0020_2124;
const MUTED: u32 = 0x005f_6368;
const PAPER: u32 = 0x00ff_ffff;
const EDGE: u32 = 0x00da_dce0;
const BLUE: u32 = 0x001a_73e8;
/// The widest line, in glyphs.
const MAX_COLUMNS: u32 = 80;

/// The surface laid out on a window: its box, each line of text at its position, and its controls with their
/// labels. Confirm is absent where the window cannot show every value a grant permits.
#[derive(Debug, PartialEq)]
struct Layout {
    /// What its lines are in, and the width and the height of a cell.
    own: Type,
    cell: (u32, u32),
    /// Window pixels to a logical one.
    px: u32,
    frame: Rect,
    lines: Vec<(u32, u32, u32, String)>,
    confirm: Option<Rect>,
    cancel: Rect,
    labels: (&'static str, &'static str),
}

/// `text` broken into lines of at most `cols` bytes, each continuation indented by `indent` more spaces.
fn wrap(text: &str, cols: usize, indent: usize, out: &mut Vec<String>) {
    let lead = text.len() - text.trim_start().len();
    let mut rest = text;
    let mut first = true;
    loop {
        let pad = if first { 0 } else { lead + indent };
        let room = cols.saturating_sub(pad).max(1);
        let (line, more) = rest.split_at(rest.len().min(room));
        out.push(format!("{}{line}", " ".repeat(pad)));
        if more.is_empty() {
            return;
        }
        rest = more;
        first = false;
    }
}

/// A grant's lines for `cols` glyphs and `room` lines, and whether they show it whole.
fn grant_lines(
    origin: &str,
    permits: &[String],
    released: &[String],
    cols: u32,
    room: u32,
) -> (Vec<String>, bool) {
    let mut required = Vec::new();
    for (text, indent) in [
        ("Allow the tool's own requests to leave?".to_owned(), 0),
        (String::new(), 0),
        (format!("Origin  {origin}"), 8),
        (String::new(), 0),
        ("This grant permits, at that origin:".to_owned(), 0),
    ] {
        wrap(&text, cols as usize, indent, &mut required);
    }
    for p in permits {
        wrap(&format!("  {p}"), cols as usize, 2, &mut required);
    }
    required.push(String::new());
    required.push(format!(
        "It releases {} recorded request(s) refused now:",
        released.len()
    ));
    let foot = [
        String::new(),
        "Later requests there holding only permitted values leave too.".to_owned(),
        "Each leaves no sooner than a browser would send it.".to_owned(),
    ];
    let fits = cols >= 24 && required.len() + foot.len() < room as usize;
    if !fits {
        return (
            vec!["The window is too small to show this grant.".to_owned()],
            false,
        );
    }
    let mut lines = required;
    // Each released request whole, while the rest still has a line to be counted on.
    let mut left = room as usize - lines.len() - foot.len();
    for (k, r) in released.iter().enumerate() {
        let mut one = Vec::new();
        wrap(&format!("  {r}"), cols as usize, 2, &mut one);
        let more = released.len() - k - 1;
        if one.len() + usize::from(more > 0) > left {
            lines.push(format!("  and {} more", released.len() - k));
            break;
        }
        left -= one.len();
        lines.extend(one);
    }
    lines.extend(foot);
    (lines, true)
}

/// `s` in printable ASCII, every other character as its escape, so that it is seen for what it is.
fn printable(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\\' => "\\\\".to_owned(),
            ' '..='~' => c.to_string(),
            c => c.escape_default().to_string(),
        })
        .collect()
}

/// A send's lines for `cols` glyphs and `room` lines, and whether they show everything but the body's end whole.
fn send_lines(head: &[String], body: &[u8], cols: u32, room: u32) -> (Vec<String>, bool) {
    let mut lines = vec!["Send this request?".to_owned(), String::new()];
    for h in head {
        wrap(&printable(h), cols as usize, 2, &mut lines);
    }
    let foot = [
        String::new(),
        "One request leaves, once, as shown. No grant changes.".to_owned(),
    ];
    let min_body = if body.is_empty() { 0 } else { 3 };
    if cols < 24 || lines.len() + min_body + foot.len() >= room as usize {
        return (
            vec!["The window is too small to show this request.".to_owned()],
            false,
        );
    }
    if !body.is_empty() {
        lines.push(String::new());
        let mut shown = Vec::new();
        let text = String::from_utf8_lossy(body);
        for l in text.split('\n') {
            wrap(&printable(l), cols as usize, 2, &mut shown);
        }
        let left = room as usize - lines.len() - foot.len();
        if shown.len() > left {
            let hidden = shown.len() - (left - 1);
            shown.truncate(left - 1);
            shown.push(format!(
                "  and {hidden} more lines of a body of {} bytes",
                body.len()
            ));
        }
        lines.extend(shown);
    }
    lines.extend(foot);
    (lines, true)
}

/// The lines of a page to open that sends something, and whether they show all of it.
fn open_lines(address: &str, sends: &[String], cols: u32, room: u32) -> (Vec<String>, bool) {
    let mut lines = vec!["Open this page?".to_owned(), String::new()];
    wrap(&printable(address), cols as usize, 2, &mut lines);
    lines.extend([
        String::new(),
        "The page then sends, for real and as you:".to_owned(),
    ]);
    for of in sends {
        wrap(
            &format!("  {}", printable(of)),
            cols as usize,
            2,
            &mut lines,
        );
    }
    lines.extend([
        String::new(),
        "It may change something on the server.".to_owned(),
    ]);
    if cols < 24 || lines.len() >= room as usize {
        let small = "The window is too small to show this address.".to_owned();
        return (vec![small], false);
    }
    (lines, true)
}

/// `c` laid out in the middle of a window `width` by `height`.
fn layout(c: &Confirmation, width: u32, height: u32, scale: f64) -> Layout {
    let px = (scale.round() as u32).max(1);
    let (own, cell, line) = lettering::code(scale);
    let pad = 2 * cell;
    let button = Rect {
        x: 0,
        y: 0,
        width: 12 * cell,
        height: 2 * line,
    };
    let cols = ((width.saturating_sub(4 * cell + 2 * pad)) / cell).min(MAX_COLUMNS);
    let room = height.saturating_sub(4 * line + 2 * pad + button.height + line) / line;
    let (lines, fits, labels) = match &c.kind {
        Ask::Grant {
            origin,
            permits,
            released,
        } => {
            let (lines, fits) = grant_lines(origin, permits, released, cols, room);
            (lines, fits, ("Confirm", "Cancel"))
        }
        Ask::Open { address, sends } => {
            let (lines, fits) = open_lines(address, sends, cols, room);
            (lines, fits, ("Open", "Cancel"))
        }
        Ask::Send { head, body } => {
            let (lines, fits) = send_lines(head, body, cols, room);
            (lines, fits, ("Send", "Cancel"))
        }
    };
    let inner = lines.iter().map(|l| l.len() as u32).max().unwrap_or(0) * cell;
    let frame_w = (inner.max(2 * button.width + cell) + 2 * pad).min(width);
    let frame_h = (lines.len() as u32 * line + line + button.height + 2 * pad).min(height);
    let frame = Rect {
        x: (width - frame_w) / 2,
        y: (height - frame_h) / 2,
        width: frame_w,
        height: frame_h,
    };
    let at = |k: u32| Rect {
        x: (frame.x + frame.width).saturating_sub(pad + k * (button.width + cell) + button.width),
        y: (frame.y + frame.height).saturating_sub(pad + button.height),
        ..button
    };
    let placed = lines
        .into_iter()
        .enumerate()
        .map(|(k, l)| {
            let ink = if k == 0 { INK } else { MUTED };
            (frame.x + pad, frame.y + pad + k as u32 * line, ink, l)
        })
        .collect();
    Layout {
        own,
        cell: (cell, line),
        px,
        frame,
        lines: placed,
        confirm: fits.then(|| at(0)),
        cancel: if fits { at(1) } else { at(0) },
        labels,
    }
}

fn area(r: Rect) -> raster::path::Rect {
    let side = |v: u32| v as f32;
    raster::path::Rect {
        left: side(r.x),
        top: side(r.y),
        right: side(r.x + r.width),
        bottom: side(r.y + r.height),
    }
}

/// The surface while it is shown, with the state its input protection keeps.
pub struct Shown {
    pub confirmation: Confirmation,
    /// When the protection last started: the surface showing, or the window moving.
    protected: Instant,
    /// The previous activation, and whether activations have been coming within the interval of each other.
    last: Option<Instant>,
    repeated: bool,
    /// The control a press went down on.
    pressed: Option<Control>,
    /// The layout last painted, which a click is hit-tested against.
    painted: Option<Layout>,
}

impl Shown {
    pub fn new(confirmation: Confirmation, now: Instant) -> Shown {
        Shown {
            confirmation,
            protected: now,
            last: None,
            repeated: false,
            pressed: None,
            painted: None,
        }
    }

    /// The window moved or changed size: the protection starts again (InputEventActivationProtector's
    /// OnWidgetStationaryStateChanged), and a press on a control that moved lands nowhere.
    pub fn moved(&mut self, now: Instant) {
        self.protected = now;
        self.pressed = None;
    }

    /// Whether an activation at `now` is one the person intended, as DefaultInputProtectionPolicy decides.
    fn intended(&mut self, now: Instant) -> bool {
        let short = self.last.is_some_and(|l| now < l + PROTECTION);
        self.last = Some(now);
        self.repeated = short;
        !self.repeated && now >= self.protected + PROTECTION
    }

    fn control_at(&self, at: (f64, f64)) -> Option<Control> {
        let l = self.painted.as_ref()?;
        if l.confirm.is_some_and(|r| r.holds(at)) {
            Some(Control::Confirm)
        } else if l.cancel.holds(at) {
            Some(Control::Cancel)
        } else {
            None
        }
    }

    /// The primary button went down at window pixel `at`.
    pub fn press(&mut self, at: (f64, f64)) {
        self.pressed = self.control_at(at);
    }

    /// The primary button came up at `at` at time `now`: the answer, where it is a click on the control it went
    /// down on and the protection lets it through.
    pub fn release(&mut self, at: (f64, f64), now: Instant) -> Option<Answer> {
        let control = self.pressed.take()?;
        if self.control_at(at) != Some(control) || !self.intended(now) {
            return None;
        }
        Some(Answer {
            ask: self.confirmation.ask,
            confirmed: control == Control::Confirm,
        })
    }

    /// Escape cancels; a cancel carries no authority, so it is never held back.
    pub fn escape(&self) -> Answer {
        Answer {
            ask: self.confirmation.ask,
            confirmed: false,
        }
    }

    /// The surface drawn over `target`, `width` by `height` window pixels, at `scale` of them per logical pixel: everything
    /// beneath is dimmed, then the box, its text and its controls.
    pub fn paint(&mut self, target: &mut [u32], width: u32, height: u32, scale: f64) {
        for p in target.iter_mut() {
            *p = (*p >> 1) & 0x007f_7f7f;
        }
        let l = layout(&self.confirmation, width, height, scale);
        let mut sheet = Sheet::default();
        let edge = l.px as f32;
        let boxed = |sheet: &mut Sheet, r: Rect, radius: f32, line: u32, paper: u32| {
            let radius = radius * scale as f32;
            sheet.fill_round(area(r), [radius; 2], paper);
            sheet.frame_round(area(r), radius, edge, line);
        };
        boxed(&mut sheet, l.frame, 10.0, EDGE, PAPER);
        let (cell, line) = l.cell;
        for (x, y, ink, text) in &l.lines {
            let baseline = l.own.baseline(*y as f32, (*y + line) as f32);
            sheet.cells(l.own, [*x as f32, baseline], cell, text, *ink);
        }
        let own = plain((14.0 * scale) as f32);
        let label = |sheet: &mut Sheet, r: Rect, text: &str, ink: u32| {
            let r = area(r);
            let left = (r.left + r.right - own.width(text)) / 2.0;
            sheet.text(own, [left, own.baseline(r.top, r.bottom)], text, ink);
        };
        if let Some(r) = l.confirm {
            boxed(&mut sheet, r, 8.0, BLUE, BLUE);
            label(&mut sheet, r, l.labels.0, PAPER);
        }
        boxed(&mut sheet, l.cancel, 8.0, BLUE, PAPER);
        label(&mut sheet, l.cancel, l.labels.1, BLUE);
        let side = |v: u32| i32::try_from(v).expect("a window's side");
        let whole = Area {
            left: side(l.frame.x),
            top: side(l.frame.y),
            right: side(l.frame.x + l.frame.width),
            bottom: side(l.frame.y + l.frame.height),
        };
        sheet.draw(target, width, whole);
        self.painted = Some(l);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(released: usize) -> Confirmation {
        Confirmation {
            ask: 7,
            kind: Ask::Grant {
                origin: "https://xn--bcher-kva.example".to_owned(),
                permits: vec!["provenance=forced".to_owned(), "method=GET".to_owned()],
                released: (0..released)
                    .map(|k| format!("GET https://xn--bcher-kva.example/{k}"))
                    .collect(),
            },
        }
    }

    /// A send shows its head whole or offers no Send; a body past the room says how much of it is not shown, and the
    /// page's bytes reach the surface as printable text alone.
    #[test]
    fn a_send_is_shown_whole() {
        let head = vec![
            "POST https://a.test/x".to_owned(),
            "X-A: \u{e9}\u{1b}".to_owned(),
        ];
        let (lines, fits) = send_lines(&head, b"one\ntwo", 40, 20);
        assert!(fits && lines.contains(&"X-A: \\u{e9}\\u{1b}".to_owned()));
        assert!(lines.contains(&"two".to_owned()));
        let long = "x\n".repeat(100);
        let (lines, fits) = send_lines(&head, long.as_bytes(), 40, 20);
        assert!(fits && lines.len() <= 20);
        assert!(
            lines
                .iter()
                .any(|l| l.contains("more lines of a body of 200 bytes"))
        );
        assert!(!send_lines(&head, b"", 40, 5).1);
    }

    /// Every permitted value is drawn and Confirm offered where they fit; where they do not, only Cancel is.
    #[test]
    fn confirm_only_where_the_grant_is_shown_whole() {
        let l = layout(&ask(2), 1280, 800, 1.0);
        let text: Vec<&str> = l.lines.iter().map(|(_, _, _, t)| t.as_str()).collect();
        assert!(text.contains(&"  provenance=forced") && text.contains(&"  method=GET"));
        assert!(text.contains(&"  GET https://xn--bcher-kva.example/1"));
        assert!(l.confirm.is_some());
        let small = layout(&ask(2), 1280, 120, 1.0);
        assert_eq!(small.confirm, None);
        assert_eq!(small.lines.len(), 1);
    }

    /// Released requests that do not fit are counted on the last line.
    #[test]
    fn released_requests_beyond_the_window_are_counted() {
        let l = layout(&ask(500), 1280, 800, 1.0);
        let last_listed = l
            .lines
            .iter()
            .rev()
            .find(|(_, _, _, t)| t.starts_with("  and "))
            .expect("a count of the rest");
        let shown = l
            .lines
            .iter()
            .filter(|(_, _, _, t)| t.starts_with("  GET "))
            .count();
        assert_eq!(last_listed.3, format!("  and {} more", 500 - shown));
        assert!(l.lines.iter().all(|(_, y, _, _)| *y < 800));
    }

    /// A click is taken only after the interval since showing, and not when it follows the last within it.
    #[test]
    fn input_is_ignored_briefly_after_showing() {
        let t0 = Instant::now();
        let mut s = Shown::new(ask(1), t0);
        let mut target = vec![0u32; 1280 * 800];
        s.paint(&mut target, 1280, 800, 1.0);
        let c = s.painted.as_ref().unwrap().confirm.unwrap();
        let at = (f64::from(c.x + 2), f64::from(c.y + 2));
        let click = |s: &mut Shown, ms: u64| {
            s.press(at);
            s.release(at, t0 + Duration::from_millis(ms))
        };
        assert_eq!(click(&mut s, 100), None, "inside the interval of showing");
        assert_eq!(
            click(&mut s, 550),
            None,
            "within the interval of the last activation"
        );
        assert_eq!(
            click(&mut s, 1200),
            Some(Answer {
                ask: 7,
                confirmed: true
            })
        );
        s.moved(t0 + Duration::from_millis(2000));
        assert_eq!(click(&mut s, 2100), None, "the window moved");
        // A press off the controls, or released elsewhere, acts on nothing.
        s.press((0.0, 0.0));
        assert_eq!(s.release(at, t0 + Duration::from_millis(5000)), None);
    }
}
