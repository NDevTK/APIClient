//! The solver panel as a document of the browser's own (own_page.rs). A text that a site or an attacker wrote stands in it as text alone. What the person can act on is a link to a
//! fragment, whose words are this module's: the number of the state that was shown, and what is asked of it. The page's process can say no
//! more than such words, which the panel judges by what that state offered, and it grants, sends and stores nothing.

use std::collections::{HashMap, VecDeque};
use std::fmt::Write;
use std::sync::Arc;

use apiclient_sandbox::pump::Pump;

use crate::field_values::Known;
use crate::own_page::{OwnPage, Part, Plain, Written};
use crate::panel_state::{
    Detail, Field, Mark, PanelIntent, PanelState, RowRef, RowTone, RowView, Solver, Sort, Switch,
    TABS, Tab,
};
use crate::record_detail::{COPY_FORMS, Choices, DetailLine, Tone};
use crate::record_row::marked;
use crate::request_text::MADE_TEXT;
use crate::solving::Solving;

const ADDRESS: &str = "https://panel.invalid/";

const DOCUMENT: &str = include_str!("panel_page/panel.html");

/// How many states are kept that an act may still be on: one that was shown while the next was drawn.
const KEPT: usize = 8;

pub struct PanelPage {
    pub own: OwnPage,
    /// The states that it was given last, each with a number, which those have the same of whose links ask the same but for the rows'.
    given: VecDeque<(u64, Arc<PanelState>)>,
    last: u64,
    /// By this number the link of a row says which one it is, whatever stands before it.
    rows: HashMap<RowRef, u64>,
}

impl Default for PanelPage {
    fn default() -> PanelPage {
        PanelPage {
            own: OwnPage::of(Written {
                name: "panel",
                address: ADDRESS,
                document: DOCUMENT,
            }),
            given: VecDeque::new(),
            last: 0,
            rows: HashMap::new(),
        }
    }
}

impl PanelPage {
    /// Its process ended.
    pub fn ended(&mut self) {
        self.own.ended();
        self.forgets();
    }

    /// Nothing of the states before the next one stays here, and their links ask nothing.
    pub fn forgets(&mut self) {
        self.given.clear();
        self.rows.clear();
    }

    /// Has it stand in an area of so many pixels of the screen, and so many of these to one of its own. Whether it takes a state, which it does
    /// not before it has drawn the one before.
    pub fn is_ready(&mut self, own: (&Pump, &mut Solving), size: ([u32; 2], f64)) -> bool {
        let (pump, solving) = own;
        self.own.stands((pump, solving), size) && self.own.is_ready(solving)
    }

    /// Has it show a state, once it is ready.
    pub fn show(&mut self, solving: &mut Solving, state: PanelState) {
        let was = self.given.back().map(|(_, was)| &**was);
        if was == Some(&state) {
            return;
        }
        if was.is_none_or(|was| !asks_as(was, &state)) {
            self.last += 1;
        }
        let seen = seen(was, &state);
        let parts = parts(&state, self.last, &mut self.rows);
        self.own.fill(solving, parts, seen);
        self.given.push_back((self.last, Arc::new(state)));
        if self.given.len() > KEPT {
            self.given.pop_front();
        }
    }

    /// What the words of a link ask, with the state that offered it. None for those of no state that is kept.
    pub fn asked(&self, words: &str) -> Option<(PanelIntent, Arc<PanelState>)> {
        let mut given = self.given.iter().rev();
        if let Some(number) = words.strip_prefix(ROW) {
            let number: u64 = number.parse().ok()?;
            let (row, _) = self.rows.iter().find(|(_, own)| **own == number)?;
            let at = |state: &PanelState| state.rows.iter().position(|of| of.key == *row);
            let found = given.find_map(|(_, state)| Some((at(state)?, state)));
            return found.map(|(at, state)| (PanelIntent::Row(at), state.clone()));
        }
        let (number, word) = words.split_once('-')?;
        let number: u64 = number.parse().ok()?;
        let (_, state) = given.find(|(own, _)| *own == number)?;
        Some((intent(word)?, state.clone()))
    }
}

/// Before the number of a row in its link.
const ROW: &str = "row";

