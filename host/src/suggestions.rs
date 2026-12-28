//! What the address bar proposes for what the person typed, in a list below it: Chromium's AutocompleteController with its
//! HistoryURLProvider, HistoryQuickProvider and OpenTabProvider. All of it is of this machine: what they type goes nowhere before Enter, so that
//! no search engine is asked for proposals, and no name is looked up or connected to ahead.
//!
//! Residual. Not covered: bookmarks. The next diff builds: them, with their titles beside those of the history. Absence shows as: a page that the
//! person kept long ago and cannot find by its name.

use apiclient_window::{Composes, Key};
use apiclient_zone::omnibox::{self, Engine, Typed};
use raster::path::{Area, Rect};
use url::Url;

use crate::history_store::{HistoryStore, Page};
use crate::lettering::{self, Sheet, plain};
use crate::screen::{BLUE, CHOSEN, FAINT, INK, MUTED, PAPER};
use crate::tab_strip_model::TabId;
use crate::text_edit::TextEdit;

/// How many there are at the most: AutocompleteResult::GetMaxMatches.
const MOST: usize = 8;

/// What the proposals are made of.
pub struct Known<'a> {
    pub history: &'a HistoryStore,
    /// The search engine that the person chose.
    pub engine: Option<&'a Engine>,
    /// The other tabs of the window, with the address of each.
    pub tabs: &'a [(TabId, String)],
}

/// What a row is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum To {
    Address(String),
    /// A tab that has the address.
    Tab(TabId),
    /// These words are looked for.
    Search(String),
    /// The engine is the person's choice from now on, and looks for the words where there are any.
    Engine(Engine, Option<String>),
    /// It only says something.
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub to: To,
    /// What the address bar has for it, and what stands in the list.
    text: String,
    label: String,
    /// What it says beside that: the title of a page.
    said: String,
    /// It is of the history.
    is_kept: bool,
}

impl Row {
    fn of(to: To, text: &str, label: String, said: &str) -> Row {
        Row {
            to,
            text: text.to_owned(),
            label,
            said: said.to_owned(),
            is_kept: false,
        }
    }
}

/// What the person does by Enter, or by a press on a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    /// `is_typed`: it is an address of theirs, and no search.
    Goes {
        address: String,
        is_typed: bool,
    },
    Tab(TabId),
    /// The engine is chosen, and leads there at once.
    Chooses(Engine, Option<String>),
    /// The list asks something first, or a row of it says something alone.
    Stays,
    /// Why it leads nowhere.
    Refused(String),
}

/// The address bar as the person writes in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Omnibox {
    pub edit: TextEdit,
    /// What they typed for which there is a list, and the list, of which the first is what Enter leads to. Empty for none.
    typed: String,
    pub rows: Vec<Row>,
    /// Which of them they are at. None where Enter leads to none of them.
    at: Option<usize>,
    /// What is selected of the text is a proposal.
    is_proposed: bool,
    /// All that they type is words that are looked for: Chrome's keyword mode, by Ctrl+K.
    pub searches: bool,
}

impl Omnibox {
    pub fn of(edit: TextEdit) -> Omnibox {
        Omnibox {
            edit,
            typed: String::new(),
            rows: Vec::new(),
            at: None,
            is_proposed: false,
            searches: false,
        }
    }

    /// Of words that are looked for, by Ctrl+K. Before there are any the list has the engines, for who wants another one.
    pub fn of_search(known: &Known<'_>) -> Omnibox {
        let mut of = Omnibox {
            searches: true,
            ..Omnibox::of(TextEdit::default())
        };
        of.is_typed(false, known);
        of
    }

    /// What the window shows of the list, if there is one.
    pub fn shown(&self) -> Option<Shown> {
        (!self.rows.is_empty()).then(|| Shown {
            rows: self.rows.clone(),
            at: self.at,
        })
    }

    /// Whether the row that they are at is of the history.
    pub fn has_kept(&self) -> bool {
        self.row().is_some_and(|row| row.is_kept)
    }

    fn row(&self) -> Option<&Row> {
        self.rows.get(self.at?)
    }

