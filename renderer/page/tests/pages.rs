//! Pages that run to their end: the order of the parser and the scripts, and what a script writes.

use renderer_base::Work;
use renderer_heap::{Value, World};
use renderer_html::Parser;
use renderer_js::interpret;
use renderer_js::store::Store;
use renderer_page::{Pages, Rest};

/// What the scripts of a page print, `quantum` units of work at a time, how many threw, and what `fired` was called with.
fn run(markup: &str, quantum: u32) -> (Vec<String>, u32, usize) {
    let store = Store::new();
    let mut pages = Pages::new(&store);
    let mut world = World::new(&renderer_page::heap(1 << 32));
    pages.open(&mut world, &[("location.hash", "#b"), ("window.name", "w")]);
    let mut texts = markup.split('|');
    let mut fired = 0;
    loop {
        match pages.run(&mut world, &mut Work::new(quantum)) {
            Rest::Quantum | Rest::Script(interpret::Rest::Quantum) => {}
            Rest::Full | Rest::Script(interpret::Rest::Full) => world.collect(),
            Rest::Script(interpret::Rest::Missing(code)) => {
                renderer_js::make(&store, code, 1000).expect("built")
            }
            Rest::Input => {
                let parser = Pages::parser(&world);
                match texts.next() {
                    Some(text) => {
                        let text = Value::name(store.name(text).0);
                        Parser::feed(&mut world.mem, parser, text);
                    }
                    None => Parser::close(&mut world.mem, parser),
                }
            }
            Rest::Fired(_) => fired += 1,
            Rest::Done => return (pages.interpreter.printed, Pages::thrown(&world), fired),
            rest => panic!("{rest:?}"),
        }
        // Whatever is not the page's own is gone at a rest.
        world.collect_all();
    }
}

fn check(markup: &str, printed: &[&str], thrown: u32, fired: usize) {
    for quantum in [1, 7, 1 << 20] {
        let (all, threw, called) = run(markup, quantum);
        assert_eq!(all, printed, "{markup} in turns of {quantum}");
        assert_eq!((threw, called), (thrown, fired), "{markup}");
    }
}

#[test]
fn scripts_run_where_they_stand() {
    check(
        "<script>var a = 1; print('one')</script><p>|<script>print('two', a)</scr|ipt><script></script>",
        &["one", "two 1"],
        0,
        0,
    );
}

/// HTML §8.4.3 document.write(): what is written is read before the call returns, and a script in it runs then.
#[test]
fn a_written_script_runs_before_the_write_returns() {
    check(
        r#"<script>print(1); document.write("<script>print(2); document.write('<script>print(3)<\\/script>'); print(4)<\/script>"); print(5);</script><script>print(6)</script>"#,
        &["1", "2", "3", "4", "5", "6"],
        0,
        0,
    );
}

/// What a written script throws is reported, and the one that wrote it goes on.
#[test]
fn a_throw_ends_its_own_script_alone() {
    check(
        "<script>document.write('<script>print(1); throw 1</' + 'script>'); print(2); throw 2</script><script>print(3); }</script><script>print(4)</script>",
        &["1", "2", "4"],
        3,
        0,
    );
}

/// Half a script that is written is read on with the rest of the document.
#[test]
fn a_write_ends_anywhere() {
    check(
        "<script>document.write('<script>fired(1); print(location.hash.slice(1), name, '); print('first');</script>2)</script>",
        &["first", "unknown() b unknown(window.name) w 2"],
        0,
        1,
    );
}