/// Whether a link that one of them offers asks the same of the other, but for the rows of a list.
fn asks_as(one: &PanelState, other: &PanelState) -> bool {
    let of = |state: &PanelState| {
        let Some(of) = &state.detail else {
            return (state.sort.is_some(), state.attacker.is_some(), None);
        };
        let choices = |line: &DetailLine| {
            let all = line.choices.iter().flat_map(|of| &of.all);
            all.map(|of| of.act).collect::<Vec<_>>()
        };
        let lines = of.lines.iter();
        let acts: Vec<_> = lines.map(|line| (line.act, choices(line))).collect();
        let offers = (of.send, of.compose, of.form, of.open);
        let of = (
            (of.of.clone(), of.title.clone()),
            offers,
            of.copies.clone(),
            of.lists.clone(),
        );
        (false, false, Some((of, acts)))
    };
    let unsolved = |of: &PanelState| Some(of.solver).filter(|of| of.is_off());
    one.tab == other.tab && unsolved(one) == unsolved(other) && of(one) == of(other)
}

/// The element that is to be seen of a new state: the top of another list or detail, or the row that is another one than before.
fn seen(was: Option<&PanelState>, now: &PanelState) -> &'static str {
    let title = |of: &PanelState| of.detail.as_ref().map(|of| (of.title.clone(), of.form));
    let is_same = |was: &PanelState| was.tab == now.tab && title(was) == title(now);
    // What became of a send stands above the form.
    let first = |of: &PanelState| {
        let form = of.detail.as_ref().filter(|of| of.form);
        form.and_then(|of| of.lines.first())
            .map(|of| of.label.clone())
    };
    match was {
        Some(was) if is_same(was) && first(was) != first(now) => "up",
        Some(was) if is_same(was) && was.selected == now.selected => "",
        _ if now.detail.is_none() && now.selected.is_some() => "on",
        Some(was) if is_same(was) => "",
        _ => "up",
    }
}

/// The words of a tab in a fragment.
const TAB_WORDS: [(Tab, &str); TABS.len()] = [
    (Tab::Findings, "findings"),
    (Tab::Api, "api"),
    (Tab::Gaps, "gaps"),
];

/// The same of the ways to turn the solver.
const SWITCH_WORDS: [(Switch, &str); 4] = [
    (Switch::Everywhere(true), "solve"),
    (Switch::Everywhere(false), "rest"),
    (Switch::Here, "here"),
    (Switch::Reload, "reload"),
];

/// What a fragment says behind the state's number.
fn word(of: PanelIntent) -> String {
    match of {
        PanelIntent::Tab(tab) => {
            let of = TAB_WORDS.iter().find(|(own, _)| *own == tab);
            of.expect("each tab has a word").1.to_owned()
        }
        PanelIntent::Switch(what) => {
            let of = SWITCH_WORDS.iter().find(|(own, _)| *own == what);
            of.expect("each has a word").1.to_owned()
        }
        PanelIntent::Filter => "filter".to_owned(),
        PanelIntent::FilterClear => "clear".to_owned(),
        PanelIntent::Sort => "sort".to_owned(),
        PanelIntent::Attacker => "attacker".to_owned(),
        PanelIntent::Row(_) => unreachable!("a row's link has the row's own number"),
        PanelIntent::List => "list".to_owned(),
        PanelIntent::Open => "open".to_owned(),
        PanelIntent::Copy(form) => {
            let at = COPY_FORMS.iter().position(|(own, _)| *own == form);
            format!("copy{}", at.expect("each form has a button"))
        }
        PanelIntent::Send => "send".to_owned(),
        PanelIntent::Compose => "compose".to_owned(),
        PanelIntent::Line(k) => format!("line{k}"),
        PanelIntent::Choice(k, of) => format!("choice{k}.{of}"),
    }
}

