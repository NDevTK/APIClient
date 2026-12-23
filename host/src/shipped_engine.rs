//! The engine `--engine` names: the compiled module a package ships, or an engine module the zone compiles itself
//! (module_cache.rs), as a development build's is. A compiled module is trusted code, so it has the host binary's own
//! standing: its build compiled it and wrote its digest into this binary, and a file with any other is refused.

use std::path::Path;

use apiclient_engine::module_cache::{self, sha256_hex, sha256_hex_of};
use apiclient_sandbox::CodeFile;

/// `<SHA-256 of the compiled module> <SHA-256 of the module it was compiled from>`, which engine/native_host.mjs gives
/// the build after compile-engine printed it; None in a host built with no module of its own.
const BUILT_WITH: Option<&str> = option_env!("APICLIENT_ENGINE_MODULE");

/// A compiled engine module, and the digest that names the engine: the module's it was compiled from.
pub struct Engine {
    pub compiled: CodeFile,
    pub digest: String,
}

/// The engine at `path`, or why it is refused. `store` is asked for where the zone keeps what it compiles, and
/// `compiling` called where it has to.
pub fn read(
    path: &str,
    store: impl FnOnce() -> String,
    compiling: impl FnOnce(),
) -> Result<Engine, String> {
    let unread = |e: std::io::Error| format!("the engine file {path} could not be read: {e}");
    let mut magic = [0u8; 4];
    std::fs::File::open(path)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut magic))
        .map_err(unread)?;
    if magic == *b"\0asm" {
        let bytes = std::fs::read(path).map_err(unread)?;
        let compiled = module_cache::compiled(&bytes, Path::new(&store()), compiling);
        return Ok(Engine {
            digest: sha256_hex(&bytes),
            compiled: CodeFile::of(&compiled)
                .map_err(|e| format!("the compiled engine could not be held as a file: {e}"))?,
        });
    }
    checked(CodeFile::open(Path::new(path)).map_err(unread)?, BUILT_WITH)
        .map_err(|why| format!("the compiled engine {path} is refused: {why}"))
}

/// `code` as the module this host was `built_with`. It is the file that runs, so what is checked is what runs.
fn checked(code: CodeFile, built_with: Option<&str>) -> Result<Engine, String> {
    let (module, wasm) = built_with
        .ok_or("this host was built with none, and runs an engine module it compiles itself")?
        .split_once(' ')
        .expect("the build states two digests");
    let digest = sha256_hex_of(|sink| code.read(sink))
        .map_err(|e| format!("it could not be read again: {e}"))?;
    if digest != module {
        return Err(format!(
            "its SHA-256 is {digest}, not the {module} this host was built with"
        ));
    }
    Ok(Engine {
        compiled: code,
        digest: wasm.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_compiled_module_runs_only_with_the_digest_the_host_was_built_with() {
        let bytes = b"\x7fELF compiled".to_vec();
        let built = format!("{} {}", sha256_hex(&bytes), "ab".repeat(32));
        let held = |b: &[u8]| CodeFile::of(b).expect("a code file");
        let e = checked(held(&bytes), Some(&built));
        let e = e.unwrap_or_else(|why| panic!("the built module is refused: {why}"));
        assert_eq!(e.digest, "ab".repeat(32));
        let mut other = bytes.clone();
        other.push(0);
        assert!(checked(held(&other), Some(&built)).is_err());
        assert!(checked(held(&bytes), None).is_err());
    }
}
