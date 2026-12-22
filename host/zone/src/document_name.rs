//! The names an engine gives the documents it makes (solver/world.c's world_mint_doc): `<creator>.<ordinal>-<sixteen hex
//! digits>`, below the name the zone gave the first one.

/// The document `name` was minted from, or None for a name with no creator component.
pub fn name_parent(name: &str) -> Option<&str> {
    let (parent, tail) = name.rsplit_once('.')?;
    let (ordinal, history) = tail.split_once('-')?;
    let ok = !parent.is_empty()
        && !ordinal.is_empty()
        && ordinal.bytes().all(|b| b.is_ascii_digit())
        && history.len() == 16
        && history
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    ok.then_some(parent)
}

/// The document of a world's name (solver/world.h's world_name), `<document>:<number>:<number>`.
pub fn document_of_world(world: &str) -> Option<&str> {
    world.rsplitn(3, ':').nth(2)
}
