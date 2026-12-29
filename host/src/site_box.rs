//! What the browser says of the site of a page, by the button at its address, in a box of the zone's own (page_dialog.rs): whose the page is by the
//! zone's record of its document, how it came here, and a row for each thing that the person can say of it, which is what holds and what a press on
//! the row does. It is made anew each time that the window shows it, so that it says what holds then.

use apiclient_messages::visit::{Permission, Permitted};
use apiclient_zone::request_referrer::url_potentially_trustworthy;

use crate::marker::Marker;
use crate::own_text::Writer;
use crate::page_dialog::{End, Row, Rows, Shown, Sign};
use crate::permission_store::PermittedOrigin;
use crate::removal;
use crate::site::Site;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SiteRow {
    /// What the origin may have, which the person takes back, or says before they are asked.
    May(Permission),
    /// See `isolation`.
    Isolated,
    /// See `protected_sites`. One that is so is isolated too, and has no row for that.
    Protected,
    LocksNow,
    /// See `solver_switch`.
    Solved,
    /// See `marker`.
    Marker,
    /// What the site keeps in the profile, of whatever origin of it.
    Keeps,
}

/// From the top. `is_said`: whether the person said something of a permission. The network has a row only then, since a page that never asked
/// for it is nothing to look at.
pub fn rows(is_protected: bool, is_said: &dyn Fn(Permission) -> bool) -> Vec<SiteRow> {
    let (first, second) = match is_protected {
        true => (SiteRow::Protected, SiteRow::LocksNow),
        false => (SiteRow::Isolated, SiteRow::Protected),
    };
    let network = [Permission::LocalNetwork, Permission::LoopbackNetwork];
    let network = network.into_iter().filter(|of| is_said(*of));
    let mut all = vec![SiteRow::May(Permission::ClipboardRead)];
    all.extend(network.map(SiteRow::May));
    all.extend([
        first,
        second,
        SiteRow::Solved,
        SiteRow::Marker,
        SiteRow::Keeps,
    ]);
    all
}

/// What there is to say.
pub struct About<'a> {
    pub origin: &'a PermittedOrigin,
    pub site: &'a Site,
    pub may: &'a dyn Fn(Permission) -> Permitted,
    pub is_isolated: bool,
    pub is_protected: bool,
    pub is_solved: bool,
    /// Whether the browser's switch is on.
    pub is_solver_on: bool,
    pub marker: Option<&'a Marker>,
    /// The host of the site, and what it keeps in words, which are empty for nothing, or none while that is not known.
    pub keeps: (&'a str, Option<&'a str>),
    /// See `removal`.
    pub asks: bool,
}

