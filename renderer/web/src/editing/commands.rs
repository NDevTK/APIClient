//! The commands that write in what is edited, as Blink's core/editing/commands of Chrome 159: each works on a `Draft`, and says where the
//! selection is behind it. What is not here Chrome has and this does not do.
//!
//! Residual. Not covered: the places of a caret before and behind a table, by which Chrome selects it first and takes a paragraph behind it
//! out of its element; `smart delete`, by which a word goes with a space beside it; quotations of a mail; a line that begins with an
//! element that is not edited, into which Chrome puts the text before that; and the blocks that `display: contents` and an inline flex box
//! or grid make of what is in them. The next diffs build: those from delete_selection_command.cc and break_blockquote_command.cc, and the
//! boxes in `Draft::show`. Absence shows as: a deletion before a table that does nothing, and a text that goes into the flex box before it.

use crate::editing::backspace::{backspace, delete};
use crate::editing::draft::{Draft, Id, Meet, NO_BREAK_SPACE, New, Show, Spot, is_space};
use crate::editing::style::{Kinds, Prop, Styles, TEXT_PROPS, lines, merged};
use renderer_layout::style::word;
use std::collections::HashSet;

/// What the element of a tab says.
pub const TAB_STYLE: &str = "white-space:pre";

/// The paragraph that a new one is of its own, unless a page says another by `defaultParagraphSeparator`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Separator {
    Div,
    Paragraph,
}

impl Separator {
    pub fn name(self) -> &'static str {
        match self {
            Separator::Div => "div",
            Separator::Paragraph => "p",
        }
    }
}

pub struct Command<'a> {
    pub draft: Draft<'a>,
    /// The ends of the selection in the order of the tree, the same for a caret.
    pub at: [Spot; 2],
    pub separator: Separator,
    /// What the next text at the caret looks like where that is not as what is around it.
    pub typing: Styles,
    /// The elements whose kinds it is to have where it is like them: `s`, and not the `strike` of the command.
    pub kinds: Kinds,
    /// Whether that is by declarations: `styleWithCSS`.
    pub by_css: bool,
    /// Elements that go with what a command takes the look of, and the address of the link that it puts around a text.
    pub removes: &'static [&'static str],
    pub link: Option<String>,
    /// Texts that come to stand side by side stay so.
    pub keeps_texts: bool,
    /// The caret is where a command says, and not at the place that stands for all there.
    pub is_exact: bool,
}

/// What a deletion does beside taking what is selected.
#[derive(Clone, Copy, Default)]
pub(super) struct Deletes {
    /// The paragraphs that it began and ended in are one then.
    pub merges: bool,
    /// Blocks around it that hold nothing but it go.
    pub cleans: bool,
    /// And links and tables that are selected whole.
    pub expands: bool,
}

const WHOLE: Deletes = Deletes {
    merges: true,
    cleans: true,
    expands: true,
};

/// What a paragraph that goes into another block says of its spaces: on each of its nodes, or in a `span` around each where the host alone
/// was around it.
struct Spaces {
    own: Option<String>,
    outer: Option<String>,
    /// They are the same in what holds the place that it goes to.
    is_alike: bool,
}

