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
                body: b"{}".to_vec(),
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

#[test]
fn no_turn_tells_what_the_thread_keeps() {
    let rows = "<div class=row><b>one</b> two <i>three</i></div>".repeat(1500);
    let page = format!(
        "<!doctype html><style>.row {{ width: 50% }} b {{ padding: 1px }}</style><p id=p></p>{rows}<script>
        async function goes(i) {{
          const p = document.getElementById('p');
          p.style.fontSize = i + 'px';
          p.textContent = 'x'.repeat(i + (localStorage.a === 'b' ? 1 : 2));
          const high = document.body.offsetHeight, wide = getComputedStyle(p).width;
          if (localStorage['k' + i]) await fetch('/k' + i + '?high=' + high);
          await fetch('/n' + i + '?wide=' + wide + matchMedia('(min-width: ' + i + 'px)').matches + document.querySelectorAll('.row b').length);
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
