//! What the person set for sites, one row for each origin, site or host that something is set for, with "Remove" for all of it (own_list.rs): that it is
//! isolated, a marker, a permission, what the solver may send there, how endpoints of it are grouped, and its zoom. Each stands by the name that it holds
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
}

impl SiteSettings {
    pub fn has(&mut self, name: &str, words: String) {
        self.all.entry(name.to_owned()).or_default().push(words);
    }

    pub fn is_isolated(&mut self, site: &str) {
        self.has_isolated = true;
        self.has(site, "isolated from other sites".to_owned());
    }

    /// `what`: what the file has, for a sentence.
    pub fn stands(&mut self, what: &'static str, standing: Standing) {
        if standing != Standing::Kept {
            self.wrong.push((what, standing));
        }
    }

    fn has_unopened(&self) -> bool {
        self.wrong.iter().any(|(_, of)| *of == Standing::Unopened)
    }
}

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
        body.push_str("<p>You set nothing for a site: no isolation, marker, permission, zoom or grant to the solver.</p>");
    }
    if is_asking {
        let walls = match settings.has_isolated {
            true => " Sites that you isolated can be reached by others again.",
            false => "",
        };
        body.push_str(&format!(
            "<div class=ask><p>Remove what you set for all sites?{walls}</p><div class=pages><a href='#{MARK}-clear'>Remove all</a><a href='#{MARK}-keep'>Keep it</a></div></div>"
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
        all.stands("isolated sites", Standing::Unopened);
        let words = asks(&all, false).body;
        assert!(words.contains("none of them holds now") && words.contains("-all'"));
        assert!(words.contains("isolated sites") && !words.contains("markers"));
        assert!(!asks(&all, true).body.contains("can be reached"));
        all.has("https://a.test", "marked \u{201c}<b>\u{201d}".to_owned());
        all.is_isolated("https://a.test");
        all.has("a.test", "zoom 110%".to_owned());
        let given = asks(&all, true);
        assert_eq!(given.rows, ["a.test", "https://a.test"]);
        assert!(
            given
                .body
                .contains("&lt;b&gt;\u{201d}, isolated from other sites")
        );
        assert!(given.body.contains("can be reached by others again"));
    }
}