    /// Any other key than those of the browser, Enter and Escape.
    pub fn key(&mut self, key: &Key, known: &Known<'_>) {
        match &key.key[..] {
            // As in Chrome what is typed next is no search any more.
            "Backspace" if self.searches && self.edit.text.is_empty() => {
                self.searches = false;
                self.closes();
            }
            "ArrowDown" | "ArrowUp" if self.rows.is_empty() => self.is_typed(false, known),
            "ArrowDown" => self.moves(1),
            "ArrowUp" => self.moves(-1),
            name => {
                let was = self.edit.text.clone();
                let is_proposal = self.is_proposed && self.edit.has_selected();
                let is_text = !key.text.is_empty() || key.composes.is_some();
                let enters = is_text && !key.modifiers.control && !key.modifiers.meta;
                self.is_proposed = false;
                if is_proposal && (enters || matches!(name, "Backspace" | "Delete")) {
                    self.edit.withdraws();
                }
                // Without the proposal the text is as they typed it.
                if !is_proposal || enters {
                    self.edit.key(key);
                }
                if self.edit.text != was {
                    let is_at_end = self.edit.halves().1.is_empty();
                    // Nothing is proposed into what an input method has under way.
                    let is_one = key.text.chars().count() == 1
                        || matches!(key.composes, Some(Composes::Writes(_)));
                    self.is_typed(enters && is_one && is_at_end, known);
                }
            }
        }
    }

    /// The list goes, and the text stays.
    pub fn closes(&mut self) {
        (self.rows, self.at) = (Vec::new(), None);
    }

    /// The engines that there are, with those words to look for, or as a choice alone.
    fn engines(&mut self, engine: Option<&Engine>, words: Option<&str>) {
        let own = engine.filter(|own| Engine::all().all(|of| of != **own));
        let text = words.unwrap_or_default();
        let row = |of: Engine| {
            let label = match words {
                Some(words) => format!("Search {} for {words}", of.name),
                None => format!("Search with {}", of.name),
            };
            let is_chosen = engine == Some(&of);
            let said = if is_chosen { "your search engine" } else { "" };
            Row::of(To::Engine(of, words.map(str::to_owned)), text, label, said)
        };
        self.rows = own
            .cloned()
            .into_iter()
            .chain(Engine::all())
            .map(row)
            .collect();
        let other = "Another one: type its address here, with %s in the place of the words";
        self.rows
            .push(Row::of(To::Nothing, text, other.to_owned(), ""));
        self.at = None;
    }

    /// The text is another since the person did something. `may_go_on`: they entered it at its end, for which the rest of an address may be
    /// proposed.
    pub fn is_typed(&mut self, may_go_on: bool, known: &Known<'_>) {
        self.typed.clone_from(&self.edit.text);
        self.closes();
        if self.typed.trim().is_empty() {
            if self.searches {
                self.engines(known.engine, None);
            }
            return;
        }
        let own = match self.searches {
            true => omnibox::search(&self.typed),
            false => omnibox::classify(&self.typed),
        };
        let typed = self.typed.trim();
        let own = match own {
            Typed::Navigate(url) => {
                let to = To::Address(url.as_str().to_owned());
                Some(Row::of(to, typed, typed.to_owned(), ""))
            }
            Typed::Search(words) => {
                let with = known.engine.map_or("", |of| &of.name);
                let label = format!("Search {with} for {words}").replace("  ", " ");
                let said = match known.engine {
                    Some(_) => "",
                    None => "asks which search engine first",
                };
                Some(Row::of(To::Search(words.clone()), &words, label, said))
            }
            Typed::Refused(_) => None,
        };
        let engine = Engine::at(typed).map(|of| {
            let label = format!("Search with {} from now on", of.name);
            Row::of(To::Engine(of, None), typed, label, "")
        });
        if self.searches {
            self.rows.extend(engine.or(own));
        } else {
            self.finds(may_go_on, own.into_iter().chain(engine), known);
        }
        self.at = (!self.rows.is_empty()).then_some(0);
    }