impl About<'_> {
    /// How its pages come, which their origin says: no page comes from another server than the one whose certificate names it.
    fn came(&self) -> String {
        let origin = self.origin.to_string();
        if origin.starts_with("https:") {
            return "The connection is secure: the server proved that it is this site, and nobody on the way there can read or change what is sent.".to_owned();
        }
        match url_potentially_trustworthy(&origin) {
            true => "It comes from this computer.".to_owned(),
            false => "Not secure: it comes without encryption, so whoever is on the way there can read and change it, with all that you write into it.".to_owned(),
        }
    }

    fn row(&self, row: SiteRow) -> Row {
        let of = |name: String, act: &'static str| Row {
            name,
            writer: Writer::Page,
            end: End::Act(act),
            sign: None,
            mark: None,
        };
        match row {
            SiteRow::May(what) => {
                let may = (self.may)(what);
                let (does, asks, what) = match what {
                    Permission::ClipboardRead => ("see", "sees", "the text that you copied"),
                    Permission::LocalNetwork => ("reach", "reaches", "devices on your network"),
                    Permission::LoopbackNetwork => ("reach", "reaches", "apps on this computer"),
                };
                let (holds, act) = match may {
                    Permitted::Allowed => (format!("It may {does}"), "Ask again"),
                    Permitted::Blocked => (format!("It may not {does}"), "Ask again"),
                    Permitted::Asks => (format!("It has to ask before it {asks}"), "Block"),
                };
                of(format!("{holds} {what}"), act)
            }
            SiteRow::Isolated => Row {
                mark: Some(self.is_isolated),
                ..of(format!("Isolate {} and all below it", self.site), "")
            },
            SiteRow::Protected => {
                let host = self.site.host().expect("the person can name it");
                Row {
                    mark: Some(self.is_protected),
                    ..of(format!("Ask for a password before {host} opens"), "")
                }
            }
            SiteRow::LocksNow => of(
                "It is open, and locks when its last tab closes".to_owned(),
                "Lock now",
            ),
            SiteRow::Solved => {
                let name = match self.is_solver_on {
                    true => "Solver on this site",
                    false => "Solver on this site (it is off for the whole browser)",
                };
                Row {
                    mark: Some(self.is_solved),
                    ..of(name.to_owned(), "")
                }
            }
            SiteRow::Marker => match self.marker {
                Some(marker) => Row {
                    writer: Writer::Person,
                    sign: Some(Sign::Colour(marker.colour)),
                    ..of(marker.text.clone(), "Change marker")
                },
                None => of("This origin has no marker".to_owned(), "Write one"),
            },
            SiteRow::Keeps if self.asks => of(removal::QUESTION.to_owned(), "Remove"),
            SiteRow::Keeps => match self.keeps {
                (host, Some("")) => of(format!("{host} keeps nothing here"), ""),
                (host, Some(all)) => of(format!("{host} keeps here: {all}"), "Remove"),
                (host, None) => of(format!("What {host} keeps here"), "Remove"),
            },
        }
    }

    /// `at`: the row that the keys are at.
    pub fn shown(&self, at: usize) -> Shown {
        let isolated = match self.is_isolated {
            _ if self.is_protected => {
                "It is behind your password, and no other site can open it, show it or ask it for anything."
            }
            true => {
                "No other site can open it, show it or ask it for anything. Its open pages begin anew once you close this."
            }
            false => "Other sites can open it and send it requests as you.",
        };
        Shown {
            title: "This site".to_owned(),
            said: format!("{}\n{}\n{isolated}", self.origin, self.came()),
            ok: "Close".into(),
            cancel: None,
            is_question: false,
            on: None,
            fields: Vec::new(),
            at: 0,
            rows: Some(Rows {
                all: {
                    let is_said = |what| (self.may)(what) != Permitted::Asks;
                    let rows = rows(self.is_protected, &is_said).into_iter();
                    rows.map(|row| self.row(row)).collect()
                },
                at,
                first: 0,
                other: None,
            }),
            covers: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(origin: &str, may: Permitted, keeps: Option<&str>) -> Shown {
        let of = PermittedOrigin::read(origin).expect("an origin");
        let url = url::Url::parse(origin, None).expect("an address");
        About {
            origin: &of,
            site: &Site::of_url(&url),
            may: &|_| may,
            is_isolated: false,
            is_protected: false,
            is_solved: true,
            is_solver_on: true,
            marker: None,
            keeps: ("a.test", keeps),
            asks: false,
        }
        .shown(1)
    }

    #[test]
    fn it_says_how_the_page_came() {
        for (origin, word) in [
            ("https://a.test", "The connection is secure"),
            ("http://a.test", "Not secure"),
            ("http://localhost:81", "It comes from this computer"),
        ] {
            let of = shown(origin, Permitted::Asks, None).said;
            let line = of.strip_prefix(&format!("{origin}\n"));
            assert!(line.is_some_and(|line| line.starts_with(word)), "{of}");
        }
    }

    #[test]
    fn a_row_has_an_act_where_a_press_on_it_does_something() {
        let acts = |may, keeps| {
            let rows = shown("https://a.test", may, keeps)
                .rows
                .expect("it has some");
            // The two of the network stand there once something is said of them.
            let last = if may == Permitted::Asks { 5 } else { 7 };
            assert_eq!((rows.at, rows.all.len()), (1, last + 1));
            [0, last].map(|at| match rows.all[at].end {
                End::Act(act) => act,
                End::Note(_) => panic!("none of these"),
            })
        };
        assert_eq!(acts(Permitted::Allowed, None), ["Ask again", "Remove"]);
        assert_eq!(acts(Permitted::Blocked, Some("")), ["Ask again", ""]);
        assert_eq!(acts(Permitted::Asks, Some("1 cookie")), ["Block", "Remove"]);
    }
}
