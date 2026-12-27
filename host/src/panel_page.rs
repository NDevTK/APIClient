//! The solver panel as a document of the browser's own: HTML without scripts that this writes, in a renderer process that has nothing else
//! (docs/spec/host.md). A text that a site or an attacker wrote stands in it as text alone. What the person can act on is a link to a
//! fragment, whose words are this module's: the number of the state that was shown, and what is asked of it. The page's process can say no
//! more than such words, which the panel judges by what that state offered, and it grants, sends and stores nothing.

use std::collections::VecDeque;
use std::fmt::Write;
use std::sync::Arc;

use apiclient_messages::Str;
use apiclient_messages::visit::{Content, Input, Opens, Size, Window};
use apiclient_sandbox::pump::Pump;
use apiclient_zone::egress_policy::{DocRecord, Reach};
use apiclient_zone::request_referrer::ReferrerPolicy;
use url::Url;

use crate::fetch::{DocumentRecord, origin_of_url, site_of_origin};
use crate::page_view;
use crate::panel_state::{
    Detail, Field, Mark, PanelIntent, PanelState, RowTone, RowView, Solver, Sort, TABS, Tab,
};
use crate::record_detail::{COPY_FORMS, DetailLine, Tone};
use crate::record_row::marked;
use crate::solving::{self, PageId, Solving};

/// Its address. RFC 6761 §6.4: no resolver has a name under `invalid.`.
const ADDRESS: &str = "https://panel.invalid/";

/// What is there before the first state: its style, and an empty body.
const DOCUMENT: &str = include_str!("panel_page/panel.html");

/// How many states are kept that an act may still be on: one that was shown while the next was drawn.
const KEPT: usize = 8;

/// How often its process may end before it is not started again by itself.
const ENDS: u32 = 3;

#[derive(Default)]
pub struct PanelPage {
    page: Option<PageId>,
    /// The states that it was given last, each with its number.
    given: VecDeque<(u64, Arc<PanelState>)>,
    last: u64,
    /// One that waits until the page has drawn the one before.
    late: Option<Arc<PanelState>>,
    /// The page's area that it was told of.
    size: [u32; 2],
    ends: u32,
}

impl PanelPage {
    pub fn page(&self) -> Option<PageId> {
        self.page
    }

    /// Whether its process ended so often that it stays away.
    pub fn is_gone(&self) -> bool {
        self.ends >= ENDS
    }

    /// Its process ended.
    pub fn ended(&mut self) {
        self.ends += 1;
        self.page = None;
        self.given.clear();
    }

    /// The person opened the panel anew.
    pub fn is_asked(&mut self) {
        self.ends = 0;
    }

    /// Has the panel show a state, in an area of so many pixels.
    pub fn show(
        &mut self,
        (pump, solving): (&Pump, &mut Solving),
        state: PanelState,
        window: Window,
    ) {
        let size = [window.page.width, window.page.height];
        if size.contains(&0) || self.is_gone() {
            return;
        }
        if self.page.is_none() {
            self.size = size;
            let page = solving.open_own(pump, own(window.clone()), page_view::first(size));
            self.page = Some(page.unwrap_or_else(|why| crate::refused(&why)));
        }
        let page = self.page.expect("it was opened");
        if self.size != size {
            self.size = size;
            solving.person(page, Input::Window { window });
        }
        let is_new = |of: &Arc<PanelState>| **of != state;
        let last = self.late.as_ref().or(self.given.back().map(|(_, of)| of));
        if last.is_none_or(is_new) {
            self.late = Some(Arc::new(state));
        }
        self.goes_on(solving);
    }

    /// Gives it the state that waits, once it is through with the one before.
    pub fn goes_on(&mut self, solving: &mut Solving) {
        let Some(page) = self.page.filter(|page| solving.has_taken(*page)) else {
            return;
        };
        let Some(state) = self.late.take() else {
            return;
        };
        self.last += 1;
        let was = self.given.back().map(|(_, was)| &**was);
        let content = Content {
            markup: text(&markup(&state, self.last)),
            seen: text(seen(was, &state)),
        };
        solving.fill(page, &content);
        self.given.push_back((self.last, state));
        if self.given.len() > KEPT {
            self.given.pop_front();
        }
    }

