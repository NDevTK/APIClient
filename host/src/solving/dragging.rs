//! A drag that a page began (HTML §6.11), as Chromium's browser process has it: from there on the pointer is no page's, and the document that it is over
//! is told of the drag instead. It hears of what types the data are, and has the data once the person drops them there. The one that they came
//! from hears of the end, with what became of it.
//!
//! As in Chrome 159 a drag that begins in a page goes to no document of another origin in the same tab: `DragSecurityInfo::IsValidDragTarget`.
//!
//! What the person drags out of another program comes over any document that the pointer is over, by the same rule: that hears the types while it is
//! over it, and has the texts and the files themselves once they are let go there. No record of the solver has any of it.
//!
//! Over a window of another program that has what is dragged, as `host/window` says, and no document of the browser hears of it. Its source hears at the
//! end what that did with it.
//!
//! Residual. Not covered: a file that a page makes for another program, by Chrome's `DownloadURL`. The next diff builds: the download of its address into
//! the place that the other program names. Absence shows as: an attachment of a mail that cannot be dragged to the desktop.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use apiclient_messages::visit::{
    Act, CLIPBOARD, DragText, Dragged, Input, Keys, Place, Pointer, Stores, effect,
};
use apiclient_messages::{List, Str, custom_data};
use apiclient_window::Carried;
use apiclient_window::clipboard::Markup;
use url::Url;

use super::pointing::Space;
use super::{PageId, Root, Solving};
use crate::download_name::kind_of;
use crate::site::Site;

/// The window has the same numbers.
const _: () = {
    use apiclient_window::effect as window;
    assert!(
        effect::COPY == window::COPY
            && effect::LINK == window::LINK
            && effect::MOVE == window::MOVE
    );
};

/// How often a drag that stands still is told again: OLE's DD_DEFDRAGINTERVAL on Windows, and elsewhere kRepeatMouseMoveTimeout of Chromium's
/// x11_drag_drop_client, where the person's system has no such.
const AGAIN: Duration = Duration::from_millis(if cfg!(windows) { 50 } else { 350 });
/// Whether what is dragged is told of where it begins. OLE's loop, by which Chromium drags on Windows, tells it by the first way from there.
const IS_TOLD_AT_ONCE: bool = !cfg!(windows);
/// The buttons that are down as it falls: OLE has them as they are by then.
const FALLS_WITH: u32 = if cfg!(windows) { 0 } else { 1 };
/// How long a page may take to say what the drag does over it once the button is let go.
const ANSWERS: Duration = Duration::from_secs(1);
const NO_KEYS: Keys = Keys {
    alt: false,
    control: false,
    meta: false,
    shift: false,
};
/// Where the pointer is while what the person drags is over no page of the tab.
const NOWHERE: Place = Place(-1.0, -1.0);

/// What began in a document of a tab.
#[derive(Clone, Copy)]
struct Source {
    root: Root,
    space: Space,
}

pub struct Drag {
    /// None of what comes from another program.
    source: Option<Source>,
    data: Dragged,
    files: Vec<PathBuf>,
    /// The tab before the person, and where the pointer is in that.
    tab: Root,
    at: Pointer,
    /// The document that hears of it, those around that in the tab, from the outermost on, and where the pointer is in it.
    over: Option<Root>,
    around: Vec<Root>,
    there: [f64; 2],
    /// Those that heard of what types it has.
    knows: BTreeSet<Root>,
    /// The pointer is over what is not to hear of it, and what was under it before is so still.
    is_nowhere: bool,
    /// The last act, the document that is to answer it, and the place that this is of in that.
    asked: Option<(u32, Root, [f64; 2])>,
    /// The pointer went on since.
    is_behind: bool,
    /// What it does there.
    effect: u32,
    /// It is over another program, which would do this with it.
    outside: Option<u32>,
    /// When somebody was last told of it, or none before that.
    told: Option<Instant>,
    /// When the button was let go.
    dropped: Option<Instant>,
}

