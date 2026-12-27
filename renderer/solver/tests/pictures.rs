//! The visit has its picture while its scripts run, between two of its tasks.

use renderer_faces::{Ask, Font, Shared};
use renderer_solver::{Explorer, Visit, Waits};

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
fn answers(faces: &Shared) {
    let mut table = faces.table();
    loop {
        let asks = table.asks();
        if asks.is_empty() {
            return;
        }
        for ask in asks {
            match ask {
                Ask::Question(number, _) => table.answered(
                    number,
                    Some(Font {
                        file: 0,
                        instance: 0,
                    }),
                ),
                Ask::File(file) => table.came(file, AHEM, true),
            }
        }
    }
}

#[test]
fn a_page_that_never_rests_is_painted_between_its_tasks() {
    let store = renderer_page::store();
    let sources = [("location.href", "https://a.test/"), ("window.name", "")];
    // Enough of a page that its picture costs as much as several of the tasks.
    let page = PAGE.to_owned() + &"<p>A text in lines.".repeat(1000);
    let mut page = Explorer::new(&store, &page, &Visit::of(&sources));
    let faces = Shared::default();
    page.measures_with(Box::new(faces.clone()));
    page.paints_with(faces.clone());
    let mut before = 0;
    while matches!(page.turn(10_000), Waits::New) {
        before += u32::from(page.paint(10_000).is_some());
        answers(&faces);
        page.hears();
    }
    assert!((3..150).contains(&before), "{before} pictures");
}
