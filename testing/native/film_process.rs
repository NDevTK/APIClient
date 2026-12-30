//! The process of a page's films and the zone's side of it. The process: sealed, it opens no file; it is given two films, of which it says frames in their order,
//! each picture of the one that goes at its moment, and draws them into the memory that it shares. The zone, against a process that says a frame that it may
//! not, or that a document alone has: that one is ended, and nothing of it is taken. The stand-ins are this binary, started in the role of the process.
//!
//!   cargo test -p apiclient-films --test film_process

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::time::{Duration, Instant};

use apiclient_films::film_process::{self, EXIT_REFUSED, OPEN_CONTROL, SWITCH};
use apiclient_films::{Films, Gone, Heard};
use apiclient_messages::films::{Break, Clock, Does, Film, FromFilms, Times, tiles_of};
use apiclient_messages::picture::{
    Area, Frame, Ground, Layer, Number, TILE, TILE_BYTES, TILES, Tile, Wanted, Writes,
};
use apiclient_messages::sounds;
use apiclient_messages::visit::Size;
use apiclient_messages::{List, frame};
use apiclient_sandbox::pump::{Next, Pump};
use apiclient_sandbox::read_only::ReadOnlyMemory;
use apiclient_sandbox::{Exit, Role, lockdown};

#[cfg(unix)]
const REFUSED: &str = "/etc/passwd";
#[cfg(windows)]
const REFUSED: &str = r"C:\Windows\win.ini";

const MODE: &str = "--stand-in";
/// 98 by 70, 16 pictures at 10 a second.
const FILM: &[u8] = include_bytes!("../../video/tests/films/arithmetic.mp4");
const SIZE: Size = Size {
    width: 98,
    height: 70,
};

fn wanted() -> Wanted {
    let part = Area {
        left: 0,
        top: 0,
        right: TILE,
        bottom: TILE,
    };
    Wanted {
        seen: part.clone(),
        all: part,
        scrollers: List::default(),
        map: None,
    }
}

/// A frame of a film with nothing in it.
fn empty(number: u32) -> Frame {
    Frame {
        number,
        at: 0,
        width: 0,
        height: 0,
        left: 0,
        top: 0,
        wheels: 0,
        map: None,
        across: 0,
        down: 0,
        thumb: 0,
        track: 0,
        bars: None,
        holds: List::default(),
        writes: None,
        lines: List::default(),
        letters: List::default(),
        ground: 0,
        scrollers: List::default(),
        layers: List::new(vec![Layer {
            on: Ground::Page,
            opacity: Number(1.0),
        }])
        .expect("one"),
        stickies: List::default(),
        groups: List::default(),
        tiles: List::default(),
        backdrops: List::default(),
        embeds: List::default(),
    }
}

/// Says what it may not once it was given a film.
fn stand_in(mode: &str) -> ! {
    let mut locked = lockdown(Role::Films, &[]);
    let mut chan = locked.channel();
    let _ = chan.read(&mut [0; 4096]).expect("the zone gives a film");
    let film = Film(1);
    let say = |of: &FromFilms| frame(of);
    let tile = Tile {
        place: TILES as u32,
        column: 0,
        row: 0,
        layer: 0,
    };
    let said = match mode {
        "garbage" => vec![0xFF; 64],
        "another-film" => say(&FromFilms::Drawn {
            film: Film(2),
            frame: empty(1),
        }),
        "another-number" => say(&FromFilms::Drawn {
            film,
            frame: empty(2),
        }),
        "too-many" => {
            let all = (1..4).map(|number| FromFilms::Drawn {
                film,
                frame: empty(number),
            });
            all.flat_map(|of| say(&of)).collect()
        }
        "shows-unasked" => say(&FromFilms::Shows {
            times: Times { begins: 0, ends: 1 },
            film,
            places: List::default(),
        }),
        "breaks-another" => say(&FromFilms::Breaks {
            film: Film(2),
            at: Break::GONE,
        }),
        "breaks-twice" => {
            let one = say(&FromFilms::Breaks {
                film,
                at: Break::GONE,
            });
            [&one[..], &one].concat()
        }
        "no-place" => say(&FromFilms::Drawn {
            film,
            frame: Frame {
                tiles: List::new(vec![tile]).expect("one"),
                ..empty(1)
            },
        }),
        // What a page alone has.
        "writes" => {
            let writes = Some(Writes {
                at: wanted().all,
                left: 0,
                is_secret: true,
            });
            let frame = Frame { writes, ..empty(1) };
            say(&FromFilms::Drawn { film, frame })
        }
        "scrolls" => {
            let holds = List::new(vec![wanted().all]).expect("one");
            let frame = Frame { holds, ..empty(1) };
            say(&FromFilms::Drawn { film, frame })
        }
        _ => panic!("no stand-in {mode}"),
    };
    chan.write_all(&said).expect("the zone reads");
    loop {
        std::thread::park();
    }
}