    /// What an address asks that the page went to, with the state that offered it. None for one that is no link of a state that is kept.
    pub fn asked(&self, address: &str) -> Option<(PanelIntent, Arc<PanelState>)> {
        let words = address.strip_prefix(ADDRESS)?.strip_prefix('#')?;
        let (number, word) = words.split_once('-')?;
        let number: u64 = number.parse().ok()?;
        let (_, state) = self.given.iter().find(|(own, _)| *own == number)?;
        Some((intent(word)?, state.clone()))
    }
}

/// No panel is as long as a message may be: what does not fit is cut, and says so.
fn text(of: &str) -> Str<{ apiclient_messages::visit::LONGEST }> {
    Str::new(of)
        .unwrap_or_else(|| Str::new("The panel has more to show than fits.").expect("it is short"))
}

/// The page as the renderer finds it.
fn own(window: Window) -> solving::Page {
    let url = Url::parse(ADDRESS, None).expect("it is an address");
    let origin = origin_of_url(&url);
    let opens = Opens {
        window,
        time: solving::now(),
        ..Opens::at(ADDRESS).expect("it is short")
    };
    solving::Page {
        top_level_site: site_of_origin(&origin),
        document: DocumentRecord {
            name: "panel".to_owned(),
            url: ADDRESS.to_owned(),
            origin,
            referrer_policy: ReferrerPolicy::NoReferrer,
            record: DocRecord {
                reach: Reach::Observed,
                driven: false,
                pinned: false,
            },
        },
        opens,
        body: DOCUMENT.as_bytes().to_vec(),
    }
}

/// The window of the panel, whose area has this size.
pub fn window([width, height]: [u32; 2]) -> Window {
    let size = Size { width, height };
    Window {
        page: size.clone(),
        whole: size.clone(),
        screen: size,
    }
}

/// The element that is to be seen of a new state: the top of another list or detail, or the row that is another one than before.
fn seen(was: Option<&PanelState>, now: &PanelState) -> &'static str {
    let title = |of: &PanelState| of.detail.as_ref().map(|of| (of.title.clone(), of.form));
    let is_same = |was: &PanelState| was.tab == now.tab && title(was) == title(now);
    match was {
        Some(was) if is_same(was) && was.selected == now.selected => "",
        _ if now.detail.is_none() && now.selected.is_some() => "on",
        Some(was) if is_same(was) => "",
        _ => "top",
    }
}

/// The words of a tab in a fragment.
const TAB_WORDS: [(Tab, &str); 4] = [
    (Tab::Findings, "findings"),
    (Tab::Api, "api"),
    (Tab::NotSent, "held"),
    (Tab::Gaps, "gaps"),
];

/// What a fragment says behind the state's number.
fn word(of: PanelIntent) -> String {
    match of {
        PanelIntent::Tab(tab) => {
            let of = TAB_WORDS.iter().find(|(own, _)| *own == tab);
            of.expect("each tab has a word").1.to_owned()
        }
        PanelIntent::Filter => "filter".to_owned(),
        PanelIntent::FilterClear => "clear".to_owned(),
        PanelIntent::Sort => "sort".to_owned(),
        PanelIntent::Attacker => "attacker".to_owned(),
        PanelIntent::Row(k) => format!("row{k}"),
        PanelIntent::List => "list".to_owned(),
        PanelIntent::Grant => "grant".to_owned(),
        PanelIntent::Open => "open".to_owned(),
        PanelIntent::Copy(form) => {
            let at = COPY_FORMS.iter().position(|(own, _)| *own == form);
            format!("copy{}", at.expect("each form has a button"))
        }
        PanelIntent::Send => "send".to_owned(),
        PanelIntent::Line(k) => format!("line{k}"),
    }
}

