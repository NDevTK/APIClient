//! Web-test mode (`--run-web-tests`, Chromium content_shell's switch): the host as a test runner's browser.
//! The seed is a testharness.js document, whose vendor hook (engine/wpt_testharnessreport.js, served at
//! `/resources/testharnessreport.js` by engine/wptserve.py as wptrunner serves its own) writes each report
//! line with `console.log`. The zone reads the top-level instance's console records (Console Standard §2.3
//! Printer's `@LOG`, browser/core/console), prints each report line of the observed world on its stdout, and
//! the harness's verdict ends the session as the person's stop does.

use serde_json::Value;

/// The report lines read so far, and whether the verdict was among them.
#[derive(Default)]
pub struct Report {
    done: bool,
}

/// What a console record is to the report.
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    /// A report line of the observed world, to print as it is.
    Report(String),
    /// A line of a world a fork forced, a witness pinned or this tool drove: the browser loading the test
    /// would not have printed it.
    OtherWorld,
    /// Not a report line.
    NotReport,
}

impl Report {
    /// Whether the harness printed its verdict (`@WPTDONE`) in the observed world.
    pub fn done(&self) -> bool {
        self.done
    }

    /// One console record of the top-level instance, the `@LOG` prefix removed, printed on stdout when it is a
    /// report line of the observed world. The record is the instance's text: one that is not the Printer's
    /// shape is refused with a diagnostic, and the engine's failure to keep its shape is not the zone's.
    pub fn record(&mut self, record: &[u8]) {
        match classify(record) {
            Ok(Line::Report(line)) => {
                if line.starts_with("@WPTDONE ") {
                    self.done = true;
                }
                println!("{line}");
            }
            Ok(Line::OtherWorld | Line::NotReport) => {}
            Err(why) => eprintln!(
                "[host] @WEBTESTREFUSED {}",
                serde_json::json!({"why": why, "record": String::from_utf8_lossy(record)})
            ),
        }
    }
}

/// The record's place in the report. A report line is one string argument starting `@WPT`, with no line
/// break, so it prints as one line; its world is observed when the running path is the page's own on its
/// unforced run (engine.h's provenance `derived`, witness mark `unpinned` and drive mark `undriven`).
pub fn classify(record: &[u8]) -> Result<Line, String> {
    let v: Value = serde_json::from_slice(record).map_err(|e| format!("not JSON: {e}"))?;
    let field = |name: &str| -> Result<&str, String> {
        v.get(name)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("no string `{name}`"))
    };
    let (provenance, pinned, driven) = (field("provenance")?, field("pinned")?, field("driven")?);
    let args = v
        .get("args")
        .and_then(Value::as_array)
        .ok_or("no array `args`")?;
    let line = match args.as_slice() {
        [Value::String(s)] if s.starts_with("@WPT") => s,
        _ => return Ok(Line::NotReport),
    };
    if line.contains(['\n', '\r']) {
        return Err("a report line holds a line break".to_owned());
    }
    if (provenance, pinned, driven) != ("derived", "unpinned", "undriven") {
        return Ok(Line::OtherWorld);
    }
    Ok(Line::Report(line.clone()))
}

#[cfg(test)]
mod tests {
    use super::{Line, classify};

    fn rec(prov: &str, pinned: &str, driven: &str, arg: &str) -> Vec<u8> {
        serde_json::json!({"level": "log", "group": 0, "provenance": prov, "pinned": pinned,
                           "driven": driven, "args": [arg]})
        .to_string()
        .into_bytes()
    }

    #[test]
    fn observed_report_lines_only() {
        let done = "@WPTDONE {\"status\":0}";
        assert_eq!(
            classify(&rec("derived", "unpinned", "undriven", done)),
            Ok(Line::Report(done.to_owned()))
        );
        for (p, w, d) in [
            ("forced", "unpinned", "undriven"),
            ("derived", "pinned", "undriven"),
            ("derived", "unpinned", "driven"),
        ] {
            assert_eq!(classify(&rec(p, w, d, done)), Ok(Line::OtherWorld));
        }
        assert_eq!(
            classify(&rec("derived", "unpinned", "undriven", "hello")),
            Ok(Line::NotReport)
        );
        assert!(
            classify(&rec(
                "derived",
                "unpinned",
                "undriven",
                "@WPT {}\n@WPTDONE {}"
            ))
            .is_err()
        );
        assert!(classify(b"{\"args\":[]}").is_err());
    }
}
