//! The zone's compiled-module cache. Cranelift compiles the engine module in tens of seconds, so the zone keeps
//! wasmtime's serialization of it in the object store as a tree `wasmtime-module-<32 hex>` holding
//! `module.cwasm` and the tree protocol's `.manifest` (engine/obj_store.mjs: publish by rename of this
//! process's `.tmp-<owner>-*`, read through a hard link in `.pins-<owner>/`, mtime as last use).
//!
//! A deserialized module is trusted code, so only the zone reads or writes the cache, and the name is a
//! SHA-256 over everything that changes the code: the artifact's bytes and wasmtime's precompile
//! compatibility hash, which covers its target triple, compiler and ISA flags, tunables, features and
//! version (wasmtime's HashedEngineCompileEnv).

use std::hash::{Hash, Hasher};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::instance::{compile_bytes, engine};

const TREE_PREFIX: &str = "wasmtime-module-";
const MODULE_FILE: &str = "module.cwasm";
const MANIFEST: &str = ".manifest";

/// A std Hasher feeding SHA-256, so a `Hash` value's bytes enter the digest as wasmtime writes them.
struct ShaHasher(Sha256);

impl Hasher for ShaHasher {
    fn write(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }
    fn finish(&self) -> u64 {
        unreachable!("the digest is read with finalize, never as a u64")
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The tree's name for the artifact `wasm` under this host's runtime configuration.
fn tree_name(wasm: &[u8]) -> String {
    let mut h = ShaHasher(Sha256::new());
    h.write(b"apiclient wasmtime module\0");
    h.write(&Sha256::digest(wasm));
    engine().precompile_compatibility_hash().hash(&mut h);
    format!("{TREE_PREFIX}{}", &hex(&h.0.finalize())[..32])
}

/// obj_store.mjs's owner token: `<pid>@<boot id's first 8 hex>.<start time>`, the start time being field 22 of
/// /proc/self/stat, so a reused pid is a different owner.
fn owner() -> String {
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id")
        .unwrap_or_else(|e| panic!("the boot id is unreadable: {e}"));
    let boot: String = boot.trim().replace('-', "").chars().take(8).collect();
    let stat = std::fs::read_to_string("/proc/self/stat")
        .unwrap_or_else(|e| panic!("/proc/self/stat is unreadable: {e}"));
    let after = &stat[stat
        .rfind(')')
        .expect("a stat line names its command in parentheses")
        + 2..];
    let start = after
        .split(' ')
        .nth(19)
        .expect("/proc/self/stat has field 22");
    assert!(
        boot.len() == 8 && start.bytes().all(|b| b.is_ascii_digit()),
        "the owner token's parts read {boot:?} and {start:?}"
    );
    format!("{}@{boot}.{start}", std::process::id())
}

fn touch(p: &Path) {
    let f =
        std::fs::File::open(p).unwrap_or_else(|e| panic!("{} cannot be opened: {e}", p.display()));
    f.set_modified(std::time::SystemTime::now())
        .unwrap_or_else(|e| panic!("{}'s mtime cannot be set: {e}", p.display()));
}

/// The tree's manifest for a module of `size` bytes: each file but the manifest, in sorted order, with its size.
fn manifest(size: u64) -> String {
    format!("{MODULE_FILE}\t{size}\n")
}

/// A hit: the module's bytes read through this process's pin of the tree, or None for a miss. A tree whose
/// files disagree with its manifest is a store integrity failure, which is fatal.
fn read_hit(store: &Path, name: &str, pins: &Path) -> Option<Vec<u8>> {
    let src = store.join(name);
    let pin = pins.join(name);
    std::fs::create_dir_all(&pin)
        .unwrap_or_else(|e| panic!("{} cannot be made: {e}", pin.display()));
    for f in [MODULE_FILE, MANIFEST] {
        match std::fs::hard_link(src.join(f), pin.join(f)) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::NotFound => return None,
            Err(e) => panic!("{} cannot be pinned: {e}", src.join(f).display()),
        }
    }
    let listed = std::fs::read_to_string(pin.join(MANIFEST))
        .unwrap_or_else(|e| panic!("the manifest of {name} is unreadable: {e}"));
    let bytes = std::fs::read(pin.join(MODULE_FILE))
        .unwrap_or_else(|e| panic!("the module of {name} is unreadable: {e}"));
    let files = std::fs::read_dir(&src)
        .unwrap_or_else(|e| panic!("{} cannot be listed: {e}", src.display()))
        .count();
    assert!(
        files == 2 && listed == manifest(bytes.len() as u64),
        "the store tree {name} holds {files} files and a manifest {listed:?} for a {}-byte module",
        bytes.len()
    );
    touch(&src);
    Some(bytes)
}

/// Publishes `module` under `name`: written to this process's temporary, its manifest beside it, pinned, then
/// renamed into place. A tree another process published first under the same name holds the same code, and
/// this process's temporary is removed.
fn publish(store: &Path, name: &str, pins: &Path, owner: &str, module: &[u8]) {
    let tmp = store.join(format!(".tmp-{owner}-{name}"));
    std::fs::create_dir(&tmp).unwrap_or_else(|e| panic!("{} cannot be made: {e}", tmp.display()));
    std::fs::write(tmp.join(MODULE_FILE), module)
        .unwrap_or_else(|e| panic!("the compiled module cannot be written: {e}"));
    std::fs::write(tmp.join(MANIFEST), manifest(module.len() as u64))
        .unwrap_or_else(|e| panic!("the manifest cannot be written: {e}"));
    let pin = pins.join(name);
    std::fs::create_dir_all(&pin)
        .unwrap_or_else(|e| panic!("{} cannot be made: {e}", pin.display()));
    for f in [MODULE_FILE, MANIFEST] {
        std::fs::hard_link(tmp.join(f), pin.join(f))
            .unwrap_or_else(|e| panic!("the published module cannot be pinned: {e}"));
    }
    match std::fs::rename(&tmp, store.join(name)) {
        Ok(()) => touch(&store.join(name)),
        Err(e)
            if matches!(
                e.kind(),
                ErrorKind::AlreadyExists | ErrorKind::DirectoryNotEmpty
            ) =>
        {
            std::fs::remove_dir_all(&tmp)
                .unwrap_or_else(|e| panic!("{} cannot be removed: {e}", tmp.display()));
        }
        Err(e) => panic!("{} cannot be published: {e}", store.join(name).display()),
    }
}

/// The compiled module for the artifact at `wasm_path`: read from the store `store` when it holds it, else
/// compiled and published there. The pin is released once the bytes are in memory.
pub fn compiled(wasm_path: &str, store: &Path) -> Vec<u8> {
    let wasm = std::fs::read(wasm_path)
        .unwrap_or_else(|e| panic!("the engine module {wasm_path} could not be read: {e}"));
    let name = tree_name(&wasm);
    let owner = owner();
    let pins: PathBuf = store.join(format!(".pins-{owner}"));
    let module = match read_hit(store, &name, &pins) {
        Some(m) => m,
        None => {
            let m = compile_bytes(&wasm);
            std::fs::remove_dir_all(&pins)
                .unwrap_or_else(|e| panic!("{} cannot be removed: {e}", pins.display()));
            publish(store, &name, &pins, &owner, &m);
            m
        }
    };
    std::fs::remove_dir_all(&pins)
        .unwrap_or_else(|e| panic!("{} cannot be removed: {e}", pins.display()));
    module
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("module-cache-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&d).expect("a scratch store");
        d
    }

    /// A miss, a publish, then a hit through a fresh pin reads back the published bytes, and the pins go.
    #[test]
    fn publish_then_hit() {
        let store = scratch("hit");
        let owner = owner();
        let pins = store.join(format!(".pins-{owner}"));
        let name = format!("{TREE_PREFIX}{}", "0".repeat(32));
        assert!(read_hit(&store, &name, &pins).is_none());
        std::fs::remove_dir_all(&pins).expect("the miss's pin");
        publish(&store, &name, &pins, &owner, b"compiled");
        std::fs::remove_dir_all(&pins).expect("the publish's pin");
        assert_eq!(
            read_hit(&store, &name, &pins).as_deref(),
            Some(&b"compiled"[..])
        );
        std::fs::remove_dir_all(&store).expect("the scratch store");
    }

    /// A tree whose files disagree with its manifest is refused.
    #[test]
    #[should_panic(expected = "holds 3 files")]
    fn a_tree_with_a_stray_file_is_refused() {
        let store = scratch("stray");
        let owner = owner();
        let pins = store.join(format!(".pins-{owner}"));
        let name = format!("{TREE_PREFIX}{}", "1".repeat(32));
        publish(&store, &name, &pins, &owner, b"compiled");
        std::fs::remove_dir_all(&pins).expect("the publish's pin");
        std::fs::write(store.join(&name).join("stray"), b"x").expect("a stray file");
        read_hit(&store, &name, &pins);
    }
}
