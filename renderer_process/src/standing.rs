//! Workers that outlive the page that began them, between the messages of the zone (`apiclient_messages::standing`) and the terms of the page.

use crate::visit::goes;
use apiclient_messages::standing::{self as told, Script};
use apiclient_messages::visit::Policy;
use apiclient_messages::{Bytes, Credentials, List, Str};
use renderer_solver::shared_worker::{Connects, Does, Options, Stands, Thrown};

/// By the place of each in `renderer_web::request::CREDENTIALS`.
const CREDENTIALS: [Credentials; 3] = [
    Credentials::Omit,
    Credentials::SameOrigin,
    Credentials::Include,
];

pub fn stands(of: &told::Stands) -> Stands<'_> {
    let credentials = CREDENTIALS.iter().position(|is| *is == of.credentials);
    Stands {
        address: &of.address,
        name: &of.name,
        is_module: of.is_module,
        options: Options {
            credentials: credentials.expect("each is there") as u8,
            is_without_same_site: of.is_without_same_site,
            extended_lifetime: of.extended_lifetime,
        },
        script: (of.script.as_ref()).map(|script| (&script.kind[..], &script.bytes[..])),
    }
}

pub fn connects(of: Connects) -> Option<told::Connects> {
    let script = match of.script {
        Some((kind, bytes)) => Some(Script {
            kind: Str::new(kind)?,
            bytes: Bytes::new(bytes)?,
        }),
        None => None,
    };
    let policies = of.policies.into_iter().map(|(is_enforced, header)| {
        Some(Policy {
            is_enforced,
            header: Str::new(header)?,
        })
    });
    Some(told::Connects {
        worker: told::Stands {
            address: Str::new(of.address)?,
            name: Str::new(of.name)?,
            is_module: of.is_module,
            credentials: CREDENTIALS[usize::from(of.options.credentials)].clone(),
            is_without_same_site: of.options.is_without_same_site,
            extended_lifetime: of.options.extended_lifetime,
            policies: List::new(policies.collect::<Option<_>>()?)?,
            script,
        },
        port: goes(&of.port),
    })
}

pub fn does(of: Does) -> told::Does {
    match of {
        Does::Fails => told::Does::Fails,
        Does::Closes => told::Does::Closes,
        Does::Throws(thrown) => told::Does::Throws {
            thrown: thrown.map(|thrown| told::Thrown {
                message: Str::cut(&thrown.message),
                address: Str::cut(&thrown.address),
                line: thrown.line,
                column: thrown.column,
            }),
        },
    }
}

pub fn threw(of: &told::Thrown) -> Thrown {
    Thrown {
        message: of.message.to_string(),
        address: of.address.to_string(),
        line: of.line,
        column: of.column,
    }
}
