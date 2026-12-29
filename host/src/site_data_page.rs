//! What the sites keep in the profile, in a tab: their cookies, their local storage and their caches, one row for each site, with "Remove" for all
//! three. It is a document of the browser's own (own_page.rs), as the list of the visits is, and says how the cookies are kept from who has the files.
//!
//! Residual. Not covered: a site that is locked is shown as such, and not unlocked from here. The next diff builds: the password of a locked site.
//! Absence shows as: a site with the words "locked" of which nothing else is said.

use std::collections::BTreeMap;

use apiclient_cookies::Kept;
use apiclient_messages::cookies::OfSite;
use apiclient_sandbox::os_crypt::Keeper;
use apiclient_sandbox::pump::Pump;
use url::Url;

use crate::history_page::ago;
use crate::own_page::{OwnPage, Plain, Written};
use crate::site;
use crate::site_store::Listed;
use crate::solving::Solving;

const ADDRESS: &str = "https://site-data.invalid/";
const DOCUMENT: &str = concat!(
    "<!doctype html><meta charset=utf-8><title>Cookies and site data</title><style>",
    include_str!("own_page/list.css"),
    "</style><body></body>"
);

/// How many sites are shown, those that were used last.
const MOST: usize = 500;

#[derive(Default)]
struct Row {
    cookies: u32,
    is_locked: bool,
    bytes: u64,
    /// In seconds since 1970.
    used: u64,
}

/// What the three stores have, by site.
pub struct SiteData {
    sites: BTreeMap<String, Row>,
    how: Keeping,
}

/// How the cookies are kept.
pub struct Keeping {
    pub kept: Kept,
    /// There is a file of them that could not be opened.
    pub has_unopened: bool,
    /// What is wrong with it, as the stores say it.
    pub troubles: Vec<String>,
}

/// The sites of a storage key (`Session::storage_key`): that of the origin, and that of the page around it where it has one.
fn sites(key: &str) -> impl Iterator<Item = String> {
    key.split('^').filter_map(|part| {
        let url = Url::parse(part, None)?;
        site::host(&url).map(str::to_owned)
    })
}

/// Whether a storage key is one that this site has a part in, as every one is of all sites.
pub fn is_of(key: &str, site: Option<&str>) -> bool {
    site.is_none_or(|site| sites(key).any(|of| of == site))
}

impl SiteData {
    /// `cookies`: with why there are none to be told of where that is so.
    pub fn of(cookies: Result<Vec<OfSite>, String>, stored: Vec<Listed>, how: Keeping) -> SiteData {
        let mut data = SiteData {
            sites: BTreeMap::new(),
            how,
        };
        match cookies {
            Ok(all) => {
                for of in all {
                    let row = data.sites.entry(of.site.to_string()).or_default();
                    row.cookies += of.count;
                    row.is_locked |= of.is_locked;
                    row.used = row.used.max(of.used);
                }
            }
            Err(why) => data.how.troubles.push(why),
        }
        for (key, bytes, used) in stored {
            if let Some(site) = sites(&key).next() {
                let row = data.sites.entry(site).or_default();
                row.bytes += bytes;
                row.used = row.used.max(used);
            }
        }
        data
    }
}

pub struct SiteDataPage {
    pub own: OwnPage,
    /// It asks whether all of it is to go.
    is_asking: bool,
    /// What it was given last, and by how many lists before. The links name its rows, whose sites are kept with it.
    given: Given,
    count: u64,
    late: Option<Given>,
}

#[derive(Default, PartialEq, Eq)]
struct Given {
    rows: Vec<String>,
    body: String,
    is_question: bool,
}

/// What the person asks of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// All that this site keeps goes, or that every one does.
    Removes(Option<String>),
    /// Whether all goes is asked, or not any more.
    Turns,
}

impl Default for SiteDataPage {
    fn default() -> SiteDataPage {
        SiteDataPage {
            own: OwnPage::of(Written {
                name: "site data",
                address: ADDRESS,
                document: DOCUMENT,
            }),
            is_asking: false,
            given: Given::default(),
            count: 0,
            late: None,
        }
    }
}

impl SiteDataPage {
    /// Its process ended.
    pub fn ended(&mut self) {
        self.own.ended();
        self.given = Given::default();
    }

    /// No tab before the person has it.
    pub fn leaves(&mut self, solving: &mut Solving) {
        if self.own.leaves(solving) {
            (self.is_asking, self.late) = (false, None);
            self.given = Given::default();
        }
    }

