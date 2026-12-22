//! net/dns/nsswitch_reader.cc at 159.0.8154.112: NsswitchReader's parse of nsswitch.conf's "hosts:" database into
//! service specifications. Reading the file (ReadNsswitch, with its kMaxFileSize) is the caller's: this crate
//! does no I/O.

use crate::base::string_split::{SplitResult, WhitespaceHandling, split_string_piece_bytes};
use crate::base::string_util::{
    TrimPositions, WHITESPACE_ASCII, is_ascii_whitespace, trim_whitespace_ascii_bytes,
};

/// kMaxFileSize: the largest nsswitch.conf ReadNsswitch reads. A larger file reads as empty.
pub const MAX_FILE_SIZE: usize = 1024 * 1024;

/// NsswitchReader::Service. The values are Chrome's metric values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Service {
    Unknown = 0,
    Files = 1,
    Dns = 2,
    Mdns = 3,
    Mdns4 = 4,
    Mdns6 = 5,
    MdnsMinimal = 6,
    Mdns4Minimal = 7,
    Mdns6Minimal = 8,
    MyHostname = 9,
    Resolve = 10,
    Nis = 11,
}

/// NsswitchReader::Status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Status {
    Unknown,
    Success,
    NotFound,
    Unavailable,
    TryAgain,
}

/// NsswitchReader::Action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Action {
    Unknown,
    Return,
    Continue,
    Merge,
}

/// NsswitchReader::ServiceAction: one `[STATUS=ACTION]` item, `!STATUS` negated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ServiceAction {
    pub negated: bool,
    pub status: Status,
    pub action: Action,
}

/// NsswitchReader::ServiceSpecification: a service and the actions that follow it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceSpecification {
    pub service: Service,
    pub actions: Vec<ServiceAction>,
}

impl ServiceSpecification {
    pub fn new(service: Service, actions: Vec<ServiceAction>) -> Self {
        Self { service, actions }
    }
}

/// SkipRestOfLine: `text` from its first line feed, or empty where it has none.
fn skip_rest_of_line(text: &[u8]) -> &[u8] {
    match text.iter().position(|&c| c == b'\n') {
        Some(line_end) => &text[line_end..],
        None => &[],
    }
}

/// FindDatabase: the trimmed rest of the first line that starts, after whitespace, with `database_name`
/// compared case-insensitively; empty where no line does.
fn find_database<'a>(mut text: &'a [u8], database_name: &[u8]) -> &'a [u8] {
    debug_assert!(!text.is_empty());
    debug_assert!(!database_name.is_empty());
    debug_assert!(!database_name.starts_with(b"#"));
    debug_assert!(!is_ascii_whitespace(database_name[0]));
    debug_assert!(database_name.ends_with(b":"));

    while !text.is_empty() {
        text = trim_whitespace_ascii_bytes(text, TrimPositions::TrimLeading);

        if text.len() >= database_name.len()
            && text[..database_name.len()].eq_ignore_ascii_case(database_name)
        {
            text = &text[database_name.len()..];
            if let Some(line_end) = text.iter().position(|&c| c == b'\n') {
                text = &text[..line_end];
            }
            return trim_whitespace_ascii_bytes(text, TrimPositions::TrimAll);
        }

        text = skip_rest_of_line(text);
    }

    &[]
}

/// TokenizeAction: one whitespace-free `STATUS=ACTION` column. A column that is not two parts around one `=`
/// is unknown in both halves; an unrecognized half is unknown alone.
fn tokenize_action(action_column: &[u8]) -> ServiceAction {
    debug_assert!(!action_column.is_empty());
    debug_assert!(!action_column.contains(&b']'));
    debug_assert!(!action_column.iter().any(|&c| is_ascii_whitespace(c)));

    let mut result = ServiceAction {
        negated: false,
        status: Status::Unknown,
        action: Action::Unknown,
    };

    let split = split_string_piece_bytes(
        action_column,
        b"=",
        WhitespaceHandling::TrimWhitespace,
        SplitResult::WantAll,
    );
    let [mut status, action] = split[..] else {
        return result;
    };

    if status.len() >= 2 && status[0] == b'!' {
        result.negated = true;
        status = &status[1..];
    }

    result.status = if status.eq_ignore_ascii_case(b"SUCCESS") {
        Status::Success
    } else if status.eq_ignore_ascii_case(b"NOTFOUND") {
        Status::NotFound
    } else if status.eq_ignore_ascii_case(b"UNAVAIL") {
        Status::Unavailable
    } else if status.eq_ignore_ascii_case(b"TRYAGAIN") {
        Status::TryAgain
    } else {
        Status::Unknown
    };

    result.action = if action.eq_ignore_ascii_case(b"RETURN") {
        Action::Return
    } else if action.eq_ignore_ascii_case(b"CONTINUE") {
        Action::Continue
    } else if action.eq_ignore_ascii_case(b"MERGE") {
        Action::Merge
    } else {
        Action::Unknown
    };

    result
}

