//! The process of a page's films: the one place where the bytes of a video are decoded. The zone starts it (lib.rs) as the host binary with SWITCH, in
//! host/sandbox's `Role::Films`, where it has no file and no network, and hands it each film's file and the memory that it draws in. It ends where the
//! channel does.
//!
//! One thread reads the channel, and each film has one of a few others, which sees to it that each of its pictures is there in time, and says its frames. A crew
//! of threads makes the pictures and draws them.

use std::collections::HashMap;
use std::io::Write;
use std::num::NonZero;
use std::process::exit;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use apiclient_messages::films::{Clock, Does, Film, FromFilms, Kind, ToFilms};
use apiclient_messages::picture::Wanted;
use apiclient_messages::visit::Size;
use apiclient_messages::{List, Reader, Str, frame};
use apiclient_sandbox::platform::monotonic_ns;
use apiclient_sandbox::read_only::Handed;
use apiclient_sandbox::socket::Inbox;
use apiclient_sandbox::{Channel, Role, lockdown};

use crate::crew::Crew;
use crate::screen::{Next, Screen, Wall};
use crate::sound::{Heard, mixes};
use crate::strip::Held;
use video::Budget;

/// The switch that makes the host binary the process of a page's films.
pub const SWITCH: &str = "--type=films";

/// What the frames of its decoders may have together, in bytes, stands behind this.
pub const ROOM: &str = "--room=";

/// The time of the page has begun when the machine's clock stood here (`platform::monotonic_ns`), which goes alike in all processes: what a message says would be as
/// late as it is read, by the time that the process takes to start.
pub const BEGAN: &str = "--began=";

/// Tests alone: where it follows SWITCH, the sealed program opens the file named after it before it hears anything.
pub const OPEN_CONTROL: &str = "--sandbox-control-open";
/// How the program ends where OPEN_CONTROL's file was not opened.
pub const EXIT_REFUSED: i32 = 13;

/// How many threads see to the films at most, and how many there are in the crew.
const MOST: usize = 4;
const CREW: usize = 8;
/// When a picture is tried again for which there was no room.
const SOON: Duration = Duration::from_millis(5);

static CHANNEL: OnceLock<Channel> = OnceLock::new();
/// Held while a message is sent.
static SAYS: Mutex<()> = Mutex::new(());

/// Says it, or ends where the zone has closed the channel.
fn say(message: &FromFilms) {
    let _says = SAYS.lock().unwrap_or_else(PoisonError::into_inner);
    let mut channel = CHANNEL.get().expect("it is set before anything runs");
    if channel.write_all(&frame(message)).is_err() {
        exit(0);
    }
}

fn crashed(panic: &std::panic::PanicHookInfo<'_>) {
    say(&FromFilms::Crashed {
        what: Str::cut(&panic.to_string()),
    });
    std::process::abort();
}

/// The file of a film, which the thread of its pictures and that of its sound have.
#[derive(Clone)]
struct Shared(Arc<Handed>);

impl std::ops::Deref for Shared {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0
    }
}

/// What the thread of a film hears of it.
enum Told {
    /// It is a new one, with its file or without.
    Opens(Option<Shared>),
    Does(Does),
    Goes(Clock),
    Shown(u32, Size, Wanted),
    Ends,
}

/// Where the pictures of all films are, for the window and for canvases: there is memory for these once the first is asked for.
#[derive(Clone)]
struct Walls(Arc<Wall>, Arc<OnceLock<Wall>>);