    fn finds(&mut self, may_go_on: bool, own: impl Iterator<Item = Row>, known: &Known<'_>) {
        let found = found(&self.typed, known.history);
        let goes_on = found.iter().find_map(|(address, page)| {
            let is_theirs = may_go_on && page.typed() > 0;
            is_theirs.then(|| goes_on(&self.typed, address))?
        });
        if let Some((text, address)) = goes_on {
            let page = known.history.pages().find(|(of, _)| *of == address);
            let title = page.map_or("", |(_, page)| &page.title);
            self.edit.proposes(&text);
            self.is_proposed = true;
            let to = To::Address(address);
            self.rows.push(Row::of(to, &text, text.clone(), title));
        }
        self.rows.extend(own);
        for (address, page) in found {
            let to = To::Address(address.to_owned());
            if self.rows.iter().all(|row| row.to != to) {
                let tab = known.tabs.iter().find(|(_, of)| of == address);
                let said = match tab {
                    Some(_) => format!("{} \u{B7} open in another tab", page.title),
                    None => page.title.clone(),
                };
                self.rows.push(Row {
                    is_kept: true,
                    to: tab.map_or(to, |(tab, _)| To::Tab(*tab)),
                    ..Row::of(To::Nothing, address, address.to_owned(), &said)
                });
            }
        }
        self.rows.truncate(MOST);
    }

    /// The person goes so many rows on, whose text the bar has then.
    fn moves(&mut self, by: isize) {
        let count = self.rows.len() as isize;
        let at = match self.at {
            Some(at) => (at as isize + by).rem_euclid(count),
            None if by > 0 => 0,
            None => count - 1,
        };
        self.at = Some(at as usize);
        self.edit = TextEdit::of(&self.rows[at as usize].text);
    }

    /// Escape: what they typed is there again with the first of the list, or the list goes. Whether there was something of either.
    pub fn gives_back(&mut self) -> bool {
        let was_open = !self.rows.is_empty();
        if self.at.is_some_and(|at| at > 0) {
            self.at = Some(0);
            self.edit = TextEdit::of(&self.typed);
        } else {
            self.closes();
        }
        was_open
    }

    /// The history has nothing of the row that they are at any more.
    pub fn forgets(&mut self, history: &mut HistoryStore) {
        let Some(row) = self.row().filter(|row| row.is_kept) else {
            return;
        };
        history.forgets(&row.text);
        let gone = self.at.take().expect("the row is there");
        self.rows.remove(gone);
        self.edit = TextEdit::of(&self.typed);
        self.at = (!self.rows.is_empty()).then_some(0);
    }

    /// Enter.
    pub fn enters(&mut self, engine: Option<&Engine>) -> Does {
        if let Some(at) = self.at {
            return self.picks(at, engine);
        }
        // The list asks for something that they have not chosen yet.
        if !self.rows.is_empty() {
            return Does::Stays;
        }
        let typed = match self.searches {
            true => omnibox::search(&self.edit.text),
            false => omnibox::classify(&self.edit.text),
        };
        match typed {
            Typed::Navigate(url) => Does::Goes {
                address: url.as_str().to_owned(),
                is_typed: true,
            },
            Typed::Search(words) => self.looks_for(&words, engine),
            Typed::Refused(why) => Does::Refused(why),
        }
    }

    /// The row at this place is chosen.
    pub fn picks(&mut self, at: usize, engine: Option<&Engine>) -> Does {
        match self.rows.get(at).map(|row| row.to.clone()) {
            Some(To::Address(address)) => Does::Goes {
                address,
                is_typed: true,
            },
            Some(To::Tab(tab)) => Does::Tab(tab),
            Some(To::Search(words)) => self.looks_for(&words, engine),
            Some(To::Engine(engine, words)) => {
                let address = words.map(|words| engine.looks_for(&words));
                Does::Chooses(engine, address)
            }
            Some(To::Nothing) | None => Does::Stays,
        }
    }

    /// Without an engine the list asks for one, with the words still there.
    fn looks_for(&mut self, words: &str, engine: Option<&Engine>) -> Does {
        match engine {
            Some(engine) => Does::Goes {
                address: engine.looks_for(words),
                is_typed: false,
            },
            None => {
                self.engines(None, Some(words));
                Does::Stays
            }
        }
    }
}

/// An address without what nobody types: its scheme and `www.`.
fn bare(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.strip_prefix("www.").unwrap_or(rest)
}