fn intent(word: &str) -> Option<PanelIntent> {
    let at = word.find(|c: char| c.is_ascii_digit());
    let (name, number) = word.split_at(at.unwrap_or(word.len()));
    let number: Option<usize> = number.parse().ok();
    let plain = [
        PanelIntent::Filter,
        PanelIntent::FilterClear,
        PanelIntent::Sort,
        PanelIntent::Attacker,
        PanelIntent::List,
        PanelIntent::Grant,
        PanelIntent::Open,
        PanelIntent::Send,
    ];
    let tabs = TAB_WORDS.map(|(tab, _)| PanelIntent::Tab(tab));
    match (name, number) {
        ("row", Some(k)) => Some(PanelIntent::Row(k)),
        ("line", Some(k)) => Some(PanelIntent::Line(k)),
        ("copy", Some(k)) => COPY_FORMS.get(k).map(|(form, _)| PanelIntent::Copy(*form)),
        _ => plain
            .into_iter()
            .chain(tabs)
            .find(|of| self::word(*of) == word),
    }
}

/// A text as markup that is that text and nothing else, in an element or in an attribute's quotes.
struct Plain<'a>(&'a str);

impl std::fmt::Display for Plain<'_> {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for c in self.0.chars() {
            match c {
                '&' => to.write_str("&amp;")?,
                '<' => to.write_str("&lt;")?,
                '>' => to.write_str("&gt;")?,
                '"' => to.write_str("&quot;")?,
                '\'' => to.write_str("&#39;")?,
                c => to.write_char(c)?,
            }
        }
        Ok(())
    }
}

/// The markup that is being written, for the state of this number.
struct Page {
    out: String,
    number: u64,
}

macro_rules! put {
    ($page:expr, $($of:tt)*) => {
        write!($page.out, $($of)*).expect("a text takes what is written")
    };
}

impl Page {
    /// Where a link goes that asks this.
    fn link(&self, of: PanelIntent) -> String {
        format!("#{}-{}", self.number, word(of))
    }

    fn button(&mut self, text: &str, class: &str, of: PanelIntent) {
        let link = self.link(of);
        put!(
            self,
            "<a class='button {class}' href='{link}'>{}</a>",
            Plain(text)
        );
    }
}

fn markup(state: &PanelState, number: u64) -> String {
    let mut page = Page {
        out: String::new(),
        number,
    };
    put!(page, "<div id=top></div><div class=top>");
    tabs(&mut page, state);
    match &state.detail {
        None => tools(&mut page, state),
        Some(detail) => title(&mut page, state, detail),
    }
    put!(page, "</div>");
    match &state.detail {
        None => list(&mut page, state),
        Some(detail) => details(&mut page, detail),
    }
    page.out
}

fn tabs(page: &mut Page, state: &PanelState) {
    put!(page, "<div class=tabs>");
    for ((tab, name), (held, passed)) in TABS.iter().zip(state.counts) {
        let count = match state.filter.is_empty() {
            true => held.to_string(),
            false => format!("{passed} of {held}"),
        };
        let on = if *tab == state.tab { " on" } else { "" };
        // What was proven, and unbuilt code that everything beside it rests on, stand out on every tab.
        let is_alarm = matches!(tab, Tab::Findings | Tab::Gaps) && held > 0;
        let alarm = if is_alarm { " alarm" } else { "" };
        let link = page.link(PanelIntent::Tab(*tab));
        put!(
            page,
            "<a class='tab{on}{alarm}' href='{link}'>{name}<span class=count>{count}</span></a>"
        );
    }
    let (class, says) = match state.solver {
        Solver::Running => ("works", "the solver works"),
        Solver::Done => ("done", "the solver is done"),
        Solver::Stopped => ("stopped", "the solver stopped"),
        Solver::Paused => ("stopped", "the solver is paused"),
        Solver::Full => ("stopped", "solver out of memory"),
    };
    put!(
        page,
        "<div class='stands {class}'><span class=dot></span>{says}</div></div>"
    );
}

/// What a list is looked through by.
fn tools(page: &mut Page, state: &PanelState) {
    let link = page.link(PanelIntent::Filter);
    let (class, holds) = match &state.typing {
        Some((before, after)) => {
            let caret = "<span class=caret></span>";
            (" on", format!("{}{caret}{}", Plain(before), Plain(after)))
        }
        None if state.filter.is_empty() => {
            ("", "Filter by address, field, value or source".to_owned())
        }
        None => (" typed", Plain(&state.filter).to_string()),
    };
    put!(
        page,
        "<div class=tools><a class='field{class}' href='{link}'>{holds}</a>"
    );
    if !state.filter.is_empty() {
        page.button("Clear", "", PanelIntent::FilterClear);
    }
    if let Some(only) = state.attacker {
        let class = if only { "on" } else { "" };
        page.button("Attacker\u{2019}s only", class, PanelIntent::Attacker);
    }
    if let Some(sort) = state.sort {
        let word = match sort {
            Sort::Address => "By address",
            Sort::Learned => "As found",
        };
        page.button(word, "", PanelIntent::Sort);
    }
    put!(page, "</div>");
}