fn intent(word: &str) -> Option<PanelIntent> {
    if let Some(places) = word.strip_prefix("choice") {
        let (line, of) = places.split_once('.')?;
        return Some(PanelIntent::Choice(line.parse().ok()?, of.parse().ok()?));
    }
    let at = word.find(|c: char| c.is_ascii_digit());
    let (name, number) = word.split_at(at.unwrap_or(word.len()));
    let number: Option<usize> = number.parse().ok();
    let plain = [
        PanelIntent::Filter,
        PanelIntent::FilterClear,
        PanelIntent::Sort,
        PanelIntent::Attacker,
        PanelIntent::List,
        PanelIntent::Open,
        PanelIntent::Send,
        PanelIntent::Compose,
    ];
    let tabs = TAB_WORDS.map(|(tab, _)| PanelIntent::Tab(tab));
    let switches = SWITCH_WORDS.map(|(what, _)| PanelIntent::Switch(what));
    match (name, number) {
        ("line", Some(k)) => Some(PanelIntent::Line(k)),
        ("copy", Some(k)) => COPY_FORMS.get(k).map(|(form, _)| PanelIntent::Copy(*form)),
        _ => plain
            .into_iter()
            .chain(tabs)
            .chain(switches)
            .find(|of| self::word(*of) == word),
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
    /// What was written since this was asked last, which is one element.
    fn takes(&mut self) -> String {
        std::mem::take(&mut self.out)
    }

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

/// What the elements of the document hold for a state: while a detail is there the list behind it stays as it was.
fn parts(state: &PanelState, number: u64, rows: &mut HashMap<RowRef, u64>) -> Vec<Part> {
    let mut page = Page {
        out: String::new(),
        number,
    };
    let mut head = Vec::new();
    put!(page, "<div class=top>");
    tabs(&mut page, state);
    match &state.detail {
        None => tools(&mut page, state),
        Some(detail) => title(&mut page, state, detail),
    }
    put!(page, "</div>");
    head.push(page.takes());
    if let Some(why) = ended(state.solver) {
        let numbers = up_to_there(state);
        put!(page, "<div class=ended><b>{why}</b> {numbers}</div>");
        head.push(page.takes());
    }
    if state.solver.is_off() {
        unsolved(&mut page, state.solver);
        head.push(page.takes());
    }
    if let Some(of) = state.spent {
        let megabytes = of.bytes >> 20;
        put!(
            page,
            "<div class=ended>The solver fetched {} requests of this page, {megabytes} MB, and fetches no more. \
             What is not sent yet you can send yourself.</div>",
            of.requests
        );
        head.push(page.takes());
    }
    let Some(detail) = &state.detail else {
        let list = list(&mut page, state, rows);
        return vec![("head", head), ("detail", Vec::new()), ("list", list)];
    };
    vec![("head", head), ("detail", details(&mut page, detail))]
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
    let says = match state.solver {
        Solver::None => None,
        Solver::Off => Some(("off", "the solver is off")),
        Solver::OffHere => Some(("off", "off for this site")),
        Solver::Unsolved => Some(("off", "not solved")),
        Solver::Running => Some(("works", "the solver works")),
        Solver::Done => Some(("done", "the solver is done")),
        Solver::Stopped => Some(("stopped", "the solver stopped")),
        Solver::Paused => Some(("stopped", "the solver is paused")),
        Solver::Stands => Some(("stopped", "the solver waits")),
        Solver::Full(_) => Some(("stopped", "solver out of memory")),
    };
    if let Some((class, says)) = says {
        put!(
            page,
            "<div class='stands {class}'><span class=dot></span>{says}</div>"
        );
    }
    let is_on = state.solver != Solver::Off;
    let link = page.link(PanelIntent::Switch(Switch::Everywhere(!is_on)));
    let class = if is_on { "switch on" } else { "switch" };
    put!(
        page,
        "<a class='{class}' href='{link}' role=switch aria-checked={is_on} aria-label='{SWITCH}' title='{SWITCH}'><span class=knob></span></a>"
    );
    put!(page, "</div>");
}

/// The name of the switch in the head.
const SWITCH: &str = "Solver, for all sites";

/// What the person can do about a page that is not solved.
fn unsolved(page: &mut Page, solver: Solver) {
    let (says, act) = match solver {
        Solver::Off => (
            "The solver is off for all sites. It runs nowhere and sends nothing. What it found before stays here.",
            None,
        ),
        Solver::OffHere => (
            "You turned the solver off for this site. What it found before stays here.",
            Some(("Turn it on here", Switch::Here)),
        ),
        Solver::Unsolved => (
            "The solver was off for this page. Reload to solve it.",
            Some(("Reload", Switch::Reload)),
        ),
        _ => return,
    };
    put!(page, "<div class=unsolved><span>{says}</span>");
    if let Some((name, act)) = act {
        let link = page.link(PanelIntent::Switch(act));
        put!(page, "<a class=button href='{link}'>{name}</a>");
    }
    put!(page, "</div>");
}

/// Why the solver ended before it had run what it could reach, if it did.
fn ended(solver: Solver) -> Option<String> {
    match solver {
        Solver::None
        | Solver::Running
        | Solver::Done
        | Solver::Off
        | Solver::OffHere
        | Solver::Unsolved => None,
        Solver::Stopped => Some("The solver\u{2019}s engine ended before it was done.".to_owned()),
        Solver::Paused => Some("The solver gave its memory back before it was done.".to_owned()),
        Solver::Stands => Some(
            "The solver stands still: it has too little memory while you are at another tab."
                .to_owned(),
        ),
        Solver::Full(memory) => Some(format!(
            "The solver ran out of memory at {} before it was done.",
            crate::downloads::size(memory)
        )),
    }
}

/// What all numbers of a solver that ended early are: what there was until then.
fn up_to_there(state: &PanelState) -> String {
    let count = |tab: Tab, one: &str, more: &str| {
        let at = TABS.iter().position(|(own, _)| *own == tab);
        let (held, _) = state.counts[at.expect("each tab is there")];
        format!("{held} {}", if held == 1 { one } else { more })
    };
    let found = [
        count(Tab::Findings, "finding", "findings"),
        count(Tab::Api, "request", "requests"),
    ];
    let more = match state.solver {
        Solver::Full(_) => "There may be more.",
        Solver::Stands => "It goes on as you come here.",
        _ => "There may be more: reload to try again.",
    };
    format!("Up to there: {}. {more}", found.join(", "))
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
            Sort::Asker => "By who sends it",
            Sort::Address => "By address",
            Sort::Learned => "As found",
        };
        page.button(word, "", PanelIntent::Sort);
    }
    put!(page, "</div>");
}

