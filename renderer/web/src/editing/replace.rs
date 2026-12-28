//! ReplaceSelectionCommand of Blink, by which a paste and what is inserted as markup come into a host, in place of what is selected there: the
//! nodes go in at the caret, their first and last paragraph are joined with what stands beside them, and items of a list go into the list
//! around them. CreateFragmentFromText makes such nodes of a text.
//!
//! Residual. Not covered: a paste into a quotation of a mail, and the spaces around a word that was copied as a word (`smart replace`). The next
//! diffs build: break_blockquote_command.cc, and the mark of such a copy on the clipboard. Absence shows as: a word that is pasted without a
//! space beside it.

use crate::editing::commands::{Command, Deletes};
use crate::editing::draft::{Draft, Id, Meet, NO_BREAK_SPACE, New, Show, Spot, is_space};
use renderer_dom::node::Node;
use renderer_heap::Ref;

const LINE_FEED: u16 = 0x0A;
const RETURN: u16 = 0x0D;
const TAB: u16 = 0x09;
/// Texts longer than this stay apart from those beside them: MergeTextNodesAroundPosition.
const MOST_JOINED: u32 = 1024;

/// What comes in, none of it with a parent yet.
#[derive(Default)]
pub struct Fragment {
    pub nodes: Vec<Id>,
    /// The text that it was made of ended in a line feed: AppleInterchangeNewline.
    pub ends_line: bool,
}

/// How it comes in.
#[derive(Clone, Copy)]
pub struct How {
    /// It looks as what is around it.
    pub matches: bool,
    pub is_paste: bool,
}

/// Where what came in begins and ends.
struct Came {
    start: Spot,
    end: Spot,
}

fn is_blank(unit: u16) -> bool {
    is_space(unit) || unit == NO_BREAK_SPACE
}

/// StringWithRebalancedWhitespace: spaces that all show, in a paragraph of their own.
fn balanced(text: &[u16], is_first: bool, is_last: bool) -> Vec<u16> {
    let mut new: Vec<u16> = Vec::with_capacity(text.len());
    for (at, unit) in text.iter().enumerate() {
        let is_kept = match new.last() {
            _ if at == 0 && is_first || at + 1 == text.len() && is_last => true,
            Some(0x20) => true,
            Some(&NO_BREAK_SPACE) => false,
            _ => text.get(at + 1).is_some_and(|next| is_blank(*next)),
        };
        new.push(match is_blank(*unit) {
            true if is_kept => NO_BREAK_SPACE,
            true => 0x20,
            false => *unit,
        });
    }
    new
}

impl Draft<'_> {
    fn text_of(&mut self, units: &[u16]) -> Id {
        let new = self.make(New::Text);
        self.replace(new, 0, 0, units, &mut []);
        new
    }

    /// A text of one line, whose tabs stand in elements of their own: FillContainerFromString.
    fn line_of(&mut self, line: &[u16]) -> Vec<Id> {
        if line.is_empty() {
            return vec![self.element("br")];
        }
        let mut all = Vec::new();
        let mut tabs: Vec<u16> = Vec::new();
        let parts: Vec<&[u16]> = line.split(|unit| *unit == TAB).collect();
        for (at, part) in parts.iter().enumerate() {
            let is_last = at + 1 == parts.len();
            if (!part.is_empty() || is_last) && !tabs.is_empty() {
                let around = self.element("span");
                self.says(around, "style", Some("white-space:pre".to_owned()));
                let inside = self.text_of(&tabs);
                self.insert(inside, Spot::Gap(around, None));
                all.push(around);
                tabs.clear();
            }
            if !part.is_empty() {
                all.push(self.text_of(&balanced(part, at == 0, is_last)));
            }
            if !is_last {
                tabs.push(TAB);
            }
        }
        all
    }

    /// The node that a place is at: Position::AnchorNode, which behind one thing is that.
    fn anchor(&self, at: Spot) -> Id {
        let before = match at {
            Spot::Text(id, _) => return id,
            Spot::Gap(_, Some(id)) => self.previous(id),
            Spot::Gap(id, None) => self.last(id),
        };
        let is_thing = |id: &Id| matches!(self.show(*id), Show::Atom(_) | Show::Break);
        match (before.filter(is_thing), at) {
            (Some(before), _) => before,
            (None, Spot::Gap(_, Some(next))) => next,
            (None, _) => before.unwrap_or(self.holder(at)),
        }
    }

    /// The item of a list that a node is in, or what a list has directly: EnclosingListChild.
    fn list_child(&self, id: Id) -> Option<Id> {
        let path = self.path(id);
        let inside = path
            .into_iter()
            .take_while(|id| !self.is_cell(*id) && *id != self.host);
        let mut inside = inside
            .filter(|id| self.is_item(*id) || self.parent(*id).is_some_and(|id| self.is_list(id)));
        inside.next()
    }

    fn cell(&self, id: Id) -> Option<Id> {
        let mut path = self.path(id).into_iter();
        path.find(|id| self.is_cell(*id))
    }

    fn is_heading(&self, id: Id) -> bool {
        self.is(id, &["h1", "h2", "h3", "h4", "h5", "h6"])
    }

    /// Whether an inline element does nothing but give a look: ElementIsStyledSpanOrHtmlEquivalent.
    pub fn gives_look(&self, id: Id) -> bool {
        const NAMES: [&str; 11] = [
            "span", "b", "strong", "i", "em", "u", "s", "strike", "sub", "sup", "font",
        ];
        let is_font = self.is(id, &["font"]);
        let names = self.attribute_names(id);
        let is_look = |name: &String| {
            name == "style" || is_font && matches!(&name[..], "color" | "face" | "size")
        };
        self.is(id, &NAMES)
            && !self.is_block(id)
            && !(is_font && names.is_empty())
            && names.iter().all(is_look)
    }

    /// The last node in one, or itself.
    pub fn deepest(&self, id: Id) -> Id {
        std::iter::successors(Some(id), |id| self.last(*id))
            .last()
            .expect("it is one itself")
    }
}

