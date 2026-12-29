//! What the cookie process answers: the jar (host/modules/cookie_jar) asked by messages, and the file that is made of it.

use apiclient_messages::cookies::{
    self, ALONE, Answer, HEADER, OfSite, Partition, Place, Question, Refused, SiteName,
};
use apiclient_messages::sealed::{self, Cookies, Saved};
use apiclient_messages::{Bytes, List, Str};
use std::collections::BTreeMap;

use cookie_jar::{Cookie, Host, Jar, Priority, Retrieval, SameSite, Source, Uri};

use crate::sealed::{Drawn, Key, Locked, read, write};

/// The browser's cookies, for one session.
#[derive(Default)]
pub struct Server {
    jar: Jar,
    /// The first seals.
    keys: [Key; 2],
    session: u64,
    /// Whether the person has the last session again.
    restores: bool,
    locked: Vec<Locked>,
    /// The sites that are behind the person's password and open, each with the key of that and the one of its block.
    open: BTreeMap<SiteName, (Key, Key)>,
    /// `Jar::revision` as the last file has it.
    written: Option<u64>,
}

fn key(words: &[u32; 8]) -> Key {
    let mut key = Key::default();
    for (four, word) in key.as_chunks_mut().0.iter_mut().zip(words) {
        *four = word.to_le_bytes();
    }
    key
}

fn seconds(of: u64) -> i64 {
    i64::try_from(of).unwrap_or(i64::MAX)
}

fn since(of: i64) -> u64 {
    u64::try_from(of).unwrap_or_default()
}

fn partition(of: &Partition) -> cookie_jar::Partition {
    cookie_jar::Partition {
        site: of.site.to_string(),
        is_within_another: of.is_within_another,
    }
}

