//! The person's environment as the engine's environment record states it (engine/host/solver/env_record.h):
//! one `api call value` line per value a host supplies and no path computes, drawn once by the zone and stated
//! to every instance of the session before `qjs_init`, so the person's world and the solving trunk that
//! re-executes it read one clock and one display. The forms are solver/env_record.c's and core/frame/
//! display.c's: the clock in whole milliseconds, lengths in whole CSS pixels and the ratio as its shortest
//! decimal of at most six places.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use apiclient_window::{Display, Rect};

/// HR-TIME §4's wall clock read at `now`, floored to a millisecond, as the `wall-clock` line. Named residual:
/// not covered, an agent created after the session starts reading the clock at its creation; the next diff
/// draws a reading when the person's world creates an agent and states it to the solving twin that creates
/// the same agent; its absence shows as a popup's `Date.now()` behind its opener's.
pub fn wall_clock(now: SystemTime) -> String {
    let ms = now
        .duration_since(UNIX_EPOCH)
        .expect("the host's clock reads after 1970")
        .as_millis();
    format!("wall-clock 0 {ms}\n")
}

/// The platform the host presents, as the `platform` line: the key of the followed Chromium's measured row for
/// the OS it runs on (apiclient_zone::followed_chromium), so every instance's Navigator answers the identity its
/// request fields carry.
pub fn platform() -> String {
    format!(
        "platform 0 {}\n",
        apiclient_zone::followed_chromium::PLATFORM
    )
}

/// The line that states the fonts a visit's instances ask, by the hash of their table (apiclient_fonts).
pub fn font_table(name: &str) -> String {
    format!("font-table 0 {name}\n")
}

/// The font tables `lines` states in order: none for the engine's own fonts, and those after the machine's where its table was
/// lost.
pub fn fonts_of(lines: &str) -> Vec<&str> {
    let mut tables: Vec<&str> = lines
        .lines()
        .filter_map(|l| l.strip_prefix("font-table "))
        .filter_map(|l| l.split_once(' '))
        .map(|(_, table)| table)
        .collect();
    if tables == ["built-in"] {
        tables.clear();
    }
    tables
}

/// The recorded environment in the file at `path`: a run's result's `environment` as `api call value` lines, each
/// ending in a newline. No result states the run's random key, so the re-execution's random values are its own. Each line's form is the engine's to judge (env_record.c's env_record_refusal), which
/// refuses the instance on the first it cannot adopt.
pub fn recorded(path: &Path) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| {
        panic!(
            "the recorded environment {} could not be read: {e}",
            path.display()
        )
    });
    assert!(
        text.ends_with('\n'),
        "the recorded environment {} is empty or does not end its last line; a run's result states the wall \
         clock at least",
        path.display()
    );
    text
}

/// The environment the result document `doc` states it ran under (its `environment`), as `api call value` lines, each
/// ending in a newline: what a run resuming that run's residue adopts, beside the random key the zone kept. A document that is not the engine's form is
/// the engine failing, so it panics.
pub fn of_result(doc: &[u8]) -> String {
    let v: serde_json::Value =
        serde_json::from_slice(doc).expect("the engine's result document is JSON");
    let rows = v["environment"]
        .as_array()
        .expect("the engine's result document states its environment");
    rows.iter()
        .map(|e| {
            let (api, call, value) = (e["api"].as_str(), e["call"].as_u64(), e["value"].as_str());
            match (api, call, value) {
                (Some(a), Some(c), Some(v)) => format!(
                    "{a} {c} {v}
"
                ),
                _ => panic!(
                    "an environment row of the result document is not api, call and value: {e}"
                ),
            }
        })
        .collect()
}

/// A length or coordinate in whole CSS pixels, as CSSOM View's members report them (`long`).
fn px(v: f64) -> i64 {
    debug_assert!(v.is_finite(), "a display length that is not finite: {v}");
    v.round() as i64
}

/// A length, which is positive.
fn len(v: f64) -> i64 {
    let n = px(v);
    assert!(n > 0, "a display length that rounds to {n} CSS pixels");
    n
}

fn rect(r: &Rect) -> String {
    format!("{},{},{},{}", px(r.x), px(r.y), len(r.width), len(r.height))
}

/// The device pixel ratio the lines state for `display` (`device-scale-factor`), to six decimal places: the
/// scale every picture of a window's instances is rasterized at.
pub fn device_ratio(display: &Display) -> f64 {
    let ratio = (display.scale_factor * 1e6).round() / 1e6;
    assert!(
        ratio > 0.0 && ratio <= 64.0,
        "a device pixel ratio of {ratio}"
    );
    ratio
}

