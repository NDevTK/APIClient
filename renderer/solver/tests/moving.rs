//! What the person sees move has a frame each time that it is another, and nothing else has one.

use renderer_faces::{Ask, FaceTable, Font, Shared};
use renderer_solver::{Explorer, Visit, Waits};

const AHEM: &[u8] = include_bytes!("../../layout/tests/Ahem.ttf");

/// The machine has one font.
fn answers(faces: &Shared) {
    let own = Font {
        file: 0,
        instance: 0,
    };
    let answer = |table: &mut FaceTable, ask: &Ask| match ask {
        Ask::Question(number, _) => table.answered(*number, Some(own)),
        Ask::File(file) => table.came(*file, AHEM, true),
    };
    let mut table = faces.table();
    loop {
        let asks = table.asks();
        if asks.is_empty() {
            return;
        }
        asks.iter().for_each(|ask| answer(&mut table, ask));
    }
}

const STYLE: &str = "<!doctype html><style>
@keyframes turns { to { transform: rotate(360deg) } } @keyframes slides { from { transform: translateX(-900px) } to { transform: translateX(0) } }
@keyframes blinks { 0%, 49% { opacity: 1 } 50%, 100% { opacity: 0 } }
div { width: 80px; height: 40px; background: red } .turns { animation: turns 2s linear infinite }</style>";

/// How many frames the page asks for between two moments of a second and a half each, for what moves alone. `looks`: whether the window
/// takes pictures.
fn frames(markup: &str, looks: bool) -> usize {
    let store = renderer_page::store();
    let page = STYLE.to_owned() + markup;
    let visit = Visit {
        is_plain: true,
        ..Visit::of(&[])
    };
    let mut page = Explorer::new(&store, &page, &visit);
    let faces = Shared::default();
    page.measures_with(Box::new(faces.clone()));
    page.paints_with(faces.clone());
    let (mut now, mut count) = (0.0, 0);
    while now < 3000.0 {
        page.clock(now);
        let mut waits = page.turn(10_000);
        while matches!(waits, Waits::New) {
            answers(&faces);
            page.hears();
            waits = page.turn(10_000);
        }
        for _ in 0..100 {
            answers(&faces);
            page.hears();
            page.paint(1_000_000);
        }
        page.looks(looks);
        let waits = match waits {
            Waits::Time(at) => at.max(now + 0.001),
            _ => f64::INFINITY,
        };
        now = match page.moves_at() {
            Some(at) if at < waits => {
                assert!(at > now, "a frame at {at}, which is {now} now");
                count += usize::from(at > 1500.0);
                at
            }
            _ => waits,
        };
    }
    count
}

#[test]
fn what_is_seen_to_move_has_frames() {
    for (page, wanted) in [
        ("<div class=turns></div>", 88..92),
        ("<div style='animation: slides 60s linear'></div>", 88..92),
        (
            "<div style='animation: turns 2s steps(8) infinite'></div>",
            5..8,
        ),
        (
            "<div style='animation: blinks 2s linear infinite'></div>",
            1..4,
        ),
        (
            "<div style='transition: width 60s' id=d></div><script>setTimeout(() => { d.style.width = '900px' }, 100)</script>",
            88..92,
        ),
        (
            "<div id=d></div><script>d.animate([{ width: '80px' }, { width: '600px' }], 60000)</script>",
            88..92,
        ),
        (
            "<div style='transition: transform 60s linear' id=d></div><script>setTimeout(() => { d.style.transform = 'translateX(900px)' }, 200)</script>",
            88..92,
        ),
    ] {
        let found = frames(page, true);
        assert!(wanted.contains(&found), "{page}: {found}");
        assert_eq!(frames(page, false), 0, "{page}, which nobody looks at");
    }
}

#[test]
fn what_nobody_sees_move_has_none() {
    for page in [
        "<div></div>",
        "<p style='height: 5000px'></p><div class=turns></div>",
        "<div class=turns style='display: none'></div>",
        "<div class=turns style='visibility: hidden'></div>",
        "<div class=turns style='animation-play-state: paused'></div>",
        "<div class=turns style='animation-iteration-count: 0.5; animation-fill-mode: both'></div>",
        "<div class=turns style='animation-delay: 60s'></div>",
        "<section style='height: 20px; overflow: hidden'><p style='height: 300px'></p><div class=turns></div></section>",
    ] {
        assert_eq!(frames(page, true), 0, "{page}");
    }
}
