//! The visit as the person has it before them, where it is the one path: its clock goes no further than the person's own, so what they do
//! comes to the page as it is then, and a request without an answer had none by now. The path waits in one place for whatever comes first,
//! and a page that has nothing left to do keeps its world, since the person may do more to it.

use crate::explorer::{Explorer, Here, Waiting, Waits};
use crate::network::Given;
use crate::stand::Stand;
use renderer_heap::Value;
use renderer_page::caches::Change;
use renderer_page::databases;
use renderer_page::locks;
use renderer_page::others::From;
use renderer_page::service_workers;
use renderer_page::service_workers::does::{Client, Worker};
use renderer_page::shared_worker::Thrown;
use renderer_page::{
    Act, Area, Became, Carried, Changed, Choice, Clip, Composes, Edit, File, Goes, Key, Keys,
    Pages, Permits, Pointer, Steps, TextPiece, Visit, Window,
};
use std::collections::VecDeque;

/// Where a message comes from: from the first of these windows to the second, or to the port of this number.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Sender {
    Window([u32; 2]),
    Port(u32),
    Client(u32, Client),
    Fellow(u32, Worker),
    Worker(u32, Worker),
    Channel(u32, String),
}

/// A message of another renderer, which that posted on the visit.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Posted {
    pub from: Sender,
    /// That of who sent it, by the zone's record.
    pub origin: String,
    /// The first that came has 1, and each behind it one more.
    pub number: u32,
    /// How many messages the page had posted, wherever those went, up to the last that had come to the sender by then.
    pub read: u32,
    /// Of one from window to window how many had been posted from that one to this with it.
    pub place: u32,
    /// Whether the person had done something in the sender's page.
    pub is_acted: bool,
    pub value: Vec<u8>,
    pub ports: Vec<u32>,
}

