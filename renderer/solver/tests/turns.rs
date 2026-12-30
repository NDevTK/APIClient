//! The order of the paths, what they cost and what is recorded are the page's: what the instance keeps of what it made for other paths counts for
//! nothing.
#![cfg(debug_assertions)]

#[path = "../../layout/tests/common/ahem.rs"]
mod ahem;

use ahem::Ahem;
use fonts::Face;
use renderer_layout::lines::{Drawn, Faces, Metrics, Others, There, Units};
use renderer_layout::style::TextStyle;
use renderer_page::{Answer, Reply, Visit};
use renderer_solver::{Came, Explorer, Waits};
use std::sync::{Arc, Mutex};

/// The sizes of a machine's fonts that somebody asked for, and whether each came.
type Asked = Arc<Mutex<Vec<(u32, bool)>>>;

/// A machine whose fonts come once they were asked for.
struct Machine(Ahem, Asked);

impl Faces for Machine {
    fn there(&mut self, style: &TextStyle, _: &[u16]) -> There {
        let size = style.font.size.get().to_bits();
        let mut all = self.1.lock().expect("no one panicked");
        match all.iter().find(|(of, _)| *of == size) {
            Some((_, true)) => return There::Yes,
            Some(_) => {}
            None => all.push((size, false)),
        }
        There::Comes
    }

    fn metrics(&mut self, style: &TextStyle) -> Metrics {
        self.0.metrics(style)
    }

    fn advances(
        &mut self,
        style: &TextStyle,
        text: &[u16],
        units: Units,
        to: &mut Vec<f32>,
    ) -> Others {
        self.0.advances(style, text, units, to)
    }

    fn glyphs(&mut self, style: &TextStyle, text: &[u16], units: Units) -> Vec<Drawn> {
        self.0.glyphs(style, text, units)
    }

    fn first(&mut self, style: &TextStyle) -> Option<Arc<Face>> {
        self.0.first(style)
    }
}

/// What each turn that is over cost, with the records that it made, and how many calls of `turn` there were.
fn turns(page: &str, forgets: bool) -> (Vec<String>, usize) {
    let store = renderer_page::store();
    let sources = [("location.href", "https://a.test/")];
    let mut explorer = Explorer::new(&store, page, &Visit::of(&sources));
    let fonts = Asked::default();
    explorer.measures_with(Box::new(Machine(Ahem::read(), fonts.clone())));
    explorer.forgets = forgets;
    let (mut all, mut calls, mut work) = (Vec::new(), 0, 0);
    let mut records_of_turn = Vec::new();
    while work < 2_000_000 {
        calls += 1;
        assert!(calls < 100_000, "the page comes no further than {work}");
        let waits = explorer.turn(1000);
        work += explorer.price();
        let records = explorer.records.drain(..).map(|of| format!("{of:?}"));
        records_of_turn.extend(records);
        let mut fonts = fonts.lock().expect("no one panicked");
        if waits == Waits::Answers {
            fonts.iter_mut().for_each(|(_, came)| *came = true);
            explorer.hears();
        }
        // One that goes on has not paid for what a turn takes beside its work.
        if explorer.price() > explorer.spent() {
            let records = std::mem::take(&mut records_of_turn);
            all.push(format!("{work} {waits:?} {records:?}"));
            if forgets {
                fonts.clear();
            }
        }
        for ask in explorer.asks() {
            let reply = Reply {
                status: 200,
                body: b"{}"[..].into(),
                url: ask.sent.address.clone(),
                ..Reply::default()
            };
            explorer.came(
                ask.number,
                Came::Answer {
                    answer: Answer::Reply(reply),
                    took: 0.0,
                },
            );
        }
    }
    (all, calls)
}

