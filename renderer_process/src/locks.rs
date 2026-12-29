//! What a page asks of its locks, in the words of the zone, and what that says of them in those of the page.

use crate::databases::{bytes_of, units_of};
use apiclient_messages::locks as zone;
use renderer_solver::locks::{Broken, Does, Done, How, Info};

/// None for what no message holds.
pub fn does(does: &Does) -> Option<zone::Does> {
    Some(match does {
        Does::Asks {
            number,
            name,
            is_exclusive,
            how,
        } => zone::Does::Asks {
            number: *number,
            name: bytes_of(name)?,
            is_exclusive: *is_exclusive,
            how: match how {
                How::Waits => zone::How::Waits,
                How::IfFree => zone::How::IfFree,
                How::Steals => zone::How::Steals,
            },
        },
        Does::Ends(number) => zone::Does::Ends { number: *number },
        Does::Lists => zone::Does::Lists,
    })
}

pub fn done(of: &zone::Done) -> Done {
    let info = |of: &zone::Info| Info {
        name: units_of(&of.name),
        is_exclusive: of.is_exclusive,
        client: of.client.to_string(),
    };
    match of {
        zone::Done::Did => Done::Did,
        zone::Done::Has => Done::Has,
        zone::Done::Not => Done::Not,
        zone::Done::Apart => Done::Apart,
        zone::Done::Lists { held, waiting } => {
            Done::Lists([held, waiting].map(|all| all.iter().map(info).collect()))
        }
    }
}

pub fn broken(of: &zone::Broken) -> Broken {
    Broken(of.number)
}