/// The page's time is at 500 milliseconds.
fn start(pump: &Pump, args: &[&str]) -> Films {
    let me = std::env::current_exe().expect("this binary's path");
    let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
    let began = Instant::now().checked_sub(Duration::from_millis(500));
    let began = began.expect("the machine runs for longer");
    Films::start(pump, &me, 1 << 24, began, &args).expect("a sandbox")
}

/// The next frames that it says, or how it is gone.
fn hears(pump: &Pump, films: &mut Films) -> Result<Vec<Heard>, Gone> {
    loop {
        let Some(Next::Peer(id, event)) = pump.next_any(None) else {
            panic!("the process is the one peer");
        };
        assert_eq!(id, films.id());
        let heard = films.hear(event)?;
        if !heard.is_empty() {
            return Ok(heard);
        }
    }
}

fn a_sealed_one_opens_no_file(pump: &Pump) {
    let mut films = start(pump, &[OPEN_CONTROL, REFUSED]);
    let gone = hears(pump, &mut films);
    assert_eq!(gone, Err(Gone::Ended(Exit::Code(EXIT_REFUSED))));
}

fn two_films_are_drawn(pump: &Pump) {
    let mut films = start(pump, &[]);
    let file = ReadOnlyMemory::of(FILM).expect("memory");
    let clock = |rate: f32| Clock {
        since: 1000,
        at: 0,
        end: 1_600_000,
        rate: Number(rate),
        loud: Number(1.0),
        is_shifted: false,
    };
    for (film, rate) in [(Film(1), 1.0), (Film(2), 0.0)] {
        films.opens(film, &file);
        films.goes(film, clock(rate));
    }
    let mut moments = Vec::new();
    let mut stands = 0;
    let mut pixels = vec![[0; 4]; TILE_BYTES / 4];
    while moments.len() < 16 {
        for heard in hears(pump, &mut films).expect("frames") {
            let Heard::Drawn(film, frame) = heard else {
                panic!("{heard:?}");
            };
            if let Some(tile) = frame.tiles.first() {
                let place = tile.place as usize * TILE_BYTES;
                films.memory().read(place, &mut pixels);
                // The first of its columns is red.
                let [red, green, blue, alpha] = pixels[60 * TILE as usize + 2];
                assert!(red > 200 && green < 60 && blue < 60 && alpha == 255);
                match film {
                    Film(1) => moments.push(frame.at),
                    _ => stands += 1,
                }
            }
            films.shown(film, frame.number, SIZE, wanted());
        }
    }
    // The first one may be there before the film goes.
    moments[0] = moments[0].max(1000);
    let wanted: Vec<u32> = (0..16).map(|at| 1000 + 100 * at).collect();
    let is_near = |(own, wanted): (&u32, &u32)| (*wanted..wanted + 90).contains(own);
    assert!(moments.iter().zip(&wanted).all(is_near), "{moments:?}");
    assert_eq!(stands, 1);
    films.stop();
    assert!(matches!(hears(pump, &mut films), Err(Gone::Ended(_))));
}

/// A film whose pictures are other bytes from its middle on.
fn a_broken_film_is_said(pump: &Pump) {
    let mut films = start(pump, &[]);
    let mut film = FILM.to_vec();
    film[3458..6280].fill(0xFF);
    let file = ReadOnlyMemory::of(&film).expect("memory");
    films.opens(Film(1), &file);
    let clock = Clock {
        since: 0,
        at: 1_500_000,
        end: 1_600_000,
        rate: Number(0.0),
        loud: Number(1.0),
        is_shifted: false,
    };
    films.goes(Film(1), clock);
    loop {
        for heard in hears(pump, &mut films).expect("its words") {
            match heard {
                Heard::Drawn(film, frame) => films.shown(film, frame.number, SIZE, wanted()),
                Heard::Breaks(film, at) => {
                    assert!(film == Film(1) && !at.is_cut, "{at:?}");
                    return;
                }
                Heard::Shows(..) => panic!("no canvas asked"),
            }
        }
    }
}

