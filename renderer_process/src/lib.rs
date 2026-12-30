//! The renderer process (docs/renderer-design.md §12): it seals itself, and then solves the documents that the zone sends. One
//! thread reads the channel; this one runs the documents and says what comes of them, and where one is seen others draw it. It ends where the channel does.

mod caches;
mod databases;
mod document;
mod faces;
mod film_pictures;
mod films;
mod hands;
mod heard;
mod images;
mod layers;
mod locks;
mod own_bars;
mod raster;
mod records;
mod requests;
mod service_workers;
mod sockets;
mod standing;
mod vectors;
mod visit;

use ::raster::Pixel;
use ::raster::spare as raster_memory;
use apiclient_messages::films::Times;
use apiclient_messages::fonts::{File, Shared as SharedFont};
use apiclient_messages::records::Long;
use apiclient_messages::visit::{Did, Input as Given};
use apiclient_messages::{Document as Number, Reader, Str, ToHost, ToRenderer, VisitIs, frame};
use apiclient_sandbox::socket::Inbox;
use apiclient_sandbox::{Channel, Role, lockdown};
use document::{Document, gap};
use hands::Hands;
use heard::Ears;
pub use heard::Keeps;
use images::Files;
use raster::{Moment, Told as Draws};
use renderer_faces::Shared;
use renderer_page::{FilmDoes, FilmPicture};
use renderer_solver::{Answer, Came, Counting};
use requests::{Asks, News, Requests};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::num::NonZero;
use std::process::exit;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use visit::Told;

/// The solver ends where its paths take all the memory that there is for them, and does not wait for the system to refuse some.
#[global_allocator]
static MEMORY: Counting = Counting;

/// Work of one turn, behind which the messages that came are taken. It is as small as the solver's own tests use, since a turn
/// costs little and a message waits for no more than one.
const QUANTUM: u32 = 1000;
/// The same of the person's visit, which is one path: docs/scheduler-policy.md, "The turn".
const VISITS: u32 = 3000;

/// How many pixels a thread that draws keeps memory for: those of a window of 1920 by 1080 pixels, four times.
const KEPT: usize = 1 << 23;

static CHANNEL: OnceLock<(Channel, Says)> = OnceLock::new();
/// Held while a message is sent, since two threads do.
static SAYS: Mutex<()> = Mutex::new(());

/// How a message goes to the zone.
pub type Says = fn(&ToHost, &Channel) -> std::io::Result<()>;

/// How this program says one.
pub fn says(message: &ToHost, mut zone: &Channel) -> std::io::Result<()> {
    zone.write_all(&frame(message))
}

/// Sends a message. Where that fails the zone has closed the channel, and this process ends as where it reads that.
fn say(message: &ToHost) {
    heard::says(message);
    let (channel, says) = CHANNEL.get().expect("it is set before anything runs");
    let _says = SAYS.lock().unwrap_or_else(PoisonError::into_inner);
    if says(message, channel).is_err() {
        exit(0);
    }
}

/// States a failed check to the zone, which reads no output of a sealed process.
fn crashed(panic: &std::panic::PanicHookInfo<'_>) {
    say(&ToHost::Crashed {
        what: Str::cut(&panic.to_string()),
    });
    std::process::abort();
}

