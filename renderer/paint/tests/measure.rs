//! Measures.

#[path = "../../layout/tests/common/mod.rs"]
#[allow(warnings, reason = "layout's own tests ask for more")]
mod common;
#[path = "../../../renderer_process/src/hands.rs"]
mod hands;
mod draw {

    use crate::common::{bitmap, laid_out};
    use crate::faces::Machine;
    use raster::image::{Album, Pixels};
    use raster::list::Picture;
    use raster::path::{Area, Rect};
    use raster::{Pixel, Tile};
    use renderer_base::Work;
    use renderer_paint::{Page, Painter};
    use std::collections::{BTreeSet, HashMap};
    use std::sync::Arc;
    use std::task::Poll;

    /// The images that stand in a page's own text.
    fn album(html: &str) -> Arc<Album> {
        let all = html.split('"').filter_map(bitmap::read);
        let all: HashMap<u32, Pixels> = all
            .map(|bitmap| (bitmap.name, Pixels::of(bitmap.size, bitmap.pixels)))
            .collect();
        Arc::new(Album::new(Box::new(move |image| all.get(&image).cloned())))
    }

    /// The pixels of a page so wide and so high, and what was left out. It rests after `piece` units of work each.
    pub fn draw(
        html: &str,
        css: &str,
        machine: &Machine,
        size: [i32; 2],
        piece: u32,
    ) -> (Vec<Pixel>, BTreeSet<&'static str>) {
        laid_out(html, css, &mut machine.clone(), piece, |page, _, _| {
            let laid = page.laid;
            let page = Page {
                laid,
                body: page.body,
                caret: None,
                image: &|_, _| None,
                pictures: &|_| None,
                look: &|_| None,
                canvas: Rect::new(0.0, 0.0, size[0] as f32, size[1] as f32),
                canvases: &HashMap::new(),
            };
            let mut painter = Painter::new(page);
            let painted = loop {
                let step = machine.with(|faces| painter.step(page, faces, &mut Work::new(piece)));
                if let Poll::Ready(done) = step {
                    break done;
                }
            };
            let (hands_count, rows, together, times) = crate::CASE.with(|c| c.get());
            let area = Area {
                left: 0,
                top: 0,
                right: size[0],
                bottom: rows * 256,
            };
            let list = Arc::new(painted.list.clone());
            {
                let l = &list;
                let kinds = |f: &dyn Fn(&raster::list::Item) -> bool| {
                    l.items.iter().filter(|i| f(i)).count()
                };
                crate::SAID.with(|of| {
                    of.borrow_mut().push_str(&format!(
                        "(items {} groups {:?} clips {} shadows {} texts {} grads {})",
                        l.items.len(),
                        l.groups
                            .iter()
                            .map(|g| (g.begins_below, g.filters.is_some(), g.backdrop.is_some()))
                            .collect::<Vec<_>>(),
                        l.clips.len(),
                        kinds(&|i| matches!(i.paint, raster::list::Paint::Shadow(_))),
                        kinds(&|i| matches!(i.paint, raster::list::Paint::Text(_))),
                        kinds(&|i| matches!(i.paint, raster::list::Paint::Gradient(..)))
                    ))
                });
            }
            let (hands, threads) = crate::hands::Hands::new(hands_count - 1);
            threads
                .into_iter()
                .for_each(|run| drop(std::thread::spawn(run)));
            let columns = (size[0] + 255) / 256;
            let tiles: Vec<Area> = (0..rows)
                .flat_map(|y| {
                    (0..columns).map(move |x| Area {
                        left: x * 256,
                        top: y * 256,
                        right: x * 256 + 256,
                        bottom: y * 256 + 256,
                    })
                })
                .collect();
            let pieces: Arc<Vec<Area>> = Arc::new(match together {
                0 => tiles,
                _ => tiles
                    .chunks(columns as usize * (rows as usize).div_ceil(hands_count))
                    .map(|all| all.iter().copied().reduce(Area::with).unwrap())
                    .collect(),
            });
            let mut all = Vec::new();
            for _ in 0..times {
                let picture = Arc::new(Picture::with_images(list.clone(), area, album(html)));
                let (pieces, count) = (pieces.clone(), pieces.len());
                let at = std::time::Instant::now();
                hands.all(count, move |at| {
                    let part = pieces[at];
                    let mut tile = Tile::new(picture.drawn_for(&(0..picture_len(&picture)), part));
                    tile.pixels.fill([255; 4]);
                    picture.draw(&mut tile);
                    std::hint::black_box(tile.part(part));
                });
                all.push(at.elapsed().as_secs_f64() * 1e3);
            }
            all.sort_by(f64::total_cmp);
            crate::SAID.with(|of| {
                of.borrow_mut().push_str(&format!(
                    "{:.1} ms least, {:.1} middle, {} tiles\n",
                    all[0],
                    all[all.len() / 2],
                    rows * columns
                ))
            });
            let tile = Tile::new(Area {
                left: 0,
                top: 0,
                right: 1,
                bottom: 1,
            });
            let mut gaps = painted.gaps;
            gaps.extend(laid.boxes.gaps.iter().copied());
            (tile.pixels, gaps)
        })
    }

    fn picture_len(_: &Picture<Arc<raster::list::List>>) -> usize {
        usize::MAX
    }
}
#[path = "common/faces.rs"]
mod faces;

use faces::Machine;
use std::io::Write;

thread_local! {
    static CASE: std::cell::Cell<(usize, i32, usize, i32)> = const { std::cell::Cell::new((1, 1, 0, 1)) };
    static SAID: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

#[test]
fn measures() {
    let machine = Machine::new(Some(include_bytes!("../../layout/tests/Ahem.ttf").to_vec()));
    let pages = [
        (
            "none",
            include_str!("../../../testing/native/m/d_none.html"),
            include_str!("../../../testing/native/m/d_none.css"),
            0,
        ),
        (
            "blur8",
            include_str!("../../../testing/native/m/d_blur8.html"),
            include_str!("../../../testing/native/m/d_blur8.css"),
            1,
        ),
        (
            "blur4+saturate",
            include_str!("../../../testing/native/m/d_blur4sat.html"),
            include_str!("../../../testing/native/m/d_blur4sat.css"),
            1,
        ),
    ];
    let say = |text: String| SAID.with(|of| of.borrow_mut().push_str(&text));
    say(format!(
        "{:?} processors\n",
        std::thread::available_parallelism()
    ));
    for (size, rows) in [([1920, 1080], &[16, 7, 5][..]), ([3840, 2160], &[9])] {
        for (name, html, css, together) in &pages {
            for rows in rows {
                for hands in 1..=4 {
                    CASE.with(|c| c.set((hands, *rows, *together, 15)));
                    say(format!(
                        "{}x{} {name}, {rows} rows, {hands} threads: ",
                        size[0], size[1]
                    ));
                    draw::draw(html, css, &machine, size, 1000);
                }
            }
        }
    }
    panic!("{}", SAID.with(|of| of.borrow().clone()));
}