fn list(page: &mut Page, state: &PanelState, numbers: &mut HashMap<RowRef, u64>) -> Vec<String> {
    let mut all = Vec::with_capacity(state.rows.len().max(1));
    if state.rows.is_empty() {
        put!(page, "<div class=none>{}</div>", Plain(&empty(state)));
        all.push(page.takes());
    }
    for (k, row) in state.rows.iter().enumerate() {
        let next = numbers.len() as u64;
        let number = match numbers.get(&row.key) {
            Some(number) => *number,
            None => *numbers.entry(row.key.clone()).or_insert(next),
        };
        self::row(page, number, row, state.selected == Some(k));
        all.push(page.takes());
    }
    all
}

fn row(page: &mut Page, number: u64, row: &RowView, is_on: bool) {
    let link = format!("#{ROW}{number}");
    let (id, on) = if is_on { (" id=on", " on") } else { ("", "") };
    let main = without_middle(&row.main);
    let (lead, main, sub) = (Plain(&row.lead), Plain(&main), Plain(&row.sub));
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
    // The method is a word of the page's own where it is none that everybody has.
    let method = match row.lead.bytes().all(|b| b.is_ascii_uppercase()) {
        true => &row.lead[..],
        false => "",
    };
    put!(
        page,
        "<a class='row{on}'{id} href='{link}'><div class='method {method}'>{lead}</div><div class=main>{main}</div>"
    );
    match &row.mark {
        None => put!(page, "<div></div>"),
        Some(mark) => {
            put!(
                page,
                "<div class='mark {}'>{}</div>",
                came(mark),
                Plain(&marked(mark))
            );
        }
    }
    if let Some(reach) = &row.reach {
        put!(page, "<div class=reach>{}</div>", Plain(reach));
    }
    fields(page, &row.fields);
    below(page);
    put!(page, "</a>");
}

/// The class of a mark, by what came back whoever sent it: one good answer says that the server has something there.
fn came(mark: &Mark) -> &'static str {
    let Mark::Sent(_, answers) = mark else {
        return "unsent";
    };
    let is_good = |of: &String| of.starts_with(['1', '2', '3']);
    match answers.iter().any(is_good) {
        true => "sent",
        false => "refused",
    }
}