impl Command<'_> {
    /// CreateFragmentFromText, for the place where the selection begins.
    pub fn fragment_of(&mut self, text: &[u16]) -> Fragment {
        let mut units: Vec<u16> = Vec::with_capacity(text.len());
        for (at, unit) in text.iter().enumerate() {
            match *unit {
                LINE_FEED if at > 0 && text[at - 1] == RETURN => {}
                RETURN => units.push(LINE_FEED),
                unit => units.push(unit),
            }
        }
        if units.is_empty() {
            return Fragment::default();
        }
        let draft = &mut self.draft;
        if draft.is_plain_text || draft.spaces(draft.holder(self.at[0])).1 {
            return Fragment {
                nodes: vec![draft.text_of(&units)],
                ends_line: !draft.is_plain_text && units.last() == Some(&LINE_FEED),
            };
        }
        if !units.contains(&LINE_FEED) {
            return Fragment {
                nodes: draft.line_of(&units),
                ends_line: false,
            };
        }
        let block = draft.block(draft.around(self.at[0]));
        let mut found = Fragment::default();
        let lines: Vec<&[u16]> = units.split(|unit| *unit == LINE_FEED).collect();
        for (at, line) in lines.iter().enumerate() {
            if line.is_empty() && at + 1 == lines.len() {
                found.ends_line = true;
                break;
            }
            let around = match block == self.draft.host {
                true => self.paragraph_element(),
                false => self.draft.copy(block),
            };
            for id in self.draft.line_of(line) {
                self.draft.insert(id, Spot::Gap(around, None));
            }
            found.nodes.push(around);
        }
        found
    }

    /// The nodes of a fragment that markup was read into, or its text for a host that has texts alone.
    pub fn fragment_from(&mut self, nodes: &[Ref<Node>]) -> Fragment {
        let mut nodes: Vec<Id> = nodes.iter().map(|r| Id::Own(*r)).collect();
        if self.draft.is_plain_text {
            let mut text = Vec::new();
            let mut open: Vec<Id> = nodes.into_iter().rev().collect();
            while let Some(id) = open.pop() {
                if self.draft.is_text(id) {
                    text.extend(self.draft.text(id).iter());
                } else if self.draft.is(id, &["br"]) {
                    text.push(LINE_FEED);
                }
                open.extend(self.draft.kids(id).into_iter().rev());
            }
            return self.fragment_of(&text);
        }
        for id in &nodes {
            self.draft.remove(*id, &mut []);
        }
        let ends_line = self.takes_line(&mut nodes);
        Fragment { nodes, ends_line }
    }

    /// RemoveInterchangeNodes: the last thing in it stands for the end of a paragraph, where Chrome wrote it into a copy. Whether it did.
    fn takes_line(&mut self, nodes: &mut Vec<Id>) -> bool {
        let Some(last) = nodes.last().copied() else {
            return false;
        };
        let last = self.draft.deepest(last);
        let class = self.draft.attribute(last, "class");
        let is_one =
            self.draft.is(last, &["br"]) && class.as_deref() == Some("Apple-interchange-newline");
        if is_one {
            nodes.retain(|id| *id != last);
            if self.draft.parent(last).is_some() {
                self.draft.remove(last, &mut []);
            }
        }
        is_one
    }

    /// A rule with the text as its `id`, or an image of that address.
    pub fn fragment_with(&mut self, is_rule: bool, given: &[u16]) -> Fragment {
        let (name, attribute) = if is_rule {
            ("hr", "id")
        } else {
            ("img", "src")
        };
        let new = self.draft.element(name);
        if !given.is_empty() {
            let said = String::from_utf16_lossy(given);
            self.draft.says(new, attribute, Some(said));
        }
        Fragment {
            nodes: vec![new],
            ends_line: false,
        }
    }

    /// Whether two paragraphs may be one: ShouldMerge.
    fn joins_with(&self, from: Spot, to: Spot) -> bool {
        let draft = &self.draft;
        let is_block = |id: Id| matches!(draft.show(id), Show::Block | Show::Atom(true));
        let [source, target] = [from, to].map(|at| draft.anchor(at));
        let [first, second] = [source, target].map(|id| draft.block(id));
        !draft.is(first, &["blockquote"])
            && draft.list_child(first) == draft.list_child(target)
            && draft.cell(source) == draft.cell(target)
            && (!draft.is_heading(first) || draft.name(first) == draft.name(second))
            && !is_block(source)
            && !is_block(target)
    }

    /// PerformTrivialReplace: one text goes into the text that all of the selection is in.
    fn replaces_text(&mut self, fragment: &Fragment, how: How) -> bool {
        let [text] = fragment.nodes[..] else {
            return false;
        };
        let (Spot::Text(id, from), Spot::Text(other, to)) = (self.at[0], self.at[1]) else {
            return false;
        };
        let is_one = id == other && self.draft.is_text(text) && !fragment.ends_line;
        if !is_one || self.look_around(self.at[0]).is_some() {
            return false;
        }
        let units = self.draft.text(text);
        self.draft.replace(id, from, to - from, &units, &mut []);
        let mut came = Came {
            start: self.at[0],
            end: Spot::Text(id, from + units.len() as u32),
        };
        if how.is_paste {
            self.clears_spaces(&mut came);
        }
        self.collapses(came.end);
        true
    }

    /// The outermost element around a place in its block that does nothing but give a look.
    pub fn look_around(&self, at: Spot) -> Option<Id> {
        let draft = &self.draft;
        let path = draft.path(draft.holder(at)).into_iter();
        let inside = path.take_while(|id| *id != draft.host && !draft.is_block(*id));
        inside.filter(|id| draft.gives_look(*id)).last()
    }

    /// NormalizeNbspInInsertedContent: a space that is kept is one like any other between two letters.
    fn clears_spaces(&mut self, came: &mut Came) {
        let mut at = Some(self.draft.holder(came.start));
        let last = self.draft.holder(came.end);
        while let Some(id) = at {
            if self.draft.is_text(id) && (self.draft.spaces(id).0 || self.draft.is_plain_text) {
                let text = self.draft.text(id);
                let from = match came.start {
                    Spot::Text(of, unit) if of == id => unit,
                    _ => 0,
                };
                let to = match came.end {
                    Spot::Text(of, unit) if of == id => unit,
                    _ => text.len() as u32,
                };
                let letter = |meet: Option<(Meet, Spot)>| match meet {
                    Some((Meet::Unit(id, unit), _)) => {
                        !is_blank(self.draft.text(id)[unit as usize])
                    }
                    _ => false,
                };
                let is_between = |at: &u32| {
                    let beside = [
                        self.draft.goes_back(Spot::Text(id, *at)),
                        self.draft.goes_on(Spot::Text(id, *at + 1)),
                    ];
                    text[*at as usize] == NO_BREAK_SPACE && beside.into_iter().all(letter)
                };
                let all: Vec<u32> = (from..to).filter(is_between).collect();
                for at in all {
                    self.draft.replace(id, at, 1, &[0x20], &mut []);
                }
            }
            if id == last {
                break;
            }
            at = self.draft_after(id, true);
        }
    }

    /// PositionAvoidingPrecedingNodes: out of what ends before the place, in the same block.
    fn out_of_ended(&self, mut at: Spot) -> Spot {
        let draft = &self.draft;
        let block = draft.block(draft.around(at));
        if matches!(at, Spot::Gap(_, Some(id)) if matches!(draft.show(id), Show::Atom(_) | Show::Break))
        {
            return at;
        }
        while draft.holder(at) != block && draft.break_at(at).is_none() {
            let next = draft.behind(draft.holder(at));
            if draft.block(draft.around(next)) != block || !draft.is_same(at, next) {
                break;
            }
            at = next;
        }
        at
    }

    /// The commands Paste and the inserting ones, of nodes in place of what is selected.
    pub fn replaces(&mut self, fragment: Fragment, how: How) {
        if self.replaces_text(&fragment, how) {
            return;
        }
        let is_rich = !self.draft.is_plain_text;
        let look = match how.matches && is_rich {
            true => {
                let typing = std::mem::take(&mut self.typing);
                super::style::merged(self.look(self.at[0]), typing)
            }
            false => Vec::new(),
        };
        let [start, end] = self.at;
        let was_end = self.draft.is_end_of_paragraph(end);
        let was_start = self.draft.is_start_of_paragraph(start);
        let block = self.draft.block(self.draft.around(start));
        let host = self.draft.host;
        let nests = was_start && was_end || block == host || self.draft.is_item(block) || !is_rich;
        if !self.is_caret() {
            self.deletes(Deletes {
                merges: was_end || self.draft.is_start_of_block(start),
                cleans: true,
                expands: false,
            });
        } else if !nests && !was_end && !was_start && (how.is_paste || self.has_blocks(&fragment)) {
            self.insert_paragraph();
            if let Some(before) = self.previous(self.at[0]) {
                self.collapses(before);
            }
        }
        let Some(mut at) = self.caret() else {
            return;
        };
        self.typing = Vec::new();
        self.kinds.clear();
        if is_rich {
            self.trims(&mut [&mut at]);
            let spaces = [self.space_before(at), self.space_behind(at)];
            for space in spaces.into_iter().flatten() {
                if let Spot::Text(id, unit) = space {
                    self.draft.replace(id, unit, 1, &[NO_BREAK_SPACE], &mut []);
                }
            }
        }
        // What only held the line open goes once something is there.
        let line = self.draft.break_at(at).filter(|_| {
            is_rich && self.draft.is_end_of_block(at) && self.draft.is_start_of_paragraph(at)
        });
        let break_behind = match self.draft.break_at(at) {
            Some((id, None)) => Some(id),
            _ => None,
        };
        let before_break = break_behind.and_then(|id| self.previous(self.draft.before(id)));
        let around = self.draft.block(self.draft.around(at));
        let mut goes_before = false;
        if !nests && around != host && !self.draft.is_cell(around) {
            let is_first = self.draft.is_start_of_block(at);
            if self.draft.is_end_of_block(at) && !(is_first && fragment.ends_line) {
                at = self.draft.behind(around);
            } else if is_first {
                at = self.draft.before(around);
                goes_before = true;
            }
        }
        at = self.out_of_ended(self.beside_link(at));
        at = self.beside_tab(at);
        self.keeps_texts = how.matches && self.look_around(at).is_some();
        let nodes = self.without_wrap(fragment.nodes, at, how);
        if nodes.is_empty() {
            return;
        }
        let in_list = self.around(at, |draft, id| draft.is_list(id)).is_some();
        if look.is_empty()
            && !how.matches
            && !in_list
            && let Some(around) = self.look_around(at)
        {
            let parent = self.draft.parent(around).expect("it is below the host");
            let next = self.splits_to(at, parent, &mut []);
            at = Spot::Gap(parent, next);
        }
        let is_text_alone = nodes.iter().all(|id| self.is_bare_line(*id));
        let Some((mut first, mut last)) = self.comes(&nodes, at) else {
            return;
        };
        if is_rich {
            self.drops_unseen(&mut first, &mut last);
        }
        if !self.draft.is_there(first) {
            return;
        }
        let begin = self.draft.start_of_content(first);
        if goes_before && !self.draft.is_start_of_paragraph(begin) {
            let new = self.draft.element("br");
            let place = self.draft.canonical(begin).unwrap_or(begin);
            self.draft.insert(new, place);
        }
        if let Some(id) = break_behind.filter(|id| self.draft.is_there(*id)) {
            let place = self.draft.before(id);
            let is_same = match (self.previous(place), before_break) {
                (Some(a), Some(b)) => self.draft.is_same(a, b),
                (a, b) => a == b,
            };
            let is_alone = !is_same
                && self.draft.is_start_of_paragraph(place)
                && self.draft.is_end_of_paragraph(place);
            if is_text_alone || is_alone {
                let parent = self.draft.parent(id).expect("it is in the host");
                self.draft.remove(id, &mut []);
                self.draft.prune(parent, &mut []);
            }
        }
        self.leaves_paragraphs(first, last);
        let mut came = self.undresses_new(first, last, how);
        self.settles(&mut came);
        let next = self.next(came.end);
        let joins_end = !was_end
            && self
                .draft
                .canonical(came.end)
                .is_some_and(|end| self.draft.is_end_of_paragraph(end))
            && (self.draft.break_at(came.end).is_none() || matches!(came.end, Spot::Text(..)))
            && next.is_some_and(|next| self.joins_with(came.end, next));
        // The line that it had of its own stays behind what is joined with it from the same block.
        let of_one = next.filter(|_| joins_end).is_some_and(|next| {
            let blocks = [next, at].map(|at| self.draft.block(self.draft.around(at)));
            blocks[0] == blocks[1]
        });
        let has_line = self.joins_start(&mut came, was_start, joins_end, last);
        self.settles(&mut came);
        let mut chosen = None;
        if fragment.ends_line {
            chosen = self.ends_with_line(&mut came, was_end);
        } else if joins_end {
            self.joins_end(&mut came);
            if has_line && of_one {
                let end = self.draft.paragraph(came.end)[1];
                let block = self.draft.block(self.draft.around(end));
                let next = self.splits_to(end, block, &mut []);
                let new = self.draft.element("br");
                self.draft.insert(new, Spot::Gap(block, next));
            }
        }
        self.settles(&mut came);
        let ends_with_thing = self.is_behind_thing(came.end);
        for place in [&mut came.start, &mut came.end] {
            *place = self
                .draft
                .canonical(*place)
                .filter(|_| !ends_with_thing)
                .unwrap_or(*place);
        }
        for place in [came.start, came.end] {
            if self.draft.is_there(self.draft.holder(place)) {
                self.balances(place);
            }
        }
        if !look.is_empty() && !is_text_alone && !self.keeps_texts {
            [came.start, came.end] = self.styles(&look, [came.start, came.end]);
        }
        if self.keeps_texts {
            for id in nodes {
                if self.draft.is_there(id) && self.draft.is_block(id) {
                    self.lifts(id);
                }
            }
        }
        if let Some(chosen) = chosen {
            came.end = chosen;
        }
        if !self.keeps_texts {
            self.joins_texts(&mut came);
        }
        let line = line.filter(|(id, _)| self.draft.is_there(*id));
        if let Some((id, None)) = line {
            for place in [&mut came.start, &mut came.end] {
                if let Spot::Gap(_, next) = place
                    && *next == Some(id)
                {
                    *next = self.draft.next(id);
                }
            }
        }
        self.closes(line);
        if how.is_paste && is_rich {
            self.clears_spaces(&mut came);
        }
        self.settles(&mut came);
        self.is_exact = ends_with_thing && chosen.is_none();
        let end = self.draft.canonical(came.end).filter(|_| !self.is_exact);
        let of_all = self.draft.start_of(host);
        self.collapses(end.unwrap_or(if self.is_exact { came.end } else { of_all }));
    }

    /// Of the two ends one that went with what it was in is where the other is, and at the beginning of the host where both did.
    fn settles(&self, came: &mut Came) {
        let draft = &self.draft;
        for place in [&mut came.start, &mut came.end] {
            if let Spot::Gap(_, Some(next)) = *place
                && draft.is_there(next)
            {
                *place = draft.before(next);
            }
        }
        let is_there = |at: Spot| match at {
            Spot::Gap(_, Some(id)) | Spot::Gap(id, None) | Spot::Text(id, _) => draft.is_there(id),
        };
        let all = [came.start, came.end];
        let mut left = all.into_iter().filter(|at| is_there(*at));
        let left = left.next().unwrap_or(self.draft.start_of(self.draft.host));
        for place in [&mut came.start, &mut came.end] {
            if !is_there(*place) {
                *place = left;
            }
        }
    }

    /// A block leaves the elements around it that only give a look, and what is in it has those then.
    fn lifts(&mut self, id: Id) {
        while let Some(around) = self.draft.parent(id)
            && around != self.draft.host
            && self.draft.gives_look(around)
        {
            if self.draft.previous(id).is_some() {
                self.draft.split_element(around, Some(id));
            }
            let look = self.draft.copy(around);
            let inside = self.draft.kids(id);
            self.draft.remove(id, &mut []);
            self.draft.insert(id, self.draft.before(around));
            self.draft.insert(look, Spot::Gap(id, None));
            for kid in inside {
                self.draft.remove(kid, &mut []);
                self.draft.insert(kid, Spot::Gap(look, None));
            }
            if self.draft.first(around).is_none() {
                self.draft.remove(around, &mut []);
            }
        }
    }

    /// Whether something in it is a block by its name: HasBlockLevelContent.
    fn has_blocks(&self, fragment: &Fragment) -> bool {
        let mut open: Vec<Id> = fragment.nodes.clone();
        while let Some(id) = open.pop() {
            if self.is_prohibited(id) {
                return true;
            }
            open.extend(self.draft.kids(id));
        }
        false
    }

    /// Whether a paragraph cannot hold it: IsProhibitedParagraphChild.
    fn is_prohibited(&self, id: Id) -> bool {
        const NAMES: [&str; 48] = [
            "address",
            "article",
            "aside",
            "blockquote",
            "caption",
            "center",
            "col",
            "colgroup",
            "dd",
            "details",
            "dir",
            "div",
            "dl",
            "dt",
            "fieldset",
            "figcaption",
            "figure",
            "footer",
            "form",
            "h1",
            "h2",
            "h3",
            "h4",
            "h5",
            "h6",
            "header",
            "hgroup",
            "hr",
            "li",
            "listing",
            "main",
            "menu",
            "nav",
            "ol",
            "p",
            "plaintext",
            "pre",
            "section",
            "summary",
            "table",
            "tbody",
            "td",
            "tfoot",
            "th",
            "thead",
            "tr",
            "ul",
            "xmp",
        ];
        self.draft.is(id, &NAMES)
    }

    /// IsPlainTextMarkup: a `div` without attributes around a text.
    fn is_bare_line(&self, id: Id) -> bool {
        let draft = &self.draft;
        let is_text = |id: Option<Id>| id.is_some_and(|id| draft.is_text(id));
        draft.is(id, &["div"])
            && draft.is_plain(id)
            && match draft.kids(id)[..] {
                [one] => draft.is_text(one) || is_text(draft.first(one)),
                [one, other] => is_text(draft.first(one)) && draft.is_text(other),
                _ => false,
            }
    }

    /// RemoveHeadContents and HandleStyleSpansBeforeInsertion: what tells of a document goes, and the look of a `span` around all in a block that
    /// has its own.
    fn without_wrap(&mut self, nodes: Vec<Id>, at: Spot, how: How) -> Vec<Id> {
        const HEAD: [&str; 5] = ["base", "link", "meta", "style", "title"];
        let mut open: Vec<Id> = nodes.iter().flat_map(|id| self.draft.kids(*id)).collect();
        while let Some(id) = open.pop() {
            match self.draft.is(id, &HEAD) {
                true => self.draft.remove(id, &mut []),
                false => open.extend(self.draft.kids(id)),
            }
        }
        let mut nodes: Vec<Id> = nodes
            .into_iter()
            .filter(|id| !self.draft.is(*id, &HEAD))
            .collect();
        let Some(first) = nodes.first().copied() else {
            return nodes;
        };
        let block = self.draft.block(self.draft.around(at));
        let kids = self.draft.kids(block);
        let is_filled = match kids[..] {
            [] => false,
            [one] => self.draft.show(one) != Show::Break,
            _ => true,
        };
        let has_own = self.draft.is_item(block)
            || self.draft.is_cell(block)
            || self.draft.is(block, &["pre"]);
        if self.draft.is(first, &["span"]) && !how.is_paste && is_filled && has_own {
            let inside = self.draft.kids(first);
            for id in &inside {
                self.draft.remove(*id, &mut []);
            }
            nodes.splice(..1, inside);
        }
        nodes
    }

    /// The nodes stand in the host, one behind the other. The first and the last of them.
    fn comes(&mut self, nodes: &[Id], at: Spot) -> Option<(Id, Id)> {
        let first = *nodes.first()?;
        let block = self.draft.block(self.draft.around(at));
        let is_of_list = self.draft.is_list(first)
            || self.draft.is_item(first)
            || self
                .draft
                .first(first)
                .is_some_and(|id| self.draft.is_list(id));
        let (mut from, mut last) =
            match is_of_list && self.draft.is_item(block) && block != self.draft.host {
                true => self.comes_as_items(first, block, at),
                false => {
                    self.draft.insert(first, at);
                    (first, first)
                }
            };
        for id in &nodes[1..] {
            self.draft.insert(*id, self.draft.behind(last));
            last = *id;
        }
        if !self.draft.is_there(from) {
            from = last;
        }
        Some((from, last))
    }

    /// InsertAsListItems: the items of a list go beside the one that the caret is in, which is parted in its middle.
    fn comes_as_items(&mut self, list: Id, item: Id, at: Spot) -> (Id, Id) {
        let mut list = list;
        let items = match self.draft.is_item(list) {
            true => vec![list],
            false => {
                while let [one] = self.draft.kids(list)[..]
                    && self.draft.is_list(one)
                {
                    list = one;
                }
                let items = self.draft.kids(list);
                for id in &items {
                    self.draft.remove(*id, &mut []);
                }
                items
            }
        };
        let is_start = self.draft.is_start_of_paragraph(at);
        let is_end = self.draft.is_end_of_paragraph(at);
        let mut place = self.draft.before(item);
        if !is_start && is_end {
            place = self.draft.behind(item);
        } else if !is_start {
            let parent = self.draft.parent(item).expect("it is below the host");
            let next = self.splits_to(at, parent, &mut []);
            place = Spot::Gap(parent, next);
        }
        let mut last = item;
        for id in &items {
            self.draft.insert(*id, place);
            last = *id;
            if !is_start && is_end {
                place = self.draft.behind(last);
            }
        }
        if self.draft.first(item).is_none() {
            self.draft.remove(item, &mut []);
        }
        (items.first().copied().unwrap_or(last), last)
    }

    /// RemoveUnrenderedTextNodesAtEnds.
    fn drops_unseen(&mut self, first: &mut Id, last: &mut Id) {
        let is_unseen = |of: &Self, id: Id| {
            let draft = &of.draft;
            draft.is_text(id) && (0..draft.length(id)).all(|at| !draft.is_seen(id, at))
        };
        let leaf = self.draft.deepest(*last);
        if is_unseen(self, leaf) {
            let is_all = leaf == *last;
            if is_all && first == last {
                self.draft.remove(leaf, &mut []);
                return;
            }
            if is_all {
                *last = self.draft.previous(leaf).expect("the first is before it");
            }
            self.draft.remove(leaf, &mut []);
        }
        if first != last && is_unseen(self, *first) {
            let next = self.draft.next(*first).expect("the last is behind it");
            self.draft.remove(*first, &mut []);
            *first = next;
        }
    }

    /// The elements among what came in, each before those in it.
    pub fn elements(&self, first: Id, last: Id) -> Vec<Id> {
        let mut all = Vec::new();
        let mut at = Some(first);
        let past = self.draft_after(self.draft.deepest(last), true);
        while let Some(id) = at.filter(|id| Some(*id) != past) {
            if self.draft.is_element(id) {
                all.push(id);
            }
            at = self.draft_after(id, true);
        }
        all
    }

    /// MakeInsertedContentRoundTrippableWithHTMLTreeBuilder: a block leaves the paragraph around it, and a heading another.
    fn leaves_paragraphs(&mut self, first: Id, last: Id) {
        for id in self.elements(first, last) {
            let path = self.draft.path(id);
            let above: Vec<Id> = path
                .into_iter()
                .skip(1)
                .filter(|id| *id != self.draft.host)
                .collect();
            if self.is_prohibited(id)
                && let Some(around) = above.iter().find(|id| self.draft.is(**id, &["p"]))
            {
                self.leaves(id, *around);
            }
            if self.draft.is_heading(id)
                && let Some(around) = above.iter().rfind(|id| self.draft.is_heading(**id))
                && self.draft.is_in(id, *around)
            {
                self.leaves(id, *around);
            }
        }
    }

    /// MoveElementOutOfAncestor.
    fn leaves(&mut self, id: Id, around: Id) {
        let is_last = self
            .draft
            .is_same(self.draft.end_of(id), self.draft.end_of(around));
        let place = match is_last {
            true => {
                self.draft.remove(id, &mut []);
                self.draft.behind(around)
            }
            false => {
                let parent = self.draft.parent(around).expect("it is below the host");
                let at = self.draft.before(id);
                self.splits_to(at, parent, &mut []);
                self.draft.remove(id, &mut []);
                self.draft.before(around)
            }
        };
        self.draft.insert(id, place);
        if self.draft.first(around).is_none() {
            self.draft.remove(around, &mut []);
        }
    }

    /// RemoveRedundantStylesAndKeepStyleSpanInline, and where the content begins and ends then.
    fn undresses_new(&mut self, first: Id, last: Id, how: How) -> Came {
        // What a caret does not go into is one thing.
        let inside = |id: &Id| match self.draft.show(*id) {
            Show::Atom(_) => None,
            _ => self.draft.last(*id),
        };
        let leaf = std::iter::successors(Some(last), inside).last();
        let leaf = leaf.expect("it is one itself");
        let mut came = Came {
            start: self.draft.start_of_content(first),
            end: self.draft.end_of_content(leaf),
        };
        for id in self.elements(first, last) {
            if !self.draft.is_there(id) {
                continue;
            }
            let Came { start, end } = &mut came;
            // One that says nothing goes too, but for that which a paragraph has with it.
            let is_bare = || self.draft.is(id, &["span", "font"]) && self.draft.is_plain(id);
            let is_styled = self.draft.attribute(id, "style").is_some();
            let left = match is_styled || how.is_paste && is_bare() {
                true => self.sheds(id, &mut [start, end]),
                false => Some(id),
            };
            let Some(id) = left else { continue };
            let parent = self.draft.parent(id).expect("it is below the host");
            let Came { start, end } = &mut came;
            let draft = &self.draft;
            let begins = || {
                draft.first(parent) == Some(id)
                    || draft.is_same(draft.start_of(parent), draft.start_of(id))
            };
            let ends = || {
                draft.last(parent) == Some(id)
                    || draft.is_same(draft.end_of(parent), draft.end_of(id))
            };
            let is_one = draft.is_block(id) && !draft.is_cell(id);
            if is_one && draft.is_same_kind(id, parent) && begins() && ends() {
                self.draft.unwrap(id, &mut [start, end]);
                continue;
            }
            let is_shut = self.draft.attribute(id, "contenteditable");
            if !is_shut.is_some_and(|says| says.eq_ignore_ascii_case("false")) {
                self.draft.says(id, "contenteditable", None);
            }
        }
        if how.is_paste {
            self.simplifies(first, last, &mut came);
        }
        came
    }

    /// SimplifyMarkupCommand: a `div` that says nothing and is alone in another that came in goes.
    fn simplifies(&mut self, first: Id, last: Id, came: &mut Came) {
        if ![first, last].into_iter().all(|id| self.draft.is_there(id)) {
            return;
        }
        let root = self.draft.parent(first);
        for id in self.elements(first, last) {
            let parent = self.draft.parent(id).expect("it is below the host");
            let is_alone = self.draft.first(parent) == self.draft.last(parent);
            let is_removable = self.draft.is(id, &["div"]) && self.draft.is_plain(id) && is_alone;
            if Some(parent) != root && is_removable {
                let into = self.draft.start_of(id);
                for place in [&mut came.start, &mut came.end] {
                    if *place == Spot::Gap(parent, Some(id)) {
                        *place = into;
                    }
                }
                self.draft.unwrap(id, &mut [&mut came.start, &mut came.end]);
            }
        }
    }

    /// Whether what is right before a place is one thing, as an image is.
    fn is_behind_thing(&self, at: Spot) -> bool {
        matches!(at, Spot::Gap(..))
            && matches!(self.draft.show(self.draft.anchor(at)), Show::Atom(_))
    }

    /// ShouldMergeStart, and that. Whether it was one paragraph, which has a line break behind it then.
    fn joins_start(&mut self, came: &mut Came, was_start: bool, joins_end: bool, last: Id) -> bool {
        let Some(start) = self.draft.canonical(came.start) else {
            return false;
        };
        let Some(before) = self.previous(start) else {
            return false;
        };
        let joins = !was_start
            && self.draft.is_start_of_paragraph(start)
            && self.draft.break_at(start).is_none()
            && self.joins_with(start, before);
        if !joins {
            return false;
        }
        // What does not show of its spaces stays behind.
        let mut places = [came.start, came.end, start, before];
        for at in 0..2 {
            let [one, more @ ..] = &mut places;
            let [other, start, before] = more;
            match at {
                0 => self.trims(&mut [one, other, start, before]),
                _ => self.trims(&mut [other, one, start, before]),
            }
        }
        let [first, second, start, before] = places;
        (came.start, came.end) = (first, second);
        let end = self.draft.canonical(came.end).unwrap_or(came.end);
        let target = self.draft.anchor(before);
        let outer = self.outermost_inline(target);
        if joins_end && target != outer && self.draft.next(outer).is_some() {
            let new = self.draft.element("br");
            self.draft.insert(new, self.draft.before(last));
        }
        let is_one = self.draft.is_same(self.draft.paragraph(end)[0], start);
        let ends_with_thing = is_one && self.is_behind_thing(came.end);
        if is_one {
            let new = self.draft.element("br");
            self.draft.insert(new, end);
        }
        let paragraph = self.draft.paragraph(start);
        let [from, to] = self.moves(paragraph, before);
        came.start = self.draft.downstream(from);
        if ends_with_thing {
            came.end = to;
        } else if !self.draft.is_there(self.draft.holder(came.end)) {
            came.end = self.draft.upstream(to);
        }
        is_one
    }

    /// EnclosingInline.
    fn outermost_inline(&self, id: Id) -> Id {
        let draft = &self.draft;
        let mut at = id;
        while let Some(parent) = draft.parent(at) {
            let mut before = std::iter::successors(draft.previous(at), |id| draft.previous(*id));
            if parent == draft.host || draft.is_block(parent) || before.any(|id| draft.is_block(id))
            {
                break;
            }
            at = parent;
        }
        at
    }

    /// MergeEndIfNeeded.
    fn joins_end(&mut self, came: &mut Came) {
        let [start, end] = [came.start, came.end].map(|at| self.draft.canonical(at).unwrap_or(at));
        let is_one = self
            .draft
            .is_same(self.draft.paragraph(start)[0], self.draft.paragraph(end)[0]);
        let is_forward = !(is_one && !self.draft.is_start_of_paragraph(start));
        let Some(next) = self.next(end) else {
            return;
        };
        let (mut target, mut moved) = match is_forward {
            true => (next, self.draft.paragraph(end)[0]),
            false => (end, next),
        };
        if self.draft.is_same(self.draft.paragraph(moved)[1], target) {
            let new = self.draft.element("br");
            self.draft
                .insert(new, self.draft.before(self.draft.anchor(moved)));
            target = self.draft.before(new);
            moved = self.draft.canonical(moved).unwrap_or(moved);
        }
        let thing = self
            .is_behind_thing(came.end)
            .then(|| self.draft.anchor(came.end));
        let paragraph = self.draft.paragraph(moved);
        let [from, to] = self.moves(paragraph, target);
        if is_forward {
            if !self.draft.is_there(self.draft.holder(came.start)) {
                came.start = from;
            }
            came.end = to;
        } else if let Some(thing) = thing {
            came.end = self.draft.behind(thing);
        }
    }

    /// What a text that ended in a line feed leaves behind it: a new paragraph, if there is none. Where the caret goes.
    fn ends_with_line(&mut self, came: &mut Came, was_end: bool) -> Option<Spot> {
        let end = self.draft.canonical(came.end).unwrap_or(came.end);
        let next = self.next(end);
        if let Some(next) = next.filter(|_| !was_end && self.draft.is_end_of_paragraph(end)) {
            return Some(self.draft.downstream(next));
        }
        if self.draft.is_start_of_paragraph(end) {
            return None;
        }
        self.collapses(end);
        let block = self.draft.block(self.draft.around(end));
        if self.draft.is_item(block) && block != self.draft.host {
            let new = self.draft.element("li");
            self.draft.insert(new, self.draft.behind(block));
            self.collapses(self.draft.start_of(new));
        } else {
            self.insert_paragraph_of(true);
        }
        came.end = self.at[0];
        Some(self.at[0])
    }

    /// MergeTextNodesAroundPosition, at the beginning of what came in.
    fn joins_texts(&mut self, came: &mut Came) {
        let id = match came.start {
            Spot::Text(id, _) => id,
            Spot::Gap(_, Some(id)) => id,
            Spot::Gap(_, None) => return,
        };
        let is_short =
            |of: &Self, id: Id| of.draft.is_text(id) && of.draft.length(id) <= MOST_JOINED;
        if !self.draft.is_there(id) || !is_short(self, id) {
            return;
        }
        if let Some(previous) = self.draft.previous(id).filter(|id| is_short(self, *id)) {
            let text = self.draft.text(previous);
            let more = text.len() as u32;
            self.draft.replace(id, 0, 0, &text, &mut []);
            for place in [&mut came.start, &mut came.end] {
                match place {
                    Spot::Text(of, unit) if *of == id => *unit += more,
                    Spot::Text(of, _) if *of == previous => *of = id,
                    _ => {}
                }
            }
            let Came { start, end } = came;
            self.draft.remove(previous, &mut [start, end]);
        }
        if let Some(next) = self.draft.next(id).filter(|id| is_short(self, *id)) {
            let (text, own) = (self.draft.text(next), self.draft.length(id));
            self.draft.replace(id, own, 0, &text, &mut []);
            for place in [&mut came.start, &mut came.end] {
                if let Spot::Text(of, unit) = place
                    && *of == next
                {
                    *place = Spot::Text(id, own + *unit);
                }
            }
            let Came { start, end } = came;
            self.draft.remove(next, &mut [start, end]);
        }
    }
}