fn list(page: &mut Page, state: &PanelState) {
    if state.rows.is_empty() {
        put!(page, "<div class=none>{}</div>", Plain(&empty(state)));
    }
    for (k, row) in state.rows.iter().enumerate() {
        let is_on = state.selected == Some(k);
        self::row(page, k, row, is_on);
    }
}

fn row(page: &mut Page, k: usize, row: &RowView, is_on: bool) {
    let link = page.link(PanelIntent::Row(k));
    let (id, on) = if is_on { (" id=on", " on") } else { ("", "") };
    let (lead, main, sub) = (Plain(&row.lead), Plain(&row.main), Plain(&row.sub));
    if let RowTone::Heading { folded } = row.tone {
        let sign = if folded { "shut" } else { "open" };
        put!(
            page,
            "<a class=head{id} href='{link}'><span class='sign {sign}'></span><b>{main}</b><span class=count>{lead}</span><span class=what>{sub}</span></a>"
        );
        return;
    }
    let below = |page: &mut Page| {
        if !row.sub.is_empty() {
            put!(page, "<div class=sub>{sub}</div>");
        }
    };
    if row.lead.is_empty() {
        let class = if row.tone == RowTone::Proven {
            "finding"
        } else {
            "plain"
        };
        put!(
            page,
            "<a class='{class}{on}'{id} href='{link}'><div class=main>{main}</div>"
        );
        below(page);
        put!(page, "</a>");
        return;
    }
    let is_relevant = row.attacks.iter().any(|of| of.is_relevant);
    let attacked = if is_relevant { " attacked" } else { "" };
    // The method is a word of the page's own where it is none that everybody has.
    let method = match row.lead.bytes().all(|b| b.is_ascii_uppercase()) {
        true => &row.lead[..],
        false => "",
    };
    put!(
        page,
        "<a class='row{on}{attacked}'{id} href='{link}'><div class='method {method}'>{lead}</div><div class=main>{main}</div>"
    );
    match &row.mark {
        None => put!(page, "<div></div>"),
        Some(mark) => {
            let class = match mark {
                Mark::Sent(_) => "sent",
                Mark::Unsent => "unsent",
                Mark::Checked => "checked",
                Mark::Held => "held",
            };
            put!(
                page,
                "<div class='mark {class}'>{}</div>",
                Plain(&marked(mark))
            );
        }
    }
    for attack in &row.attacks {
        let class = if attack.is_relevant { "attack" } else { "sub" };
        put!(page, "<div class={class}>{}</div>", Plain(&attack.said));
    }
    parts(page, &row.fields);
    below(page);
    put!(page, "</a>");
}

/// The parts of a request that have a name, a line for each place that a request has them in.
fn parts(page: &mut Page, fields: &[Field]) {
    /// How many a line shows: a row is read at a glance, and its detail has all.
    const SHOWN: usize = 12;
    for of in fields.chunk_by(|a, b| a.part == b.part) {
        put!(page, "<div class=part><i>{}</i>", of[0].part);
        for field in &of[..of.len().min(SHOWN)] {
            if field.name.is_empty() {
                put!(
                    page,
                    "<span class='of own'><i>an attacker\u{2019}s, which part is not known</i></span>"
                );
                continue;
            }
            let class = if field.is_attackers { " own" } else { "" };
            put!(
                page,
                "<span class='of{class}'><b>{}</b>",
                Plain(&field.name)
            );
            match &field.example {
                Some(example) if example.is_empty() => put!(page, " <i>empty</i></span>"),
                Some(example) => put!(page, " {}</span>", Plain(&short(example))),
                None => put!(page, " <i>no value known</i></span>"),
            }
        }
        if of.len() > SHOWN {
            put!(page, "<i>and {} more</i>", of.len() - SHOWN);
        }
        put!(page, "</div>");
    }
}