/// The rest of an address that begins as the person typed, and where that leads: its host alone while they are in that.
fn goes_on(typed: &str, address: &str) -> Option<(String, String)> {
    let lower = typed.to_lowercase();
    let from = [address, address.split_once("://")?.1, bare(address)]
        .into_iter()
        .find(|of| of.to_lowercase().starts_with(&lower))?;
    // The chars that they typed stay as they are.
    let rest = from.get(typed.len()..)?;
    let host = Url::parse(address, None)?.front().host().len();
    let skipped = address.len() - from.len();
    let start = address.len() - address.split_once("://")?.1.len();
    let slash = start + address[start..].find('/').unwrap_or(address.len() - start);
    let is_in_host = host > 0 && skipped + typed.len() <= slash;
    let end = if is_in_host { slash } else { address.len() };
    let rest = &rest[..end.checked_sub(skipped + typed.len())?.min(rest.len())];
    let to = match is_in_host {
        true => format!("{}/", &address[..slash]),
        false => address.to_owned(),
    };
    Some((format!("{typed}{rest}"), to))
}

/// The pages that have all words of a text at the beginning of one of theirs, the best first: those whose host begins so before others, then
/// by how often their address was typed, how often they were visited and when last (HistoryURLProvider's CompareHistoryMatch).
fn found<'a>(typed: &str, history: &'a HistoryStore) -> Vec<(&'a str, &'a Page)> {
    let typed = typed.trim().to_lowercase();
    let words: Vec<&str> = bare(&typed).split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let has = |text: &str| {
        let begins = |at: usize| !text[..at].ends_with(char::is_alphanumeric);
        let is_in = |word: &&str| text.match_indices(*word).any(|(at, _)| begins(at));
        words.iter().map(is_in).collect::<Vec<bool>>()
    };
    let mut all: Vec<_> = history
        .pages()
        .filter_map(|(address, page)| {
            let own = bare(address).to_lowercase();
            let (in_address, in_title) = (has(&own), has(&page.title.to_lowercase()));
            let is_it = in_address.iter().zip(&in_title).all(|(a, b)| *a || *b);
            let rank = (
                own.starts_with(words[0]),
                page.typed(),
                page.visits.len(),
                page.last(),
            );
            is_it.then_some((rank, address, page))
        })
        .collect();
    all.sort_by_key(|(rank, address, _)| (std::cmp::Reverse(*rank), address.len()));
    all.truncate(MOST);
    all.into_iter()
        .map(|(_, address, page)| (address, page))
        .collect()
}

/// What the window shows of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub rows: Vec<Row>,
    pub at: Option<usize>,
}

/// The list laid out, below the address bar and over the page.
pub struct Layout {
    sheet: Sheet,
    frame: Rect,
    rows: Vec<Rect>,
}

const ROW: f32 = 36.0;
const PAD: f32 = 8.0;

impl Layout {
    /// `below`: the area of the address bar.
    pub fn of(shown: &Shown, below: Rect, scale: f64) -> Layout {
        let by = scale as f32;
        let frame = Rect {
            left: below.left,
            top: (below.bottom + 4.0 * by).round(),
            right: below.right,
            bottom: (below.bottom + (4.0 + 2.0 * PAD + shown.rows.len() as f32 * ROW) * by).round(),
        };
        let mut sheet = Sheet::default();
        sheet.fill_round(frame, [12.0 * by; 2], PAPER);
        sheet.frame_round(frame, 12.0 * by, by, FAINT);
        let own = plain(14.0 * by);
        let mut rows = Vec::new();
        for (at, row) in shown.rows.iter().enumerate() {
            let top = frame.top + (PAD + at as f32 * ROW) * by;
            let area = Rect {
                left: frame.left + by,
                top: top.round(),
                right: frame.right - by,
                bottom: (top + ROW * by).round(),
            };
            if Some(at) == shown.at {
                sheet.fill(area, CHOSEN);
            }
            rows.push(area);
            let within = Rect {
                left: area.left + 14.0 * by,
                right: area.right - 14.0 * by,
                ..area
            };
            if within.is_empty() {
                continue;
            }
            let baseline = own.baseline(area.top, area.bottom);
            // What a page wrote is drawn where the browser's own faces have its letters.
            let ink = if row.is_kept { BLUE } else { INK };
            let parts = [(&row.label, ink), (&row.said, MUTED)];
            let mut x = within.left;
            for (text, ink) in parts {
                let room = within.right - x;
                if text.is_empty() || !lettering::draws(text) || room < 40.0 * by {
                    continue;
                }
                let text = own.cut(text, room);
                x = sheet.text(own, [x, baseline], &text, ink) + 16.0 * by;
            }
        }
        Layout { sheet, frame, rows }
    }

