//! `compile-engine <qjs.wasm> <object store> <qjs.cwasm>`: the engine module compiled for every machine this platform's
//! package runs on (instance.rs's compiler) and written whole to the last path, for the host build that follows to ship.
//! Prints `<SHA-256 of the compiled module> <SHA-256 of qjs.wasm>`, which that build is given as APICLIENT_ENGINE_MODULE
//! and the host it makes checks the file against (the host's shipped_engine.rs).

use std::path::Path;

use apiclient_engine::module_cache::{compiled, sha256_hex};

fn main() {
    apiclient_check::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [wasm, store, out] = args.as_slice() else {
        eprintln!("usage: compile-engine <qjs.wasm> <object store> <qjs.cwasm>");
        std::process::exit(2);
    };
    let wasm = std::fs::read(wasm)
        .unwrap_or_else(|e| panic!("the engine module {wasm} is unreadable: {e}"));
    let module = compiled(&wasm, Path::new(store), || {});
    let tmp = format!("{out}.tmp-{}", std::process::id());
    std::fs::write(&tmp, &module)
        .and_then(|()| std::fs::rename(&tmp, out))
        .unwrap_or_else(|e| panic!("{out} cannot be written: {e}"));
    println!("{} {}", sha256_hex(&module), sha256_hex(&wasm));
}