/// The start of a value that is long.
fn short(value: &str) -> String {
    const LONGEST: usize = 48;
    match value.char_indices().nth(LONGEST) {
        Some((at, _)) => format!("{}\u{2026}", &value[..at]),
        None => value.to_owned(),
    }
}

/// The head of a detail: the way back, and what it is of.
fn title(page: &mut Page, state: &PanelState, detail: &Detail) {
    let of = TABS.iter().find(|(tab, _)| *tab == state.tab);
    let back = match detail.form {
        true => "Request",
        false => of.expect("TABS lists every tab").1,
    };
    put!(page, "<div class=tools>");
    page.button(&format!("\u{2039} {back}"), "", PanelIntent::List);
    let gone = if detail.gone {
        " (no longer in the store)"
    } else {
        ""
    };
    put!(
        page,
        "<div class=title>{}{gone}</div></div>",
        Plain(&detail.title)
    );
}

fn details(page: &mut Page, detail: &Detail) {
    put!(page, "<div class=acts>");
    if let Some(word) = detail.send {
        page.button(word, "first", PanelIntent::Send);
    }
    if detail.open {
        page.button("Open it", "first", PanelIntent::Open);
    }
    if detail.grant.is_some() && !detail.gone {
        page.button("Allow\u{2026}", "first", PanelIntent::Grant);
    }
    for (form, word) in COPY_FORMS {
        if detail.copies.contains(&form) {
            page.button(&format!("Copy {word}"), "", PanelIntent::Copy(form));
        }
    }
    put!(
        page,
        "<span class=said>{}</span></div>",
        Plain(&detail.said)
    );
    for (k, line) in detail.lines.iter().enumerate() {
        self::line(page, k, line);
    }
}

fn line(page: &mut Page, k: usize, of: &DetailLine) {
    let link = page.link(PanelIntent::Line(k));
    let (label, value) = (Plain(&of.label), Plain(&of.value));
    if of.heading {
        let what = match of.value.is_empty() {
            true => String::new(),
            false => format!("<span class=what>{value}</span>"),
        };
        match of.act {
            None => put!(page, "<h2>{label}{what}</h2>"),
            Some(_) => {
                let sign = if of.value.is_empty() { "open" } else { "shut" };
                put!(
                    page,
                    "<a href='{link}'><h2><span class='sign {sign}'></span>{label}{what}</h2></a>"
                );
            }
        }
        return;
    }
    let class = match of.tone {
        Tone::Plain => "",
        Tone::Attacker => " attackers",
        Tone::Unknown if of.act.is_some() => " input unknown",
        Tone::Unknown => " unknown",
        Tone::Input => " input",
        Tone::Editing => " editing",
        Tone::Link => " link",
    };
    let inner = format!("<div class=label>{label}</div><div class='value main'>{value}</div>");
    match of.act {
        None => put!(page, "<div class='line{class}'>{inner}</div>"),
        Some(_) => put!(page, "<a class='line{class}' href='{link}'>{inner}</a>"),
    }
}