/// Files that a document is to have, and the act that drops them there.
pub struct Given {
    pub root: Root,
    pub files: Vec<PathBuf>,
    data: Dragged,
    pointer: Pointer,
    at: [f64; 2],
    /// The document that it came from, if it was one.
    source: Option<Root>,
}

/// A link that fell on a document.
pub struct Fell {
    over: Root,
    act: u32,
    list: Str<CLIPBOARD>,
    /// The site that it was dragged from. None: another program.
    pub from: Option<Site>,
}

impl Fell {
    pub fn address(&self) -> Option<Url> {
        first(&self.list)
    }
}

/// What the browser itself takes of a drag.
pub enum Taken {
    /// An address of a server.
    Link(Url),
    Text(String),
}

pub struct ForBrowser {
    pub taken: Taken,
    /// Of `effect`.
    pub does: u32,
    /// The document that it was dragged from. None: another program.
    pub source: Option<Root>,
}

/// RFC 2483 §5 The text/uri-list Internet Media Type: the first line that is an address.
fn line(list: &str) -> Option<&str> {
    let mut lines = list.lines();
    lines.find(|line| !line.is_empty() && !line.starts_with('#'))
}

/// What stands for an address that is kept from who is not to know it.
const BLOCKED: &str = "about:blank#blocked";

/// The first address of a list, if a server has it.
pub fn first(list: &str) -> Option<Url> {
    Url::parse(line(list)?, None).filter(|url| matches!(url.scheme(), "http" | "https"))
}

/// An address as a page may have it, where Chrome's `ChildProcessSecurityPolicyImpl::CanRequestURL` lets it know the like.
fn link(address: &str) -> Option<String> {
    let of = Url::parse(address, None)?;
    let is_kept = matches!(
        of.scheme(),
        "about" | "chrome" | "file" | "javascript" | "view-source"
    );
    let address = of.as_str().to_owned();
    Some(match is_kept && address != "about:blank" {
        true => BLOCKED.to_owned(),
        false => address,
    })
}

/// What another program has the person drag, as a page has it.
fn data(of: &Carried) -> Dragged {
    let custom = of.contents.custom.as_deref().and_then(custom_data::read);
    let custom = custom.unwrap_or_default().into_iter().map(|pair| {
        let [kind, text] = pair.map(|units| String::from_utf16_lossy(&units));
        (kind, Some(text))
    });
    let html = of.contents.html.as_ref().map(|html| html.text.clone());
    let texts = [
        ("text/plain", of.contents.text.clone()),
        ("text/uri-list", of.address.as_deref().and_then(link)),
        ("text/html", html),
    ];
    let texts = texts.map(|(kind, text)| (kind.to_owned(), text));
    let texts = texts.into_iter().chain(custom).filter_map(|(kind, text)| {
        Some(DragText {
            kind: Str::new(kind)?,
            text: Str::new(text?)?,
        })
    });
    let kinds = of.files.iter().map(|file| {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        Str::cut(kind_of(&name))
    });
    Dragged {
        texts: List::new(texts.take(64).collect()).expect("no more than those"),
        files: List::new(kinds.collect()).expect("so many were left"),
        allowed: of.allowed & effect::EVERY,
        is_dropped: false,
    }
}

/// The data without what they are.
fn types(of: &Dragged) -> Dragged {
    let texts = of.texts.iter().map(|of| {
        let mut of = of.clone();
        of.text = apiclient_messages::Str::cut("");
        of
    });
    Dragged {
        texts: List::new(texts.collect()).expect("as many as there were"),
        ..of.clone()
    }
}