    /// Has it show what there is in an area of this size. `data`: none until the stores have said it.
    pub fn show(
        &mut self,
        (pump, solving): (&Pump, &mut Solving),
        data: Option<&SiteData>,
        size: ([u32; 2], f64),
        now: u64,
    ) {
        if self.own.stands((pump, solving), size) {
            let new = data.map(|data| body(data, self.is_asking, now));
            self.late = new.filter(|new| *new != self.given);
            self.goes_on(solving);
        }
    }

    /// Gives it the list that waits, once it is through with the one before.
    pub fn goes_on(&mut self, solving: &mut Solving) {
        if self.late.is_some() && self.own.is_ready(solving) {
            self.given = self.late.take().expect("just seen");
            self.count += 1;
            let markup = self.given.body.replace(MARK, &self.count.to_string());
            self.own.fill_whole(solving, &markup);
        }
    }

    /// What the words of a link ask. None for those of no link of the list that is there.
    pub fn asked(&mut self, words: &str) -> Option<Asked> {
        let (count, word) = words.split_once('-')?;
        if count.parse() != Ok(self.count) {
            return None;
        }
        match word {
            "all" => self.is_asking = true,
            "keep" => self.is_asking = false,
            "clear" if self.given.is_question => {
                self.is_asking = false;
                return Some(Asked::Removes(None));
            }
            _ => {
                let at = word.strip_prefix("no")?.parse::<usize>().ok()?;
                return Some(Asked::Removes(Some(self.given.rows.get(at)?.clone())));
            }
        }
        Some(Asked::Turns)
    }
}

/// What stands for the number of the list in its links until it is given.
const MARK: &str = "\u{1}";

fn size(bytes: u64) -> String {
    match bytes {
        0..1024 => format!("{bytes} bytes"),
        1024..1_048_576 => format!("{} KB", bytes / 1024),
        _ => format!("{}.{} MB", bytes >> 20, ((bytes % (1 << 20)) * 10) >> 20),
    }
}

/// Who can have what the sites keep.
fn how(kept: Kept) -> &'static str {
    match kept {
        Kept::By(Keeper::System) if cfg!(target_os = "macos") => {
            "What sites keep here, their cookies, their local storage and their caches, is sealed with a key that your Keychain keeps for you. A copy of the browser's files signs nobody in. A program that you run can still ask the Keychain for the key, and a script in a site's own page still reads what that site keeps. After each update of this browser macOS asks you once more whether it may have the key, because the download has no signature by which macOS would know it again."
        }
        Kept::By(Keeper::System) => {
            "What sites keep here, their cookies, their local storage and their caches, is sealed with a key that your system keeps for you. A copy of the browser's files signs nobody in. A program that you run can still ask your system for the key, and a script in a site's own page still reads what that site keeps."
        }
        Kept::By(Keeper::File) => {
            "What sites keep here is sealed, but this system has no keyring that would keep the key to it, so it is a file beside it. Whoever can read your files, a program that you run as well, can sign in as you."
        }
        Kept::Not => {
            "What sites keep is not saved now: what you sign in to is forgotten when the browser closes."
        }
    }
}

