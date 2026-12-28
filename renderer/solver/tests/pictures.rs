//! The visit has its pictures behind its frames, while its scripts run too.

use renderer_faces::{Ask, FaceTable, Font, Shared};
use renderer_solver::{Explorer, Shown, Visit, Waits};

/// It makes one box higher in each of so many tasks, none of which waits for another.
const PAGE: &str = "<!doctype html><div id=box style='background: red'></div><script>
const { port1, port2 } = new MessageChannel();
let height = 0;
port1.onmessage = () => {
  for (let i = 0; i < 2000; i++) { height += 1 / 2000; }
  box.style.height = height + 'px';
  if (height < 200) { port2.postMessage(0); }
};
port2.postMessage(0);
</script>";

const AHEM: &[u8] = include_bytes!("../../layout/tests/Ahem.ttf");

/// The machine has one font.
fn answer(table: &mut FaceTable, ask: &Ask) {
    const OWN: Font = Font {
        file: 0,
        instance: 0,
    };
    match ask {
        Ask::Question(number, _) => table.answered(*number, Some(OWN)),
        Ask::File(file) => table.came(*file, AHEM, true),
    }
}

fn answers(faces: &Shared) {
    let mut table = faces.table();
    loop {
        let asks = table.asks();
        if asks.is_empty() {
            return;
        }
        asks.iter().for_each(|ask| answer(&mut table, ask));
    }
}

#[test]
fn a_page_that_never_rests_is_painted_behind_its_frames() {
    let store = renderer_page::asked_store();
    let sources = [("location.href", "https://a.test/"), ("window.name", "")];
    let page = PAGE.to_owned() + &"<p>A text in lines.".repeat(1000);
    let visit = Visit {
        is_plain: true,
        ..Visit::of(&sources)
    };
    let mut page = Explorer::new(&store, &page, &visit);
    let faces = Shared::default();
    page.measures_with(Box::new(faces.clone()));
    page.paints_with(faces.clone());
    // Time goes by as the page works, and its picture takes some of it.
    let (mut at, mut heights) = (0.0, Vec::new());
    while at < 1000.0 {
        at += 1.0;
        page.clock(at);
        page.turn(2_000);
        if let Some((_, _, Shown::Page(picture))) = page.paint(10_000) {
            heights.push(picture.size[1]);
        }
        answers(&faces);
        page.hears();
    }
    // One for each frame at most.
    let most = (at / 16.0) as usize + 1;
    assert!(
        (5..=most).contains(&heights.len()),
        "{heights:?} in {at} ms"
    );
    assert!(heights.is_sorted(), "{heights:?}");
}

/// A picture rests while it is made, and a font that it saw missing in its first text comes before it has looked at the last one.
#[test]
fn a_font_that_comes_while_a_picture_is_made_is_not_missed() {
    let store = renderer_page::asked_store();
    let page = "<!doctype html>".to_owned()
        + &"<p>A text in lines.".repeat(1000)
        + "<script>const p = document.createElement('p');
p.style.cssText = 'font-family: Other; height: 77777px'; p.append('new'); document.body.prepend(p);</script>";
    let mut page = Explorer::new(&store, &page, &Visit::of(&[]));
    let faces = Shared::default();
    page.measures_with(Box::new(faces.clone()));
    page.paints_with(faces.clone());
    let mut height = 0;
    loop {
        let waits = page.turn(10_000);
        if let Some((_, _, Shown::Page(picture))) = page.paint(100) {
            height = picture.size[1];
        }
        let asks = faces.table().asks();
        if asks.is_empty() && !matches!(waits, Waits::New) && !page.is_painting() {
            break;
        }
        for ask in asks {
            answer(&mut faces.table(), &ask);
            page.hears();
        }
    }
    assert!(
        height > 77_777,
        "nothing comes any more, and the last picture is {height} pixels high"
    );
}

/// The heights of some go by a font all the same, which comes before they are laid out.
#[test]
fn controls_without_a_text_wait_for_what_they_are_measured_by() {
    let store = renderer_page::asked_store();
    let page = "<!doctype html><select size=3></select><textarea></textarea><button></button><select></select><input type=file>";
    let mut page = Explorer::new(&store, page, &Visit::of(&[]));
    let faces = Shared::default();
    page.measures_with(Box::new(faces.clone()));
    page.paints_with(faces.clone());
    let mut pictures = 0;
    for _ in 0..200 {
        page.turn(10_000);
        pictures += u32::from(page.paint(100_000).is_some());
        answers(&faces);
        page.hears();
    }
    assert!(pictures > 0, "no picture came");
}