impl Drag {
    fn of(
        source: Option<Source>,
        (data, files): (Dragged, Vec<PathBuf>),
        at: (Root, Pointer),
    ) -> Drag {
        Drag {
            source,
            data,
            files,
            tab: at.0,
            at: at.1,
            over: None,
            around: Vec::new(),
            there: [0.0; 2],
            knows: BTreeSet::new(),
            is_nowhere: false,
            asked: None,
            is_behind: false,
            effect: 0,
            outside: None,
            told: Some(Instant::now()),
            dropped: None,
        }
    }

    /// Whether it began in a page.
    pub fn is_own(&self) -> bool {
        self.source.is_some()
    }

    /// The document that it began in.
    fn root(&self) -> Option<Root> {
        self.source.as_ref().map(|of| of.root)
    }

    pub fn effect(&self) -> u32 {
        self.outside.unwrap_or(self.effect)
    }

    /// Whether it is over another program.
    pub fn is_outside(&self) -> bool {
        self.outside.is_some()
    }

    /// What of it another program may have.
    pub fn carried(&self) -> Carried {
        let (mut of, mut custom) = (Carried::default(), Vec::new());
        for DragText { kind, text } in self.data.texts.iter() {
            let whole = text.to_string();
            match &kind[..] {
                "text/plain" => of.contents.text = Some(whole),
                "text/html" => {
                    of.contents.html = Some(Markup {
                        text: whole,
                        part: None,
                    })
                }
                "text/uri-list" => {
                    of.address = line(text).and_then(link).filter(|of| of != BLOCKED);
                }
                kind => custom.push([kind, &whole].map(|of| of.encode_utf16().collect())),
            }
        }
        let has_custom = !custom.is_empty();
        of.contents.custom = has_custom.then(|| custom_data::write(&custom));
        of.allowed = self.data.allowed;
        of
    }

    /// The first address of a `text/uri-list` (RFC 2483 §5 The text/uri-list Internet Media Type), or else the text, and the document that it
    /// came from. None where neither is there, or its source lets nobody have a copy of it.
    pub fn for_browser(&self) -> Option<ForBrowser> {
        let texts = self.data.texts.iter();
        let of = |kind: &str| Some(texts.clone().find(|of| of.kind[..] == *kind)?.text.clone());
        let link = of("text/uri-list").and_then(|list| first(&list));
        let text = || of("text/plain").filter(|text| !text.trim().is_empty());
        let taken = link
            .map(Taken::Link)
            .or_else(|| Some(Taken::Text(text()?.to_string())))?;
        let mut both = [effect::COPY, effect::LINK].into_iter();
        Some(ForBrowser {
            taken,
            does: both.find(|of| self.data.allowed & of != 0)?,
            source: self.root(),
        })
    }

    /// The document of the tab before the person.
    pub fn tab(&self) -> Root {
        self.tab
    }
}

impl Solving {
    /// A document says that the person drags this out of it. It is so where the last press went to that document, and it is told that it is over
    /// where it is not.
    /// Answers how far the document stands from the corner of the tab.
    pub fn drags(&mut self, source: Root, data: Dragged) -> Option<[f64; 2]> {
        let page = self.pages.get(&source.0);
        let own = page.map(|page| (source.0, page.outer_of(source.1)));
        let held = self.held.as_ref().filter(|held| Some(held.to()) == own);
        let last = self.last_pointer.clone();
        let (Some(held), Some((at, buttons)), None) = (held, last, &self.drag) else {
            self.drag_is_over(source, 0);
            return None;
        };
        let corner = held.space().out([0.0; 2]);
        let source = Source {
            root: own.expect("it holds the press"),
            space: held.space(),
        };
        let mut drag = Drag::of(Some(source), (data, Vec::new()), (held.tab(), at));
        // The person may have let go before the page came to say it.
        drag.dropped = (buttons & 1 == 0).then(Instant::now);
        let is_told = IS_TOLD_AT_ONCE || drag.dropped.is_some();
        drag.told = None;
        self.drag = Some(drag);
        self.held = None;
        if is_told {
            self.goes_over();
        }
        Some(corner)
    }

