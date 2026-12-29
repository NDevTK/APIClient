//! `compile <file>...`: compiles modules and says how many instructions each came to and how long it took, or why it is none.

use renderer_base::Work;
use renderer_wasm::{Compiler, Step};
use std::time::Instant;

fn main() {
    for file in std::env::args().skip(1) {
        let bytes = std::fs::read(&file).expect("a file that is read");
        let (size, begun) = (bytes.len(), Instant::now());
        let mut compiler = Compiler::new(bytes.into(), std::sync::Arc::default());
        let made = loop {
            match compiler.step(&mut Work::new(1000)) {
                Step::More => {}
                made => break made,
            }
        };
        let took = begun.elapsed();
        match made {
            Step::Done(module) => {
                let ops: usize = module.code.iter().map(|of| of.ops.len()).sum();
                let functions = module.code.len();
                println!(
                    "{file}: {size} bytes, {functions} functions, {ops} instructions in {took:?}"
                );
            }
            why => println!("{file}: {why:?}"),
        }
    }
}
