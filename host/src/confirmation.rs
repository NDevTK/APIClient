//! The zone's confirmation surface for an act that carries authority, and for HTML §7.4.2.4's unload prompt: a
//! fixed layout the window's thread draws over everything it composites, in the zone's own bitmap font
//! (bitmap_font.rs), from text the session serialized or the surface's own. No chrome document or page instance
//! draws any of it. While it is shown it takes all input: a click acts only on its two controls, Escape cancels,
//! Return takes the unload prompt's default control, and the rest is dropped. As Chromium's dialog buttons do (ui/views/window/dialog_client_view.cc's InputEventActivationProtector and
//! ui/views/input_protection/default_input_protection_policy.cc, 159.0.8154.112), an activation within
//! views::GetDoubleClickInterval of the surface showing, of the window moving, or of the previous activation
//! is ignored.

use std::time::{Duration, Instant};

use crate::bitmap_font::{self, COLUMNS, ROWS};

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
    /// HTML §7.4.2.4's unload prompt: whether the person leaves the document their navigation unloads. Its text
    /// is the user agent's, never the page's ("the actual value of the returnValue attribute is ignored"):
    /// Chrome 155's tab-modal dialog's, laid out at the top of the page's area, Leave its default control.
    Leave,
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

/// `s` in the bitmap font's printable ASCII, every other character as its escape.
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

/// `c` laid out on a window `width` by `height` whose page area starts `top` pixels down: a grant centred on the
/// window, the unload prompt at the top of the page's area, as Chrome's tab-modal dialog is.
fn layout(c: &Confirmation, width: u32, height: u32, top: u32, scale: f64) -> Layout {
    let px = ((2.0 * scale).round() as u32).max(1);
    let (cell, line) = ((COLUMNS + 1) * px, (ROWS + 3) * px);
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
        Ask::Send { head, body } => {
            let (lines, fits) = send_lines(head, body, cols, room);
            (lines, fits, ("Send", "Cancel"))
        }
        Ask::Leave => {
            let mut lines = Vec::new();
            wrap("Leave site?", cols as usize, 0, &mut lines);
            wrap(
                "Changes you made may not be saved.",
                cols as usize,
                0,
                &mut lines,
            );
            (lines, true, ("Leave", "Cancel"))
        }
    };
    let inner = lines.iter().map(|l| l.len() as u32).max().unwrap_or(0) * cell;
    let frame_w = (inner.max(2 * button.width + cell) + 2 * pad).min(width);
    let frame_h = (lines.len() as u32 * line + line + button.height + 2 * pad).min(height);
    let y = match c.kind {
        Ask::Grant { .. } | Ask::Send { .. } => (height - frame_h) / 2,
        Ask::Leave => top.min(height - frame_h),
    };
    let frame = Rect {
        x: (width - frame_w) / 2,
        y,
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
        px,
        frame,
        lines: placed,
        confirm: fits.then(|| at(0)),
        cancel: if fits { at(1) } else { at(0) },
        labels,
    }
}

fn fill(target: &mut [u32], width: u32, r: Rect, color: u32) {
    let height = target.len() as u32 / width;
    for y in r.y..(r.y + r.height).min(height) {
        let row = (y * width) as usize;
        target[row + r.x.min(width) as usize..row + (r.x + r.width).min(width) as usize]
            .fill(color);
    }
}

/// A rectangle `r` filled with `paper` inside an edge `px` wide in `edge`.
fn boxed(target: &mut [u32], width: u32, r: Rect, px: u32, edge: u32, paper: u32) {
    fill(target, width, r, edge);
    let inside = Rect {
        x: r.x + px,
        y: r.y + px,
        width: r.width.saturating_sub(2 * px),
        height: r.height.saturating_sub(2 * px),
    };
    fill(target, width, inside, paper);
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

    /// Return takes the unload prompt's default control, Leave, which carries no authority: the person's own
    /// navigation goes on. A grant has no default control.
    pub fn enter(&self) -> Option<Answer> {
        matches!(self.confirmation.kind, Ask::Leave).then_some(Answer {
            ask: self.confirmation.ask,
            confirmed: true,
        })
    }

    /// The surface drawn over `target`, `width` by `height` window pixels whose page area starts `top` pixels
    /// down, at `scale` window pixels per logical pixel: everything beneath is dimmed, then the box, its text and
    /// its controls.
    pub fn paint(&mut self, target: &mut [u32], width: u32, height: u32, top: u32, scale: f64) {
        for p in target.iter_mut() {
            *p = (*p >> 1) & 0x007f_7f7f;
        }
        let l = layout(&self.confirmation, width, height, top, scale);
        let px = l.px;
        boxed(target, width, l.frame, px, EDGE, PAPER);
        for (x, y, ink, text) in &l.lines {
            bitmap_font::draw(target, width, *x, *y, px, *ink, text);
        }
        let label = |target: &mut [u32], r: Rect, text: &str, ink: u32| {
            let w = text.len() as u32 * (COLUMNS + 1) * px;
            let (x, y) = (r.x + (r.width - w) / 2, r.y + (r.height - ROWS * px) / 2);
            bitmap_font::draw(target, width, x, y, px, ink, text);
        };
        if let Some(r) = l.confirm {
            boxed(target, width, r, px, BLUE, BLUE);
            label(target, r, l.labels.0, PAPER);
        }
        boxed(target, width, l.cancel, px, BLUE, PAPER);
        label(target, l.cancel, l.labels.1, BLUE);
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
        let l = layout(&ask(2), 1280, 800, 0, 1.0);
        let text: Vec<&str> = l.lines.iter().map(|(_, _, _, t)| t.as_str()).collect();
        assert!(text.contains(&"  provenance=forced") && text.contains(&"  method=GET"));
        assert!(text.contains(&"  GET https://xn--bcher-kva.example/1"));
        assert!(l.confirm.is_some());
        let small = layout(&ask(2), 1280, 120, 0, 1.0);
        assert_eq!(small.confirm, None);
        assert_eq!(small.lines.len(), 1);
    }

    /// Released requests that do not fit are counted on the last line.
    #[test]
    fn released_requests_beyond_the_window_are_counted() {
        let l = layout(&ask(500), 1280, 800, 0, 1.0);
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
        s.paint(&mut target, 1280, 800, 0, 1.0);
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

    /// The unload prompt is the user agent's two lines at the top of the page's area, Leave its default control;
    /// a grant has none.
    #[test]
    fn the_unload_prompt_is_the_user_agents_text_at_the_page_top() {
        let leave = Confirmation {
            ask: 3,
            kind: Ask::Leave,
        };
        let l = layout(&leave, 1280, 800, 87, 1.0);
        let text: Vec<&str> = l.lines.iter().map(|(_, _, _, t)| t.as_str()).collect();
        assert_eq!(text, ["Leave site?", "Changes you made may not be saved."]);
        assert_eq!((l.frame.y, l.labels), (87, ("Leave", "Cancel")));
        assert!(l.confirm.is_some());
        let t0 = Instant::now();
        assert_eq!(
            Shown::new(leave, t0).enter(),
            Some(Answer {
                ask: 3,
                confirmed: true
            })
        );
        assert_eq!(Shown::new(ask(1), t0).enter(), None);
    }
}