    /// The person has this over a tab, from another program, or nothing any more.
    pub fn carries(&mut self, tab: Root, of: Option<Carried>) {
        let is_other = self.drag.as_ref().is_some_and(|drag| drag.source.is_some());
        if is_other {
            return;
        }
        self.drag_ends();
        let Some(mut of) = of else {
            return;
        };
        of.files.truncate(4096);
        let data = data(&of);
        let keys = self
            .last_pointer
            .as_ref()
            .map(|(pointer, _)| pointer.keys.clone());
        let at = Pointer {
            number: 0,
            act: Act::Move,
            at: NOWHERE,
            moved: Place(0.0, 0.0),
            screen: Place(0.0, 0.0),
            buttons: 1,
            keys: keys.unwrap_or(NO_KEYS),
        };
        self.drag = Some(Drag::of(None, (data, of.files), (tab, at)));
    }

    /// The person let go of it.
    pub fn lets_fall(&mut self) {
        let Some(drag) = self.drag.as_mut().filter(|drag| drag.source.is_none()) else {
            return;
        };
        drag.dropped = Some(Instant::now());
        if drag.asked.is_none() {
            self.drops();
        }
    }

    /// Another tab is before the person, over which another program goes on to drag.
    pub fn drag_follows(&mut self, tab: Root) {
        if let Some(drag) = self.drag.as_mut().filter(|drag| !drag.is_own()) {
            (drag.tab, drag.at.at) = (tab, NOWHERE);
        }
    }

    /// What a page has dragged is over another program from now on, which would do this with it, or did, or over none any more.
    pub fn drag_is_outside(&mut self, does: Option<u32>) {
        let Some(drag) = self.drag.as_mut().filter(|drag| drag.is_own()) else {
            return;
        };
        let was = std::mem::replace(&mut drag.outside, does);
        if was.is_none() != does.is_none() && drag.asked.is_none() && drag.dropped.is_none() {
            self.goes_over();
        }
    }

    /// The browser itself took what was dragged: its source hears what became of it, and no page of the rest.
    pub fn is_taken(&mut self) {
        if let Some(mut drag) = self.drag.take() {
            let does = drag.for_browser().map_or(0, |of| of.does);
            if let Some(over) = drag.over {
                self.leaves(over, &drag.at);
            }
            drag.effect = does;
            self.is_dragged(drag);
        }
    }

    pub fn dragged(&self) -> Option<&Drag> {
        self.drag.as_ref()
    }

    /// The pointer did something in this tab while something is dragged, of which the pages hear as `goes_over` has it.
    pub(super) fn drags_on(&mut self, tab: Root, pointer: &Pointer) -> bool {
        let Some(drag) = self.drag.as_mut() else {
            return false;
        };
        if matches!(pointer.act, Act::Wheel { .. }) || drag.dropped.is_some() {
            return true;
        }
        let is_own = drag.source.is_some();
        if !is_own && matches!(pointer.act, Act::Press { .. }) {
            // The other program is through with it, and did not say so.
            self.drag_ends();
            return false;
        }
        // The browser's own page beside it takes nothing.
        if !is_own && tab != drag.tab {
            return true;
        }
        let is_let_go = is_own && matches!(pointer.act, Act::Release { button: 0, .. });
        let mut new = Pointer {
            act: Act::Move,
            ..pointer.clone()
        };
        if !is_own {
            // The other program has the pointer, and its button is down.
            new.buttons = 1;
            if matches!(pointer.act, Act::Leave) {
                new.at = NOWHERE;
            }
        }
        let is_same = (drag.tab, drag.at.at) == (tab, new.at);
        (drag.tab, drag.at) = (tab, new);
        drag.dropped = is_let_go.then(Instant::now);
        match drag.asked {
            // The document said by now what the drag does there.
            None if is_let_go && is_same && drag.told.is_some() => self.drops(),
            None => self.goes_over(),
            Some(_) => drag.is_behind |= !is_same,
        }
        true
    }