/// What a canvas asks for comes in its order, in the size that it says, and none of what is not.
fn a_canvas_has_pictures(pump: &Pump) {
    let mut films = start(pump, &[]);
    let film = Film(1);
    films.opens(film, &ReadOnlyMemory::of(FILM).expect("memory"));
    let sheet = films.shares();
    let size = |width: u32, height: u32| Size { width, height };
    let all = [
        (700_000, size(98, 70)),
        (0, size(600, 300)),
        (900_000, size(0, 5)),
        (u64::MAX, size(98, 70)),
    ];
    for (at, size) in all.clone() {
        films.does(film, Does::Shows { at, size });
    }
    let mut wanted = all.into_iter();
    while wanted.len() > 0 {
        for heard in hears(pump, &mut films).expect("its words") {
            let Heard::Shows(of, at, size, places, times) = heard else {
                assert!(matches!(heard, Heard::Drawn(..)), "{heard:?}");
                continue;
            };
            let next = wanted.next().expect("no more than were asked for");
            assert_eq!((of, at, size.clone()), (film, next.0, next.1));
            assert_eq!(places.is_empty(), size.width == 0);
            if !places.is_empty() {
                let [across, down] = tiles_of(&size).expect("a size");
                assert_eq!(places.len(), (across * down) as usize);
                // The first of its columns is red, down to the last row.
                let place = places[(across * (down - 1)) as usize] as usize;
                let row = ((size.height - 1) % TILE * TILE) as usize;
                let mut last = [[0; 4]];
                sheet.region().read(place * TILE_BYTES + row * 4, &mut last);
                let [red, green, blue, _] = last[0];
                assert!(red > 200 && green < 60 && blue < 60, "{last:?}");
                films.does(film, Does::Took);
                assert_eq!(times.begins, at.min(1_500_000));
                assert_eq!(
                    times.ends,
                    if at > 1_500_000 {
                        u64::MAX
                    } else {
                        at + 100_000
                    }
                );
            }
        }
    }
}

/// A film with sound alone: it stands in the memory a while before it is heard, and no more once the film stands.
fn a_sound_is_there_before_its_moment(pump: &Pump) {
    const SOUND: &[u8] = include_bytes!("../../sound/tests/sounds/lc.mp4");
    let mut films = start(pump, &[]);
    films.opens(Film(1), &ReadOnlyMemory::of(SOUND).expect("memory"));
    let clock = |rate: f32| Clock {
        since: 1000,
        at: 0,
        end: 600_000,
        rate: Number(rate),
        loud: Number(1.0),
        is_shifted: false,
    };
    // From which moment on and up to which there is some, modulo 2^32, and how loud it is.
    let there = |films: &Films| {
        let mut ends = [[0; 4]; 2];
        films.memory().read(sounds::AT, &mut ends);
        let [from, to] = ends.map(u32::from_ne_bytes);
        let mut loud = 0.0f32;
        for at in from..to {
            let mut sample = [[0; 4]; 2];
            films.memory().read(sounds::place(at), &mut sample);
            loud += sample
                .map(f32::from_ne_bytes)
                .map(|of| of * of)
                .iter()
                .sum::<f32>();
        }
        (from, to, loud)
    };
    // What is said to the process goes out as the pump turns, each message once the one before it is taken.
    let wait = |films: &mut Films, is: &dyn Fn((u32, u32, f32)) -> bool| {
        let by = Instant::now() + Duration::from_secs(10);
        while !is(there(films)) {
            assert!(Instant::now() < by, "{:?}", there(films));
            let next = Instant::now() + Duration::from_millis(5);
            if let Some(Next::Peer(_, event)) = pump.next_any(Some(next)) {
                films.hear(event).expect("it goes on");
            }
        }
    };
    // No later than the page's time.
    let began = Instant::now();
    films.goes(Film(1), clock(1.0));
    wait(&mut films, &|(from, to, loud)| {
        from >= 24_000 && to > 55_000 && loud > 1.0
    });
    films.goes(Film(1), clock(0.0));
    // It ends where the page is then, though there was some for a while.
    wait(&mut films, &|(_, to, _)| {
        let now = 500 + began.elapsed().as_millis() as u32;
        to < (now + 150) * 48
    });
    films.stop();
}

fn one_that_lies_is_ended(pump: &Pump) {
    for mode in [
        "garbage",
        "another-film",
        "another-number",
        "too-many",
        "no-place",
        "writes",
        "scrolls",
        "breaks-another",
        "shows-unasked",
        "breaks-twice",
    ] {
        let mut films = start(pump, &[MODE, mode]);
        films.opens(Film(1), &ReadOnlyMemory::of(FILM).expect("memory"));
        let gone = hears(pump, &mut films);
        assert!(matches!(gone, Err(Gone::Broke(_))), "{mode}: {gone:?}");
        let gone = hears(pump, &mut films);
        assert!(matches!(gone, Err(Gone::Ended(_))), "{mode}: {gone:?}");
    }
}

fn main() {
    apiclient_sandbox::enter_reaper_if_requested();
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|of| of == SWITCH) {
        match args.get(2) {
            Some(of) if of == MODE => stand_in(&args[3]),
            _ => film_process::main(&args),
        }
    }
    if let Err(refused) = apiclient_sandbox::available() {
        panic!("no sandbox: {}", refused.0);
    }
    let pump = Pump::new();
    a_sealed_one_opens_no_file(&pump);
    println!("ok: a sealed one opens no file");
    two_films_are_drawn(&pump);
    println!("ok: two films are drawn");
    a_broken_film_is_said(&pump);
    println!("ok: a broken film is said");
    a_canvas_has_pictures(&pump);
    println!("ok: a canvas has pictures");
    a_sound_is_there_before_its_moment(&pump);
    println!("ok: a sound is there before its moment");
    one_that_lies_is_ended(&pump);
    println!("ok: one that lies is ended");
}