/// The parts of a request that have a name, a line for each place that a request has them in.
fn fields(page: &mut Page, fields: &[Field]) {
    /// How many letters of them all a row shows, some three lines: it is read at a glance, and its detail has all.
    const SHOWN: usize = 200;
    let letters = |field: &Field| {
        let own = field.example.iter().filter(|_| field.values.is_empty());
        let texts = own.chain(&field.values);
        // With the space around each, as wide as some letters.
        field.name.len() + 6 + texts.map(|of| short(of).len() + 3).sum::<usize>()
    };
    let mut left = SHOWN;
    for of in fields.chunk_by(|a, b| a.part == b.part) {
        put!(page, "<div class=fields><i>{}</i>", of[0].part);
        let mut shown = 0;
        for field in of {
            let wide = letters(field);
            // An attacker's is why somebody looks.
            if shown > 0 && left < wide && field.attacker.is_none() {
                left = 0;
                continue;
            }
            left = left.saturating_sub(wide);
            shown += 1;
            if field.name.is_empty() {
                let by = Plain(field.attacker.as_deref().unwrap_or_default());
                put!(
                    page,
                    "<span class='of theirs'><i>a part of it, by {by}</i></span>"
                );
                continue;
            }
            let class = match (&field.attacker, field.is_made) {
                (Some(_), _) => " theirs",
                (None, true) => " made",
                (None, false) => "",
            };
            put!(
                page,
                "<span class='of{class}'><b>{}</b>",
                Plain(&field.name)
            );
            match &field.example {
                _ if field.is_left_out => put!(page, " <i>may be left out</i>"),
                _ if field.is_open => put!(page, " <i>its fields are not known</i>"),
                _ if !field.values.is_empty() => {
                    let values = field.values.iter().map(|of| match of.is_empty() {
                        true => "<i>empty</i>".to_owned(),
                        false => Plain(&short(of)).to_string(),
                    });
                    let values: Vec<String> = values.collect();
                    let between = match field.is_list {
                        true => "<i>,</i> ",
                        false => " <i>|</i> ",
                    };
                    put!(page, " {}", values.join(between));
                    if field.more > 0 {
                        put!(page, " <i>+{}</i>", field.more);
                    }
                }
                Some(example) if field.is_made && *example == MADE_TEXT => {
                    put!(page, " <i>text</i>");
                }
                Some(example) if example.is_empty() => put!(page, " <i>empty</i>"),
                Some(example) => put!(page, " {}", Plain(&short(example))),
                None => put!(page, " <i>no value known</i>"),
            }
            if let Some(by) = &field.attacker {
                put!(page, " <i>by {}</i>", Plain(by));
            }
            if let Some((has, of)) = field.among {
                put!(page, " <i>in {has} of {of}</i>");
            }
            put!(page, "</span>");
        }
        if shown < of.len() {
            put!(page, "<i>and {} more</i>", of.len() - shown);
        }
        put!(page, "</div>");
    }
}