/// What is asked of a layout is paid for by the size of the page.
#[test]
fn a_layout_costs_as_much_as_the_page_is_large() {
    let work = |rows: usize, asks: &str| {
        let store = renderer_page::store();
        let page = format!(
            "<!doctype html>{}<script>for (let i = 0; i < 9; i++) {{ document.body.title = i; {asks} }}</script>",
            "<p>a</p>".repeat(rows)
        );
        let mut explorer = Explorer::new(&store, &page, &Visit::of(&[]));
        explorer.measures_with(Box::new(Ahem::read()));
        let mut work = 0;
        while explorer.turn(1000) == Waits::New {
            work += explorer.spent();
        }
        work
    };
    let of = |rows| work(rows, "document.body.offsetHeight") - work(rows, "");
    let [small, large] = [100, 1000].map(of);
    assert!(large > 8 * small, "{small} and {large}");
}

/// A path costs what it does, wherever its turns end.
#[test]
fn a_path_costs_the_same_in_other_turns() {
    let rows: String = (0..900)
        .map(|i| format!("<div class=row title=t{i}><b>one</b> two &amp; <i>th<!-- -->ree</i><svg><path d='M0 0h{i}z'/></svg></div>"))
        .collect();
    let rules: String = (0..300)
        .map(|i| {
            format!(
                ".a{i} > .row:nth-child(2n+{i}), #p{i} {{ width: calc({i}px + 1em); --v{i}: {i} }}"
            )
        })
        .collect();
    let page = format!(
        "<!doctype html><style>{rules}</style><p id=p></p>{rows}<table>x<tr><td>y</table><script>
        const p = document.getElementById('p');
        const all = JSON.parse(JSON.stringify([...document.querySelectorAll('.row')].map((r, i) => ({{ i, of: r.title.repeat(9) }}))));
        all.sort((a, b) => a.of < b.of ? -1 : 1);
        p.innerHTML = all.map(a => a.of.replace(/t+(\\d*)/g, '<u>$1</u>')).join('');
        p.className = 'a' + document.body.offsetHeight + getComputedStyle(p).width;
        </script>{rows}<script>
        const style = document.createElement('style');
        style.textContent = '.row {{ padding: 1px }}'.repeat(400);
        document.head.append(style);
        document.title = document.body.offsetHeight + encodeURIComponent(p.innerHTML).length;
        </script>"
    );
    let work = |quantum: u32| {
        let store = renderer_page::store();
        let mut explorer = Explorer::new(&store, &page, &Visit::of(&[]));
        explorer.measures_with(Box::new(Ahem::read()));
        let mut work = 0;
        loop {
            let waits = explorer.turn(quantum);
            work += explorer.spent();
            if waits != Waits::New {
                return work;
            }
        }
    };
    assert_eq!([1000, 777, 150].map(work), [work(100_000); 3]);
}

#[test]
fn no_turn_tells_what_the_thread_keeps() {
    let rows = "<div class=row><b>one</b> two <i>three</i></div>".repeat(1500);
    let page = format!(
        "<!doctype html><style>.row {{ width: 50% }} b {{ padding: 1px }}</style>
        <svg id=drawn width=9 height=9><circle r=9 /><rect width=4 height=4 /></svg><p id=p></p>{rows}<script>
        const seen = [];
        for (const type of ['layout-shift', 'largest-contentful-paint'])
          new PerformanceObserver(list => seen.push(list.getEntries().length)).observe({{ type, buffered: true }});
        new IntersectionObserver(all => seen.push(all.length)).observe(document.querySelector('b'));
        async function goes(i) {{
          const p = document.getElementById('p');
          p.style.fontSize = i + 'px';
          p.textContent = 'x'.repeat(i + (localStorage.a === 'b' ? 1 : 2));
          for (let frame = 0; frame < 2; frame++) await new Promise(requestAnimationFrame);
          const at = document.elementFromPoint(12, 12).id;
          const high = document.body.offsetHeight, wide = getComputedStyle(p).width;
          if (localStorage['k' + i]) await fetch('/k' + i + '?high=' + high);
          await fetch('/n' + i + '?wide=' + wide + at + '&seen=' + seen + matchMedia('(min-width: ' + i + 'px)').matches + document.querySelectorAll('.row b').length);
          if (i < 9) goes(i + 1);
        }}
        goes(1);
        </script>"
    );
    let [(kept, calls), (gone, more)] = [false, true].map(|forgets| turns(&page, forgets));
    let other = (0..)
        .zip(kept.iter().zip(&gone))
        .find(|(_, (one, two))| one != two);
    assert!(other.is_none(), "another turn: {other:#?}");
    assert_ne!(calls, more, "nothing was kept, or nothing was let go");
}

