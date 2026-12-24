//! The machine's time zone on Linux and macOS, as Chrome's ICU finds it (putil.cpp's `uprv_tzname`): the variable `TZ` where it names
//! one, else the file that /etc/localtime is a link to.
//!
//! Residual. Not covered: an /etc/localtime that is a copy and no link, of which ICU looks for the file with the same bytes. The next
//! diff does that. Absence shows as a page in UTC on such a machine.

use std::path::Path;

pub(crate) fn time_zone() -> Option<String> {
    let set = std::env::var("TZ").ok();
    // POSIX's own form, which begins with a colon or has a rule behind a comma, is not a name.
    let set = set.filter(|name| !name.is_empty() && !name.contains([':', ',']));
    let named = |path: &Path| {
        let path = path.to_str()?;
        path.split_once("zoneinfo/").map(|of| of.1.to_owned())
    };
    set.or_else(|| {
        // The link's own words first, since a zone of today's name may itself be a link to one of an older name.
        let link = Path::new("/etc/localtime");
        let to = std::fs::read_link(link).ok();
        let whole = || std::fs::canonicalize(link).ok();
        to.and_then(|to| named(&to))
            .or_else(|| whole().and_then(|to| named(&to)))
    })
}