    pub fn holds(&self, (x, y): (f64, f64)) -> bool {
        holds(&self.frame, (x, y))
    }

    /// Which of the rows is there.
    pub fn at(&self, at: (f64, f64)) -> Option<usize> {
        self.rows.iter().position(|area| holds(area, at))
    }

    /// Draws it over a window so many pixels wide.
    pub fn paint(&self, target: &mut [u32], width: u32) {
        let height = target.len() as u32 / width.max(1);
        let side = |v: f32, most: u32| (v.round().max(0.0) as u32).min(most) as i32;
        let whole = Area {
            left: side(self.frame.left, width),
            top: side(self.frame.top, height),
            right: side(self.frame.right, width),
            bottom: side(self.frame.bottom, height),
        };
        self.sheet.draw(target, width, whole);
    }
}

fn holds(area: &Rect, (x, y): (f64, f64)) -> bool {
    (f64::from(area.left)..f64::from(area.right)).contains(&x)
        && (f64::from(area.top)..f64::from(area.bottom)).contains(&y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use apiclient_window::Modifiers;

    fn key(name: &str, text: &str) -> Key {
        Key {
            pressed: true,
            key: name.to_owned(),
            code: String::new(),
            location: 0,
            repeat: false,
            modifiers: Modifiers::default(),
            key_code: 0,
            text: text.to_owned(),
            composes: None,
        }
    }

    /// Each test has a file of its own by this name.
    fn history(test: &str) -> HistoryStore {
        let path = std::env::temp_dir().join(format!("suggestions-{}-{test}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut history = HistoryStore::at(&path, 0);
        history.visits("https://en.home.test/", true, 1);
        history.visits("https://en.home.test/bread", false, 2);
        history.is_titled("https://en.home.test/bread", "How to bake Bread");
        history.visits("http://www.end.test/a", true, 3);
        history.visits("https://b.test/?end", false, 4);
        std::fs::remove_file(&path).expect("it was written");
        history
    }

    fn known(history: &HistoryStore) -> Known<'_> {
        Known {
            history,
            engine: None,
            tabs: &[],
        }
    }

    fn with<'a>(engine: Option<&'a Engine>, history: &'a HistoryStore) -> Known<'a> {
        Known {
            engine,
            ..known(history)
        }
    }

    fn typed(text: &str, known: &Known<'_>) -> Omnibox {
        let mut of = Omnibox::of(TextEdit::of_all("https://was.test/"));
        for c in text.chars() {
            of.key(&key(&c.to_string(), &c.to_string()), known);
        }
        of
    }

    fn labels(of: &Omnibox) -> Vec<&str> {
        of.rows.iter().map(|row| &row.label[..]).collect()
    }

    fn goes(address: &str, is_typed: bool) -> Does {
        Does::Goes {
            address: address.to_owned(),
            is_typed,
        }
    }

    #[test]
    fn an_address_goes_on_as_the_person_had_it() {
        let history = history("words");
        let known = known(&history);
        let mut of = typed("en", &known);
        assert_eq!(of.edit.parts(), ["en", "d.test", ""]);
        assert_eq!(of.enters(None), goes("http://www.end.test/", true));
        assert_eq!(
            labels(&of),
            [
                "end.test",
                "Search for en",
                "http://www.end.test/a",
                "https://en.home.test/",
                "https://en.home.test/bread",
                "https://b.test/?end"
            ]
        );
        // The next letter is another one than was proposed.
        of.key(&key(".", "."), &known);
        assert_eq!(of.edit.parts(), ["en.", "home.test", ""]);
        of.key(&key("Backspace", ""), &known);
        assert_eq!(of.edit.parts(), ["en.", "", ""]);
        assert_eq!(labels(&of)[0], "Search for en.");
        of.key(&key("Backspace", ""), &known);
        assert_eq!(of.edit.parts(), ["en", "", ""]);
    }

    #[test]
    fn words_find_a_title_and_the_keys_go_through_the_list() {
        let mut history = history("search");
        let engine = Engine::all().next();
        let engine = engine.as_ref();
        let mut of = typed("bake br", &with(engine, &history));
        let bread = "https://en.home.test/bread";
        assert_eq!(labels(&of), ["Search Google for bake br", bread]);
        of.key(&key("ArrowDown", ""), &with(engine, &history));
        assert_eq!((of.at, &of.edit.text[..]), (Some(1), bread));
        assert_eq!(of.enters(engine), goes(bread, true));
        assert!(of.gives_back(), "to what they typed");
        assert_eq!((of.at, &of.edit.text[..]), (Some(0), "bake br"));
        let there = "https://www.google.com/search?q=bake+br";
        assert_eq!(of.enters(engine), goes(there, false));
        of.key(&key("ArrowUp", ""), &with(engine, &history));
        of.forgets(&mut history);
        assert_eq!(labels(&of).len(), 1);
        assert_eq!(typed("bake br", &with(engine, &history)).rows.len(), 1);
        assert!(of.gives_back(), "the list goes");
        assert!(of.rows.is_empty() && !of.gives_back());
        // One that is open in a tab leads there.
        let of = crate::browser_list::BrowserList::new(());
        let tab = of.active(of.front());
        let tabs = [(tab, "https://b.test/?end".to_owned())];
        let known = Known {
            tabs: &tabs,
            ..with(engine, &history)
        };
        let mut of = typed("end", &known);
        let at = labels(&of)
            .iter()
            .position(|of| of.starts_with("https://b"));
        assert_eq!(of.picks(at.expect("a row"), engine), Does::Tab(tab));
    }

    #[test]
    fn who_has_no_engine_is_asked_for_one() {
        let history = history("third");
        let known = known(&history);
        let mut of = typed("two words", &known);
        assert_eq!(of.enters(None), Does::Stays);
        let all = ["Google", "Bing", "DuckDuckGo"];
        let rows = all.map(|name| format!("Search {name} for two words"));
        assert_eq!(labels(&of)[..3], rows);
        assert_eq!((&of.edit.text[..], of.at), ("two words", None));
        // A second Enter chooses none for them, and the last row only says something.
        assert_eq!(of.enters(None), Does::Stays);
        assert_eq!(of.picks(3, None), Does::Stays);
        let there = "https://duckduckgo.com/?q=two+words".to_owned();
        let engine = Engine::all().nth(2).expect("the third");
        assert_eq!(of.picks(2, None), Does::Chooses(engine, Some(there)));
        assert!(of.gives_back());
        assert!(of.rows.is_empty() && of.edit.text == "two words");
    }

    #[test]
    fn a_search_is_of_any_text_and_another_engine_is_chosen_there() {
        let history = history("fourth");
        let engine = Engine::all().nth(1);
        let known = Known {
            engine: engine.as_ref(),
            ..known(&history)
        };
        let mut of = Omnibox::of_search(&known);
        assert_eq!(labels(&of)[1], "Search with Bing");
        assert_eq!(of.rows[1].said, "your search engine");
        assert_eq!(of.enters(engine.as_ref()), Does::Stays);
        let google = Engine::all().next().expect("the first");
        assert_eq!(of.picks(0, engine.as_ref()), Does::Chooses(google, None));
        let mut types = |text: &str| {
            for c in text.chars() {
                of.key(&key(&c.to_string(), &c.to_string()), &known);
            }
            let all = labels(&of).join(", ");
            (all, of.enters(engine.as_ref()))
        };
        let there = goes("https://www.bing.com/search?q=en.home.test", false);
        let wanted = ("Search Bing for en.home.test".to_owned(), there);
        assert_eq!(types("en.home.test"), wanted);
        let mut of = Omnibox::of_search(&known);
        let own = "https://find.test/%s";
        for c in own.chars() {
            of.key(&key(&c.to_string(), &c.to_string()), &known);
        }
        assert_eq!(labels(&of), ["Search with find.test from now on"]);
        let own = Engine::at(own).expect("an engine");
        assert_eq!(of.enters(None), Does::Chooses(own, None));
    }
}