/// The lines for `display`, whose page area (the top-level traversable's viewport) is `viewport`, in logical
/// pixels. CSSOM View's members report whole CSS pixels (`long`), so each length is rounded to one.
pub fn lines(display: &Display, viewport: Rect) -> String {
    let ratio = device_ratio(display);
    assert!(
        (1..=48).contains(&display.depth),
        "a colour depth of {} bits",
        display.depth
    );
    format!(
        "{}device-scale-factor 0 {ratio}\n{}screen-rect 0 {}\n\
         screen-available-rect 0 {}\nscreen-depth 0 {}\n",
        viewport_line(0, viewport),
        window_line(0, display),
        rect(&display.monitor),
        rect(&display.work_area),
        display.depth
    )
}

/// Reading `call` of the display after the person's `call`-th resize, as `lines` states reading 0: the viewport's
/// size and the client window's rectangle, the two values a resize changes (engine/host/solver/env_record.h).
pub fn reading(call: u32, display: &Display, viewport: Rect) -> String {
    assert!(call > 0, "reading 0 is the display the window opened on");
    viewport_line(call, viewport) + &window_line(call, display)
}

fn viewport_line(call: u32, viewport: Rect) -> String {
    format!(
        "viewport-size {call} {},{}\n",
        len(viewport.width),
        len(viewport.height)
    )
}

fn window_line(call: u32, display: &Display) -> String {
    format!("window-rect {call} {}\n", rect(&display.outer))
}

/// The call of the last display reading the environment `lines` hold.
pub fn last_reading(lines: &str) -> u32 {
    lines
        .lines()
        .filter_map(|l| l.strip_prefix("viewport-size "))
        .filter_map(|l| l.split(' ').next()?.parse().ok())
        .max()
        .expect("every environment states the viewport's size")
}

/// The display reading `reading` (`reading`'s two lines) as call `call` of another record.
pub fn as_call(reading: &str, call: u32) -> String {
    reading
        .lines()
        .map(|l| {
            let mut f = l.splitn(3, ' ');
            let (api, value) = (f.next(), f.nth(1));
            let (Some(api), Some(value)) = (api, value) else {
                panic!("a display reading's line is not api, call and value: {l:?}")
            };
            format!("{api} {call} {value}\n")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn states_the_clock_in_whole_milliseconds() {
        let at = UNIX_EPOCH + std::time::Duration::from_micros(1_733_400_000_123_999);
        assert_eq!(wall_clock(at), "wall-clock 0 1733400000123\n");
    }

    #[test]
    fn states_each_value_in_its_form() {
        let d = Display {
            inner: r(0.0, 30.0, 1400.0, 870.0),
            outer: r(0.0, 0.0, 1400.0, 900.0),
            monitor: r(0.0, 0.0, 1400.0, 900.0),
            work_area: r(0.0, 0.0, 1400.0, 860.0),
            scale_factor: 1.25,
            depth: 24,
        };
        assert_eq!(
            lines(&d, r(0.0, 0.0, 1400.4, 869.6)),
            "viewport-size 0 1400,870\ndevice-scale-factor 0 1.25\nwindow-rect 0 0,0,1400,900\n\
             screen-rect 0 0,0,1400,900\nscreen-available-rect 0 0,0,1400,860\nscreen-depth 0 24\n"
        );
    }

    #[test]
    fn a_later_reading_states_the_viewport_and_the_window() {
        let d = Display {
            inner: r(10.0, 40.0, 900.0, 600.0),
            outer: r(10.0, 10.0, 900.0, 630.0),
            monitor: r(0.0, 0.0, 1400.0, 900.0),
            work_area: r(0.0, 0.0, 1400.0, 900.0),
            scale_factor: 1.0,
            depth: 24,
        };
        assert_eq!(
            reading(3, &d, r(10.0, 114.0, 900.0, 526.0)),
            "viewport-size 3 900,526\nwindow-rect 3 10,10,900,630\n"
        );
    }

    #[test]
    fn a_whole_ratio_is_written_without_a_fraction() {
        let d = Display {
            inner: r(-1920.0, 0.0, 800.0, 600.0),
            outer: r(-1920.0, 0.0, 800.0, 600.0),
            monitor: r(-1920.0, 0.0, 1920.0, 1080.0),
            work_area: r(-1920.0, 0.0, 1920.0, 1080.0),
            scale_factor: 2.0,
            depth: 30,
        };
        assert!(
            lines(&d, r(0.0, 0.0, 800.0, 600.0))
                .contains("device-scale-factor 0 2\nwindow-rect 0 -1920,0,800,600\n")
        );
    }
}
