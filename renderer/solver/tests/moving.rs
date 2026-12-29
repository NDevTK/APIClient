//! What the person sees move has a frame each time that it is another, and nothing else has one.

use raster::list::List;
use renderer_faces::{Ask, FaceTable, Font, Shared};
use renderer_solver::{Explorer, Shown, Visit, Waits};

const AHEM: &[u8] = include_bytes!("../../layout/tests/Ahem.ttf");

/// The machine has one font.
fn answers(faces: &Shared) {
    let own = Font {
        file: 0,
        instance: 0,
    };
    let answer = |table: &mut FaceTable, ask: &Ask| match ask {
        Ask::Question(number, _) => table.answered(*number, Some(own)),
        Ask::File(file) => table.came(*file, Some(AHEM.into())),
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
@keyframes fades { to { opacity: 0 } } @keyframes blinks { 0%, 49% { opacity: 1 } 50%, 100% { opacity: 0 } }
div { width: 80px; height: 40px; background: red } .turns { animation: turns 2s linear infinite }</style>";

/// What a run of three seconds showed: how many frames the page asked for in the second half of it for what moves alone, how many pictures were
/// painted, how often it went on, and the list at each moment.
#[derive(Default)]
struct Run {
    frames: usize,
    painted: usize,
    turns: usize,
    lists: Vec<(f64, List)>,
}

fn frames(markup: &str, looks: bool) -> usize {
    run(markup, looks, QUANTUM).frames
}

/// The work of a turn.
const QUANTUM: u32 = 10_000;

/// `looks`: whether the window takes pictures.
fn run(markup: &str, looks: bool, quantum: u32) -> Run {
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
    let (mut now, mut run) = (0.0, Run::default());
    while now < 3000.0 {
        page.clock(now);
        let waits = loop {
            let waits = page.turn(quantum);
            answers(&faces);
            let is_heard = page.hears();
            while let Some((_, at, shown)) = page.picture() {
                match shown {
                    Shown::Page(picture) => {
                        run.painted += 1;
                        run.lists.push((at, picture.painted.list.clone()));
                    }
                    Shown::Moves(further) => {
                        let (_, last) = run.lists.last().expect("one was painted before");
                        run.lists.push((at, further.moves.of(last)));
                    }
                }
            }
            if !is_heard && !matches!(waits, Waits::New) {
                break waits;
            }
        };
        page.looks(0, looks);
        let waits = match waits {
            Waits::Time(at) => at.max(now + 0.001),
            _ => f64::INFINITY,
        };
        run.turns += 1;
        assert!(run.turns < 3000, "at {now} the page waits until {waits}");
        now = match page.moves_at() {
            Some(at) if at < waits => {
                assert!(at > now - 1.0, "a frame at {at}, which is {now} now");
                run.frames += usize::from(at > 1500.0);
                at.max(now)
            }
            _ => waits,
        };
    }
    run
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
            "<svg width=90 height=90><circle r=20><animate attributeName=r to=90 dur=9s /></circle></svg>",
            88..92,
        ),
        (
            "<svg width=90 height=90><circle r=20><animate attributeName=r values=1;2;3;4 calcMode=discrete dur=2s repeatCount=indefinite /></circle></svg>",
            2..5,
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
        "<svg width=90 height=90 style='display: none'><circle r=20><animate attributeName=r to=90 dur=9s /></circle></svg>",
        "<svg width=90 height=90><circle r=20><set attributeName=r to=90 dur=9s /></circle></svg>",
        "<svg width=90 height=90 onload=pauseAnimations()><circle r=20><animate attributeName=r to=90 dur=9s /></circle></svg>",
        "<div class=turns style='visibility: hidden'></div>",
        "<div class=turns style='animation-play-state: paused'></div>",
        "<div class=turns style='animation-iteration-count: 0.5; animation-fill-mode: both'></div>",
        "<div class=turns style='animation-delay: 60s'></div>",
        "<section style='height: 20px; overflow: hidden'><p style='height: 300px'></p><div class=turns></div></section>",
    ] {
        assert_eq!(frames(page, true), 0, "{page}");
    }
}

/// Has a page show the same, but painted anew in each frame: something else about it is another each time.
const TITLES: &str = "<script>let n = 0; const next = () => { document.body.title = n++; requestAnimationFrame(next) }; next()</script>";

/// The lists of a page that is hardly ever painted are those of it as it is painted each time.
fn is_as_painted(page: &str) {
    let own = run(page, true, QUANTUM);
    let other = run(&(page.to_owned() + TITLES), true, QUANTUM);
    let counts = (own.painted, other.painted);
    assert!(
        own.painted < 12 && other.painted > 150,
        "{page}: {counts:?}"
    );
    let mut both = 0;
    for (at, list) in &own.lists {
        let is_then = |(own, _): &&(f64, List)| own == at;
        let Some((_, same)) = other.lists.iter().rfind(is_then) else {
            continue;
        };
        assert_eq!(list.transforms, same.transforms, "{page} at {at}");
        assert!(list == same, "{page} at {at}: another list");
        both += 1;
    }
    assert!(both > 100, "{page}: {both} moments");
}

/// What is in it has the same map, mirrored, so the two go together only where the inner one is painted anew.
#[test]
fn one_that_takes_the_map_of_another_goes_with_it() {
    let page =
        "<div class=turns><p style='scale: -1 1; transform: inherit; width: 40px'>text</p></div>";
    let own = run(page, true, QUANTUM);
    let other = run(&(page.to_owned() + TITLES), true, QUANTUM);
    assert!(own.painted > 150, "{}", own.painted);
    let mut both = 0;
    for (at, list) in &own.lists {
        let Some((_, same)) = other.lists.iter().rfind(|(own, _)| own == at) else {
            continue;
        };
        assert!(list == same, "at {at}: another list");
        both += 1;
    }
    assert!(both > 100, "{both} moments");
}

#[test]
fn a_map_or_an_opacity_moves_without_another_painting() {
    for page in [
        "<div class=turns>text</div>",
        "<p style='margin: 20.3px; opacity: .7'><div style='animation: slides 3s linear infinite'><div class=turns></div></div></p>",
        "<div style='animation: fades 1.1s alternate infinite; overflow: hidden'>a<b>b</b></div>",
        // The page has frames of its own, which change nothing.
        "<div class=turns></div><script>new IntersectionObserver(() => {}).observe(document.querySelector('.turns'))</script>",
        "<div class=turns></div><script>const own = () => requestAnimationFrame(own); own()</script>",
        "<div style='transition: all 2s' id=d></div><script>setTimeout(() => { d.style.cssText = 'scale: 2 .5; opacity: 0; transition: all 2s' }, 505)</script>",
    ] {
        is_as_painted(page);
    }
}

/// `d` and the window are scrolled in each frame.
#[test]
fn a_scroll_moves_without_another_painting() {
    const SCROLLS: &str = "<script>let at = 0; const scrolls = () => { at += 2.5; d.scrollTo(at / 3, at); scrollTo(0, at); requestAnimationFrame(scrolls) }; scrolls()</script>";
    const STYLE: &str = "<style>#d { height: 150px; width: 150.4px; overflow: auto; margin: 7.7px } p { width: 300px; height: 200px } body { height: 3000px } b { position: sticky; top: 9px; background: red }</style>";
    for page in [
        "<div id=d><p>text<p>more<p></div>",
        // What sticks in it, and to the window.
        "<div id=d style='float: left'><p>text<p>more<section style='height: 90px'><b style='display: block; bottom: 4px'>b</b></section><p></div><b style='display: block'>c</b>",
        // One in another, what another box holds, and what stands still.
        "<div id=d style='direction: rtl'><p>text<div style='overflow: scroll; height: 50px'><p>inner</div><p></p><i style='position: absolute; top: 9px'>held</i></div><i style='position: fixed; top: 9px'>still</i>",
        // A context of its own in it, and one around it.
        "<div style='scale: 1.5; height: 200px'><div id=d><p style='position: relative; z-index: 2; opacity: .5'>text<p style='rotate: 3deg'>more<p></div></div>",
    ] {
        is_as_painted(&format!("{STYLE}{page}{SCROLLS}"));
    }
}

/// The caret of a field comes and goes twice in a second, and the page is as it was painted: css-ui-4 §5.2.
#[test]
fn a_caret_blinks_without_another_painting() {
    for field in [
        "<input autofocus>",
        "<div contenteditable autofocus>text</div>",
    ] {
        let run = run(field, true, QUANTUM);
        let shown = run.lists.iter().filter(|(at, _)| *at > 1000.0).count();
        assert!(run.painted < 6, "{field}: painted {} times", run.painted);
        assert!((2..9).contains(&shown), "{field}: {shown} in two seconds");
    }
}

/// What is far from the window is painted as that comes near, and something that reaches far or shows another document always.
#[test]
fn what_is_far_from_the_window_waits() {
    let page = |more: &str, to: u32| {
        format!(
            "<style>body {{ margin: 0 }} div {{ height: 100px; border-top: 1px solid }}</style>{}{more}<script>setTimeout(() => scrollTo(0, {to}), 500)</script>",
            "<div></div>".repeat(300)
        )
    };
    let of = |more: &str, to| {
        let run = run(&page(more, to), true, QUANTUM);
        let sizes: Vec<usize> = run.lists.iter().map(|(_, list)| list.runs.len()).collect();
        (run.painted, sizes[0], sizes[sizes.len() - 1])
    };
    let (painted, first, last) = of("", 1500);
    assert_eq!(
        (painted, last),
        (1, first),
        "it went on by the same picture"
    );
    let (painted, _, last) = of("", 15000);
    assert_eq!(painted, 2);
    assert!(
        first < last && last < 2 * first + 9,
        "both sides of the window are painted: {first}, {last}"
    );
    for more in [
        "<div style='box-shadow: 0 -29000px red'></div>",
        "<div><iframe></iframe></div>",
    ] {
        let (.., more) = of(more, 1500);
        assert!(more > first, "{more} and {first}");
    }
}
