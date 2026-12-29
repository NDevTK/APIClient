//! What a page does to its databases, in the words of the zone, and what that says of them in those of the page.

use apiclient_messages::databases as zone;
use apiclient_messages::{Bytes, List};
use renderer_solver::databases::{
    Change, Commit, Does, Done, Entry, Head, Index, Path, Store, Units,
};

/// None for what no message holds.
pub fn does(does: &Does) -> Option<zone::Does> {
    Some(match does {
        Does::Lists => zone::Does::Lists,
        Does::Comes { name, reads } => zone::Does::Comes {
            name: bytes_of(name)?,
            reads: *reads,
        },
        Does::Tells {
            name,
            turn,
            versions: [old, new],
        } => zone::Does::Tells {
            name: bytes_of(name)?,
            turn: *turn,
            old: *old,
            new: *new,
        },
        Does::Waits { name, turn } => zone::Does::Waits {
            name: bytes_of(name)?,
            turn: *turn,
        },
        Does::Leaves { name, turn, holds } => zone::Does::Leaves {
            name: bytes_of(name)?,
            turn: *turn,
            holds: *holds,
        },
        Does::Closes { name } => zone::Does::Closes {
            name: bytes_of(name)?,
        },
        Does::Heard { name, turn, holds } => zone::Does::Heard {
            name: bytes_of(name)?,
            turn: *turn,
            holds: *holds,
        },
        Does::Locks {
            name,
            number,
            stores,
            writes,
        } => zone::Does::Locks {
            name: bytes_of(name)?,
            number: *number,
            stores: List::new(stores.clone())?,
            writes: *writes,
        },
        Does::Commits {
            name,
            number,
            commit,
        } => zone::Does::Commits {
            name: bytes_of(name)?,
            number: *number,
            commit: said(commit)?,
        },
        Does::Unlocks { name, number } => zone::Does::Unlocks {
            name: bytes_of(name)?,
            number: *number,
        },
    })
}

pub fn bytes_of(units: &Units) -> Option<zone::Units> {
    let bytes: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    Bytes::new(bytes)
}

pub fn units_of(bytes: &zone::Units) -> Units {
    let (all, _) = bytes.as_chunks::<2>();
    all.iter().map(|unit| u16::from_le_bytes(*unit)).collect()
}

fn all<A, B, const N: usize>(of: &[A], one: impl Fn(&A) -> Option<B>) -> Option<List<B, N>> {
    List::new(of.iter().map(one).collect::<Option<Vec<_>>>()?)
}

fn path(of: &Path) -> Option<zone::Path> {
    Some(match of {
        Path::None => zone::Path::None,
        Path::One(units) => zone::Path::One {
            units: bytes_of(units)?,
        },
        Path::Many(paths) => zone::Path::Many {
            all: all(paths, bytes_of)?,
        },
    })
}

fn said(of: &Commit) -> Option<zone::Commit> {
    let index = |of: &Index| {
        Some(zone::Index {
            number: of.number,
            name: bytes_of(&of.name)?,
            path: path(&of.path)?,
            is_unique: of.is_unique,
            is_multi: of.is_multi,
        })
    };
    let head = |of: &Head| {
        Some(zone::Head {
            name: bytes_of(&of.name)?,
            path: path(&of.path)?,
            counts: of.counts,
            indexes: all(&of.indexes, index)?,
        })
    };
    let beside = |(index, key): &(u32, Vec<u8>)| {
        Some(zone::Beside {
            index: *index,
            key: Bytes::new(&key[..])?,
        })
    };
    let entry = |of: &Entry| {
        Some(zone::Entry {
            key: Bytes::new(&of.key[..])?,
            beside: all(&of.beside, beside)?,
            value: Bytes::new(&of.value[..])?,
        })
    };
    let store = |of: &Store| {
        Some(zone::Store {
            number: of.number,
            head: match &of.head {
                Some(of) => Some(head(of)?),
                None => None,
            },
            next: of.next,
            is_cleared: of.is_cleared,
            gone: all(&of.gone, |key| Bytes::new(&key[..]))?,
            entries: all(&of.entries, entry)?,
        })
    };
    Some(zone::Commit {
        version: of.version,
        last: of.last,
        gone: List::new(of.gone.clone())?,
        stores: all(&of.stores, store)?,
    })
}

fn path_of(of: &zone::Path) -> Path {
    match of {
        zone::Path::None => Path::None,
        zone::Path::One { units } => Path::One(units_of(units)),
        zone::Path::Many { all } => Path::Many(all.iter().map(units_of).collect()),
    }
}

fn commit(of: &zone::Commit) -> Commit {
    let index = |of: &zone::Index| Index {
        number: of.number,
        name: units_of(&of.name),
        path: path_of(&of.path),
        is_unique: of.is_unique,
        is_multi: of.is_multi,
    };
    let head = |of: &zone::Head| Head {
        name: units_of(&of.name),
        path: path_of(&of.path),
        counts: of.counts,
        indexes: of.indexes.iter().map(index).collect(),
    };
    let entry = |of: &zone::Entry| Entry {
        key: of.key.to_vec(),
        beside: (of.beside.iter().map(|of| (of.index, of.key.to_vec()))).collect(),
        value: of.value.to_vec(),
    };
    let store = |of: &zone::Store| Store {
        number: of.number,
        head: of.head.as_ref().map(head),
        next: of.next,
        is_cleared: of.is_cleared,
        gone: of.gone.iter().map(|key| key.to_vec()).collect(),
        entries: of.entries.iter().map(entry).collect(),
    };
    Commit {
        version: of.version,
        last: of.last,
        gone: of.gone.to_vec(),
        stores: of.stores.iter().map(store).collect(),
    }
}

pub fn done(of: &zone::Done) -> Done {
    match of {
        zone::Done::Did => Done::Did,
        zone::Done::Apart => Done::Apart,
        zone::Done::Turn { turn, found } => Done::Turn {
            turn: *turn,
            found: found.as_ref().map(commit),
        },
        zone::Done::Told { is_alone } => Done::Told {
            is_alone: *is_alone,
        },
        zone::Done::Lists { all } => {
            let all = all.iter().map(|of| (units_of(&of.name), of.version));
            Done::Lists(all.collect())
        }
        zone::Done::TooMuch => Done::TooMuch,
    }
}

pub fn change(of: &zone::Change) -> Change {
    match of {
        zone::Change::Commits { name, commit: of } => Change::Commits {
            name: units_of(name),
            commit: commit(of),
        },
        zone::Change::Tells {
            name,
            turn,
            old,
            new,
        } => Change::Tells {
            name: units_of(name),
            turn: *turn,
            versions: [*old, *new],
        },
        zone::Change::Ends => Change::Ends,
    }
}