/// A page that goes round a loop for each unit of a text, each element of a list or up to a number asks at each round whether there is one more. The
/// ten thousandth is come to behind some tens of times the work of the thousandth, where it would be a hundred times if each round was sought from the
/// start, and what the solver does beside is in proportion to the work.
#[test]
fn a_loop_is_gone_round_as_often_as_it_takes() {
    const LOOPS: [&str; 4] = [
        "const s = location.hash; for (let i = 0; i < s.length; i++) if (i === 1000 || i === 10000) fetch('round/' + i);",
        "const s = location.hash; let i = 0; while (s.charCodeAt(i) !== 33) if (++i === 1000 || i === 10000) fetch('round/' + i);",
        "window.go = n => { for (let i = 0; i < n; i++) if (i === 1000 || i === 10000) fetch('round/' + i); };",
        "window.go = s => { for (let i = 0; i < s.length; i++) if (i === 1000 || i === 10000) fetch('round/' + i); };",
    ];
    for script in LOOPS {
        let store = renderer_page::asked_store();
        let markup = format!("<!doctype html><script>{script}</script>");
        let sources = [
            ("location.href", "https://a.test/#abc"),
            ("location.hash", "#abc"),
        ];
        let mut explorer = Explorer::new(&store, &markup, &Visit::of(&sources));
        let mut at = Vec::new();
        while at.len() < 2 {
            explorer.turn(1000);
            for ask in explorer.asks() {
                explorer.came(ask.number, Came::Unsent);
            }
            if explorer.records.len() > at.len() {
                at.push(explorer.steps());
            }
        }
        println!("{at:?}");
        let [(work, beside), (all, all_beside)] = at[..] else {
            unreachable!("both came");
        };
        assert!(all < 60 * work, "{script}: {at:?}");
        assert!(all_beside < 60 * beside.max(10_000), "{script}: {at:?}");
    }
}

/// A function that calls itself without end throws as deep in as another run of it does, however short the turns are.
#[test]
fn calls_without_end_throw() {
    let depth = |quantum: u32| {
        let store = renderer_page::store();
        let page = "<script>let n = 0; function f() { n++; f(); } try { f(); } catch (e) { print(e.name, n); }</script>";
        let mut explorer = Explorer::new(&store, page, &Visit::of(&[]));
        explorer.calls_uncalled = false;
        while explorer.ended.is_empty() {
            explorer.turn(quantum);
        }
        explorer.ended[0].printed.join(" ")
    };
    let [short, long] = [1000, 1 << 20].map(depth);
    assert!(short.starts_with("RangeError "), "{short}");
    assert_eq!(short, long);
}

/// What else there is to do comes in between two pieces of a text that is read.
#[test]
fn a_long_script_is_read_in_pieces() {
    let calls = |text: &str| {
        let store = renderer_page::store();
        let page = format!("<script>function f(){{{text}}}print(1)</script>");
        let mut explorer = Explorer::new(&store, &page, &Visit::of(&[]));
        let calls = std::iter::from_fn(|| (explorer.turn(1000) == Waits::New).then_some(()));
        let calls = calls.count();
        assert_eq!(explorer.ended[0].printed, ["1"]);
        calls
    };
    let long = "f({a:1,b:[2,3]});".repeat(50_000);
    let [few, many] = ["", &long].map(calls);
    assert!(many > few + 40, "{few} and {many} calls");
}