/// Properties with their values.
type Says = Vec<(&'static str, String)>;

impl<'a> Command<'a> {
    pub fn is_caret(&self) -> bool {
        self.at[0] == self.at[1]
    }

    pub(super) fn collapses(&mut self, at: Spot) {
        self.at = [at, at];
    }

    /// The nearest element around a place that is one of these.
    pub fn around(&self, at: Spot, is_one: impl Fn(&Draft<'a>, Id) -> bool) -> Option<Id> {
        let path = self.draft.path(self.draft.holder(at));
        path.into_iter().find(|id| is_one(&self.draft, *id))
    }

    /// The place that stands at the caret.
    pub(super) fn caret(&self) -> Option<Spot> {
        self.draft.canonical(self.at[0])
    }

    /// Blink's RebalanceWhitespaceAt, which has the spaces around a place be such that all of them show.
    pub(super) fn balances(&mut self, at: Spot) {
        let Spot::Text(id, unit) = at else {
            return;
        };
        let draft = &mut self.draft;
        if draft.is_plain_text || !draft.is_there(id) || !draft.spaces(id).0 {
            return;
        }
        let text = draft.text(id);
        let keeps_lines = draft.spaces(id).1;
        let is_blank = |unit: &u16| match *unit {
            0x0A => !keeps_lines,
            unit => is_space(unit) || unit == NO_BREAK_SPACE,
        };
        let (head, tail) = text.split_at(unit as usize);
        let before = head.iter().rev().take_while(|unit| is_blank(unit)).count();
        let behind = tail.iter().take_while(|unit| is_blank(unit)).count();
        let (from, to) = (head.len() - before, head.len() + behind);
        if from == to {
            return;
        }
        let is_first = from == 0 || draft.is_start_of_paragraph(Spot::Text(id, from as u32));
        let next = draft.next(id).filter(|next| draft.is_text(*next));
        let goes_on =
            next.is_some_and(|next| draft.text(next).first().is_some_and(|unit| !is_blank(unit)));
        let is_last = to == text.len() || draft.is_end_of_paragraph(Spot::Text(id, to as u32));
        let is_last = is_last && !goes_on;
        let count = to - from;
        let mut new: Vec<u16> = Vec::with_capacity(count);
        for at in 0..count {
            let last = new.last().copied();
            let is_kept = at == 0 && is_first
                || at + 1 == count && is_last
                || last == Some(0x20)
                || last.is_none() && count > 1;
            new.push(if is_kept { NO_BREAK_SPACE } else { 0x20 });
        }
        if new != text[from..to] {
            draft.replace(id, from as u32, count as u32, &new, &mut []);
        }
    }

    /// The spaces between two places of one text that do not show go.
    pub(super) fn trims(&mut self, places: &mut [&mut Spot]) {
        let at = *places[0];
        let (from, to) = (self.draft.upstream(at), self.draft.downstream(at));
        let mut all = Vec::new();
        let mut from = from;
        while from != to {
            match self.draft.unseen_from(from, to) {
                Some((id, unit, behind)) => {
                    all.push((id, unit));
                    from = behind;
                }
                None => break,
            }
        }
        for (id, unit) in all.into_iter().rev() {
            self.draft.replace(id, unit, 1, &[], places);
        }
    }

    /// Blink's PositionAvoidingSpecialElementBoundary: at an edge of a link the place is beside it.
    pub(super) fn beside_link(&self, at: Spot) -> Spot {
        let draft = &self.draft;
        let is_link = |draft: &Draft<'a>, id: Id| {
            draft.is(id, &["a"]) && draft.attribute(id, "href").is_some() && !draft.is_block(id)
        };
        let Some(link) = self.around(at, is_link) else {
            return at;
        };
        if draft.is_same(at, draft.end_of(link)) {
            return match draft.break_at(at) {
                Some((id, _)) if draft.is_in(id, link) => at,
                _ => draft.behind(link),
            };
        }
        match draft.is_same(at, draft.start_of(link)) {
            true => draft.before(link),
            false => at,
        }
    }

    /// PositionOutsideTabSpan: nothing but a tab goes into the element that keeps one.
    pub(super) fn beside_tab(&self, at: Spot) -> Spot {
        let draft = &self.draft;
        let is_tab = |draft: &Draft<'a>, id: Id| {
            let is_one = draft.is(id, &["span"]);
            is_one && draft.attribute(id, "style").as_deref() == Some(TAB_STYLE)
        };
        match self.around(at, is_tab) {
            Some(tab) if draft.is_same(at, draft.start_of(tab)) => draft.before(tab),
            Some(tab) if draft.is_same(at, draft.end_of(tab)) => draft.behind(tab),
            _ => at,
        }
    }

    /// InsertTextCommand, of a text in one line.
    fn puts(&mut self, text: &[u16]) {
        if self.takes_place_of(text) {
            return;
        }
        if !self.is_caret() {
            self.deletes(Deletes {
                merges: true,
                ..Deletes::default()
            });
        }
        let Some(start) = self.caret() else {
            return;
        };
        // An inline host has no end of a block, by which Chrome knows such a break.
        let is_open = |id: Id, unit| {
            self.draft.is_start_of_paragraph(start)
                && self.draft.holds_open(id, unit)
                && !(self.draft.is_inline_host() && self.draft.block(id) == self.draft.host)
        };
        let line = self.draft.break_at(start);
        let line = line.filter(|(id, unit)| is_open(*id, *unit));
        let mut at = self.draft.upstream(start);
        self.trims(&mut [&mut at]);
        // What held spaces alone that went is no place any more.
        if matches!(at, Spot::Text(id, _) if self.draft.length(id) == 0) {
            at = self.draft.downstream(at);
        }
        at = self.beside_tab(self.beside_link(at));
        if text == [0x09] && self.draft.spaces(self.draft.holder(at)).0 {
            let tab = self.draft.element("span");
            self.draft.insert(tab, at);
            self.draft.says(tab, "style", Some(TAB_STYLE.to_owned()));
            let inside = self.draft.make(New::Text);
            self.draft.insert(inside, Spot::Gap(tab, None));
            self.draft.replace(inside, 0, 0, text, &mut []);
            self.closes(line);
            return self.collapses(Spot::Text(inside, 1));
        }
        let (id, unit) = match at {
            Spot::Text(id, unit) => (id, unit),
            Spot::Gap(..) => {
                let new = self.draft.make(New::Text);
                self.draft.insert(new, at);
                (new, 0)
            }
        };
        self.closes(line);
        self.draft.replace(id, unit, 0, text, &mut []);
        let end = unit + text.len() as u32;
        self.balances(Spot::Text(id, end));
        if !text.iter().all(|unit| is_space(*unit)) {
            self.balances(Spot::Text(id, unit));
        }
        let typing = std::mem::take(&mut self.typing);
        let typing = self.unlike(typing, Spot::Text(id, end));
        match typing.is_empty() {
            true => self.collapses(Spot::Text(id, end)),
            false => {
                let range = [Spot::Text(id, unit), Spot::Text(id, end)];
                let [_, end] = self.styles(&typing, range);
                self.collapses(end);
            }
        }
        self.kinds.clear();
    }

    /// InsertTextCommand::PerformTrivialReplace: a text without spaces is put for what is selected of one text node, whose elements all stay.
    fn takes_place_of(&mut self, text: &[u16]) -> bool {
        let draft = &self.draft;
        let at = [draft.downstream(self.at[0]), draft.upstream(self.at[1])];
        let (Spot::Text(id, from), Spot::Text(other, to)) = (at[0], at[1]) else {
            return false;
        };
        let is_plain = text.iter().all(|unit| !is_space(*unit));
        if id != other || from >= to || !is_plain || self.beside_tab(at[0]) != at[0] {
            return false;
        }
        // A link of one letter could not be edited. As in Chrome that is seen only where the place that stands for its beginning is in it, which
        // it is at the start of a paragraph.
        let link = self.around(at[0], |draft, id| draft.is(id, &["a"]));
        if let Some(link) = link.filter(|_| text.len() == 1) {
            let ends = [draft.start_of(link), draft.end_of(link)];
            if (0..2).all(|i| draft.canonical(ends[i]) == Some(at[i])) {
                return false;
            }
        }
        self.draft.replace(id, from, to - from, text, &mut []);
        self.collapses(Spot::Text(id, from + text.len() as u32));
        true
    }

    /// The line break that held an empty line open goes, once something is there.
    pub(super) fn closes(&mut self, line: Option<(Id, Option<u32>)>) {
        match line {
            Some((id, None)) => self.draft.remove(id, &mut []),
            Some((id, Some(unit))) => self.draft.replace(id, unit, 1, &[], &mut []),
            None => {}
        }
    }

    /// TypingCommand::InsertTextRunWithoutNewlines.
    pub fn insert_text(&mut self, text: &[u16]) {
        match text {
            [] => self.delete_selection(),
            _ => self.puts(text),
        }
    }

    pub fn delete_selection(&mut self) {
        if !self.is_caret() {
            self.deletes(WHOLE);
        }
    }

    /// Whether a place between two nodes is beside a block that is not edited: a caret that goes from place to place passes both.
    fn is_beside_island(&self, at: Spot) -> bool {
        let is_one = |found: Option<(Meet, Spot)>| matches!(found, Some((Meet::Atom(id, _), _)) if self.draft.is_island(id));
        let draft = &self.draft;
        matches!(at, Spot::Gap(..)) && (is_one(draft.goes_back(at)) || is_one(draft.goes_on(at)))
    }

    /// The first place at which a caret stands before another's.
    pub fn previous(&self, at: Spot) -> Option<Spot> {
        let draft = &self.draft;
        let mut from = at;
        while let Some((meet, before)) = draft.goes_back(from) {
            let found = match meet {
                Meet::Unit(id, unit) => {
                    let text = draft.text(id);
                    let count = backspace(&text[..=unit as usize]) as u32;
                    return Some(Spot::Text(id, unit + 1 - count));
                }
                Meet::Atom(id, _) if draft.is_island(id) => {
                    match draft.goes_back(before).map(|of| of.0) {
                        Some(Meet::Unit(..) | Meet::Break(..)) => draft.canonical(before),
                        _ => None,
                    }
                }
                Meet::Atom(..) => return Some(before),
                Meet::Break(id, unit) if !draft.holds_open(id, unit) => return Some(before),
                _ => draft.canonical(before),
            };
            let found = found.filter(|at| !self.is_beside_island(*at));
            if let Some(found) =
                found.filter(|found| !draft.is_same(*found, at) && draft.is_before(*found, at))
            {
                return Some(found);
            }
            from = before;
        }
        None
    }

    /// And behind it.
    pub fn next(&self, at: Spot) -> Option<Spot> {
        let draft = &self.draft;
        let mut from = at;
        while let Some((meet, behind)) = draft.goes_on(from) {
            let found = match meet {
                Meet::Unit(id, unit) => {
                    let text = draft.text(id);
                    let count = delete(&text[unit as usize..]) as u32;
                    return Some(Spot::Text(id, unit + count));
                }
                Meet::Atom(id, _) if draft.is_island(id) => {
                    match draft.goes_on(behind).map(|of| of.0) {
                        Some(Meet::Unit(..) | Meet::Break(..)) => draft.canonical(behind),
                        _ => None,
                    }
                }
                Meet::Atom(..) => return Some(behind),
                Meet::Break(id, unit) if !draft.holds_open(id, unit) => return Some(behind),
                _ => draft.canonical(behind),
            };
            let found = found.filter(|at| !self.is_beside_island(*at));
            if let Some(found) =
                found.filter(|found| !draft.is_same(*found, at) && draft.is_before(at, *found))
            {
                return Some(found);
            }
            from = behind;
        }
        None
    }

    /// What a command of a key takes the place of or takes away: the selection, or what the deletion chooses by itself.
    pub fn takes(&self, is_on: Option<bool>, to: Option<Spot>) -> [Spot; 2] {
        let (Some(is_on), true) = (is_on, self.is_caret()) else {
            return self.at;
        };
        let Some(at) = self.caret() else {
            return self.at;
        };
        let other = to.or_else(|| match is_on {
            true => self.next(at),
            false => self.previous(at),
        });
        match (other, is_on) {
            (None, _) => [at, at],
            (Some(other), true) => [at, other],
            (Some(other), false) => [other, at],
        }
    }

    /// TypingCommand::DeleteKeyPressed, up to `to` where that is not the character before the caret. Whether it did anything.
    pub fn delete_back(&mut self, to: Option<Spot>) -> bool {
        if !self.is_caret() {
            self.delete_selection();
            return true;
        }
        let Some(at) = self.caret() else {
            return false;
        };
        self.collapses(at);
        let previous = self.previous(at);
        let cell = |of: &Self, at: Spot| of.around(at, |draft, id| draft.is_cell(id));
        let own = cell(self, at);
        if previous.is_none_or(|previous| cell(self, previous) != own) {
            if self.breaks_out_of_item(at) {
                return true;
            }
            if previous.is_none() && self.next(at).is_none() && self.empties() {
                return true;
            }
            return false;
        }
        let previous = to.or(previous).expect("one is there");
        self.at = [previous, at];
        self.delete_selection();
        true
    }

    /// TypingCommand::ForwardDeleteKeyPressed.
    pub fn delete_on(&mut self, to: Option<Spot>) -> bool {
        if !self.is_caret() {
            self.delete_selection();
            return true;
        }
        let Some(at) = self.caret() else {
            return false;
        };
        self.collapses(at);
        let cell = |of: &Self, at: Spot| of.around(at, |draft, id| draft.is_cell(id));
        let Some(next) = self
            .next(at)
            .filter(|next| cell(self, *next) == cell(self, at))
        else {
            return false;
        };
        self.at = [at, to.unwrap_or(next)];
        self.delete_selection();
        true
    }

    /// TypingCommand::MakeEditableRootEmpty.
    fn empties(&mut self) -> bool {
        let host = self.draft.host;
        let kids = self.draft.kids(host);
        let is_line = matches!(kids[..], [one] if self.draft.show(one) == Show::Break);
        if kids.is_empty() || is_line && !self.draft.is_inline_host() {
            return false;
        }
        for kid in kids {
            self.draft.remove(kid, &mut []);
        }
        self.collapses(Spot::Gap(host, None));
        true
    }

    /// Links and tables whose first or last place an end is at are within the selection.
    fn expands(&self, [mut start, mut end]: [Spot; 2]) -> [Spot; 2] {
        let draft = &self.draft;
        let special = |at: Spot, is_first: bool| {
            let edge = |id: Id| match is_first {
                true => draft.start_of(id),
                false => draft.end_of(id),
            };
            self.around(at, |draft, id| {
                let is_one = draft.is(id, &["table"])
                    || draft.is(id, &["a"]) && draft.attribute(id, "href").is_some();
                id != draft.host && is_one && draft.is_same(at, edge(id))
            })
        };
        loop {
            let (first, last) = (special(start, true), special(end, false));
            match (first, last) {
                (None, None) => return [start, end],
                (Some(first), None) if !draft.is_before(draft.behind(first), end) => {
                    return [start, end];
                }
                (None, Some(last)) if !draft.is_before(start, draft.before(last)) => {
                    return [start, end];
                }
                (Some(first), Some(last)) if first != last && draft.is_in(first, last) => {
                    start = draft.before(first);
                }
                (Some(first), Some(last)) if first != last && draft.is_in(last, first) => {
                    end = draft.behind(last);
                }
                _ => {
                    start = first.map_or(start, |id| draft.before(id));
                    end = last.map_or(end, |id| draft.behind(id));
                }
            }
        }
    }

    /// DeleteSelectionCommand.
    pub(super) fn deletes(&mut self, how: Deletes) {
        let given = self.draft.downstream(self.at[1]);
        let is_in_host = self.draft.holder(given) == self.draft.host || self.draft.is_inline_host();
        let [start, end] = match how.expands {
            true => self.expands(self.at),
            false => self.at,
        };
        let draft = &self.draft;
        // InitializeStartEnd: a rule that the selection ends before goes with it.
        let rule = match end {
            Spot::Gap(_, Some(id)) if draft.is(id, &["hr"]) => Some(id),
            _ => None,
        };
        let end = rule.map_or(end, |id| draft.behind(id));
        let mut from = draft.upstream(start);
        let mut to = draft.downstream(end);
        let first = draft.downstream(start);
        let breaks_end = draft.canonical(end).and_then(|end| draft.break_at(end));
        let is_whole = draft.is_start_of_paragraph(start) && draft.is_end_of_paragraph(end);
        let mut wants_line = !is_in_host && is_whole && breaks_end.is_none();
        let cell = |at: Spot| self.around(at, |draft, id| draft.is_cell(id));
        let last_cell = cell(to);
        let merges = how.merges && (last_cell.is_none() || last_cell == cell(from));
        let mut ending = match merges && !draft.is_end_of_paragraph(to) {
            true => to,
            false => first,
        };
        // A `br` that is a line of its own goes, and with it only that.
        let is_line = match (draft.break_at(from), draft.break_at(first)) {
            (Some((id, None)), Some((other, None))) if id == other => {
                draft.is_start_of_paragraph(from) && draft.upstream(end) == draft.behind(id)
            }
            _ => false,
        };
        let starts_empty = !is_line
            && matches!(draft.break_at(from), Some((id, None))
                if draft.is_start_of_paragraph(from)
                    && !(draft.is_start_of_block(from) && draft.is_end_of_block(draft.behind(id))));
        if is_line && let Some((id, None)) = draft.break_at(from) {
            self.draft.remove(id, &mut [&mut ending, &mut to]);
            return self.ends(ending);
        }
        if starts_empty {
            ending = to;
        }
        // SaveTypingStyleState: what is typed in place of it looks as its beginning did.
        let is_of_one = matches!((from, to), (Spot::Text(a, _), Spot::Text(b, _)) if a == b)
            && !is_whole_text(&self.draft, from, to);
        // ShouldNotInheritStyleFrom: what holds no text gives none.
        let is_of_thing = matches!(
            self.draft.goes_on(first),
            Some((Meet::Atom(..) | Meet::Break(_, None), _))
        );
        let kinds = match is_of_thing || self.draft.is_plain_text {
            true => Kinds::new(),
            false => self.kinds_at(first),
        };
        let look = match is_of_one && kinds.is_empty() || is_of_thing || self.draft.is_plain_text {
            true => Styles::new(),
            false => self.look_of_typed(first),
        };
        let mut spaces = [self.space_before(from), self.space_behind(to)];
        // What the end is told by.
        let end_of = rule.unwrap_or(match to {
            Spot::Text(id, _) | Spot::Gap(id, _) => id,
        });
        let rows = [from, to].map(|at| self.around(at, |draft, id| draft.is(id, &["tr"])));
        self.takes_out(
            &mut from,
            &mut to,
            &mut ending,
            &mut spaces,
            &mut wants_line,
        );
        for space in spaces.into_iter().flatten() {
            if let Spot::Text(id, unit) = space
                && self.draft.is_there(id)
                && unit < self.draft.length(id)
                && !self.draft.is_seen(id, unit)
            {
                self.draft.replace(id, unit, 1, &[NO_BREAK_SPACE], &mut []);
            }
        }
        if merges && self.draft.is_there(end_of) {
            self.merges(from, to, &mut ending, starts_empty);
        }
        self.clears_rows(rows, &mut ending);
        if wants_line {
            if how.cleans {
                self.unwraps(&mut ending);
            }
            let line = self.draft.element("br");
            self.draft.insert(line, ending);
            ending = self.draft.before(line);
        }
        self.ends(ending);
        self.typing = self.unlike(look, ending);
        self.kinds = match self.typing.is_empty() {
            true => Kinds::new(),
            false => kinds,
        };
    }

    fn ends(&mut self, ending: Spot) {
        self.balances(ending);
        let at = self.draft.canonical(ending).unwrap_or(ending);
        self.collapses(at);
    }

    /// The space that stands before a place, if it is one that may collapse.
    pub(super) fn space_before(&self, at: Spot) -> Option<Spot> {
        match self.draft.goes_back(at) {
            Some((Meet::Unit(id, unit), before))
                if is_space(self.draft.text(id)[unit as usize]) && self.draft.spaces(id).0 =>
            {
                Some(before)
            }
            _ => None,
        }
    }

    pub(super) fn space_behind(&self, at: Spot) -> Option<Spot> {
        match self.draft.goes_on(at) {
            Some((Meet::Unit(id, unit), _))
                if is_space(self.draft.text(id)[unit as usize]) && self.draft.spaces(id).0 =>
            {
                Some(Spot::Text(id, unit))
            }
            _ => None,
        }
    }

    /// HandleGeneralDelete: the nodes and the parts of texts between two places go.
    fn takes_out(
        &mut self,
        from: &mut Spot,
        to: &mut Spot,
        ending: &mut Spot,
        spaces: &mut [Option<Spot>; 2],
        wants_line: &mut bool,
    ) {
        let blocks = [*from, *to].map(|at| self.draft.block(self.draft.around(at)));
        let mut at = match *from {
            Spot::Text(id, unit) if *to != Spot::Text(id, 0) => {
                let length = self.draft.length(id);
                let end = match *to {
                    Spot::Text(other, end) if other == id => end,
                    _ => length,
                };
                if unit > 0 || end < length {
                    let [first, second] = spaces;
                    let mut places = vec![&mut *from, &mut *to, &mut *ending];
                    places.extend(first.iter_mut().chain(second.iter_mut()));
                    self.draft.replace(id, unit, end - unit, &[], &mut places);
                    if matches!(*to, Spot::Text(other, _) if other == id) {
                        return;
                    }
                    self.after(id)
                } else {
                    Some(id)
                }
            }
            Spot::Text(id, _) => Some(id),
            Spot::Gap(parent, None) => self.after(parent),
            Spot::Gap(_, next) => next,
        };
        while let Some(id) = at {
            let is_last = match *to {
                Spot::Text(of, _) => of == id,
                Spot::Gap(_, Some(next)) if next == id => break,
                _ => false,
            };
            let holder = self.draft.holder(*to);
            let holds = holder != id && self.draft.is_in(holder, id) || holder == id && !is_last;
            // Whether nothing of it is behind the end.
            let is_whole = match is_last {
                true => matches!(*to, Spot::Text(_, unit) if unit == self.draft.length(id)),
                false => !holds || self.ends_with(id, *to),
            };
            if !is_whole {
                if is_last {
                    if let Spot::Text(_, unit) = *to {
                        let [first, second] = spaces;
                        let mut places = vec![&mut *from, &mut *to, &mut *ending];
                        places.extend(first.iter_mut().chain(second.iter_mut()));
                        self.draft.replace(id, 0, unit, &[], &mut places);
                    }
                    break;
                }
                at = self.draft.first(id);
                if at.is_none() {
                    break;
                }
                continue;
            }
            let next = match is_last || holds {
                true => None,
                false => self.after(id),
            };
            if blocks[0] == id && self.has_line_before(id)
                || blocks[1] == id && self.has_line_behind(id)
            {
                *wants_line = true;
            }
            let [first, second] = spaces;
            let mut places = vec![&mut *from, &mut *to, &mut *ending];
            places.extend(first.iter_mut().chain(second.iter_mut()));
            if self.draft.is_of_table(id) {
                for kid in self.draft.kids(id) {
                    self.draft.remove(kid, &mut places);
                }
                if self.draft.is_cell(id) && !self.has_height(id) {
                    let line = self.draft.element("br");
                    self.draft.insert(line, Spot::Gap(id, None));
                }
            } else {
                let parent = self.draft.parent(id).expect("it is in the host");
                self.draft.remove(id, &mut places);
                self.prunes_inline(parent, &mut places);
            }
            at = next.filter(|id| self.draft.is_there(*id));
        }
    }

    /// Whether a cell with nothing in it is as high as another of its row.
    fn has_height(&self, cell: Id) -> bool {
        let row = self
            .draft
            .parent(cell)
            .filter(|id| self.draft.is(*id, &["tr"]));
        let kids = row.map_or(Vec::new(), |row| self.draft.kids(row));
        kids.into_iter().any(|id| {
            self.draft.is_cell(id) && !self.draft.is_start_of_block(self.draft.end_of(id))
        })
    }

    /// An inline box that has nothing any more goes.
    fn prunes_inline(&mut self, from: Id, places: &mut [&mut Spot]) {
        let mut at = from;
        while at != self.draft.host
            && self.draft.first(at).is_none()
            && self.draft.show(at) == Show::Inline
        {
            let parent = self.draft.parent(at).expect("it is below the host");
            self.draft.remove(at, places);
            at = parent;
        }
    }

    /// The node behind one and all that is in it, in the order of the tree.
    pub fn after(&self, id: Id) -> Option<Id> {
        let mut path = self.draft.path(id);
        path.pop();
        path.into_iter().find_map(|id| self.draft.next(id))
    }

    /// Whether a place is the last in a node.
    fn ends_with(&self, id: Id, at: Spot) -> bool {
        let draft = &self.draft;
        let mut at = at;
        loop {
            at = match at {
                Spot::Text(of, unit) if unit == draft.length(of) => draft.behind(of),
                Spot::Gap(of, None) if of == id => return true,
                Spot::Gap(of, None) => draft.behind(of),
                _ => return false,
            };
        }
    }

    /// Whether a text of the parent stands beside a block that goes, so that the line there has to stay.
    fn has_line_before(&self, id: Id) -> bool {
        let before = self.draft.goes_back(self.draft.before(id));
        matches!(before, Some((Meet::Unit(..) | Meet::Atom(_, false), _)))
    }

    fn has_line_behind(&self, id: Id) -> bool {
        let behind = self.draft.goes_on(self.draft.behind(id));
        matches!(behind, Some((Meet::Unit(..) | Meet::Atom(_, false), _)))
    }

    /// RemovePreviouslySelectedEmptyTableRows.
    fn clears_rows(&mut self, [first, last]: [Option<Id>; 2], ending: &mut Spot) {
        if first == last {
            return;
        }
        let is_bare = |of: &Self, row: Id| {
            let cells = of.draft.kids(row);
            cells.iter().all(|id| {
                !of.draft.is_cell(*id)
                    || of.draft.is_start_of_block(of.draft.end_of(*id))
                    || matches!(of.draft.kids(*id)[..], [one] if of.draft.show(one) == Show::Break)
            })
        };
        let there = |of: &Self, id: Option<Id>| id.filter(|id| of.draft.is_there(*id));
        let mut rows = Vec::new();
        if let Some(last) = there(self, last) {
            let before =
                std::iter::successors(self.draft.previous(last), |id| self.draft.previous(*id));
            rows.extend(before.take_while(|id| Some(*id) != first));
            rows.push(last);
        }
        if let Some(first) = there(self, first) {
            let behind = std::iter::successors(self.draft.next(first), |id| self.draft.next(*id));
            // The two walks meet where both rows are left.
            let behind = behind.take_while(|id| Some(*id) != last);
            let known: HashSet<Id> = rows.iter().copied().collect();
            rows.extend(behind.filter(|id| !known.contains(id)));
        }
        for row in rows {
            let is_at = self.draft.is_in(self.draft.holder(*ending), row);
            if self.draft.is(row, &["tr"]) && is_bare(self, row) && !is_at {
                self.draft.remove(row, &mut [ending]);
            }
        }
    }

    /// RemoveRedundantBlocks: a `div` without attributes that is the only thing in what it is in goes, and leaves what it has.
    fn unwraps(&mut self, at: &mut Spot) {
        let mut id = self.draft.around(*at);
        while id != self.draft.host {
            let parent = self.draft.parent(id).expect("it is below the host");
            let is_bare = self.draft.is(id, &["div"])
                && self.draft.is_plain(id)
                && self.draft.first(parent) == self.draft.last(parent)
                && !self.draft.is_cell(parent);
            if is_bare {
                self.draft.unwrap(id, &mut [at]);
            }
            id = parent;
        }
    }

    /// DeleteSelectionCommand::MergeParagraphs, from the end of what is left before to the start of what is left behind it.
    fn merges(&mut self, from: Spot, to: Spot, ending: &mut Spot, starts_empty: bool) {
        if from == to || !self.draft.is_before(from, to) {
            return;
        }
        let Some(mut origin) = self.draft.canonical(to) else {
            return;
        };
        let around = self.draft.block(self.draft.holder(from));
        let target = self.draft.canonical(from);
        let is_gone = target.is_none_or(|at| {
            let holder = self.draft.holder(at);
            !self.draft.is_in(holder, around)
                || holder == around && self.draft.first(holder).is_none()
        });
        let is_other = target.is_some_and(|at| !self.draft.is_same(at, origin));
        let mut line = None;
        if is_gone || starts_empty && is_other {
            let new = self.draft.element("br");
            self.draft.insert(new, from);
            line = Some(new);
            origin = self.draft.canonical(to).unwrap_or(origin);
        }
        let target = match line {
            Some(line) => self.draft.before(line),
            None => target.expect("it is in its block"),
        };
        if self.draft.is_same(target, origin) {
            return;
        }
        let [start, end] = self.draft.paragraph(origin);
        if self.draft.is_same(start, self.draft.paragraph(target)[0]) {
            return;
        }
        let lists = [target, origin].map(|at| {
            let item = self.around(at, |draft, id| draft.is_item(id))?;
            self.draft
                .parent(item)
                .filter(|list| self.draft.is_list(*list))
        });
        if let [Some(first), Some(second)] = lists
            && self.are_one_list(first, second)
        {
            for kid in self.draft.kids(second) {
                self.draft.remove(kid, &mut []);
                self.draft.insert(kid, Spot::Gap(first, None));
            }
            self.draft.remove(second, &mut []);
            *ending = target;
            return;
        }
        // The one above is empty, and the one below stands further in, as an item of a list does: that stays.
        if !starts_empty
            && self.draft.is_start_of_paragraph(target)
            && self.depth(origin) > self.depth(target)
            && let Some((id, None)) = self.draft.break_at(target)
        {
            let parent = self.draft.parent(id).expect("it is in the host");
            let mut at = origin;
            self.draft.remove(id, &mut [&mut at]);
            self.draft.prune(parent, &mut [&mut at]);
            *ending = at;
            return;
        }
        let is_apart = matches!(self.draft.goes_on(origin), Some((Meet::Atom(_, true), _)));
        if is_apart && !self.draft.is_start_of_paragraph(target) {
            *ending = from;
            return;
        }
        [*ending, _] = self.moves([start, end], target);
    }

    /// How far in the lines of a place stand: the lists and the quotations around it.
    fn depth(&self, at: Spot) -> usize {
        let path = self.draft.path(self.draft.holder(at));
        path.into_iter()
            .filter(|id| self.draft.is(*id, &["ul", "ol", "blockquote", "dd"]))
            .count()
    }

    /// Blink's CanMergeLists: two lists of one kind with nothing between.
    fn are_one_list(&self, first: Id, second: Id) -> bool {
        let draft = &self.draft;
        let is_alike = [["ul"], ["ol"]]
            .iter()
            .any(|name| draft.is(first, name) && draft.is(second, name));
        first != second
            && is_alike
            && !draft.is_in(first, second)
            && !draft.is_in(second, first)
            && draft.is_same(draft.end_of(first), draft.behind(first))
            && match draft.goes_on(draft.behind(first)) {
                Some((Meet::Into(id), _)) => id == second,
                _ => false,
            }
    }

    /// The gap at a place among what is directly in a block around it: what holds the place is split where it is in the middle, and these places
    /// go with what is parted.
    pub(super) fn splits_to(
        &mut self,
        at: Spot,
        block: Id,
        places: &mut [&mut Spot],
    ) -> Option<Id> {
        let mut at = at;
        loop {
            at = match at {
                Spot::Text(id, 0) => self.draft.before(id),
                Spot::Text(id, unit) if unit == self.draft.length(id) => self.draft.behind(id),
                Spot::Text(id, unit) => {
                    self.draft.split_text(id, unit, places);
                    self.draft.before(id)
                }
                Spot::Gap(id, next) if id == block => return next,
                Spot::Gap(id, None) => self.draft.behind(id),
                Spot::Gap(id, next) if next == self.draft.first(id) => self.draft.before(id),
                Spot::Gap(id, next) => {
                    self.draft.split_element(id, next);
                    self.draft.before(id)
                }
            };
        }
    }

    /// CompositeEditCommand::MoveParagraph: what is between two places of a paragraph goes to another. From where to where it is then.
    pub(super) fn moves(&mut self, [start, end]: [Spot; 2], target: Spot) -> [Spot; 2] {
        let block = self.draft.block(self.draft.around(start));
        let look = self.look(start);
        // While the block is where it was.
        let to_block = self.draft.block(self.draft.around(target));
        let mut spaces = Spaces {
            own: None,
            outer: None,
            is_alike: self.has_same_spaces(block, self.draft.around(target)),
        };
        let (mut before, mut after) = (self.previous(start), self.next(end));
        // The two ends, and what else is told of by its place, may be in one text.
        let (mut target, mut from, mut to) = (target, start, end);
        let mut places: Vec<&mut Spot> = vec![&mut target, &mut from, &mut to];
        places.extend(before.iter_mut().chain(after.iter_mut()));
        let stop = self.splits_to(end, block, &mut places);
        let start = *places[1];
        let first = self.splits_to(start, block, &mut places);
        let line = self.draft.break_at(to);
        let mut all = Vec::new();
        let mut at = first;
        while let Some(id) = at
            && at != stop
        {
            all.push(id);
            at = self.draft.next(id);
        }
        // What does not show before the paragraph stays, or goes where it begins the block.
        let is_unseen = |of: &Self, id: Id| of.draft.show(id) == Show::Nothing;
        let shown = all.iter().position(|id| !is_unseen(self, *id));
        all.drain(..shown.unwrap_or(0));
        // HighestAncestorToWrapMarkup: an element around all of it stays behind, but for those that stand for a look.
        const LOOKS: [&str; 8] = ["u", "s", "strike", "i", "em", "b", "strong", "a"];
        let mut wraps: Vec<Id> = Vec::new();
        while let [one] = all[..]
            && self.draft.is_element(one)
            && self.draft.show(one) == Show::Inline
            && !self.draft.is(one, &LOOKS)
            && self.draft.first(one).is_some()
        {
            wraps.insert(0, one);
            all = self.draft.kids(one);
        }
        let first = wraps.last().or(all.first());
        let first = first.and_then(|id| self.draft.previous(*id));
        let ahead: Vec<Id> = std::iter::successors(first, |id| self.draft.previous(*id)).collect();
        if ahead.iter().all(|id| is_unseen(self, *id)) {
            for id in ahead {
                self.draft.remove(id, &mut []);
            }
        }
        let mut places: Vec<&mut Spot> = vec![&mut target];
        places.extend(before.iter_mut().chain(after.iter_mut()));
        let says = self.says_around(&wraps, block, to_block);
        let innermost = wraps.first().copied().unwrap_or(block);
        spaces.own = self.spaces_of(innermost, to_block);
        spaces.outer = self.spaces_of_host(innermost, to_block);
        for id in all.iter().chain(wraps.last()) {
            self.draft.remove(*id, &mut places);
        }
        match line {
            // It went with what was moved.
            Some((id, None)) if !self.draft.is_there(id) => {}
            Some((id, None)) => {
                let parent = self.draft.parent(id).expect("it is in the host");
                self.draft.remove(id, &mut places);
                self.prunes_inline(parent, &mut places);
            }
            Some((id, Some(unit))) => self.draft.replace(id, unit, 1, &[], &mut places),
            None => {}
        }
        if line.is_none() {
            let mut at = Spot::Gap(block, stop);
            let is_bare =
                self.draft.is_start_of_paragraph(at) && self.draft.is_end_of_paragraph(at);
            if is_bare {
                let mut places: Vec<&mut Spot> = vec![&mut target];
                places.extend(before.iter_mut().chain(after.iter_mut()));
                self.unwraps_for(&mut at, &mut places);
                // What is left there and is not seen goes with it.
                let left = self.draft.holder(at);
                let holds = |of: &Spot| self.draft.is_in(self.draft.holder(*of), left);
                if left != self.draft.host
                    && self.draft.is_block(left)
                    && !self.draft.is_of_table(left)
                    && self.draft.is_start_of_block(self.draft.end_of(left))
                    && !holds(places[0])
                {
                    for kid in self.draft.kids(left) {
                        self.draft.remove(kid, &mut places);
                    }
                }
                self.draft.prune(left, &mut places);
            }
        }
        if self.draft.is_there(block) {
            let mut places: Vec<&mut Spot> = vec![&mut target];
            places.extend(before.iter_mut().chain(after.iter_mut()));
            self.draft.prune(block, &mut places);
        }
        // InsertPlaceholderBrIfPruningCollapsed: what stood on either side of the paragraph is not one line now.
        let before = before.filter(|at| self.draft.is_there(self.draft.holder(*at)));
        if let Some(before) = before.and_then(|at| self.draft.canonical(at)) {
            let is_inside = !self.draft.is_start_of_paragraph(before)
                && !self.draft.is_end_of_paragraph(before);
            let is_one = after.is_some_and(|after| {
                self.draft.is_there(self.draft.holder(after)) && self.draft.is_same(before, after)
            });
            if is_inside || is_one {
                let new = self.draft.element("br");
                self.draft.insert(new, before);
            }
        }
        self.arrives(&all, (innermost, says, &look, &spaces), target)
    }

    fn unwraps_for(&mut self, at: &mut Spot, places: &mut [&mut Spot]) {
        let mut id = self.draft.around(*at);
        while id != self.draft.host {
            let parent = self.draft.parent(id).expect("it is below the host");
            let is_bare = self.draft.is(id, &["div"])
                && self.draft.is_plain(id)
                && self.draft.first(parent) == self.draft.last(parent)
                && !self.draft.is_cell(parent);
            if is_bare {
                // Chrome's places of the paragraphs beside it are behind the element then, since its nodes go out one by one.
                let behind = self.draft.behind(id);
                for place in places.iter_mut().skip(1) {
                    if self.draft.is_in(self.draft.holder(**place), id) {
                        **place = behind;
                    }
                }
                *at = Spot::Gap(parent, self.draft.next(id));
                self.draft.unwrap(id, places);
            }
            id = parent;
        }
    }

    /// The nodes stand at the end of the paragraph that the place is in, and look as they did in the block that they come from.
    fn arrives(
        &mut self,
        all: &[Id],
        (from, says, look, spaces): (Id, Says, &Styles, &Spaces),
        target: Spot,
    ) -> [Spot; 2] {
        let line = self
            .draft
            .break_at(target)
            .filter(|(id, unit)| self.draft.holds_open(*id, *unit));
        let block = self.draft.block(self.draft.around(target));
        // In an element that gives them the look that they had they stay in that.
        let is_alike = self.look_around(target).is_some()
            && spaces.is_alike
            && self.unlike(look.clone(), target).is_empty()
            && all
                .iter()
                .all(|id| self.draft.show(*id) != Show::Block && !self.draft.gives_look(*id));
        let gap = match is_alike {
            true => self.gap_at(target),
            false => Spot::Gap(block, self.splits_to(target, block, &mut [])),
        };
        // What it would not have there.
        let to = self.draft.around(gap);
        let says = says.into_iter();
        let says = says.filter(|(name, value)| self.draft.is_new_to(name, value, [from, to]));
        let says = says.map(|(name, value)| format!("{name}: {value};"));
        let says: Vec<String> = says.chain(spaces.own.clone()).collect();
        let style = (!says.is_empty()).then(|| says.join(" "));
        let came: Vec<Id> = all.iter().flat_map(|id| self.elements(*id, *id)).collect();
        for id in came {
            self.draft.rewrites(id);
        }
        let mut last = None;
        for id in all {
            let id = *id;
            let style_says = |of: &Self| of.draft.attribute(id, "style");
            let has_own = style_says(self).is_some_and(|says| says.contains("white-space"));
            if let Some(outer) = spaces.outer.as_ref().filter(|_| !has_own) {
                let around = self.draft.element("span");
                self.draft.insert(around, gap);
                self.draft.says(around, "style", Some(outer.clone()));
                self.draft.insert(id, Spot::Gap(around, None));
            } else if let Some(style) = &style {
                self.draft.insert(id, gap);
                self.declares_for(id, style);
            } else {
                self.draft.insert(id, gap);
                self.undresses_span(id);
            }
            last = Some(id);
        }
        let mut ending = target;
        let mut behind = last.map(|last| self.draft.end_of_content(self.draft.deepest(last)));
        if let Some(first) = all.first().copied() {
            if let Spot::Text(id, unit) = target
                && !self.keeps_texts
                && self.draft.is_text(first)
                && self.draft.previous(first) == Some(id)
            {
                debug_assert_eq!(
                    unit,
                    self.draft.length(id),
                    "a paragraph is joined at its end"
                );
                let more = self.draft.text(first);
                self.draft.replace(id, unit, 0, &more, &mut []);
                self.draft.remove(first, &mut []);
                if last == Some(first) {
                    behind = Some(Spot::Text(id, unit + more.len() as u32));
                }
            } else if matches!(target, Spot::Gap(..)) {
                ending = self.draft.start_of(first);
            }
        }
        if !self.keeps_texts
            && let [one] = all[..]
            && let Some(next) = self.draft.next(one).filter(|_| self.draft.is_text(one))
            && self.draft.is_text(next)
        {
            let (own, more) = (self.draft.length(one), self.draft.text(next));
            self.draft.replace(one, own, 0, &more, &mut []);
            self.draft.remove(next, &mut []);
        }
        self.closes(line.filter(|_| !all.is_empty()));
        [ending, behind.unwrap_or(ending)]
    }

    /// The gap at a place, in whatever that is in: a text is parted there.
    fn gap_at(&mut self, at: Spot) -> Spot {
        match at {
            Spot::Text(id, 0) => self.draft.before(id),
            Spot::Text(id, unit) if unit == self.draft.length(id) => self.draft.behind(id),
            Spot::Text(id, unit) => {
                self.draft.split_text(id, unit, &mut []);
                self.draft.before(id)
            }
            at => at,
        }
    }

    /// CreateWrappingStyleForSerialization: what the texts of a block have by the `style` and the names of the elements around them, the innermost
    /// first.
    fn says_around(&self, inner: &[Id], from: Id, to: Id) -> Says {
        let mut found = Says::new();
        if from == to && inner.is_empty() {
            return found;
        }
        for id in inner.iter().copied().chain(self.draft.path(from)) {
            for (name, value) in self.draft.says_of_text(id) {
                match found.iter_mut().find(|of| of.0 == name) {
                    None => found.push((name, value)),
                    Some(of) if name == Prop::Lines.name() => {
                        if !lines(&of.1).any(|line| line == value) {
                            of.1 = format!("{} {value}", of.1);
                        }
                    }
                    Some(_) => {}
                }
            }
        }
        let place = |name: &str| TEXT_PROPS.iter().position(|of| *of == name);
        found.sort_by_key(|of| place(of.0).unwrap_or(TEXT_PROPS.len()));
        found
    }

    /// An inline node has declarations of its own, or a `span` around it that has them where it is a text.
    fn declares_for(&mut self, id: Id, style: &str) {
        if self.draft.is_text(id) {
            let around = self.draft.element("span");
            self.draft.insert(around, self.draft.before(id));
            self.draft.says(around, "style", Some(style.to_owned()));
            self.draft.remove(id, &mut []);
            self.draft.insert(id, Spot::Gap(around, None));
        } else if self.draft.show(id) == Show::Inline {
            let own = self.draft.attribute(id, "style");
            let own = own.filter(|own| !own.is_empty());
            let all = own.map_or_else(|| style.to_owned(), |own| self.draft.over(style, &own));
            self.draft.says(id, "style", Some(all));
        }
    }

    /// RemoveRedundantStylesAndKeepStyleSpanInline: a `span` that is there for its style goes where elements are in it, which have that then.
    fn undresses_span(&mut self, id: Id) {
        let names = self.draft.attribute_names(id);
        let kids = self.draft.kids(id);
        if !self.draft.is(id, &["span"])
            || names != ["style"]
            || kids.iter().all(|id| self.draft.is_text(*id))
        {
            return;
        }
        let style = self.draft.attribute(id, "style").expect("it has one");
        self.draft.unwrap(id, &mut []);
        for kid in kids {
            self.declares_for(kid, &style);
        }
    }

    /// How the spaces and the lines of an element's texts are kept: the two halves of `white-space`.
    fn spaces_in(&self, id: Id) -> Option<[String; 2]> {
        let style = self.draft.computed(id)?;
        Some(["white-space-collapse", "text-wrap-mode"].map(|name| word(&style, name).to_owned()))
    }

    fn has_same_spaces(&self, one: Id, other: Id) -> bool {
        self.spaces_in(one) == self.spaces_in(other)
    }

    /// What spaces a text of the host itself has, where they are something else in the block that it goes to.
    fn spaces_of_host(&self, from: Id, to: Id) -> Option<String> {
        let own = self.spaces_in(from)?;
        let is_plain = own[0] == "collapse" && own[1] == "wrap";
        // As in Chrome 159 a `pre` itself gives them its own.
        let is_pre = self.draft.is(to, &["pre"]);
        let is_one = from == self.draft.host && from != to && is_plain && !is_pre;
        (is_one && !self.has_same_spaces(from, to)).then(|| "white-space: normal".to_owned())
    }

    /// What spaces are in a block by what a page says of it or of one around it, where they are something else in the other: `pre` alone says
    /// nothing, as its name goes with what is in it.
    fn spaces_of(&self, from: Id, to: Id) -> Option<String> {
        let draft = &self.draft;
        if self.has_same_spaces(from, to) {
            return None;
        }
        let own = self.spaces_in(from)?;
        let says = |id: Id| {
            let own = draft.attribute(id, "style");
            let parent = draft.parent(id);
            own.is_some_and(|own| own.contains("white-space"))
                || !parent.is_some_and(|parent| self.has_same_spaces(id, parent))
        };
        let by = std::iter::successors(Some(from), |id| draft.parent(*id)).find(|id| says(*id))?;
        if draft.is(by, &["pre", "listing", "xmp"]) || draft.is_in(to, by) {
            return None;
        }
        let word = match [&own[0][..], &own[1][..]] {
            ["collapse", "wrap"] => "normal",
            ["collapse", _] => "nowrap",
            ["preserve-breaks", "wrap"] => "pre-line",
            ["preserve", "wrap"] => "pre-wrap",
            ["preserve", _] => "pre",
            _ => return None,
        };
        Some(format!("white-space: {word};"))
    }

    /// ShouldUseBreakElement: a `br`, or a line feed in what keeps those or has no elements, but for a `pre`.
    fn line_break(&mut self, at: Spot) -> Id {
        let holder = self.draft.holder(at);
        let keeps_feeds = self.draft.spaces(holder).1;
        let is_in_pre = self
            .around(at, |draft, id| draft.is(id, &["pre"]))
            .is_some();
        if is_in_pre || !self.draft.is_plain_text && !keeps_feeds {
            return self.draft.element("br");
        }
        let new = self.draft.make(New::Text);
        self.draft.replace(new, 0, 0, &[0x0A], &mut []);
        new
    }

    /// InsertLineBreakCommand.
    pub fn insert_line_break(&mut self) {
        if !self.is_caret() {
            self.deletes(WHOLE);
        }
        let Some(at) = self.caret() else {
            return;
        };
        let at = self.beside_link(at);
        let mut new = self.line_break(at);
        let is_last = self.draft.is_end_of_paragraph(at) && self.draft.break_at(at).is_none();
        if is_last {
            let is_beside = matches!(self.draft.goes_back(at), Some((Meet::Atom(_, true), _)));
            self.draft.insert(new, at);
            if !is_beside {
                let more = self.line_break(at);
                self.draft.insert(more, self.draft.behind(new));
                new = more;
            }
            return self.collapses(match self.draft.is_text(new) {
                true => Spot::Text(new, 0),
                false => self.draft.before(new),
            });
        }
        self.draft.insert(new, at);
        let mut to = self.draft.behind(new);
        if let Spot::Gap(_, Some(next)) = to
            && self.draft.is_text(next)
        {
            let start = Spot::Text(next, 0);
            if self.draft.length(next) > 0 && !self.draft.is_seen(next, 0) {
                // The spaces that the break has collapse are one that is kept.
                let text = self.draft.text(next);
                let count = text.iter().take_while(|unit| is_space(**unit)).count() as u32;
                if self.draft.spaces(next).0 {
                    self.draft
                        .replace(next, 0, count, &[NO_BREAK_SPACE], &mut []);
                }
            }
            to = start;
        }
        self.collapses(to);
        self.balances(to);
    }

    pub(super) fn paragraph_element(&mut self) -> Id {
        self.draft.element(self.separator.name())
    }

    /// An element with an empty line, at a place.
    fn empty_line(&mut self, id: Id) {
        let line = self.draft.element("br");
        self.draft.insert(line, Spot::Gap(id, None));
    }

    /// CompositeEditCommand::BreakOutOfEmptyListItem: an item with nothing in it is a paragraph behind its list. Whether it was one.
    fn breaks_out_of_item(&mut self, at: Spot) -> bool {
        let draft = &self.draft;
        let is_empty = draft.is_start_of_paragraph(at) && draft.is_end_of_paragraph(at);
        let item = self.around(at, |draft, id| {
            draft.is_item(id)
                || draft.is_block(id) && draft.parent(id).is_some_and(|id| draft.is_list(id))
        });
        let Some(item) = item.filter(|item| {
            is_empty
                && *item != draft.host
                && draft.is_start_of_block(at)
                && draft.is_same(at, draft.start_of(*item))
                && draft.is_same(at, draft.end_of(*item))
        }) else {
            return false;
        };
        let Some(list) = draft
            .parent(item)
            .filter(|id| draft.is_list(*id) && *id != draft.host)
        else {
            return false;
        };
        let around = draft.parent(list).expect("it is below the host");
        let mut new = None;
        if draft.is_item(around) && around != draft.host {
            if draft.is_same(draft.end_of(around), draft.end_of(list)) {
                self.draft.split_element(around, Some(list));
                self.draft.unwrap(around, &mut []);
                new = Some(self.draft.element("li"));
            }
        } else if draft.is_list(around) {
            new = Some(self.draft.element("li"));
        }
        let new = match new {
            Some(new) => new,
            None => self.paragraph_element(),
        };
        let beside = |of: &Self, is_on: bool| {
            let mut at = item;
            loop {
                let next = match is_on {
                    true => of.draft.next(at),
                    false => of.draft.previous(at),
                }?;
                if of.draft.is_element(next) {
                    return Some(next);
                }
                at = next;
            }
        };
        let (previous, next) = (beside(self, false), beside(self, true));
        if next.is_some() {
            if previous.is_some() {
                self.draft.split_element(list, Some(item));
            }
            self.draft.insert(new, self.draft.before(list));
            self.draft.remove(item, &mut []);
        } else {
            self.draft.insert(new, self.draft.behind(list));
            self.draft
                .remove(if previous.is_some() { item } else { list }, &mut []);
        }
        self.empty_line(new);
        self.collapses(self.draft.start_of(new));
        true
    }

    /// The elements between a node and a block around it, the nearest first.
    fn between(&self, from: Spot, block: Id) -> Vec<Id> {
        let path = self.draft.path(self.draft.around(from)).into_iter();
        // GetAncestorsInsideBlock: beside a link the element that has it is where the place is, and none around it.
        let is_beside = |id: Id| self.draft.is(id, &["a"]);
        let skipped = match from {
            Spot::Gap(id, next) => {
                let beside = match next {
                    Some(next) => self.draft.previous(next),
                    None => self.draft.last(id),
                };
                usize::from([next, beside].into_iter().flatten().any(is_beside))
            }
            Spot::Text(..) => 0,
        };
        let path = path.take_while(|id| *id != block);
        path.skip(skipped).collect()
    }

    /// The same elements once more, one in the other, in a new block. The innermost.
    fn copies(&mut self, all: &[Id], into: Id) -> Id {
        let mut parent = into;
        for id in all.iter().rev() {
            let new = self.draft.copy(*id);
            self.draft.insert(new, Spot::Gap(parent, None));
            self.draft.says(new, "id", None);
            parent = new;
        }
        parent
    }

    /// InsertParagraphSeparatorCommand.
    pub fn insert_paragraph(&mut self) {
        self.insert_paragraph_of(false);
    }

    /// The same. `is_plain`: the new one is none like that around it.
    pub(super) fn insert_paragraph_of(&mut self, is_plain: bool) {
        if !self.is_caret() {
            self.deletes(WHOLE);
        }
        let Some(at) = self.caret() else {
            return;
        };
        let host = self.draft.host;
        let block = self.draft.block(self.draft.around(at));
        let item = self.around(at, |draft, id| {
            let is_list = |id| draft.is_list(id) || draft.is(id, &["dl"]);
            id != host && draft.parent(id).is_some_and(is_list)
        });
        let is_apart = matches!(self.draft.goes_back(at), Some((Meet::Atom(id, true), _)) if self.draft.is(id, &["hr"]));
        let is_line = self.is_of_phrases(host)
            || item.is_some_and(|id| !self.draft.is_block(id))
            || self.draft.is_cell(block)
            || self.draft.is(block, &["form", "pre", "caption"])
            || is_apart;
        if is_line {
            return self.insert_line_break();
        }
        let beside = self.beside_link(at);
        let is_beside = beside != at;
        let at = beside;
        if self.breaks_out_of_item(at) {
            return;
        }
        let is_at_edge = self.draft.is_start_of_paragraph(at) || self.draft.is_end_of_paragraph(at);
        if is_at_edge
            && !self.draft.is(block, &["h1", "h2", "h3", "h4", "h5"])
            && !self.draft.is_plain_text
        {
            self.typing = merged(self.look(at), std::mem::take(&mut self.typing));
            self.kinds.clear();
        }
        // As in Chrome 159 a last line behind a link begins without its look.
        if is_beside && self.draft.is_end_of_block(at) {
            self.typing.clear();
        }
        self.breaks(at, block, item, is_plain);
        let typing = std::mem::take(&mut self.typing);
        self.typing = self.unlike(typing, self.at[0]);
    }

    /// The rest of it, in a block that has paragraphs.
    fn breaks(&mut self, at: Spot, block: Id, item: Option<Id>, is_plain: bool) {
        let host = self.draft.host;
        let is_nested = block == host;
        let is_heading = self.draft.is(block, &["h1", "h2", "h3", "h4", "h5"]);
        let is_last = self.draft.is_end_of_block(at);
        let is_first = self.draft.is_start_of_block(at);
        let new = match is_nested || is_plain || is_heading && is_last {
            true => self.paragraph_element(),
            false => self.draft.copy(block),
        };
        let own_item = item.filter(|id| *id != block);
        if is_last {
            if is_nested {
                if is_first && self.draft.break_at(at).is_none() {
                    let more = self.paragraph_element();
                    self.draft.insert(more, Spot::Gap(block, None));
                    self.empty_line(more);
                }
                self.draft.insert(new, Spot::Gap(block, None));
            } else if let Some(item) = own_item {
                let around = self.draft.copy(item);
                self.draft.insert(around, self.draft.behind(item));
                self.draft.insert(new, Spot::Gap(around, None));
            } else {
                let mut beside = block;
                // An outer `div` that has nothing behind this one is the paragraph as well.
                if self.draft.is(new, &["div"]) {
                    while self.draft.next(beside).is_none()
                        && let Some(parent) = self.draft.parent(beside)
                        && parent != host
                        && self.draft.is(parent, &["div"])
                        && self.draft.is_plain(parent)
                    {
                        beside = parent;
                    }
                }
                self.draft.insert(new, self.draft.behind(beside));
            }
            let all = self.between(at, block);
            let inner = self.copies(&all, new);
            self.empty_line(inner);
            return self.collapses(self.draft.start_of(inner));
        }
        let is_beside = matches!(self.draft.goes_back(at), Some((Meet::Out(_), _)));
        if is_first || is_beside {
            let reference = match (is_first, is_nested) {
                (true, false) => match own_item {
                    Some(item) => {
                        let around = self.draft.copy(item);
                        self.draft.insert(around, self.draft.before(item));
                        self.draft.insert(new, Spot::Gap(around, None));
                        None
                    }
                    None => Some(block),
                },
                (true, true) => self.draft.first(block),
                (false, _) => match at {
                    Spot::Gap(id, next) if id == block => next,
                    _ => self.between(at, block).last().copied().or(match at {
                        Spot::Text(id, _) => Some(id),
                        Spot::Gap(_, next) => next,
                    }),
                },
            };
            if let Some(reference) = reference {
                self.draft.insert(new, self.draft.before(reference));
            }
            let at = self.beside_link(self.draft.downstream(at));
            let all = self.between(at, block);
            let inner = self.copies(&all, new);
            self.empty_line(inner);
            return self.collapses(at);
        }
        if self.draft.is_start_of_paragraph(at) {
            let line = self.draft.element("br");
            self.draft.insert(line, at);
            // Another empty line is all that there is to do before one.
            let behind = self.draft.behind(line);
            let found = self.draft.canonical(behind);
            if matches!(
                found.and_then(|at| self.draft.break_at(at)),
                Some((_, None))
            ) {
                return self.collapses(behind);
            }
        }
        self.splits(at, block, new, own_item, is_nested);
    }

    /// The rest of it: what is behind the place goes into the new block.
    fn splits(&mut self, at: Spot, block: Id, new: Id, item: Option<Id>, is_nested: bool) {
        let at = self.draft.downstream(at);
        if let Some(Spot::Text(id, unit)) = self.space_before(at) {
            self.draft.replace(id, unit, 1, &[NO_BREAK_SPACE], &mut []);
        }
        let first = self.splits_to(at, block, &mut []);
        let mut rest = Vec::new();
        let mut next = first;
        while let Some(id) = next {
            rest.push(id);
            next = self.draft.next(id);
        }
        if is_nested {
            self.draft.insert(new, Spot::Gap(block, first));
        } else if let Some(item) = item {
            let around = self.draft.copy(item);
            self.draft.insert(around, self.draft.behind(item));
            self.draft.insert(new, Spot::Gap(around, None));
        } else {
            self.draft.insert(new, self.draft.behind(block));
        }
        for id in rest {
            self.draft.remove(id, &mut []);
            self.draft.insert(id, Spot::Gap(new, None));
        }
        let at = self.draft.downstream(self.draft.start_of(new));
        let mut start = self.first_text(new);
        if let Some(Spot::Text(id, _)) = start
            && self.draft.length(id) > 0
            && !self.draft.is_seen(id, 0)
        {
            let text = self.draft.text(id);
            let count = text.iter().take_while(|unit| is_space(**unit)).count() as u32;
            self.draft.replace(id, 0, count, &[NO_BREAK_SPACE], &mut []);
            start = Some(Spot::Text(id, 0));
        }
        self.collapses(start.unwrap_or(at));
    }

    /// The text that a block begins with.
    fn first_text(&self, id: Id) -> Option<Spot> {
        let mut at = self.draft.first(id)?;
        loop {
            if self.draft.is_text(at) {
                return Some(Spot::Text(at, 0));
            }
            if self.draft.show(at) != Show::Inline {
                return None;
            }
            at = self.draft.first(at)?;
        }
    }

    /// Whether a host is an element that holds no paragraphs, so that Enter breaks the line there.
    fn is_of_phrases(&self, host: Id) -> bool {
        const NAMES: [&str; 46] = [
            "a", "abbr", "area", "audio", "b", "bdi", "bdo", "br", "button", "canvas", "cite",
            "code", "data", "datalist", "del", "dfn", "em", "embed", "i", "iframe", "img", "input",
            "ins", "kbd", "label", "map", "mark", "meter", "noscript", "object", "output",
            "picture", "progress", "q", "ruby", "s", "samp", "select", "slot", "small", "span",
            "strong", "sub", "sup", "time", "u",
        ];
        let Id::Own(r) = host else {
            unreachable!("a host is there");
        };
        let states = self.draft.states;
        let mut path = std::iter::successors(Some(r), |r| states.parent(*r));
        path.any(|r| states.is_one(r, &NAMES) || states.is_one(r, &["var"]))
    }
}

/// Whether nothing of a text is outside of two places in it.
fn is_whole_text(draft: &Draft<'_>, from: Spot, to: Spot) -> bool {
    matches!((from, to), (Spot::Text(a, 0), Spot::Text(b, end)) if a == b && end == draft.length(b))
}