/// TokenizeActions: the whitespace-separated columns of one bracketed action list, brackets removed.
fn tokenize_actions(actions: &[u8]) -> Vec<ServiceAction> {
    debug_assert!(!actions.is_empty());
    debug_assert_ne!(actions[0], b'[');
    debug_assert!(!actions.contains(&b']'));
    debug_assert!(!is_ascii_whitespace(actions[0]));

    split_string_piece_bytes(
        actions,
        WHITESPACE_ASCII,
        WhitespaceHandling::KeepWhitespace,
        SplitResult::WantNonempty,
    )
    .into_iter()
    .map(tokenize_action)
    .collect()
}

/// TokenizeService: one whitespace-free service column, matched case-insensitively.
fn tokenize_service(service_column: &[u8]) -> ServiceSpecification {
    debug_assert!(!service_column.is_empty());
    debug_assert!(!service_column.iter().any(|&c| is_ascii_whitespace(c)));
    debug_assert_ne!(service_column[0], b'[');

    const SERVICES: [(&[u8], Service); 11] = [
        (b"files", Service::Files),
        (b"dns", Service::Dns),
        (b"mdns", Service::Mdns),
        (b"mdns4", Service::Mdns4),
        (b"mdns6", Service::Mdns6),
        (b"mdns_minimal", Service::MdnsMinimal),
        (b"mdns4_minimal", Service::Mdns4Minimal),
        (b"mdns6_minimal", Service::Mdns6Minimal),
        (b"myhostname", Service::MyHostname),
        (b"resolve", Service::Resolve),
        (b"nis", Service::Nis),
    ];
    let service = SERVICES
        .iter()
        .find(|(name, _)| service_column.eq_ignore_ascii_case(name))
        .map_or(Service::Unknown, |&(_, service)| service);
    ServiceSpecification::new(service, Vec::new())
}

/// GetActionsStringAndRemoveBrackets: the action list that opens `database`, without its brackets, any repeated
/// opening brackets, or leading whitespace; and the count of bytes it spans with its closing brackets and the
/// whitespace after them. An unclosed list runs to the end.
fn get_actions_string_and_remove_brackets(database: &[u8]) -> (&[u8], usize) {
    debug_assert!(!database.is_empty());
    debug_assert_eq!(database[0], b'[');

    let (mut actions, mut num_bytes) = match database.iter().position(|&c| c == b']') {
        None => (&database[1..], database.len()),
        Some(action_end) => (&database[1..action_end], action_end),
    };

    actions = trim_whitespace_ascii_bytes(actions, TrimPositions::TrimLeading);
    while actions.first() == Some(&b'[') {
        actions = trim_whitespace_ascii_bytes(&actions[1..], TrimPositions::TrimLeading);
    }

    while num_bytes < database.len()
        && (database[num_bytes] == b']' || is_ascii_whitespace(database[num_bytes]))
    {
        num_bytes += 1;
    }

    (actions, num_bytes)
}

/// TokenizeDatabase: the services of a trimmed database line, each with the actions that follow it. A comment
/// ends the line; actions before any service attach to an unknown one.
fn tokenize_database(mut database: &[u8]) -> Vec<ServiceSpecification> {
    let mut tokenized: Vec<ServiceSpecification> = Vec::new();

    while !database.is_empty() {
        debug_assert!(!is_ascii_whitespace(database[0]));

        if database[0] == b'#' {
            return tokenized;
        }

        if database[0] == b'[' {
            if tokenized.is_empty() {
                tokenized.push(ServiceSpecification::new(Service::Unknown, Vec::new()));
            }

            let (actions, num_actions_bytes) = get_actions_string_and_remove_brackets(database);
            database = &database[num_actions_bytes..];

            if !actions.is_empty() {
                let tokenized_actions = tokenize_actions(actions);
                tokenized
                    .last_mut()
                    .expect("a specification was pushed above")
                    .actions
                    .extend(tokenized_actions);
            }
        } else {
            let column_end = database
                .iter()
                .position(|&c| is_ascii_whitespace(c))
                .unwrap_or(database.len());
            tokenized.push(tokenize_service(&database[..column_end]));
            database = &database[column_end..];
        }

        database = trim_whitespace_ascii_bytes(database, TrimPositions::TrimLeading);
    }

    tokenized
}

/// GetDefaultHosts: "files dns".
fn get_default_hosts() -> Vec<ServiceSpecification> {
    vec![
        ServiceSpecification::new(Service::Files, Vec::new()),
        ServiceSpecification::new(Service::Dns, Vec::new()),
    ]
}

/// ReadAndParseHosts over the file ReadNsswitch read: the first "hosts:" database, or "files dns" where the
/// file is empty (unread) or has none.
pub fn parse_hosts(file: &[u8]) -> Vec<ServiceSpecification> {
    if file.is_empty() {
        return get_default_hosts();
    }

    let hosts = find_database(file, b"hosts:");
    if hosts.is_empty() {
        return get_default_hosts();
    }

    tokenize_database(hosts)
}
