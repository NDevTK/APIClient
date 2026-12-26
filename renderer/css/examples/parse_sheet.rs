//! The time that the syntax of some sheets takes: `cargo run --release -p renderer-css --example parse_sheet -- <file>...`.

use renderer_base::Work;
use renderer_css::parser::{Begun, Contents, Declared, Grammar, Parser, Span, Text};
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
use renderer_css::unit::Unit;
use std::task::Poll;
use std::time::Instant;

/// Counts what it is given, all of it valid.
#[derive(Default)]
struct Count {
    rules: u32,
    declarations: u32,
}

impl<U: Unit> Grammar<U> for Count {
    type Context = ();

    fn declaration(
        &mut self,
        _: Text<'_, U>,
        (): (),
        _: Declared,
        _: bool,
        _: &mut Work,
    ) -> Poll<bool> {
        self.declarations += 1;
        Poll::Ready(true)
    }

    fn rule(&mut self, _: Text<'_, U>, (): (), _: Span, _: &mut Work) -> Poll<Begun<()>> {
        self.rules += 1;
        Poll::Ready(Some(((), Contents::Mixed)))
    }

    fn at_rule(
        &mut self,
        _: Text<'_, U>,
        (): (),
        _: u32,
        _: Span,
        block: bool,
        _: &mut Work,
    ) -> Poll<Begun<()>> {
        self.rules += 1;
        Poll::Ready(block.then_some(((), Contents::Mixed)))
    }

    fn end(&mut self, _: Text<'_, U>, (): (), _: Span) {}
}

fn main() {
    for path in std::env::args().skip(1) {
        let text = std::fs::read_to_string(&path).expect("a sheet");
        let units = text.as_bytes();
        let (mut best, mut count, mut made) = ([f64::MAX; 2], Count::default(), 0);
        for _ in 0..20 {
            let begun = Instant::now();
            let mut tokens = Tokens::default();
            while !tokens.step(units, &mut Work::new(10_000)) {}
            let tokenized = begun.elapsed().as_secs_f64();
            let text = Text {
                source: Source { units },
                tokens: &tokens.list,
            };
            count = Count::default();
            let mut parser = Parser::new((), Contents::Rules);
            while !parser.step(text, &mut count, &mut Work::new(10_000)) {}
            let parsed = begun.elapsed().as_secs_f64() - tokenized;
            best = [best[0].min(tokenized), best[1].min(parsed)];
            made = tokens.list.len();
        }
        println!(
            "{path}: {} KB, {made} tokens in {:.2} ms, {} rules and {} declarations in {:.2} ms",
            units.len() / 1024,
            best[0] * 1e3,
            count.rules,
            count.declarations,
            best[1] * 1e3,
        );
    }
}