/// What the documents' thread hears.
enum Hears {
    Zone(ToRenderer),
    /// The bytes of a font of the machine's, or none of one that is there no more.
    Font(File, Option<&'static [u8]>),
    /// What a film shows at a time in a size, or none of one without a picture there.
    FilmPicture(FilmPicture, Option<(Times, Vec<Pixel>)>),
    /// The window takes another picture of the document, or no more until it is told that it does.
    Looks(Number, bool),
}

fn listen(to: &Sender<Hears>, draw: Option<&Sender<Draws>>) {
    let (channel, _) = CHANNEL.get().expect("it is set before anything runs");
    let mut inbox = Inbox::default();
    let mut reader = Reader::default();
    let mut bytes = vec![0; 64 * 1024];
    loop {
        let count = channel
            .read_receiving(&mut bytes, &mut inbox)
            .expect("the channel is read");
        if count == 0 {
            exit(0);
        }
        reader.push(&bytes[..count]);
        while let Some(message) = reader.take().expect("the zone sends messages") {
            let is_taken = match message {
                ToRenderer::Shown {
                    document,
                    frame,
                    wants,
                } => {
                    let draw = draw.expect("the zone is shown what it gave memory for");
                    draw.send(Draws::Shown(document, frame, wants)).is_ok()
                }
                ToRenderer::FontBytes { file, bytes } => {
                    let map = |of: SharedFont| {
                        let memory = inbox.take_memory(&of.handle, of.length as usize);
                        memory.forever()
                    };
                    to.send(Hears::Font(file, bytes.map(map))).is_ok()
                }
                ToRenderer::FilmPicture {
                    document: _,
                    film,
                    at,
                    size,
                    times,
                    pixels,
                } => {
                    let map = |of: SharedFont| {
                        let memory = inbox.take_memory(&of.handle, of.length as usize);
                        (times, memory.as_chunks::<4>().0.to_vec())
                    };
                    let of = FilmPicture {
                        film: film.0,
                        at,
                        size: [size.width, size.height].map(|side| side as i32),
                    };
                    to.send(Hears::FilmPicture(of, pixels.map(map))).is_ok()
                }
                message => to.send(Hears::Zone(message)).is_ok(),
            };
            assert!(is_taken, "no thread of this process ends first");
        }
    }
}

/// Says what a page did on the visit.
fn say_did(requests: &mut Requests, page: Number, of: &mut Document<'_>, told: Told) {
    match told {
        Told::Did(document, did) => {
            let document = requests.document(page, document);
            records::said(document, did.map(|did| *did))
                .iter()
                .for_each(say);
        }
        Told::Service { document, at, says } => {
            let document = requests.document(page, document);
            let number = |of: u32| requests.number(page, of - 1);
            let did = service_workers::says(says, number);
            let did = did.map(|says| Long::Did {
                at,
                did: Did::Service { says },
            });
            records::said(document, did).iter().for_each(say);
        }
        Told::Film(document, film, does) => {
            let document = requests.document(page, document);
            let request = |number| requests.number(page, number);
            match does {
                FilmDoes::Ends => requests.files().films.ends(film.0),
                _ => requests.files().films.has(film.0, document),
            }
            films::does(does, request, |does| {
                say(&ToHost::Film {
                    document,
                    film,
                    does,
                });
            });
        }
        Told::Took { number, bytes } => requests.takes(page, number, bytes, &say),
        Told::Gone(number) => requests.gone(page, number).iter().for_each(say),
        Told::Sized(number, size) => {
            requests.sized(page, number, size).iter().for_each(say);
        }
        Told::Says {
            at,
            number,
            says,
            bytes,
        } => {
            let heard = requests.does(page, (at, number), (says, bytes), &say);
            if let Some((heard, took)) = heard {
                of.heard(number, heard, took);
            }
        }
    }
}

/// Says when something that is seen of a document moves, where that is new.
fn say_moves(document: Number, of: &mut Document<'_>) {
    if let Some(at) = of.moves() {
        say(&ToHost::Moves { document, at });
    }
}

/// Has the drawing thread say when it is done with what somebody waits for: `Input::Draws`.
fn asks_drawn(
    requests: &Requests,
    page: Number,
    of: &mut Document<'_>,
    draw: Option<&Sender<Draws>>,
) {
    for (document, number, at) in of.is_drawn() {
        let told = Draws::Asks(requests.document(page, document), number, at);
        let draw = draw.expect("a visit is given memory to draw in");
        draw.send(told)
            .expect("the drawing thread never ends first");
    }
}

/// A font came, for which any of the documents may have waited.
fn go_on(documents: &mut HashMap<Number, Document<'_>>, running: &mut VecDeque<Number>) {
    for (document, of) in documents {
        if of.goes_on() {
            running.push_back(*document);
        }
        say_moves(*document, of);
    }
}

/// Runs the documents within `most` bytes of memory.
fn solves(
    ears: &mut Ears,
    draw: Option<&Sender<Draws>>,
    (files, faces): (&Arc<Files>, &Shared),
    most: u64,
) -> ! {
    let store = renderer_page::store();
    let mut documents: HashMap<Number, Document<'_>> = HashMap::new();
    // Which of these each document stands beside that is none of them.
    let mut beside: HashMap<Number, Number> = HashMap::new();
    // Those that do not rest, the next first.
    let mut running: VecDeque<Number> = VecDeque::new();
    let mut requests = Requests::new(files.clone());
    loop {
        let is_painted = documents.values().any(Document::is_painted);
        let done = documents.values().map(|of| of.of_paths).sum();
        let waits = running.is_empty() && !is_painted;
        if waits {
            renderer_solver::rests();
        }
        let next = ears.next(waits, done);
        let next = match next {
            Some(Hears::Zone(message)) => Some(message),
            Some(Hears::Looks(document, is_on)) => {
                let around = beside.get(&document).copied();
                let page = around.unwrap_or(document);
                let of = documents.get_mut(&page).expect("it was committed");
                if of.looks(around.map(|_| document), is_on) {
                    running.push_back(page);
                }
                say_moves(page, of);
                continue;
            }
            Some(Hears::Font(file, bytes)) => {
                faces.table().came(file.0, bytes.map(Into::into));
                go_on(&mut documents, &mut running);
                continue;
            }
            Some(Hears::FilmPicture(of, pixels)) => {
                files.films.came(of, pixels);
                go_on(&mut documents, &mut running);
                continue;
            }
            None => None,
        };
        match next {
            Some(ToRenderer::Commit {
                document,
                paths,
                work,
                memory,
            }) => {
                let memory = most.min(memory) as usize;
                let was = documents.insert(document, Document::new(paths, work, memory));
                assert!(was.is_none(), "{document:?} was committed twice");
            }
            Some(ToRenderer::Joins {
                document,
                page,
                window,
            }) => {
                let number = requests.joins(page, document);
                let of = documents.get_mut(&page).expect("it was committed");
                of.joins(document, window.0, number);
                beside.insert(document, page);
            }
            Some(ToRenderer::Picker {
                document,
                page,
                at,
                picker,
                size,
            }) => {
                let number = requests.joins(page, document);
                let of = documents.get_mut(&page).expect("it was committed");
                let was = of.runs;
                of.picks(document, (picker, number), at, &size);
                beside.insert(document, page);
                if of.runs && !was {
                    running.push_back(page);
                }
            }
            Some(ToRenderer::Opens {
                document,
                bytes,
                last,
            }) => {
                let page = beside.get(&document).unwrap_or(&document);
                let of = documents.get_mut(page);
                of.expect("it was committed").opens(document, &bytes, last);
            }
            Some(ToRenderer::Body {
                document,
                at,
                bytes,
                last,
                length,
            }) => {
                let last = last.then_some(length);
                let page = *beside.get(&document).unwrap_or(&document);
                let of = documents.get_mut(&page);
                let of = of.expect("it was committed");
                let was = of.runs;
                match page == document {
                    true => of.body(&store, (faces, files), (&bytes, at), last),
                    false => of.body_beside(document, (&bytes, at), last),
                }
                if of.runs && !was {
                    running.push_back(page);
                }
            }
            Some(ToRenderer::Solve {
                document,
                work,
                memory,
                at,
            }) => {
                let memory = most.min(memory) as usize;
                let of = documents.get_mut(&document);
                of.expect("it was committed").solve(work, memory, at);
                running.push_back(document);
            }
            Some(ToRenderer::Input {
                document,
                at,
                input,
            }) => {
                let page = *beside.get(&document).unwrap_or(&document);
                let of = documents.get_mut(&page).expect("it was committed");
                let was = of.runs;
                if input == Given::Retires {
                    let draw = draw.expect("a visit is given memory to draw in");
                    draw.send(Draws::Gone(document))
                        .expect("the drawing thread never ends first");
                }
                if let Given::Stands {
                    document,
                    window,
                    sizes,
                } = &input
                {
                    let number = requests.joins(page, *document);
                    beside.insert(*document, page);
                    let window = (window.0, visit::sizes(sizes));
                    of.stands((*document, number), at, window);
                } else {
                    of.person(document, at, &input);
                }
                if of.runs && !was {
                    running.push_back(page);
                }
            }
            Some(ToRenderer::Content {
                document,
                at,
                bytes,
                last,
            }) => {
                let of = documents.get_mut(&document).expect("it was committed");
                let was = of.runs;
                of.content(at, &bytes, last);
                if of.runs && !was {
                    running.push_back(document);
                }
            }
            Some(ToRenderer::Stores {
                document,
                at,
                bytes,
                last,
            }) => {
                let page = *beside.get(&document).unwrap_or(&document);
                let of = documents.get_mut(&page).expect("it was committed");
                let was = of.runs;
                of.stores((document, at), &bytes, last);
                if of.runs && !was {
                    running.push_back(page);
                }
            }
            Some(ToRenderer::File {
                document,
                name,
                kind,
                modified,
            }) => {
                let page = *beside.get(&document).unwrap_or(&document);
                let of = documents.get_mut(&page).expect("it was committed");
                of.file(&name, &kind, modified);
            }
            Some(ToRenderer::FileBytes { document, bytes }) => {
                let page = *beside.get(&document).unwrap_or(&document);
                let of = documents.get_mut(&page).expect("it was committed");
                of.file_bytes(&bytes);
            }
            Some(ToRenderer::Posted {
                document,
                at,
                bytes,
                last,
            }) => {
                let of = documents.get_mut(&document).expect("it was committed");
                let was = of.runs;
                of.posted(at, &bytes, last);
                if of.runs && !was {
                    running.push_back(document);
                }
            }
            Some(ToRenderer::Goes {
                document,
                at,
                bytes,
                last,
            }) => {
                let of = documents.get_mut(&document).expect("it was committed");
                let was = of.runs;
                of.goes(at, &bytes, last);
                if of.runs && !was {
                    running.push_back(document);
                }
            }
            Some(ToRenderer::Pasted {
                document,
                at,
                read,
                bytes,
                last,
            }) => {
                let of = documents.get_mut(&document).expect("it was committed");
                let was = of.runs;
                of.pasted((document, at), read, &bytes, last);
                if of.runs && !was {
                    running.push_back(document);
                }
            }
            Some(ToRenderer::Compose {
                document,
                bytes,
                last,
            }) => {
                let of = documents.get_mut(&document).expect("it was committed");
                let was = of.runs;
                of.composes(&bytes, last);
                if of.runs && !was {
                    running.push_back(document);
                }
            }
            Some(ToRenderer::Visited {
                document,
                bytes,
                last,
            }) => {
                let of = documents.get_mut(&document).expect("it was committed");
                of.sees(&bytes, last);
            }
            Some(ToRenderer::ComposeStops { document, number }) => {
                let of = documents.get_mut(&document).expect("it was committed");
                let was = of.runs;
                of.stops_composing(number);
                if of.runs && !was {
                    running.push_back(document);
                }
            }
            Some(message) => {
                let Some(message) = faces::hear(&mut faces.table(), message) else {
                    go_on(&mut documents, &mut running);
                    continue;
                };
                if let Some((document, number, news)) = requests.hear(message, &say) {
                    let of = documents.get_mut(&document).expect("it was committed");
                    let was = of.runs;
                    match news {
                        News::Came(came) => of.came(number, came),
                        News::Heard(comes, took) => of.heard(number, comes, took),
                        News::Loaded(load) => of.loaded(number, load),
                        News::Ends(how, took, length) => of.ends(number, (how, took), length),
                    }
                    if of.runs && !was {
                        running.push_back(document);
                    }
                }
            }
            None => {
                for (number, of) in &mut documents {
                    let picture = of.picture(&mut |said| say(&said.of(*number)));
                    if let Some((of_its, at, picture)) = picture {
                        let document = requests.document(*number, of_its);
                        let due = of.due(at);
                        let told = Draws::Looks(document, Moment { at, due }, picture);
                        let draw = draw.expect("a visit is given memory to draw in");
                        draw.send(told)
                            .expect("the drawing thread never ends first");
                        say_moves(*number, of);
                    }
                    asks_drawn(&requests, *number, of, draw);
                }
                let Some(document) = running.pop_front() else {
                    faces::asks(&mut faces.table()).iter().for_each(say);
                    files.films.questions().iter().for_each(say);
                    continue;
                };
                let of = documents.get_mut(&document).expect("it was committed");
                let quantum = if of.is_visits() { VISITS } else { QUANTUM };
                let time = ears.time(of.time(), done);
                let waits = of.turn((quantum, time), &mut |said| say(&said.of(document)));
                asks_drawn(&requests, document, of, draw);
                // Each request behind what the page did before it: a cookie that it set, or an address that it took.
                let asks = of.asks();
                let mut did = of.did().into_iter();
                // What canvases are to have of films goes before what it did, by which a film may be gone, and behind that where one is new.
                files.films.questions().iter().for_each(say);
                let mut done = 0;
                for ask in asks {
                    let before = did.by_ref().take(ask.behind - done);
                    before.for_each(|did| say_did(&mut requests, document, of, did));
                    done = ask.behind;
                    match requests.ask(document, of.is_visits(), &ask) {
                        Asks::Zone(messages) => messages.iter().for_each(say),
                        Asks::Waits => {}
                        Asks::Came(came) => of.came(ask.number, came),
                        Asks::Unsaid => {
                            say(&gap("a request that no message holds").of(document));
                            // What a path asks of the zone itself is then in its own world alone.
                            let is_own = ask.sent.own.is_some();
                            let failed = Came::Answer {
                                answer: Answer::Failed,
                                took: 0.0,
                            };
                            of.came(ask.number, if is_own { failed } else { Came::Unsent });
                        }
                    }
                }
                did.for_each(|did| say_did(&mut requests, document, of, did));
                files.films.questions().iter().for_each(say);
                faces::asks(&mut faces.table()).iter().for_each(say);
                // Behind the requests, whose numbers they name.
                let (questions, records, better) = of.records();
                let mut say_long = |long| records::said(document, long).iter().for_each(say);
                for question in &questions {
                    let long = records::question(question, &mut of.texts);
                    of.texts.before(long).for_each(&mut say_long);
                }
                for record in &records {
                    let asked = record.asked;
                    let asked = asked.and_then(|number| requests.number(document, number));
                    let long = records::record(record, asked, &mut of.texts);
                    of.texts.before(long).for_each(&mut say_long);
                }
                better.iter().map(records::better).for_each(&mut say_long);
                for (number, composed) in &of.composed() {
                    let long = records::composed(*number, composed, &mut of.texts);
                    of.texts.before(long).for_each(&mut say_long);
                }
                // Behind the records, which they name.
                for (record, by_person) in of.unled() {
                    say_long(Some(Long::Unled { record, by_person }));
                }
                let attacked = of.attacked();
                attacked
                    .iter()
                    .map(records::attacked)
                    .for_each(&mut say_long);
                let findings = of.findings();
                findings.iter().map(records::finding).for_each(say_long);
                if of.runs {
                    running.push_back(document);
                } else if of.rests(&waits) {
                    let at = of.visit_at();
                    say(&ToHost::Resting {
                        document,
                        waits,
                        at,
                        inputs: of.inputs,
                        is_awaited: of.is_awaited(),
                        memory: renderer_solver::taken() as u64,
                        done: of.done,
                        again: of.again(),
                        visit: match of.visit_is() {
                            renderer_solver::VisitIs::Goes => VisitIs::Goes,
                            renderer_solver::VisitIs::Stood(done) => VisitIs::Stood { done },
                            // One that no message holds was never asked for, and has its answer.
                            renderer_solver::VisitIs::Waits(number) => requests
                                .number(document, number)
                                .map_or(VisitIs::Goes, |request| VisitIs::Waits { request }),
                        },
                        heard: of.at_end()[0],
                        woken: of.at_end()[1],
                    });
                    say_moves(document, of);
                }
            }
        }
    }
}

/// Runs what a visit heard once more, in this process and with none around it, to its end.
pub fn runs_again(heard: &[u8], says: Says) -> ! {
    let (own, _other) = apiclient_sandbox::channel();
    assert!(CHANNEL.set((own, says)).is_ok(), "it is set once");
    let (tell, drawn) = channel();
    std::thread::spawn(move || drawn.iter().for_each(drop::<Draws>));
    let faces = Shared::default();
    let files = Arc::new(Files::new(true, faces.clone()));
    let mut ears = Ears::Again(heard::Again::new(heard));
    solves(&mut ears, Some(&tell), (&files, &faces), u64::MAX)
}

/// Seals this process, and runs what the zone sends it from then on. `keeps`: takes what the documents' thread hears of it.
pub fn run(says: Says, keeps: Option<Keeps>) -> ! {
    let mut locked = lockdown(Role::Renderer, &[]);
    assert!(
        CHANNEL.set((locked.channel(), says)).is_ok(),
        "it is set once"
    );
    std::panic::set_hook(Box::new(crashed));
    // Where it runs a visit, which it draws.
    let memory = locked.region();
    let (to, from) = channel();
    let (up, is_up) = channel();
    // One for all documents: which font the machine has is the same for each path of each.
    let faces = Shared::default();
    let files = Arc::new(Files::new(memory.is_some(), faces.clone()));
    let mut draw = None;
    let mut threads: Vec<Box<dyn FnOnce() + Send>> = Vec::new();
    if let Some(memory) = memory {
        let (tell, drawn) = channel();
        let looked = to.clone();
        draw = Some(tell);
        let files = files.clone();
        let processors = std::thread::available_parallelism().map_or(1, NonZero::get);
        let (hands, others) = Hands::new(hands::count(processors) - 1);
        threads.push(Box::new(move || {
            raster_memory::keep(KEPT);
            let looks = |document, is_on| {
                let told = Hears::Looks(document, is_on);
                looked
                    .send(told)
                    .expect("the documents' thread never ends first");
            };
            raster::run(&drawn, &Arc::new(memory), &hands, files, (&say, &looks));
        }));
        for other in others {
            threads.push(Box::new(move || {
                raster_memory::keep(KEPT);
                other();
            }));
        }
    }
    let listens = draw.clone();
    threads.push(Box::new(move || listen(&to, listens.as_ref())));
    // A sealed process makes no thread, and a thread that starts calls what a sealed one may not.
    for thread in threads {
        let up = up.clone();
        std::thread::spawn(move || {
            up.send(()).expect("the main thread waits for it");
            thread();
        });
        is_up.recv().expect("the thread starts");
    }
    let most = locked.memory();
    locked.seal();
    let mut ears = Ears::now(from, keeps);
    solves(&mut ears, draw.as_ref(), (&files, &faces), most)
}