/// An address of a few lines at most, whose ends are what tells it from another. The detail has all of it.
fn without_middle(address: &str) -> String {
    const FIRST: usize = 170;
    const LAST: usize = 60;
    let ends = |from: usize| address.char_indices().nth(from).map(|(at, _)| at);
    let count = address.chars().count();
    match (ends(FIRST), count > FIRST + LAST + 10) {
        (Some(first), true) => {
            let last = ends(count - LAST).expect("it is longer");
            format!("{}\u{2026}{}", &address[..first], &address[last..])
        }
        _ => address.to_owned(),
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

fn details(page: &mut Page, detail: &Detail) -> Vec<String> {
    let mut all = Vec::with_capacity(detail.lines.len() + 1);
    put!(page, "<div class=acts>");
    let mut buttons = [
        detail.send.map(|word| (word, PanelIntent::Send)),
        detail.compose.map(|of| (of.0, PanelIntent::Compose)),
    ];
    if detail.compose.is_some_and(|of| of.1) {
        buttons.reverse();
    }
    for (at, (word, does)) in buttons.into_iter().flatten().enumerate() {
        page.button(word, if at == 0 { "first" } else { "" }, does);
    }
    if detail.open {
        page.button("Open it", "first", PanelIntent::Open);
    }
    for (form, word) in COPY_FORMS {
        if detail.copies.contains(&form) {
            page.button(&format!("Copy {word}"), "", PanelIntent::Copy(form));
        }
    }
    put!(page, "<span class=said>{}</span>", Plain(&detail.said));
    if let Some(warning) = &detail.warning {
        put!(page, "<div class=warning>{}</div>", Plain(warning));
    }
    put!(page, "</div>");
    all.push(page.takes());
    for (k, line) in detail.lines.iter().enumerate() {
        self::line(page, k, line);
        all.push(page.takes());
    }
    all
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
        Tone::Proven => " proven",
        Tone::Unknown if of.act.is_some() => " input unknown",
        Tone::Unknown => " unknown",
        Tone::Made if of.act.is_some() => " input made",
        Tone::Made => " made",
        Tone::Input => " input",
        Tone::Editing => " editing",
        Tone::Link => " link",
    };
    let inner = match &of.part {
        None => format!("<div class=label>{label}</div><div class='value main'>{value}</div>"),
        Some(part) => {
            // Those deep in a body keep some room for their names.
            let depth = 14 * part.depth.min(6);
            let from = match part.from.is_empty() {
                true => String::new(),
                false => format!("<div class=from>{}</div>", Plain(&part.from)),
            };
            let kind = match part.kind {
                "" => String::new(),
                kind => format!(" <span class=kind>{kind}</span>"),
            };
            format!(
                "<div class=name style='padding-left:{depth}px'>{label}</div><div class=main><span class=value>{value}</span>{kind}{from}</div>"
            )
        }
    };
    let class = match of.part {
        Some(_) => format!("{class} part"),
        None => class.to_owned(),
    };
    // What a line offers are links of their own, which none is in.
    if of.choices.is_some() {
        put!(page, "<div>");
    }
    match of.act {
        None => put!(page, "<div class='line{class}'>{inner}</div>"),
        Some(_) => put!(page, "<a class='line{class}' href='{link}'>{inner}</a>"),
    }
    if let Some(choices) = &of.choices {
        self::choices(page, k, choices);
        put!(page, "</div>");
    }
}

/// The values of a field in all requests of its endpoint, those that are known in one way together, and what they bring along.
fn choices(page: &mut Page, k: usize, of: &Choices) {
    put!(page, "<div class=choices><i>{}</i>", of.how);
    let (mut at, mut last) = (0, None);
    for alike in of.all.chunk_by(|a, b| a.known == b.known) {
        let said = match (last, alike[0].known) {
            (_, Known::Sent) => "the page sent",
            (Some(Known::Sent), Known::Computed) => "its code computes",
            (_, Known::Offered) => "its control offers",
            (_, Known::Compared) => "its code compares it with",
            _ => "",
        };
        last = Some(alike[0].known);
        if !said.is_empty() {
            put!(page, "<i>{said}</i>");
        }
        for one in alike {
            let text = match one.text.is_empty() {
                true => "(empty)".to_owned(),
                false => Plain(&short(&one.text)).to_string(),
            };
            let link = page.link(PanelIntent::Choice(k, at));
            match one.act.filter(|_| !one.is_shown) {
                Some(_) => put!(page, "<a class=choice href='{link}'>{text}</a>"),
                None if one.is_shown => put!(page, "<span class='choice on'>{text}</span>"),
                None => put!(page, "<span class=choice>{text}</span>"),
            }
            at += 1;
        }
    }
    if of.more > 0 {
        put!(page, "<i>and {} more</i>", of.more);
    }
    for brings in &of.brings {
        put!(page, "<div class=from>{}</div>", Plain(brings));
    }
    put!(page, "</div>");
}

/// What a list without a row says: whether the solver is still looking, never that the page is safe.
fn empty(panel: &PanelState) -> String {
    if !panel.filter.is_empty() {
        return format!("Nothing here holds \"{}\".", panel.filter);
    }
    let said = match (panel.tab, panel.solver) {
        (Tab::Findings, Solver::None) => {
            "There is no page in this tab yet. Once one is open, each attack on it that is proven stands here with its steps."
        }
        (Tab::Api, Solver::None) => {
            "There is no page in this tab yet. Once one is open, the requests that its code makes and can make stand here."
        }
        (_, Solver::None) => "There is no page in this tab yet.",
        (Tab::Findings, Solver::Off | Solver::OffHere | Solver::Unsolved) => {
            "Nothing was proven while the solver was on. That does not make the page safe."
        }
        (Tab::Api, Solver::Off | Solver::OffHere | Solver::Unsolved) => {
            "No request was found while the solver was on."
        }
        (Tab::Findings, Solver::Running) => "Nothing proven yet. The solver is still looking.",
        (Tab::Api, Solver::Running) => "No request found yet. The solver is still looking.",
        (Tab::Findings, Solver::Stopped | Solver::Paused | Solver::Stands | Solver::Full(_)) => {
            "Nothing was proven up to there. That does not make the page safe."
        }
        (Tab::Api, Solver::Stopped | Solver::Paused | Solver::Stands | Solver::Full(_)) => {
            "No request was found up to there."
        }
        (Tab::Findings, Solver::Done) => {
            "The solver has run everything it could reach and proved nothing. That does not make the page safe."
        }
        (Tab::Api, Solver::Done) => {
            "The solver has run everything it could reach and found no request."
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
    use crate::panel_state::{Heading, RowRef, Section, Site};
    use crate::record_detail;
    use apiclient_view::endpoint::Sender;

    fn request(main: &str) -> RowView {
        RowView {
            fields: Vec::new(),
            reach: None,
            key: RowRef::Section(Heading {
                section: Section::Requests,
                site: Site::Own,
            }),
            lead: "GET".to_owned(),
            main: main.to_owned(),
            mark: Some(Mark::Sent(Sender::Page, vec!["200".to_owned()])),
            sub: String::new(),
            tone: RowTone::Plain,
        }
    }

    fn markup(state: &PanelState) -> String {
        let parts = parts(state, 3, &mut HashMap::new()).into_iter();
        parts.flat_map(|(_, of)| of).collect()
    }

    #[test]
    fn a_mark_has_the_colour_of_what_came_back() {
        let of = |answers: &[&str]| {
            let answers = answers.iter().map(ToString::to_string).collect();
            [Sender::Page, Sender::Person, Sender::Solver]
                .map(|by| came(&Mark::Sent(by, Vec::clone(&answers))))
        };
        assert_eq!(of(&["204"]), ["sent"; 3]);
        assert_eq!(of(&["302"]), ["sent"; 3]);
        assert_eq!(of(&["200", "404"]), ["sent"; 3]);
        for bad in ["404", "500", "no answer"] {
            assert_eq!(of(&[bad]), ["refused"; 3]);
        }
        assert_eq!(came(&Mark::NotYet), "unsent");
    }

    #[test]
    fn a_long_address_has_its_ends() {
        let long = format!("https://a.test/{}\u{e4}/end", "x".repeat(400));
        let short = without_middle(&long);
        assert!(short.starts_with("https://a.test/xx") && short.ends_with("x\u{e4}/end"));
        assert_eq!(short.chars().count(), 231);
        assert_eq!(without_middle(&long[..240]), long[..240]);
    }

    /// A text that a site wrote opens no element, ends no attribute and names no link, wherever it stands.
    #[test]
    fn what_a_site_wrote_is_no_markup() {
        let bad = "</a><a href='#1-send' onclick=x>\"&lt;";
        let mut state = PanelState::of(Tab::Api, vec![request(bad)]);
        (state.rows[0].lead, state.rows[0].sub) = (bad.to_owned(), bad.to_owned());
        state.rows[0].reach = Some(bad.to_owned());
        state.rows[0].fields = vec![Field {
            part: "query",
            name: bad.to_owned(),
            example: Some(bad.to_owned()),
            attacker: Some(bad.to_owned()),
            is_made: false,
            is_open: false,
            is_left_out: false,
            among: None,
            values: Vec::new(),
            more: 0,
            is_list: false,
        }];
        (state.filter, state.typing) = (bad.to_owned(), Some((bad.to_owned(), bad.to_owned())));
        let list = markup(&state);
        state.detail = Some(Detail {
            of: Vec::new(),
            title: bad.to_owned(),
            lines: vec![DetailLine {
                heading: false,
                label: bad.to_owned(),
                value: bad.to_owned(),
                tone: Tone::Plain,
                act: None,
                part: Some(record_detail::Piece {
                    depth: 1,
                    kind: "text",
                    from: bad.to_owned(),
                }),
                choices: None,
            }],
            gone: false,
            copies: Vec::new(),
            lists: Vec::new(),
            send: None,
            compose: None,
            form: false,
            open: false,
            said: bad.to_owned(),
            warning: None,
        });
        for of in [list, markup(&state)] {
            assert!(!of.contains("onclick=x>"), "{of}");
            assert!(!of.contains("#1-send'"), "{of}");
            assert!(
                of.contains("&lt;/a&gt;&lt;a href=&#39;#1-send&#39; onclick=x&gt;&quot;&amp;lt;")
            );
        }
    }

    /// Each part says whose input reaches it.
    #[test]
    fn a_part_says_by_what_an_attacker_reaches_it() {
        let field = |name: &str, by: Option<&str>| Field {
            part: "query",
            name: name.to_owned(),
            example: Some("1".to_owned()),
            attacker: by.map(str::to_owned),
            is_made: false,
            is_open: false,
            is_left_out: false,
            among: None,
            values: Vec::new(),
            more: 0,
            is_list: false,
        };
        let mut state = PanelState::of(Tab::Api, vec![request("/a")]);
        state.rows[0].fields = vec![
            field("", Some("# text")),
            field("q", Some("?q=")),
            field("n", None),
        ];
        let of = markup(&state);
        for said in [
            "<span class='of theirs'><i>a part of it, by # text</i></span>",
            "<span class='of theirs'><b>q</b> 1 <i>by ?q=</i></span>",
            "<span class='of'><b>n</b> 1</span>",
        ] {
            assert!(of.contains(said), "{of}");
        }
    }

    /// The items of a list are no choice, and a text that nobody has is no value.
    #[test]
    fn a_field_says_what_its_values_are() {
        let field = |name: &str, example: &str, values: &[&str]| Field {
            part: "body",
            name: name.to_owned(),
            example: Some(example.to_owned()),
            attacker: None,
            is_made: values.is_empty(),
            is_open: false,
            is_left_out: false,
            among: None,
            values: values.iter().map(|of| (*of).to_owned()).collect(),
            more: 0,
            is_list: name == "tags",
        };
        let mut state = PanelState::of(Tab::Api, vec![request("/a")]);
        state.rows[0].fields = vec![
            field("tags", "new", &["new", "trial"]),
            field("role", "guest", &["guest", "admin"]),
            field("email", MADE_TEXT, &[]),
        ];
        let of = markup(&state);
        for said in [
            "<b>tags</b> new<i>,</i> trial<",
            "<b>role</b> guest <i>|</i> admin<",
            "<b>email</b> <i>text</i><",
        ] {
            assert!(of.contains(said), "{of}");
        }
    }

    /// Each link comes back as what it asks, of a state that is kept, and nothing else does.
    #[test]
    fn a_link_asks_what_it_says() {
        let mut page = PanelPage::default();
        let state = Arc::new(PanelState::of(Tab::Api, vec![request("/a")]));
        page.given.push_back((7, state.clone()));
        let intents = [
            PanelIntent::Tab(Tab::Gaps),
            PanelIntent::Filter,
            PanelIntent::FilterClear,
            PanelIntent::Line(0),
            PanelIntent::Copy(COPY_FORMS[4].0),
            PanelIntent::Switch(Switch::Everywhere(false)),
            PanelIntent::Switch(Switch::Reload),
        ];
        for of in intents {
            let words = format!("7-{}", word(of));
            assert_eq!(page.asked(&words), Some((of, state.clone())));
        }
        let row = |page: &PanelPage, number: u64| page.asked(&format!("row{number}"));
        page.rows.insert(state.rows[0].key.clone(), 5);
        assert_eq!(row(&page, 5), Some((PanelIntent::Row(0), state.clone())));
        assert_eq!(row(&page, 0), None);
        for none in [
            "8-send", "7-", "7-row", "7-copy9", "send", "", "row", "7-row5",
        ] {
            assert_eq!(page.asked(none), None, "{none}");
        }
    }

    /// Whatever ended it early stands above every list and every detail, with what was found until then.
    #[test]
    fn a_solver_that_ended_early_says_so_at_the_top() {
        let mut state = PanelState::of(Tab::Gaps, vec![request("/found")]);
        state.counts = [(1, 1), (12, 12), (1, 1)];
        for (solver, why) in [
            (Solver::Stopped, "engine ended"),
            (Solver::Paused, "gave its memory back"),
            (Solver::Stands, "stands still"),
            (Solver::Full(5 << 29), "ran out of memory at 2.5 GB"),
        ] {
            state.solver = solver;
            let of = markup(&state);
            let (top, _) = of.split_once("/found").expect("the row");
            assert!(top.contains(why), "{of}");
            assert!(top.contains("Up to there: 1 finding, 12 requests."), "{of}");
        }
        for solver in [Solver::Running, Solver::Done] {
            state.solver = solver;
            assert!(!markup(&state).contains("Up to there"));
        }
    }

    /// Whoever has it off sees that above what was found, with the way to have it on.
    #[test]
    fn a_solver_that_is_off_says_so_with_a_way_back() {
        let mut state = PanelState::of(Tab::Api, vec![request("/found")]);
        for (solver, says, way) in [
            (Solver::Off, "It runs nowhere and sends nothing", "-solve'"),
            (Solver::OffHere, "off for this site", "-here'"),
            (Solver::Unsolved, "Reload to solve it", "-reload'"),
        ] {
            state.solver = solver;
            let of = markup(&state);
            let (top, _) = of.split_once("/found").expect("the row");
            assert!(top.contains(says) && top.contains(way), "{of}");
            assert_eq!(top.contains("-rest'"), solver != Solver::Off);
            let mut on = state.clone();
            on.solver = Solver::Done;
            assert!(!asks_as(&state, &on), "each link has a number of its own");
        }
    }

    #[test]
    fn an_empty_list_never_says_that_a_page_is_safe() {
        let mut panel = PanelState::of(Tab::Findings, Vec::new());
        panel.solver = Solver::Done;
        assert!(empty(&panel).contains("does not make the page safe"));
        panel.solver = Solver::None;
        assert!(empty(&panel).starts_with("There is no page in this tab yet."));
        assert!(!markup(&panel).contains("the solver"));
        panel.filter = "a".to_owned();
        assert_eq!(empty(&panel), "Nothing here holds \"a\".");
    }
}