/// What another document of the page finds, which who runs it has.
pub trait Finds {
    fn visit(&self, run: &mut dyn FnMut(&Visit<'_>));
}

/// What the person does, and what of the page's other renderers this one hears of.
pub enum Input {
    /// See `Pages::joins`.
    Joins {
        window: u32,
        number: u32,
        finds: Box<dyn Finds>,
    },
    /// Of the text of a document of this number: see `Pages::feed`.
    Reads {
        number: u32,
        text: TextPiece<String>,
    },
    /// The `about:blank` in this window, which one of the documents opened, has a number and is seen: see `Changed::Stands`.
    Stands {
        window: u32,
        number: u32,
        sizes: Window,
    },
    Pointer(u32, Pointer),
    Key(Typed),
    Goes(Goes),
    History {
        window: u32,
        steps: Steps,
        is_joint: bool,
        heard: u32,
    },
    /// What `Changed` has of the same names, with their texts and bytes.
    Windows(Became),
    PostsTaken(u32),
    Window(u32, Window),
    AsksToLeave(u32),
    Retires(u32),
    Stops(u32),
    /// Who runs the page wants to know when the document of this number is painted as it is then: see `Explorer::is_drawn`.
    Draws {
        document: u32,
        number: u32,
    },
    /// See `Changed::Picker`.
    Picker {
        number: u32,
        window: u32,
        document: u32,
        size: [u32; 2],
    },
    PickerRefused(u32),
    /// See `Changed::FilmBreaks`.
    FilmBreaks(u32, crate::FilmBreak),
    /// See `Changed::Pastes`.
    Pastes(Clip),
    /// See `Composes`, which has the text, what is selected of it and what the input method is at.
    Composes(String, [[u32; 2]; 2]),
    Writes(String),
    EndsComposing,
    /// See `Changed::Reads`.
    HasClipboard {
        window: u32,
        number: u32,
        clip: Option<Clip>,
    },
    /// See `Changed::Permits`.
    Permits {
        window: u32,
        now: Permits,
    },
    /// See `Changed::Finds`, and the two behind it.
    Finds {
        window: u32,
        number: u32,
        text: String,
    },
    FindsNext {
        window: u32,
        number: u32,
        how: [bool; 3],
    },
    EndsFind {
        window: u32,
        selects: bool,
    },
    /// See `Changed::Pings`.
    Pings {
        window: u32,
        number: u32,
    },
    /// See `Changed::Dragged`, and the one behind it.
    Dragged {
        window: u32,
        texts: Vec<[String; 2]>,
        files: Vec<String>,
        given: Option<Vec<File>>,
        allowed: u32,
    },
    DragEnds(u32, Pointer, u32),
    /// See `Changed::Fills`, and the one behind it.
    Fills {
        window: u32,
        is_on: bool,
        number: u32,
    },
    FrameFills {
        window: u32,
        is_on: bool,
    },
    /// See `Changed::FrameSettles`.
    FrameSettles {
        window: u32,
        number: u32,
    },
    /// See `Changed::Menu`.
    Menu(Choice),
    /// See `Changed::Chosen`.
    Chosen(u32, Option<Vec<File>>),
    Moves {
        window: u32,
        address: String,
        replaces: bool,
    },
    FrameGoes {
        window: u32,
        number: u32,
        is_first: bool,
    },
    Posted(Posted),
    PortCloses(u32),
    /// See `Changed::Connects`, and the one behind it.
    Connects(u32),
    ConnectFails(u32, Option<Thrown>),
    Focuses {
        window: u32,
        is_left: bool,
    },
    Tabs {
        window: u32,
        is_on: bool,
    },
    Holds {
        window: u32,
        is_held: bool,
    },
    Turns {
        window: u32,
        delta: [f64; 2],
    },
    Touched,
    /// They answer the dialog of this number: by OK or not, and with this in the field of a prompt.
    Answers {
        number: u32,
        is_ok: bool,
        text: String,
    },
    Cookies {
        window: u32,
        all: Vec<String>,
        written: u32,
    },
    Stored {
        window: u32,
        kind: Area,
        key: Option<String>,
        value: Option<String>,
        by: String,
    },
    /// Another renderer, or the person, changed the caches of the document in this window.
    Caches {
        window: u32,
        change: Change,
    },
    /// The same of its databases.
    Databases {
        window: u32,
        change: databases::Change,
    },
    /// The same of its locks.
    Locks {
        window: u32,
        change: locks::Broken,
    },
    /// See `Changed::Workers`, and the one behind it.
    Workers {
        window: u32,
        change: service_workers::Change,
    },
    Event(service_workers::Event),
    /// What a page of the browser's own holds, and the id of the element in it that is to be seen, or nothing.
    Content {
        edits: Vec<Edit>,
        seen: String,
    },
}

/// A `Key` with its texts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Typed {
    pub act: u32,
    pub is_down: bool,
    pub key: String,
    pub code: String,
    pub number: u32,
    pub location: u32,
    pub repeats: bool,
    pub text: String,
    pub keys: Keys,
}

impl Input {
    /// Takes a move of the pointer into the one before it, which the page has not come to: Pointer Events §10 "coalesced events".
    ///
    /// Residual. Not covered: what the one was made of, so that getCoalescedEvents() of a move that a person made has nothing in it, where Chrome's
    /// has each and at least one. The next diff builds: the moves kept beside the act, and an event for each as the page asks. Absence shows as: a
    /// page to draw on that goes by that list, on which no line comes.
    fn goes_on_with(&mut self, next: &Input) -> bool {
        let (Input::Pointer(window, own), Input::Pointer(of, next)) = (self, next) else {
            return false;
        };
        let is_move = |of: &Pointer| of.act == Act::Move;
        let is_one = is_move(own) && is_move(next) && own.buttons == next.buttons;
        let is_one = is_one && window == of;
        if !is_one || own.keys != next.keys {
            return false;
        }
        let moved = [0, 1].map(|axis: usize| own.moved[axis] + next.moved[axis]);
        *own = Pointer { moved, ..*next };
        true
    }

