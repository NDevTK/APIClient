//! What the person set for sites, one row for each origin, site or host that something is set for, with "Remove" for all of it (own_list.rs): that it is
//! isolated, that it is not solved, a marker, a permission, how endpoints of it are grouped, and its zoom. Each stands by the name that it holds
//! for, so that a row says what "Remove" takes away and no more.

use std::collections::BTreeMap;

use apiclient_seal::profile_files::Standing;

use crate::own_list::{Given, MARK, OwnList, Turned};
use crate::own_page::Plain;

/// The names that something is set for, each with the words for it.
#[derive(Default)]
pub struct SiteSettings {
    all: BTreeMap<String, Vec<String>>,
    /// How each file of them is kept that is not as it should be, with what it has.
    wrong: Vec<(&'static str, Standing)>,
    has_isolated: bool,
    has_unsolved: bool,
    /// Whether the solver is off for the browser.
    pub is_unsolved: bool,
    /// The file of the isolated sites did not open.
    pub lacks_walls: bool,
    /// Every page waits for the person to have seen that.
    pub waits: bool,
}

impl SiteSettings {
    pub fn has(&mut self, name: &str, words: String) {
        self.all.entry(name.to_owned()).or_default().push(words);
    }

    pub fn is_isolated(&mut self, site: &str) {
        self.has_isolated = true;
        self.has(site, "isolated from other sites".to_owned());
    }

    pub fn is_unsolved_at(&mut self, host: &str) {
        self.has_unsolved = true;
        self.has(host, "not solved".to_owned());
    }

    /// `what`: what the file has, for a sentence.
    pub fn stands(&mut self, what: &'static str, standing: Standing) {
        if standing != Standing::Kept {
            self.wrong.push((what, standing));
        }
    }

    fn has_unopened(&self) -> bool {
        self.lacks_walls || self.wrong.iter().any(|(_, of)| *of == Standing::Unopened)
    }
}

/// What the file of `solver_switch` has.
pub const SITES_WITHOUT: &str = "sites without the solver";

/// What the person has to know of each kind of trouble, before and behind what it is about.
const TROUBLES: [(Standing, &str, &str); 3] = [
    (
        Standing::Unopened,
        "There are settings of before that could not be opened, so none of them holds now",
        "What you set from now on is forgotten when the browser closes. \u{201c}Remove all\u{201d} deletes the files that did not open.",
    ),
    (
        Standing::NoKey,
        "Your system gives no key for what you set, so it is forgotten when the browser closes",
        "",
    ),
    (
        Standing::Failing,
        "The disk did not take what you changed last",
        "",
    ),
];

pub fn body(settings: &SiteSettings, Turned { is_asking, .. }: Turned) -> Given {
    let mut body = OwnList::SiteSettings.head();
    if settings.lacks_walls {
        body.push_str("<div class='how wrong'><b>The sites that you isolated are NOT isolated now.</b> The file with their names could not be opened, so other sites reach them. If the key comes back, so do they. \u{201c}Remove all\u{201d} deletes the file, and you can isolate them anew.</div>");
    }
    if settings.waits {
        body.push_str(&format!(
            "<p>No page was opened yet.</p><div class=pages><a href='#{MARK}-on'>Go on</a></div>"
        ));
    }
    let (says, act, link) = match settings.is_unsolved {
        true => (
            "The solver is off: no page is solved, and nothing is sent for one.",
            "Turn it on",
            "solves",
        ),
        false => (
            "The solver is on: it runs the pages that you open and sends requests of theirs.",
            "Turn it off",
            "rests",
        ),
    };
    body.push_str(&format!(
        "<div class=how>{says}</div><div class=pages><a href='#{MARK}-{link}'>{act}</a></div>"
    ));
    for (kind, before, behind) in TROUBLES {
        let its = settings.wrong.iter().filter(|(_, of)| *of == kind);
        let its: Vec<_> = its.map(|(what, _)| *what).collect();
        if !its.is_empty() {
            body.push_str(&format!(
                "<div class='how wrong'>{before}: {}. {behind}</div>",
                its.join(", ")
            ));
        }
    }
    if settings.all.is_empty() && !settings.has_unopened() {
        body.push_str(
            "<p>You set nothing for a site: no isolation, marker, permission or zoom.</p>",
        );
    }
    if is_asking {
        let walls = match settings.has_isolated {
            true => " Sites that you isolated can be reached by others again.",
            false => "",
        };
        let unsolved = SITES_WITHOUT;
        let is_lost = settings.wrong.contains(&(unsolved, Standing::Unopened));
        let solver = match settings.has_unsolved || is_lost {
            true => " The solver works on the sites again that you turned it off for.",
            false => "",
        };
        body.push_str(&format!(
            "<div class=ask><p>Remove what you set for all sites?{walls}{solver}</p><div class=pages><a href='#{MARK}-clear'>Remove all</a><a href='#{MARK}-keep'>Keep it</a></div></div>"
        ));
    } else if !settings.all.is_empty() || settings.has_unopened() {
        body.push_str(&format!(
            "<div class=pages><a href='#{MARK}-all'>Remove all\u{2026}</a></div>"
        ));
    }
    for (at, (name, words)) in settings.all.iter().enumerate() {
        body.push_str(&format!(
            "<div class=row><span class=page><b>{}</b><span>{}</span></span><a class=gone href='#{MARK}-no{at}'>Remove</a></div>",
            Plain(name),
            Plain(&words.join(", ")),
        ));
    }
    Given {
        rows: settings.all.keys().cloned().collect(),
        body,
        is_question: is_asking,
        ..Given::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_has_one_row_and_what_is_wrong_is_said() {
        let asks = |settings: &SiteSettings, is_asking| {
            let first = 0;
            body(settings, Turned { first, is_asking })
        };
        let mut all = SiteSettings::default();
        assert!(!asks(&all, false).body.contains("-all'"));
        all.stands("markers", Standing::Kept);
        all.stands("zoom", Standing::Unopened);
        let words = asks(&all, false).body;
        assert!(words.contains("none of them holds now") && words.contains("-all'"));
        assert!(words.contains("zoom") && !words.contains("markers"));
        assert!(!asks(&all, true).body.contains("can be reached"));
        for (lacks_walls, waits) in [(true, true), (true, false), (false, true)] {
            let lost = SiteSettings {
                lacks_walls,
                waits,
                ..SiteSettings::default()
            };
            let words = asks(&lost, false).body;
            let first = words.find("are NOT isolated now");
            assert_eq!(first.is_some(), lacks_walls);
            assert!(first < words.find("<p>").or(Some(words.len())));
            assert_eq!(words.contains("-on'"), waits);
            assert_eq!(words.contains("-all'"), lacks_walls);
            assert_eq!(words.contains("You set nothing"), !lacks_walls);
        }
        all.has("https://a.test", "marked \u{201c}<b>\u{201d}".to_owned());
        all.is_isolated("https://a.test");
        assert!(!asks(&all, true).body.contains("The solver works on"));
        all.is_unsolved_at("a.test");
        all.has("a.test", "zoom 110%".to_owned());
        let given = asks(&all, true);
        assert_eq!(given.rows, ["a.test", "https://a.test"]);
        assert!(
            given
                .body
                .contains("&lt;b&gt;\u{201d}, isolated from other sites")
        );
        assert!(given.body.contains("can be reached by others again"));
        assert!(given.body.contains("The solver works on the sites again"));
    }
}