/// What a list without a row says: whether the solver is still looking, never that the page is safe.
fn empty(panel: &PanelState) -> String {
    if !panel.filter.is_empty() {
        return format!("Nothing here holds \"{}\".", panel.filter);
    }
    let said = match (panel.tab, panel.solver) {
        (Tab::Findings, Solver::Running) => "Nothing proven yet. The solver is still looking.",
        (Tab::Api, Solver::Running) => "No request found yet. The solver is still looking.",
        (Tab::Findings | Tab::Api, Solver::Stopped) => {
            "The solver's engine ended before it was done, so this says nothing about the page. Reload to try again."
        }
        (Tab::Findings | Tab::Api, Solver::Paused) => {
            "The solver gave its memory back before it was done, so this says nothing about the page. Reload to go on."
        }
        (Tab::Findings, Solver::Full) => {
            "The solver ran out of memory before it had run everything it could reach, and had proved nothing. That does not make the page safe."
        }
        (Tab::Api, Solver::Full) => {
            "The solver ran out of memory before it had run everything it could reach, and had found no request."
        }
        (Tab::Findings, Solver::Done) => {
            "The solver has run everything it could reach and proved nothing. That does not make the page safe."
        }
        (Tab::Api, Solver::Done) => {
            "The solver has run everything it could reach and found no request."
        }
        (Tab::NotSent, _) => {
            "No request has been held back. One the solver would send where you have not allowed it is listed here."
        }
        (Tab::Gaps, _) => {
            "No run has met a part of the browser that is not built. One that does is listed here, since what came after rests on it."
        }
    };
    said.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panel_state::{Attack, Heading, RowRef, Section, Site};

    fn request(main: &str) -> RowView {
        RowView {
            fields: Vec::new(),
            attacks: Vec::new(),
            key: RowRef::Section(Heading {
                section: Section::Requests,
                site: Site::Own,
            }),
            lead: "GET".to_owned(),
            main: main.to_owned(),
            mark: Some(Mark::Sent(vec!["200".to_owned()])),
            sub: String::new(),
            tone: RowTone::Plain,
        }
    }

    /// A text that a site wrote opens no element, ends no attribute and names no link, wherever it stands.
    #[test]
    fn what_a_site_wrote_is_no_markup() {
        let bad = "</a><a href='#1-send' onclick=x>\"&lt;";
        let mut state = PanelState::of(Tab::Api, vec![request(bad)]);
        (state.rows[0].lead, state.rows[0].sub) = (bad.to_owned(), bad.to_owned());
        state.rows[0].attacks = vec![Attack {
            said: bad.to_owned(),
            is_relevant: true,
        }];
        state.rows[0].fields = vec![Field {
            part: "query",
            name: bad.to_owned(),
            example: Some(bad.to_owned()),
            is_attackers: true,
        }];
        (state.filter, state.typing) = (bad.to_owned(), Some((bad.to_owned(), bad.to_owned())));
        let list = markup(&state, 3);
        state.detail = Some(Detail {
            title: bad.to_owned(),
            lines: vec![DetailLine {
                heading: false,
                label: bad.to_owned(),
                value: bad.to_owned(),
                tone: Tone::Plain,
                act: None,
            }],
            gone: false,
            grant: None,
            copies: Vec::new(),
            send: None,
            form: false,
            open: false,
            said: bad.to_owned(),
        });
        for of in [list, markup(&state, 3)] {
            assert!(!of.contains("onclick=x>"), "{of}");
            assert!(!of.contains("#1-send'"), "{of}");
            assert!(
                of.contains("&lt;/a&gt;&lt;a href=&#39;#1-send&#39; onclick=x&gt;&quot;&amp;lt;")
            );
        }
    }

    /// Each link comes back as what it asks, of a state that is kept, and nothing else does.
    #[test]
    fn a_link_asks_what_it_says() {
        let mut page = PanelPage::default();
        let state = Arc::new(PanelState::of(Tab::Api, vec![request("/a")]));
        page.given.push_back((7, state.clone()));
        let intents = [
            PanelIntent::Tab(Tab::NotSent),
            PanelIntent::Filter,
            PanelIntent::FilterClear,
            PanelIntent::Row(12),
            PanelIntent::Line(0),
            PanelIntent::Copy(COPY_FORMS[4].0),
            PanelIntent::Grant,
        ];
        for of in intents {
            let address = format!("{ADDRESS}#7-{}", word(of));
            assert_eq!(page.asked(&address), Some((of, state.clone())));
        }
        for none in [
            "#8-send", "#7-", "#7-row", "#7-copy9", "#send", "", "?7-send",
        ] {
            assert_eq!(page.asked(&format!("{ADDRESS}{none}")), None, "{none}");
        }
        assert_eq!(page.asked("https://a.test/#7-send"), None);
    }

    #[test]
    fn an_empty_list_never_says_that_a_page_is_safe() {
        let mut panel = PanelState::of(Tab::Findings, Vec::new());
        panel.solver = Solver::Done;
        assert!(empty(&panel).contains("does not make the page safe"));
        panel.filter = "a".to_owned();
        assert_eq!(empty(&panel), "Nothing here holds \"a\".");
    }
}