    /// What changes outside of the page.
    pub(crate) fn changes(&self) -> Changed<'_> {
        match self {
            Input::Window(window, sizes) => Changed::Window(*window, *sizes),
            Input::AsksToLeave(window) => Changed::AsksToLeave(*window),
            Input::Retires(window) => Changed::Retires(*window),
            Input::Stops(window) => Changed::Stops(*window),
            Input::Picker {
                number,
                window,
                document,
                size,
            } => Changed::Picker {
                number: *number,
                window: *window,
                document: *document,
                size: *size,
            },
            Input::Pastes(clip) => Changed::Pastes(clip),
            Input::Composes(text, [selected, now]) => {
                Changed::Composes(Composes::Text(text, *selected, *now))
            }
            Input::Writes(text) => Changed::Composes(Composes::Writes(text)),
            Input::EndsComposing => Changed::Composes(Composes::Ends),
            Input::HasClipboard {
                window,
                number,
                clip,
            } => Changed::Reads {
                window: *window,
                number: *number,
                clip: clip.as_ref(),
            },
            Input::Permits { window, now } => Changed::Permits {
                window: *window,
                now: *now,
            },
            Input::Finds {
                window,
                number,
                text,
            } => Changed::Finds {
                window: *window,
                number: *number,
                text,
            },
            Input::FindsNext {
                window,
                number,
                how,
            } => Changed::FindsNext {
                window: *window,
                number: *number,
                how: *how,
            },
            Input::EndsFind { window, selects } => Changed::EndsFind {
                window: *window,
                selects: *selects,
            },
            Input::Pings { window, number } => Changed::Pings {
                window: *window,
                number: *number,
            },
            Input::Dragged {
                window,
                texts,
                files,
                given,
                allowed,
            } => Changed::Dragged(
                *window,
                Carried {
                    texts,
                    files,
                    given: given.as_deref(),
                    allowed: *allowed,
                },
            ),
            Input::DragEnds(window, pointer, effect) => {
                Changed::DragEnds(*window, *pointer, *effect)
            }
            Input::Fills {
                window,
                is_on,
                number,
            } => Changed::Fills {
                window: *window,
                is_on: *is_on,
                number: *number,
            },
            Input::FrameFills { window, is_on } => Changed::FrameFills {
                window: *window,
                is_on: *is_on,
            },
            Input::FrameSettles { window, number } => Changed::FrameSettles {
                window: *window,
                number: *number,
            },
            Input::Menu(choice) => Changed::Menu(*choice),
            Input::PickerRefused(number) => Changed::PickerRefused(*number),
            Input::FilmBreaks(film, at) => Changed::FilmBreaks(*film, *at),
            Input::Chosen(number, files) => Changed::Chosen(*number, files.as_deref()),
            Input::Pointer(window, pointer) => Changed::Pointer(*window, *pointer),
            Input::Key(of) => Changed::Key(Key {
                act: of.act,
                is_down: of.is_down,
                key: &of.key,
                code: &of.code,
                number: of.number,
                location: of.location,
                repeats: of.repeats,
                text: &of.text,
                keys: of.keys,
            }),
            Input::Content { edits, seen } => Changed::Content { edits, seen },
            Input::Windows(what) => Changed::Windows(what),
            Input::Goes(goes) => Changed::Goes(goes),
            Input::History {
                window,
                steps,
                is_joint,
                heard,
            } => Changed::History {
                window: *window,
                steps: *steps,
                is_joint: *is_joint,
                heard: *heard,
            },
            Input::FrameGoes {
                window,
                number,
                is_first,
            } => Changed::FrameGoes {
                window: *window,
                number: *number,
                is_first: *is_first,
            },
            Input::Moves {
                window,
                address,
                replaces,
            } => Changed::Moves {
                window: *window,
                address,
                replaces: *replaces,
            },
            Input::PostsTaken(bytes) => Changed::PostsTaken(*bytes),
            Input::Posted(of) => Changed::Posted {
                from: match &of.from {
                    Sender::Window(windows) => From::Window(*windows, &of.origin),
                    Sender::Port(number) => From::Port(*number),
                    Sender::Client(number, client) => From::Client(*number, client),
                    Sender::Fellow(number, worker) => From::Fellow(*number, worker),
                    Sender::Worker(window, worker) => From::Worker(*window, worker),
                    Sender::Channel(window, name) => From::Channel(*window, name),
                },
                number: [of.number, of.place],
                value: &of.value,
                ports: &of.ports,
            },
            Input::PortCloses(number) => Changed::PortCloses(*number),
            Input::Connects(number) => Changed::Connects(*number),
            Input::ConnectFails(number, thrown) => Changed::ConnectFails(*number, thrown.as_ref()),
            Input::Focuses { window, is_left } => Changed::Focuses {
                window: *window,
                is_left: *is_left,
            },
            Input::Tabs { window, is_on } => Changed::Tabs {
                window: *window,
                is_on: *is_on,
            },
            Input::Holds { window, is_held } => Changed::Holds {
                window: *window,
                is_held: *is_held,
            },
            Input::Turns { window, delta } => Changed::Turns {
                window: *window,
                delta: *delta,
            },
            Input::Touched => Changed::Touched,
            Input::Cookies {
                window,
                all,
                written,
            } => Changed::Cookies {
                window: *window,
                all,
                written: *written,
            },
            Input::Caches { window, change } => Changed::Caches {
                window: *window,
                change,
            },
            Input::Databases { window, change } => Changed::Databases {
                window: *window,
                change,
            },
            Input::Locks { window, change } => Changed::Locks {
                window: *window,
                change: *change,
            },
            Input::Workers { window, change } => Changed::Workers {
                window: *window,
                change,
            },
            Input::Event(event) => Changed::Event(event),
            Input::Stored {
                window,
                kind,
                key,
                value,
                by,
            } => Changed::Stored {
                window: *window,
                kind: *kind,
                key: key.as_deref(),
                value: value.as_deref(),
                by: Some(by),
            },
            Input::Stands {
                window,
                number,
                sizes,
            } => Changed::Stands {
                window: *window,
                number: *number,
                sizes: *sizes,
            },
            Input::Joins { .. }
            | Input::Reads { .. }
            | Input::Draws { .. }
            | Input::Answers { .. } => {
                unreachable!("the page does something with it")
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Person {
    /// The path while it waits, and when the page does something by itself, where that is known.
    asleep: Option<Waiting>,
    due: Option<f64>,
    /// Whether the frame that shows what the person did last is still to come.
    is_awaited: bool,
    /// What the person did that the page has not come to, with the moment of each.
    inputs: VecDeque<(f64, Input)>,
    /// The moment of the last that the page was told of: see `moment`.
    told: Option<f64>,
}

impl Person {
    /// The moment of what is told now, which happened at that one by the clock of who tells it. The page has all that it is told, of the person, of its
    /// documents and of its requests, in the order that it was told in, whatever was measured of each: so each has a moment of its own behind the one
    /// before it. That is more than Chrome 159 promises, where the person's inputs, the bodies of requests, a frame's own messages and a port's
    /// each come by a pipe of their own, and one pipe says nothing of another.
    pub(crate) fn moment(&mut self, at: f64) -> f64 {
        // Two moments so far apart are not one by the clock of the page, which counts from 1970.
        const APART: f64 = 1.0 / 1024.0;
        let at = self.told.map_or(at, |last| at.max(last + APART));
        self.told = Some(at);
        at
    }
}

/// What comes to the page next.
#[derive(Clone, Copy)]
enum Next {
    Answer(Given),
    Input,
    /// The page's own timer or frame.
    Page,
    /// A frame that the page does not hear of: something in it moves, and the person looks.
    Moves,
}

impl Explorer<'_> {
    /// So much time has gone by outside of the page, in milliseconds since it began: what a person has the visit before them for, and how
    /// long a request may have had no answer.
    pub fn clock(&mut self, at: f64) {
        self.gone = self.gone.max(self.told_as(at));
        match self.person {
            Some(_) => self.wakes(),
            None => self.wakes_late(),
        }
    }

    /// The moment nearest to this one that the page's clock can show: that counts from 1970, and by its numbers what is due now is so by both.
    fn told_as(&self, at: f64) -> f64 {
        let start = self.pages.interpreter.start;
        (start + at) - start
    }

    /// The person does this now, so many milliseconds after the page began.
    pub fn does(&mut self, at: f64, input: Input) {
        let at = self.told_as(at);
        let person = self.person.as_mut();
        let person = person.expect("a person has the visit before them alone");
        // One that goes on with the last is one with it, unless the page is told of something else between them.
        let last = person.inputs.back_mut();
        let last = last.filter(|(at, _)| Some(*at) == person.told);
        if !last.is_some_and(|(_, last)| last.goes_on_with(&input)) {
            let at = person.moment(at);
            person.inputs.push_back((at, input));
        }
        // What was told is there now, though its own moment is behind the clock of who tells it.
        let at = person.told.map_or(at, |told| at.max(told));
        self.clock(at);
    }

    /// Lets the visit look again at what comes next.
    pub(crate) fn wakes(&mut self) {
        let person = self.person.as_mut();
        if let Some(path) = person.and_then(|person| person.asleep.take()) {
            self.goes_on(path.into());
        }
    }

    /// The page can do nothing by itself before so many milliseconds pass, or before something comes. Whether the path goes on now.
    pub(crate) fn goes_on_alone(&mut self, here: &mut Here, passes: Option<f64>) -> bool {
        let now = self.since();
        let answer = self.next_answer(here);
        let person = self.person.as_ref().expect("the visit is alone");
        let input = person.inputs.front();
        let input = input.filter(|(_, input)| passes.is_none() || !self.is_early(input));
        let input = input.map(|(at, _)| (*at, Next::Input));
        let person = self.person.as_mut().expect("just seen");
        let start = self.pages.interpreter.start;
        let answer = answer.map(|given| (given.came - start, Next::Answer(given)));
        let page = passes.map(|passes| (now + passes, Next::Page));
        // In the order in which they came, though the path is behind all of them; and what the stores have now is there before the reply that brought it.
        let all = [input, answer, page].into_iter().flatten();
        let own = all.min_by(|a, b| a.0.total_cmp(&b.0));
        let own = own.map(|(at, next)| (at.max(now), next));
        let due = own.map(|(at, _)| at);
        person.due = due;
        let moves = self.moves_at();
        let moves = moves.map(|at| (self.told_as(at), Next::Moves));
        let first = moves.or(own);
        let Some((at, next)) = first.filter(|(at, _)| *at <= self.gone) else {
            self.visit_at = due.map_or(self.gone, |due| due.min(self.gone));
            return false;
        };
        match next {
            Next::Page => {}
            Next::Moves => {
                // It shows what is so now: what lay between was not to be seen in time.
                let until = due.map_or(self.gone, |due| due.min(self.gone));
                self.pages.pass(&mut self.world, until.max(now) - now);
                self.pages.waits_again(&mut self.world);
                self.moved();
            }
            Next::Answer(given) => self.give_answer(here, given),
            Next::Input => {
                let person = self.person.as_mut().expect("just seen");
                let (_, input) = person.inputs.pop_front().expect("one was looked at");
                self.pages.pass(&mut self.world, at - now);
                let world = &mut self.world;
                match input {
                    Input::Answers {
                        number,
                        is_ok,
                        text,
                    } => self.pages.answers_dialog(world, number, is_ok, &text),
                    Input::Joins {
                        window,
                        number,
                        finds,
                    } => {
                        finds.visit(&mut |visit| {
                            self.pages.joins(world, [window, number], visit);
                        });
                        self.drops_gone();
                        self.pictures.iter_mut().for_each(|of| of.begins(number));
                    }
                    Input::Draws { document, number } => {
                        self.pages.waits_again(world);
                        self.draws(document, number);
                    }
                    Input::Reads { number, text } => {
                        let text = text.map(|text| Value::name(self.store.name(&text).0));
                        self.pages.feed(world, number, text);
                    }
                    input => {
                        let retires = matches!(input, Input::Retires(_));
                        let begins = match input {
                            Input::Stands { number, .. } => Some(number),
                            _ => None,
                        };
                        self.pages.changed(world, &input.changes());
                        if let Input::Picker { document, .. } = input {
                            self.pictures.iter_mut().for_each(|of| of.begins(document));
                        }
                        if retires || begins.is_some() {
                            self.drops_gone();
                        }
                        if let (Some(number), Some(pictures)) = (begins, &mut self.pictures) {
                            pictures.begins(number);
                        }
                    }
                }
            }
        }
        true
    }

    /// Whether the page has something to do first: a document hears that it goes before the next one is there in its place.
    fn is_early(&self, input: &Input) -> bool {
        match input {
            Input::Joins { window, .. } => self.pages.is_retiring(&self.world, *window),
            _ => false,
        }
    }

    /// Whether something that the person did, or an answer, waits for the page.
    pub(crate) fn hears_outside(&mut self, here: &mut Here) -> bool {
        let person = self.person.as_ref().expect("the visit is alone");
        let is_there = |(at, input): &(f64, Input)| *at <= self.gone && !self.is_early(input);
        if person.inputs.front().is_some_and(is_there) {
            return true;
        }
        let start = self.pages.interpreter.start;
        self.next_answer(here)
            .is_some_and(|given| given.at - start <= self.gone)
    }

    /// When the visit, which rests, has a frame for its animations alone, if the person sees one move. At one moment the page's own frame comes
    /// first, which shows what moves as well: two clocks that count from other moments round it by less than a millisecond.
    pub fn moves_at(&self) -> Option<f64> {
        let due = self.person.as_ref()?.due;
        // One that is owed is so from when the visit came to rest.
        let at = self.pictures.as_ref()?.moves_at()?;
        let at = at.max(self.visit_at.min(self.gone));
        due.is_none_or(|due| at + 1.0 < due).then_some(at)
    }

    /// The visit rests until something comes.
    pub(crate) fn sleeps(&mut self, mut here: Here) {
        self.assumes(&mut here);
        here.way.printed = std::mem::take(&mut self.pages.interpreter.printed);
        self.pages.waits_again(&mut self.world);
        let is_awaited = self.pages.is_awaited(&mut self.world);
        let person = self.person.as_mut().expect("the visit is alone");
        person.is_awaited = is_awaited;
        // It may go on for ever, and what it came to that is not built is said now.
        if person.due.is_none() || here.way.missed.is_some() {
            let thrown = Pages::thrown(&self.world);
            self.end(&here, thrown, here.way.requests.waits());
            here.way.missed = None;
        }
        let stand = Stand::at(self.leave(), here.way);
        let person = self.person.as_mut().expect("just seen");
        person.asleep = Some(Waiting::at(stand));
    }

    /// Whether the visit, which rests, has yet to make the frame that shows what the person did last.
    pub fn is_awaited(&self) -> bool {
        self.person.as_ref().is_some_and(|person| person.is_awaited)
    }

    /// What the visit waits for behind a turn.
    pub(crate) fn person_waits(&self) -> Option<Waits> {
        let person = self.person.as_ref()?;
        if !self.ahead.is_empty() {
            return Some(Waits::New);
        }
        let Some(path) = &person.asleep else {
            return Some(match self.outside.is_empty() {
                true if self.visit.is_none() => Waits::Nothing,
                true => Waits::New,
                false => Waits::Answers,
            });
        };
        Some(match person.due {
            Some(due) => Waits::Time(due),
            None if self.awaits_of(&path.stand.way.requests) => Waits::Answers,
            None => Waits::Nothing,
        })
    }
}