    /// The outermost document that would hear of the drag where the pointer is, and where it is in that.
    fn under_drag(&self) -> Option<(Root, [f64; 2])> {
        let drag = self.drag.as_ref().filter(|drag| drag.outside.is_none())?;
        let at = [drag.at.at.0, drag.at.at.1];
        let is_in = |root: Root, at: [f64; 2]| {
            let size = self.size_of(root).map(f64::from);
            (0..2).all(|axis| (0.0..size[axis]).contains(&at[axis]))
        };
        if !is_in(drag.tab, at) {
            return None;
        }
        // In the tab of the source its own renderer alone hears of it.
        match drag.source {
            Some(Source { root, space }) if self.is_in_frame(drag) => {
                let own = space.into(at);
                is_in(root, own).then_some((root, own))
            }
            _ => Some((drag.tab, at)),
        }
    }

    /// Whether it began in a document that has a frame of the tab, which another renderer has.
    fn is_in_frame(&self, drag: &Drag) -> bool {
        let is_other = |root: &Root| root.0 != drag.tab.0 && self.top_of(*root) == Some(drag.tab);
        drag.root().as_ref().is_some_and(is_other)
    }

    /// Tells the document under the pointer of the drag, and the one that it was over before that it is no more, or ends it.
    fn goes_over(&mut self) {
        let under = self.under_drag();
        let is_nowhere = under.is_none()
            && self
                .drag
                .as_ref()
                .is_some_and(|drag| self.is_in_frame(drag));
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        drag.is_behind = false;
        drag.told = Some(Instant::now());
        drag.is_nowhere = is_nowhere;
        match under {
            // One that is around the document that it is over says whether it is there still.
            Some((root, at)) if drag.around.contains(&root) => self.asks(root, at),
            Some((root, at)) => self.comes_over(root, at, Vec::new()),
            None if is_nowhere => {}
            None => self.goes_out(),
        }
        let is_through = |drag: &Drag| drag.asked.is_none() && drag.dropped.is_some();
        if self.drag.as_ref().is_some_and(is_through) {
            self.drops();
        }
    }