/// Asks the jar with where `place` is.
fn at<T>(place: &Place, asks: impl FnOnce(cookie_jar::Place<'_>) -> T) -> T {
    let host = match place.is_address {
        true => Host::Ip(&place.host),
        false => Host::Domain(&place.host),
    };
    let uri = Uri {
        host,
        path: &place.path,
        secure: place.is_secure,
    };
    asks((uri, &partition(&place.partition)))
}

impl Server {
    /// One whose file is sealed with one of these, and from now on with the first.
    pub fn with(keys: [Key; 2]) -> Server {
        Server {
            keys,
            ..Server::default()
        }
    }

    /// None where the question has no answer.
    pub fn answer(&mut self, question: Question) -> Option<Answer> {
        match question {
            Question::Begins {
                sealed,
                session,
                restores,
                now,
            } => {
                self.session = session;
                let refused = sealed.and_then(|bytes| self.begins(&bytes, restores, now).err());
                Some(Answer::Began {
                    count: self.jar.cookies().len() as u32,
                    refused,
                })
            }
            Question::Carries {
                place,
                by,
                is_sent,
                now,
            } => Some(self.carries(&place, by, is_sent, seconds(now))),
            Question::Views {
                place,
                is_same_site,
                now,
            } => {
                let jar = &mut self.jar;
                let all = at(&place, |of| {
                    jar.document_view(of, is_same_site, seconds(now))
                });
                let all = all.into_iter().filter_map(Bytes::new).collect();
                let all = List::new(all).expect("a site has no more cookies");
                Some(Answer::Viewed { all })
            }
            Question::Sets {
                place,
                source,
                cookie,
                now,
            } => {
                let source = match source {
                    cookies::Source::Http {
                        is_same_site,
                        is_top_level_navigation,
                    } => Source::Http {
                        same_site: is_same_site,
                        top_level_navigation: is_top_level_navigation,
                    },
                    cookies::Source::Document { is_same_site } => Source::NonHttp {
                        same_site: is_same_site,
                    },
                };
                let jar = &mut self.jar;
                // One that §5.6 or §5.7 ignores is the standard's own answer, not a failure.
                let _ignored = at(&place, |of| jar.receive(of, &cookie, source, seconds(now)));
                // It would stand in the open: nobody has the key of a site that the person locked.
                for site in self.locked.iter().filter_map(Locked::site) {
                    self.jar.takes(site);
                }
                None
            }
            Question::Lists { now } => Some(self.lists(seconds(now))),
            Question::Removes {
                site: Some(site),
                within: Some(within),
                drawn,
                now,
            } => {
                self.jar.clears(&site, &partition(&within));
                Some(self.seals(key(&drawn), seconds(now)))
            }
            Question::Removes {
                site, drawn, now, ..
            } => {
                self.jar.removes(site.as_deref());
                self.locked
                    .retain(|of| site.is_some() && of.site() != site.as_ref());
                Some(self.seals(key(&drawn), seconds(now)))
            }
            Question::Seals { drawn, now } => {
                Some(match self.written == Some(self.jar.revision()) {
                    true => Answer::Sealed { bytes: None },
                    false => self.seals(key(&drawn), seconds(now)),
                })
            }
            Question::Opens {
                site,
                by,
                drawn,
                now,
            } => Some(Answer::Opened {
                is_open: self.opens(site, key(&by), key(&drawn), seconds(now)),
            }),
            Question::Closes {
                site,
                is_free,
                drawn,
                now,
            } => {
                let mut drawn = Drawn::of(key(&drawn));
                if let Some(keys) = self.open.remove(&site).filter(|_| !is_free) {
                    let its = self.jar.takes(&site);
                    let its = its.iter().collect();
                    self.locked.push(self.locks(site, &keys, &mut drawn, its));
                }
                Some(self.seals_by(drawn, seconds(now)))
            }
        }
    }

    /// Whether the site is open by this key now.
    fn opens(&mut self, site: SiteName, by: Key, drawn: Key, now: i64) -> bool {
        let is_its = |of: &Locked| of.site() == Some(&site);
        let own = match self.locked.iter().position(is_its) {
            Some(at) => {
                let Some((own, all)) = self.locked[at].opens(&by) else {
                    return false;
                };
                self.locked.remove(at);
                self.jar.gives(self.are_there(&all), now);
                own
            }
            None => Drawn::of(drawn).bytes(),
        };
        self.open.insert(site, (by, own));
        true
    }

    /// The most of these that a block has, those that were used last.
    fn locks(
        &self,
        site: SiteName,
        (by, own): &(Key, Key),
        drawn: &mut Drawn,
        mut all: Vec<&Cookie>,
    ) -> Locked {
        all.sort_by_key(|of| std::cmp::Reverse(of.used));
        all.truncate(sealed::COOKIES);
        Locked::of(site, (by, own), drawn, &self.saves(&all))
    }

    fn saves(&self, all: &[&Cookie]) -> Cookies {
        let all = all.iter().filter_map(|of| saved(of)).collect();
        Cookies {
            session: self.session,
            all: List::new(all).expect("a jar has no more"),
        }
    }

    fn begins(&mut self, bytes: &[u8], restores: bool, now: u64) -> Result<(), Refused> {
        let (open, locked) = read(bytes, &self.keys)?;
        self.locked = locked;
        self.restores = restores;
        let all = open.iter().flat_map(|of| self.are_there(of));
        self.jar = Jar::of(all.collect(), seconds(now));
        Ok(())
    }

    /// Those of a block that this session has.
    fn are_there(&self, of: &Cookies) -> Vec<Cookie> {
        let is_same = of.session == self.session;
        let is_there = |of: &Cookie| {
            let page = of.partition.as_ref();
            let is_of_alone = page.is_some_and(|page| page.site.starts_with(ALONE));
            is_same || (self.restores || of.expiry.is_some()) && !is_of_alone
        };
        of.all.iter().map(cookie).filter(is_there).collect()
    }

    /// RFC 6265bis-22 §5.8.1 The Cookie Header Field.
    fn carries(&mut self, place: &Place, by: cookies::Sent, is_sent: bool, now: i64) -> Answer {
        let retrieval = |is_same_site| Retrieval::Http {
            same_site: is_same_site,
            safe_method: by.is_safe_method,
            top_level_navigation: by.is_top_level_navigation,
        };
        let jar = &mut self.jar;
        let (names, others, header) = at(place, |of| {
            let names = jar.cookie_names(of, retrieval(by.is_same_site), now);
            let others = jar.cookie_names(of, retrieval(false), now).len();
            let header = match is_sent {
                true => jar.cookie_string(of, retrieval(by.is_same_site), now),
                false => Vec::new(),
            };
            (names, others, header)
        });
        let has_strict = others < names.len();
        let names = names.into_iter().filter_map(Bytes::new).collect();
        Answer::Carried {
            header: Bytes::<HEADER>::new(header).expect("a site has no more cookies"),
            names: List::new(names).expect("a site has no more cookies"),
            has_strict,
        }
    }

    fn lists(&mut self, now: i64) -> Answer {
        let mut sites = std::collections::BTreeMap::<&str, (u32, i64)>::new();
        for of in self.jar.cookies() {
            if of.expiry.is_some_and(|expiry| expiry < now) {
                continue;
            }
            let (count, used) = sites.entry(of.site()).or_default();
            *count += 1;
            *used = of.used.max(*used);
        }
        let open = sites.into_iter().filter_map(|(site, (count, used))| {
            Some(OfSite {
                site: SiteName::new(site)?,
                count,
                used: since(used),
                is_locked: false,
            })
        });
        let locked = self.locked.iter().filter_map(|of| {
            Some(OfSite {
                site: of.site()?.clone(),
                count: 0,
                used: 0,
                is_locked: true,
            })
        });
        let sites = open.chain(locked).take(cookies::SITES).collect();
        Answer::Listed {
            sites: List::new(sites).expect("so many were taken"),
        }
    }

    fn seals(&mut self, drawn: Key, now: i64) -> Answer {
        self.seals_by(Drawn::of(drawn), now)
    }

    /// Where all do not fit into a file, those are left out that were used longest ago.
    fn seals_by(&mut self, mut drawn: Drawn, now: i64) -> Answer {
        self.written = Some(self.jar.revision());
        let mut all: Vec<&Cookie> = self.jar.cookies().iter().collect();
        all.retain(|of| of.expiry.is_none_or(|expiry| expiry >= now));
        let mut own = Vec::new();
        for (site, keys) in &self.open {
            let (its, others) = all.into_iter().partition(|of| of.is_of(site));
            all = others;
            own.push(self.locks(site.clone(), keys, &mut drawn, its));
        }
        all.sort_by_key(|of| std::cmp::Reverse(of.used));
        all.truncate(sealed::COOKIES);
        loop {
            let locked = self.locked.iter().chain(&own);
            let drawn = Drawn::of(drawn.bytes());
            match write(&self.keys[0], drawn, &self.saves(&all), locked) {
                Some(bytes) => {
                    let bytes = Bytes::new(bytes);
                    return Answer::Sealed { bytes };
                }
                None => all.truncate(all.len() / 2),
            }
        }
    }
}

/// None for one that no file has: the path of its address is longer than any.
fn saved(of: &Cookie) -> Option<Saved> {
    let partition = of.partition.as_ref().map(|of| {
        Some(Partition {
            site: Str::new(of.site.as_str())?,
            is_within_another: of.is_within_another,
        })
    });
    let partition = match partition {
        Some(partition) => Some(partition?),
        None => None,
    };
    Some(Saved::Cookie {
        partition,
        name: Bytes::new(of.name.clone())?,
        value: Bytes::new(of.value.clone())?,
        expiry: of.expiry.map(since),
        domain: Str::new(String::from_utf8(of.domain.clone()).ok()?)?,
        is_address: of.domain_is_ip,
        path: Bytes::new(of.path.clone())?,
        created: [since(of.creation.0), of.creation.1],
        is_host_only: of.host_only,
        is_secure: of.secure_only,
        is_http_only: of.http_only,
        same_site: match of.same_site {
            SameSite::Default => sealed::SameSite::Default,
            SameSite::None => sealed::SameSite::None,
            SameSite::Strict => sealed::SameSite::Strict,
            SameSite::Lax => sealed::SameSite::Lax,
        },
        priority: match of.priority {
            Priority::Low => sealed::Priority::Low,
            Priority::Medium => sealed::Priority::Medium,
            Priority::High => sealed::Priority::High,
        },
        used: since(of.used),
    })
}

fn cookie(of: &Saved) -> Cookie {
    let Saved::Cookie {
        partition: own,
        name,
        value,
        expiry,
        domain,
        is_address,
        path,
        created: [created, order],
        is_host_only,
        is_secure,
        is_http_only,
        same_site,
        priority,
        used,
    } = of;
    Cookie {
        partition: own.as_ref().map(partition),
        name: name.to_vec(),
        value: value.to_vec(),
        expiry: expiry.map(seconds),
        domain: domain.as_bytes().to_vec(),
        domain_is_ip: *is_address,
        path: path.to_vec(),
        creation: (seconds(*created), *order),
        host_only: *is_host_only,
        secure_only: *is_secure,
        http_only: *is_http_only,
        same_site: match same_site {
            sealed::SameSite::Default => SameSite::Default,
            sealed::SameSite::None => SameSite::None,
            sealed::SameSite::Strict => SameSite::Strict,
            sealed::SameSite::Lax => SameSite::Lax,
        },
        priority: match priority {
            sealed::Priority::Low => Priority::Low,
            sealed::Priority::Medium => Priority::Medium,
            sealed::Priority::High => Priority::High,
        },
        used: seconds(*used),
    }
}
