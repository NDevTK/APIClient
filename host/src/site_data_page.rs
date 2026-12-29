//! What the sites keep in the profile, in a tab: their cookies, their local storage, their caches and their service workers, one row for each site, with
//! "Remove" for all of that (own_list.rs). It says how all that the profile keeps of the person is kept from who has the files.

use std::collections::BTreeMap;

use apiclient_cookies::Kept;
use apiclient_messages::cookies::OfSite;
use apiclient_sandbox::os_crypt::Keeper;
use url::Url;

use crate::own_list::{Given, MARK, OwnList, Turned, ago};
use crate::own_page::Plain;
use crate::removal;
use crate::site;
use crate::site_store::Listed;

/// How many sites are shown, those that were used last.
const MOST: usize = 500;

#[derive(Default)]
struct Row {
    cookies: u32,
    is_locked: bool,
    /// Whether it is behind the person's password: see `protected_sites`.
    is_protected: bool,
    bytes: u64,
    /// In seconds since 1970.
    used: u64,
}

impl Row {
    /// What there is of it, in words.
    fn has(&self) -> String {
        let mut has = Vec::new();
        match (self.is_protected, self.is_locked) {
            (_, true) => has.push("locked".to_owned()),
            (true, false) => has.push("behind your password, open now".to_owned()),
            (false, false) => {}
        }
        if self.cookies > 0 {
            let more = if self.cookies == 1 { "" } else { "s" };
            has.push(format!("{} cookie{more}", self.cookies));
        }
        if self.bytes > 0 {
            has.push(format!("{} stored", size(self.bytes)));
        }
        has.join(", ")
    }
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

    /// What the site of this host keeps, in words, which are empty for nothing. None where a store could not say.
    pub fn of_site(&self, host: &str) -> Option<String> {
        let is_whole = self.how.troubles.is_empty() && !self.how.has_unopened;
        let row = self.sites.get(host).map(Row::has);
        row.or(is_whole.then(String::new))
    }

    /// The site is behind the person's password, whatever it keeps.
    pub fn is_protected(&mut self, site: &str, is_locked: bool) {
        let row = self.sites.entry(site.to_owned()).or_default();
        (row.is_protected, row.is_locked) = (true, is_locked);
    }
}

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
            "What sites keep here, their cookies, their local storage, their caches and their service workers, is sealed with a key that your Keychain keeps for you, and so are the pages that you visited, the tabs of the last session and what you set for sites. A copy of the browser's files signs nobody in. A program that you run can still ask the Keychain for the key, and a script in a site's own page still reads what that site keeps. After each update of this browser macOS asks you once more whether it may have the key, because the download has no signature by which macOS would know it again."
        }
        Kept::By(Keeper::System) => {
            "What sites keep here, their cookies, their local storage, their caches and their service workers, is sealed with a key that your system keeps for you, and so are the pages that you visited, the tabs of the last session and what you set for sites. A copy of the browser's files signs nobody in. A program that you run can still ask your system for the key, and a script in a site's own page still reads what that site keeps."
        }
        Kept::By(Keeper::File) => {
            "What sites keep here is sealed, and so are the pages that you visited, the tabs of the last session and what you set for sites, but this system has no keyring that would keep the key to it, so it is a file beside it. Whoever can read your files, a program that you run as well, can sign in as you."
        }
        Kept::Not => {
            "What sites keep is not saved now: what you sign in to is forgotten when the browser closes."
        }
    }
}

/// `asks`: whether the row of a site does, as `removal` has it. Beside that one the whole page takes it back.
pub fn body(
    data: &SiteData,
    Turned { is_asking, .. }: Turned,
    asks: impl Fn(&str) -> bool,
    now: u64,
) -> Given {
    let mut all: Vec<_> = data.sites.iter().collect();
    all.sort_by_key(|(_, row)| std::cmp::Reverse(row.used));
    let mut body = OwnList::SiteData.head();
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
        let used = match row.used {
            0 => String::new(),
            used => ago(now.saturating_sub(used)),
        };
        let (class, says, around) = match asks(site) {
            true => (
                "row asked",
                removal::QUESTION.to_owned(),
                format!("<a class=beside tabindex=-1 href='#{MARK}-keep'></a>"),
            ),
            false => ("row", row.has(), String::new()),
        };
        body.push_str(&format!(
            "{around}<div class='{class}'><i>{used}</i><span class=page><b>{}</b><span>{says}</span></span><a class=gone href='#{MARK}-no{at}'>Remove</a></div>",
            Plain(site),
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
        ..Given::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_messages::Str;

    fn body(data: &SiteData, is_asking: bool, now: u64) -> Given {
        super::body(
            data,
            Turned {
                first: 0,
                is_asking,
            },
            |_| false,
            now,
        )
    }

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