    /// It is over no document any more.
    fn goes_out(&mut self) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        (drag.effect, drag.asked) = (0, None);
        drag.around.clear();
        let pointer = drag.at.clone();
        if let Some(over) = drag.over.take() {
            self.leaves(over, &pointer);
        }
    }

    /// The document has it from here on, within these.
    fn comes_over(&mut self, root: Root, at: [f64; 2], around: Vec<Root>) {
        if self
            .drag
            .as_ref()
            .is_some_and(|drag| drag.over != Some(root))
        {
            self.goes_out();
            let drag = self.drag.as_mut().expect("just seen");
            (drag.over, drag.around) = (Some(root), around);
            // It comes in by one act and is over it by the next, as Chrome has both.
            self.asks(root, at);
        }
        self.asks(root, at);
    }

    /// Has the document say what the drag does at this place of it.
    fn asks(&mut self, root: Root, at: [f64; 2]) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let pointer = drag.at.clone();
        if drag.over == Some(root) {
            drag.there = at;
        }
        if drag.knows.insert(root) {
            let data = types(&drag.data);
            self.has_drag(root, data);
        }
        let asked = self.acts(root, Act::Drag, &pointer, at);
        let drag = self.drag.as_mut().expect("just seen");
        drag.asked = asked.map(|number| (number, root, at));
    }

    /// The document says that a frame of another renderer is there, which has this document: see `Did::Passes`.
    pub(super) fn drag_passes(&mut self, (by, act): (Root, u32), (to, at): (Root, [f64; 2])) {
        let Some(drag) = self.drag.as_ref() else {
            return;
        };
        if drag.asked.is_none_or(|of| (of.0, of.1) != (act, by)) {
            return;
        }
        // One that began in this tab goes to no document of another origin there.
        let is_nowhere = drag
            .root()
            .is_some_and(|root| self.top_of(root) == Some(drag.tab));
        let drag = self.drag.as_mut().expect("just seen");
        drag.asked = None;
        if is_nowhere {
            drag.is_nowhere = true;
            if drag.is_behind {
                self.goes_over();
            } else if drag.dropped.is_some() {
                self.drops();
            }
        } else if drag.over == Some(to) || drag.around.contains(&to) {
            self.asks(to, at);
        } else {
            let place = drag.around.iter().position(|root| *root == by);
            let mut around = std::mem::take(&mut drag.around);
            around.truncate(place.unwrap_or(around.len()));
            around.push(by);
            self.comes_over(to, at, around);
        }
    }

    /// The stores of the document have this of the drag. Those of the solver never do: it is the person's own.
    fn has_drag(&mut self, (page, document): Root, data: Dragged) {
        let stores = Stores::Dragged { data };
        self.does(page, |renderer, at| renderer.stores(document, at, &stores));
    }

    /// Gives a document an act of the drag. Its number, or none where nobody has it.
    fn acts(&mut self, root: Root, act: Act, pointer: &Pointer, [x, y]: [f64; 2]) -> Option<u32> {
        self.acts_at += 1;
        let number = self.acts_at;
        let pointer = Pointer {
            number,
            act,
            at: Place(x, y),
            moved: Place(0.0, 0.0),
            ..pointer.clone()
        };
        let window = self.shown_with(root.0, root.1)?.window;
        let is_there = self.person_at(root.0, (window, root.1), Input::Pointer { pointer });
        is_there.then_some(number)
    }

    /// The document hears that the drag is over it no more. Chrome 159 says no place of that.
    fn leaves(&mut self, root: Root, pointer: &Pointer) {
        let pointer = Pointer {
            screen: Place(0.0, 0.0),
            buttons: 1,
            ..pointer.clone()
        };
        self.acts(root, Act::DragLeave, &pointer, [0.0; 2]);
    }

    /// A document says what the drag does over it, by the act of this number.
    pub fn drag_is(&mut self, (page, _): Root, act: u32, does: u32) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let its = drag.asked.filter(|of| (of.0, of.1.0) == (act, page));
        let Some((_, root, at)) = its else {
            return;
        };
        drag.asked = None;
        if drag.over != Some(root) {
            // It came out of the frame that it was over.
            let place = drag.around.iter().position(|of| *of == root);
            let mut around = std::mem::take(&mut drag.around);
            around.truncate(place.unwrap_or(0));
            return self.comes_over(root, at, around);
        }
        // One of those that the source allows, and no more than one.
        let does = does & drag.data.allowed;
        drag.effect = if does.count_ones() == 1 { does } else { 0 };
        if drag.is_behind {
            self.goes_over();
        } else if drag.dropped.is_some() {
            self.drops();
        }
    }

    /// The button was let go, and what is under the pointer said what that does.
    fn drops(&mut self) {
        let Some(mut drag) = self.drag.take() else {
            return;
        };
        if let Some(does) = drag.outside {
            (drag.effect, drag.is_nowhere) = (does, false);
            if let Some(over) = drag.over.take() {
                self.leaves(over, &drag.at);
            }
        }
        if let Some(over) = drag.over {
            if drag.effect == 0 || drag.is_nowhere {
                self.leaves(over, &drag.at);
            } else {
                let data = Dragged {
                    is_dropped: true,
                    ..drag.data.clone()
                };
                let pointer = Pointer {
                    buttons: FALLS_WITH,
                    ..drag.at.clone()
                };
                self.falls = Some(Given {
                    root: over,
                    files: drag.files.clone(),
                    data,
                    pointer,
                    at: drag.there,
                    source: drag.root(),
                });
                if drag.files.is_empty() {
                    let given = self.falls.take().expect("just made");
                    self.falls_on(given);
                }
            }
        }
        self.is_dragged(drag);
    }

    /// What fell with files, which the document is to have before `falls_on`, once `may` says so of its page.
    pub fn falls(&mut self, may: impl Fn(PageId) -> bool) -> Option<Given> {
        self.falls.take_if(|given| may(given.root.0))
    }

    /// The document has its files, if there are any, and what the person let go falls on it.
    pub fn falls_on(&mut self, given: Given) {
        let mut texts = given.data.texts.iter();
        let link = texts.find(|of| &of.kind[..] == "text/uri-list");
        let link = link.map(|of| of.text.clone());
        self.has_drag(given.root, given.data);
        let act = self.acts(given.root, Act::Drop, &given.pointer, given.at);
        self.fell = act.zip(link).map(|(act, list)| Fell {
            over: given.root,
            act,
            list,
            from: given.source.and_then(|(page, _)| self.own_site(page)),
        });
    }

    /// The document has no use for the link that fell on it by this act: what that is, by what was dragged and not by what the document says. Once.
    pub fn opens_fallen(&mut self, root: Root, act: u32) -> Option<Fell> {
        self.fell.take_if(|of| (of.over, of.act) == (root, act))
    }

    /// The source hears that the drag is over, and what is under the pointer hears of that again.
    fn is_dragged(&mut self, drag: Drag) {
        if let Some(Source { root, space }) = drag.source {
            let [x, y] = space.into([drag.at.at.0, drag.at.at.1]);
            let pointer = Pointer {
                buttons: 0,
                at: Place(x, y),
                ..drag.at.clone()
            };
            let effect = if drag.is_nowhere { 0 } else { drag.effect };
            self.tells(root.0, root.1, Input::DragEnds { pointer, effect });
        }
        if drag.at.at != NOWHERE {
            let pointer = Pointer {
                act: Act::Move,
                buttons: 0,
                ..drag.at
            };
            self.gives_person(drag.tab, Input::Pointer { pointer });
        }
    }

    /// The document is told that what it says is dragged is not.
    fn drag_is_over(&mut self, (page, document): Root, effect: u32) {
        if let Some((pointer, _)) = self.last_pointer.clone() {
            self.tells(page, document, Input::DragEnds { pointer, effect });
        }
    }

    /// The person gives it up, by Escape or by taking it out of the window.
    pub fn drag_ends(&mut self) -> bool {
        let Some(mut drag) = self.drag.take() else {
            return false;
        };
        if let Some(over) = drag.over {
            self.leaves(over, &drag.at);
        }
        drag.effect = 0;
        self.is_dragged(drag);
        true
    }

    /// A page is gone, which a drag may have come from or be over.
    pub(super) fn drag_loses(&mut self, page: PageId) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        if drag.root().is_some_and(|root| root.0 == page) {
            self.drag = None;
            return;
        }
        let is_its = |root: &Root| root.0 == page;
        drag.knows.retain(|root| !is_its(root));
        if drag.over.iter().chain(&drag.around).any(is_its) {
            (drag.over, drag.asked, drag.effect) = (None, None, 0);
            drag.around.clear();
        }
    }

    /// Tells it again where the pointer stands still, and drops where nobody answers. When that is next.
    pub fn drag_goes_on(&mut self) -> Option<Instant> {
        let due = |drag: &Drag| match drag.dropped {
            Some(at) => Some(at + ANSWERS),
            None => drag.told.map(|told| told + AGAIN),
        };
        let drag = self.drag.as_ref()?;
        if due(drag)? <= Instant::now() {
            match (drag.dropped, drag.asked) {
                (Some(_), _) => self.drops(),
                (None, None) => self.goes_over(),
                (None, Some(_)) => {
                    self.drag.as_mut().expect("just seen").told = Some(Instant::now());
                }
            }
        }
        self.drag.as_ref().and_then(due)
    }
}