/// Runs the films of one thread, of a page whose time began then.
fn plays(
    from: &Receiver<(Film, Told)>,
    began: Instant,
    Walls(wall, sheet): &Walls,
    crew: &Crew,
    budget: &Budget,
) {
    let mut films: HashMap<Film, Screen> = HashMap::new();
    let mut until: Option<Instant> = None;
    loop {
        let first = match until {
            None => from.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(until) => from.recv_timeout(until.saturating_duration_since(Instant::now())),
        };
        let first = match first {
            Ok(first) => Some(first),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        for (film, told) in first.into_iter().chain(from.try_iter()) {
            if let Told::Opens(file) = told {
                let file = file.map(|file| Box::new(file) as Held);
                let screen = Screen::new(file, crew.clone(), budget.clone());
                films.insert(film, screen);
                continue;
            }
            let of = films.get_mut(&film).expect("the zone said that it opens");
            match told {
                Told::Opens(_) => unreachable!("just seen"),
                Told::Does(does) => of.does(&does, sheet.get()),
                Told::Goes(clock) => of.goes(clock),
                Told::Shown(frame, size, wants) => of.is_shown(frame, &size, wants, wall),
                Told::Ends => {
                    of.lets_go(wall);
                    films.remove(&film);
                }
            }
        }
        until = None;
        for (film, of) in &mut films {
            let now = began.elapsed().as_secs_f64() * 1000.0;
            while let Some((places, times)) = sheet.get().and_then(|sheet| of.shows(sheet)) {
                let places = List::new(places).expect("no more than there are");
                say(&FromFilms::Shows {
                    film: *film,
                    places,
                    times,
                });
            }
            let (frame, next) = of.next(now, wall);
            if let Some(frame) = frame {
                say(&FromFilms::Drawn { film: *film, frame });
            }
            if let Some(at) = of.breaks() {
                say(&FromFilms::Breaks { film: *film, at });
            }
            let next = match next {
                Next::Now => Some(Duration::ZERO),
                Next::In(more) => Some(Duration::from_secs_f64((more / 1000.0).clamp(0.0, 1e6))),
                Next::Told => None,
            };
            let next = next.map(|more| Instant::now() + more);
            // There is room for it once the window has let go of something.
            let waits = of.has_asks().then(|| Instant::now() + SOON);
            let next = next.into_iter().chain(waits).min();
            until = until.into_iter().chain(next).min();
        }
    }
}

/// What the thread of the sound hears of that, and whether it is nobody else's.
fn heard(told: &Told) -> (bool, Option<Heard>) {
    match told {
        Told::Opens(file) => {
            let file = file.clone().map(|file| Box::new(file) as Held);
            (false, Some(Heard::Opens(file)))
        }
        Told::Does(does) => match does {
            Does::Head { of, .. }
            | Does::Shots { of, .. }
            | Does::Bytes { of, .. }
            | Does::Line { of, .. } => match of {
                Kind::Pictures => (false, None),
                Kind::Sound => (true, Some(Heard::Does(does.clone()))),
            },
            Does::Shows { .. } | Does::Took => (false, None),
            does => (false, Some(Heard::Does(does.clone()))),
        },
        Told::Goes(clock) => (false, Some(Heard::Goes(*clock))),
        Told::Shown(..) => (false, None),
        Told::Ends => (false, Some(Heard::Ends)),
    }
}

fn listen(
    threads: &[Sender<(Film, Told)>],
    sound: &Sender<(Film, Heard)>,
    sheet: &OnceLock<Wall>,
) -> ! {
    let channel = CHANNEL.get().expect("it is set before anything runs");
    let mut inbox = Inbox::default();
    let mut reader = Reader::<ToFilms>::default();
    let mut bytes = vec![0; 64 * 1024];
    // Which thread has each film, and how many each has.
    let mut of: HashMap<Film, usize> = HashMap::new();
    let mut counts = vec![0usize; threads.len()];
    loop {
        let count = channel
            .read_receiving(&mut bytes, &mut inbox)
            .expect("the channel is read");
        if count == 0 {
            exit(0);
        }
        reader.push(&bytes[..count]);
        while let Some(message) = reader.take().expect("the zone sends messages") {
            let (film, told) = match message {
                ToFilms::Sheet { sheet: shared } => {
                    let region = inbox.take_region(&shared.handle, shared.length as usize);
                    let is_first = sheet.set(Wall::new(Arc::new(region))).is_ok();
                    assert!(is_first, "it is handed one");
                    continue;
                }
                ToFilms::File { film, file } => {
                    let file = inbox.take_memory(&file.handle, file.length as usize);
                    (film, Told::Opens(Some(Shared(Arc::new(file)))))
                }
                ToFilms::Does { film, does } => {
                    let told = match does {
                        Does::Opens => Told::Opens(None),
                        Does::Ends => Told::Ends,
                        does => Told::Does(does),
                    };
                    (film, told)
                }
                ToFilms::Goes { film, clock } => (film, Told::Goes(clock)),
                ToFilms::Shown {
                    film,
                    frame,
                    size,
                    wants,
                } => (film, Told::Shown(frame, size, wants)),
            };
            // Its sound is one thread's, whichever has its pictures.
            let (is_sounds, heard) = heard(&told);
            if let Some(heard) = heard {
                let is_taken = sound.send((film, heard)).is_ok();
                assert!(is_taken, "no thread of this process ends first");
            }
            if is_sounds {
                continue;
            }
            if matches!(told, Told::Opens(_)) {
                let least = (0..counts.len()).min_by_key(|at| counts[*at]);
                let least = least.expect("there is a thread");
                counts[least] += 1;
                of.insert(film, least);
            }
            let thread = of[&film];
            if matches!(told, Told::Ends) {
                of.remove(&film);
                counts[thread] -= 1;
            }
            let is_taken = threads[thread].send((film, told)).is_ok();
            assert!(is_taken, "no thread of this process ends first");
        }
    }
}

/// The program, which `args` started. It ends with the channel.
pub fn main(args: &[String]) -> ! {
    let mut locked = lockdown(Role::Films, &[]);
    let is_first = CHANNEL.set(locked.channel()).is_ok();
    assert!(is_first, "it is set once");
    std::panic::set_hook(Box::new(crashed));
    let memory = locked.region();
    let memory = Arc::new(memory.expect("the zone gives it memory to draw in"));
    let sheet = Arc::new(OnceLock::new());
    let walls = Walls(Arc::new(Wall::new(memory.clone())), sheet.clone());
    let number = |of: &str| -> Option<u64> {
        let of = args.iter().find_map(|own| own.strip_prefix(of))?;
        of.parse().ok()
    };
    let room = number(ROOM).map(|of| of as usize);
    let budget = Budget::new(room.expect("the zone says how much its frames may have"));
    let began = number(BEGAN).expect("the zone says when the page began");
    let gone = Duration::from_nanos(monotonic_ns().saturating_sub(began));
    let now = Instant::now();
    let began = now.checked_sub(gone).unwrap_or(now);
    let processors = std::thread::available_parallelism().map_or(1, NonZero::get);
    let (up, is_up) = channel();
    let mut threads = Vec::new();
    let mut count = 0;
    let crew = Crew::new(processors.clamp(1, CREW));
    for _ in 0..processors.clamp(1, CREW) {
        let (up, crew) = (up.clone(), crew.clone());
        std::thread::spawn(move || {
            up.send(()).expect("the main thread waits for it");
            crew.works();
        });
        count += 1;
    }
    for _ in 0..processors.saturating_sub(1).clamp(1, MOST) {
        let (tell, told) = channel();
        let (up, walls) = (up.clone(), walls.clone());
        let (crew, budget) = (crew.clone(), budget.clone());
        std::thread::spawn(move || {
            up.send(()).expect("the main thread waits for it");
            plays(&told, began, &walls, &crew, &budget);
        });
        threads.push(tell);
        count += 1;
    }
    let (sound, heard) = channel();
    std::thread::spawn(move || {
        up.send(()).expect("the main thread waits for it");
        mixes(&heard, began, memory);
    });
    // A sealed process makes no thread, and each says that it is there: the first sound of a page may wait for all of them.
    for _ in 0..=count {
        is_up.recv().expect("the thread starts");
    }
    let _sealed = locked.seal();
    if let Some(at) = args.iter().position(|of| of == OPEN_CONTROL)
        && std::fs::File::open(&args[at + 1]).is_err()
    {
        exit(EXIT_REFUSED);
    }
    listen(&threads, &sound, &sheet)
}
