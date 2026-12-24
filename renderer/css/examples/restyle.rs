//! The time that all styles of a page take: `restyle <page.html> <sheet.css>`, the least of twenty times, beside that of matching alone.

#[path = "../tests/common/page.rs"]
mod page;

use page::Page;
use renderer_base::Work;
use renderer_css::cascade::Origin;
use renderer_css::compute::Environment;
use renderer_css::media::Machine;
use renderer_css::memo::Memo;
use renderer_css::resolver::Resolver;
use renderer_css::rules::{Finding, Rules, Used};
use renderer_css::selector::Selectors;
use renderer_css::sheet::Reader;
use std::sync::Arc;
use std::task::Poll;
use std::time::Instant;

/// Milliseconds, the least of twenty times.
fn least(mut run: impl FnMut()) -> f64 {
    let time = |_| {
        let begun = Instant::now();
        run();
        begun.elapsed().as_secs_f64() * 1e3
    };
    (0..20).map(time).fold(f64::MAX, f64::min)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let html = std::fs::read(args.next().expect("a page")).expect("a page to read");
    let css = std::fs::read_to_string(args.next().expect("a sheet")).expect("a sheet to read");
    let page = Page::parse(&String::from_utf8_lossy(&html));
    let elements = page.elements();
    let units: Vec<u16> = css.encode_utf16().collect();
    let latin1: Option<Vec<u8>> = units.iter().map(|unit| u8::try_from(*unit).ok()).collect();
    let mut sheet = None;
    let read = least(|| {
        let mut reader = Reader::new(false);
        let work = &mut Work::new(u32::MAX);
        let read = match &latin1 {
            Some(units) => reader.step(&units[..], &page.store, work),
            None => reader.step(&units[..], &page.store, work),
        };
        if let Poll::Ready(read) = read {
            sheet = Some(Arc::new(read));
        }
    });
    let sheet = sheet.expect("it was read");
    let sheets = vec![
        Used {
            origin: Origin::Browser,
            sheet: renderer_css::browser_sheet::read(&page.store),
            base: None,
        },
        Used {
            origin: Origin::Author,
            sheet,
            base: None,
        },
    ];
    let mut rules = Rules::default();
    let index = least(|| rules = Rules::new(sheets.clone(), &Machine::default()));
    let (plain, none) = (page.plain(), Selectors::default());
    let of = page.matching(&none, &plain);
    let matched = least(|| {
        let mut memo = Memo::new(&page.heap, &page.store, &rules);
        let mut finding = Finding::default();
        for r in &elements {
            finding.begin(&rules, of, &mut memo, *r);
            while finding
                .step(&rules, of, &mut memo, *r, &mut Work::new(1000))
                .is_pending()
            {}
        }
    });
    let mut made = 0;
    let styled = least(|| {
        let environment = Environment::default();
        let mut resolver = Resolver::new(&page.heap, &page.store, &rules, environment);
        for r in &elements {
            while resolver
                .style(&rules, of, *r, &mut Work::new(1000))
                .is_pending()
            {}
        }
        made = resolver.made;
    });
    println!(
        "{} elements, {made} styles made: sheet {read:.2} ms, index {index:.2} ms, matching {matched:.2} ms, all styles {styled:.2} ms",
        elements.len(),
    );
}