fn body(data: &SiteData, is_asking: bool, now: u64) -> Given {
    let mut all: Vec<_> = data.sites.iter().collect();
    all.sort_by_key(|(_, row)| std::cmp::Reverse(row.used));
    let mut body = "<h1>Cookies and site data</h1>".to_owned();
    body.push_str(&format!("<div class=how>{}</div>", how(data.how.kept)));
    for why in &data.how.troubles {
        body.push_str(&format!("<div class='how wrong'>{}</div>", Plain(why)));
    }
    if data.how.has_unopened {
        body.push_str("<div class='how wrong'>There are files of what sites kept that could not be opened. They still have what they had, also of a site that you remove here. \u{201c}Remove all\u{201d} deletes them.</div>");
    }
    let count = all.len();
    if all.is_empty() {
        body.push_str("<p>No site keeps anything here.</p>");
    }
    if is_asking {
        let unopened = match data.how.has_unopened {
            true => " The files that could not be opened are deleted too.",
            false => "",
        };
        body.push_str(&format!(
            "<div class=ask><p>Remove what all sites keep? You will be signed out of each.{unopened}</p><div class=pages><a href='#{MARK}-clear'>Remove all</a><a href='#{MARK}-keep'>Keep it</a></div></div>"
        ));
    } else {
        body.push_str(&format!(
            "<div class=pages><a href='#{MARK}-all'>Remove all\u{2026}</a></div>"
        ));
    }
    all.truncate(MOST);
    for (at, (site, row)) in all.iter().enumerate() {
        let mut has = Vec::new();
        if row.is_locked {
            has.push("locked".to_owned());
        }
        if row.cookies > 0 {
            let more = if row.cookies == 1 { "" } else { "s" };
            has.push(format!("{} cookie{more}", row.cookies));
        }
        if row.bytes > 0 {
            has.push(format!("{} stored", size(row.bytes)));
        }
        let used = match row.used {
            0 => String::new(),
            used => ago(now.saturating_sub(used)),
        };
        body.push_str(&format!(
            "<div class=row><i>{used}</i><span class=page><b>{}</b><span>{}</span></span><a class=gone href='#{MARK}-no{at}'>Remove</a></div>",
            Plain(site),
            has.join(", "),
        ));
    }
    if count > MOST {
        body.push_str(&format!(
            "<p>{} more sites that you were on longer ago.</p>",
            count - MOST
        ));
    }
    Given {
        rows: all.into_iter().map(|(site, _)| site.clone()).collect(),
        body,
        is_question: is_asking,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::Str;

    fn cookies(site: &str, count: u32, used: u64) -> OfSite {
        OfSite {
            site: Str::new(site).expect("it is short"),
            count,
            used,
            is_locked: false,
        }
    }

    fn how(kept: Kept) -> Keeping {
        Keeping {
            kept,
            has_unopened: false,
            troubles: Vec::new(),
        }
    }

    fn data() -> SiteData {
        let stored = vec![
            ("https://www.shop.test".to_owned(), 2048, 100),
            ("https://ads.test^https://shop.test".to_owned(), 10, 50),
            ("http://127.0.0.1:8080".to_owned(), 3 << 20, 60),
        ];
        let all = vec![cookies("shop.test", 2, 200), cookies("<b>.test", 1, 10)];
        SiteData::of(Ok(all), stored, how(Kept::By(Keeper::System)))
    }

    #[test]
    fn what_the_stores_have_is_one_row_for_each_site() {
        let data = data();
        let given = body(&data, false, 7400);
        assert_eq!(
            given.rows,
            ["shop.test", "127.0.0.1", "ads.test", "<b>.test"]
        );
        let shop = "<i>2 hours ago</i><span class=page><b>shop.test</b><span>2 cookies, 2 KB stored</span>";
        assert!(given.body.contains(shop), "{}", given.body);
        assert!(
            given
                .body
                .contains("<b>&lt;b&gt;.test</b><span>1 cookie</span>")
        );
        assert!(given.body.contains("3.0 MB stored"));
        // A frame of another site in its pages goes with it.
        let within = "https://ads.test^https://shop.test";
        for site in ["shop.test", "ads.test"] {
            assert!(is_of(within, Some(site)), "{site}");
        }
        assert!(is_of("https://www.shop.test", Some("shop.test")));
        assert!(!is_of("https://www.shop.test", Some("ads.test")));
        assert!(is_of("https://a.test", None));
    }

    #[test]
    fn a_row_is_asked_for_by_its_number_alone_and_all_by_a_second_press() {
        let mut page = SiteDataPage::default();
        let given = |page: &mut SiteDataPage| {
            page.given = body(&data(), page.is_asking, 7400);
            page.count += 1;
        };
        given(&mut page);
        let shop = Some(Asked::Removes(Some("shop.test".to_owned())));
        assert_eq!(page.asked("1-no0"), shop);
        for word in ["2-no0", "1-no4", "1-no", "1-clear", "no0", "1-"] {
            assert_eq!(page.asked(word), None, "{word}");
        }
        assert_eq!(page.asked("1-all"), Some(Asked::Turns));
        assert_eq!(page.asked("1-clear"), None, "nobody was asked yet");
        given(&mut page);
        assert_eq!(page.asked("2-clear"), Some(Asked::Removes(None)));
    }

    #[test]
    fn what_is_wrong_with_the_cookies_is_said() {
        let why = "the keyring is locked".to_owned();
        let mut of = how(Kept::Not);
        of.troubles.push(why.clone());
        let mut data = SiteData::of(Err("no answer".to_owned()), Vec::new(), of);
        let first = body(&data, false, 0).body;
        for words in [
            "What sites keep is not saved now",
            &why,
            "no answer",
            "No site keeps",
        ] {
            assert!(first.contains(words), "{words}: {first}");
        }
        // A site may keep something since the list was made.
        assert!(first.contains("-all'"), "{first}");
        data.how.has_unopened = true;
        let first = body(&data, false, 0).body;
        assert!(first.contains("could not be opened"), "{first}");
        assert!(body(&data, true, 0).body.contains("are deleted too"));
    }
}
