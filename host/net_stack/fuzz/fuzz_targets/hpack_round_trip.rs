//! quiche's HpackEncoder, decoded by its HpackDecoder. The first byte picks the encoder's options (bit 0 disables
//! Huffman, bit 1 cookie crumbling, bit 2 compression; bits 3 and 4 the strategy: EncodeHeaderBlock,
//! EncodeHeaderSet or EncodeRepresentations), and bit 5 applies the second byte times 16 as the
//! SETTINGS_HEADER_TABLE_SIZE before the first block. A third byte other than 255 bounds the table at 16 times it,
//! and the fourth, plus one, is the largest piece the progressive strategies ask for.
//! The rest is header lists. A tag byte of 255 ends a list, and each of the next two bytes, when not 0, applies a
//! setting of 16 times one less than it to both ends. A tag below 16 names a field from NAMES, and any other tag
//! is a name length plus 16, the name's bytes following; then a length byte and the value's bytes. A header set
//! is built with AppendValueOrAddHeader, and a list of representations is the fields as given.
//! Each list decodes to the fields the encoder's representations are, computed here apart from the encoder:
//! pseudo-headers first, then the rest in order; a cookie split into crumbs (RFC 9113 §8.2.3 Compressing the
//! Cookie Header Field) when crumbling is on, else kept whole from a header set and split at NUL from
//! representations; a header set's other values a field per fragment. The listener hears the same fields, and
//! both ends' dynamic tables are the same size after each list.

#![no_main]

use apiclient_net_stack::quiche::common::http::http_header_block::HttpHeaderBlock;
use apiclient_net_stack::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use apiclient_net_stack::quiche::http2::hpack::decoder::hpack_decoder::HpackDecoder;
use apiclient_net_stack::quiche::http2::hpack::decoder::hpack_decoder_listener::HpackDecoderListener;
use apiclient_net_stack::quiche::http2::hpack::hpack_encoder::{HpackEncoder, ProgressiveEncoder};

use libfuzzer_sys::fuzz_target;

use std::cell::RefCell;
use std::rc::Rc;

/// Names a tag below 16 picks, so pseudo-headers and cookies are reached without spelling them.
const NAMES: [&[u8]; 16] = [
    b":authority",
    b":method",
    b":path",
    b":scheme",
    b":status",
    b"cookie",
    b"cookie",
    b"accept",
    b"accept-encoding",
    b"user-agent",
    b"content-type",
    b"Cookie",
    b"",
    b":",
    b"x-a",
    b"set-cookie",
];

type Field = (Vec<u8>, Vec<u8>);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Strategy {
    HeaderBlock,
    HeaderSet,
    Representations,
}

/// One header list, and the settings applied to both ends before it.
struct List {
    settings: Vec<u32>,
    fields: Vec<Field>,
}

/// The header lists `input` holds, or None when a field runs past its end.
fn parse_lists(mut input: &[u8]) -> Option<Vec<List>> {
    let mut lists = vec![List {
        settings: vec![],
        fields: vec![],
    }];
    let take = |n: usize, input: &mut &[u8]| -> Option<Vec<u8>> {
        let (head, rest) = input.split_at_checked(n)?;
        *input = rest;
        Some(head.to_vec())
    };
    while let Some((&tag, rest)) = input.split_first() {
        input = rest;
        if tag == 255 {
            let settings = take(2, &mut input)?;
            lists.push(List {
                settings: settings
                    .iter()
                    .filter(|&&s| s != 0)
                    .map(|&s| 16 * (u32::from(s) - 1))
                    .collect(),
                fields: vec![],
            });
            continue;
        }
        let name = match tag {
            0..16 => NAMES[usize::from(tag)].to_vec(),
            _ => take(usize::from(tag - 16), &mut input)?,
        };
        let len = take(1, &mut input)?[0];
        let value = take(usize::from(len), &mut input)?;
        lists.last_mut().unwrap().fields.push((name, value));
    }
    Some(lists)
}

/// A cookie's crumbs as quiche cuts them for RFC 9113 §8.2.3: spaces and tabs trimmed at both ends, the value
/// split at each ';', and one space after a ';' dropped.
fn crumbs(value: &[u8]) -> Vec<Vec<u8>> {
    let is_space = |c: &u8| *c == b' ' || *c == b'\t';
    let start = value
        .iter()
        .position(|c| !is_space(c))
        .unwrap_or(value.len());
    let end = value
        .iter()
        .rposition(|c| !is_space(c))
        .map_or(start, |i| i + 1);
    value[start..end]
        .split(|&c| c == b';')
        .enumerate()
        .map(|(i, crumb)| match crumb {
            [b' ', rest @ ..] if i > 0 => rest.to_vec(),
            _ => crumb.to_vec(),
        })
        .collect()
}

/// The fields the encoder emits for `given`: a header set's fragments or the representations as given.
fn expected(given: &[Field], strategy: Strategy, crumble: bool) -> Vec<Field> {
    let mut pseudo = vec![];
    let mut regular = vec![];
    for (name, value) in given {
        if name == b"cookie" {
            let pieces = if crumble {
                crumbs(value)
            } else if strategy == Strategy::Representations {
                value.split(|&c| c == 0).map(<[u8]>::to_vec).collect()
            } else {
                vec![value.clone()]
            };
            regular.extend(pieces.into_iter().map(|v| (name.clone(), v)));
        } else if name.first() == Some(&b':') {
            pseudo.push((name.clone(), value.clone()));
        } else {
            regular.push((name.clone(), value.clone()));
        }
    }
    pseudo.extend(regular);
    pseudo
}

/// The fields of each decoded list, and any error.
#[derive(Default)]
struct Recorder {
    fields: Vec<Field>,
    errors: Vec<String>,
}

impl HpackDecoderListener for Recorder {
    fn on_header_list_start(&mut self) {
        assert!(self.fields.is_empty());
    }
    fn on_header(&mut self, name: &[u8], value: &[u8]) {
        self.fields.push((name.to_vec(), value.to_vec()));
    }
    fn on_header_list_end(&mut self) {}
    fn on_header_error_detected(&mut self, error_message: &str) {
        self.errors.push(error_message.to_string());
    }
}

/// Drains `encoderator` in pieces of at most `piece` bytes; only the last may be empty.
fn drain(mut encoderator: Box<dyn ProgressiveEncoder + '_>, piece: usize) -> Vec<u8> {
    let mut block = vec![];
    while encoderator.has_next() {
        let next = encoderator.next(piece);
        assert!(next.len() <= piece, "a piece of {}", next.len());
        assert!(
            !next.is_empty() || !encoderator.has_next(),
            "an empty piece with more to come"
        );
        block.extend(next);
    }
    block
}

fuzz_target!(|input: &[u8]| {
    let [flags, setting, bound, piece, rest @ ..] = input else {
        return;
    };
    let Some(lists) = parse_lists(rest) else {
        return;
    };
    let strategy = match (flags >> 3) % 4 {
        0 | 3 => Strategy::HeaderBlock,
        1 => Strategy::HeaderSet,
        _ => Strategy::Representations,
    };
    let crumble = flags & 2 == 0;
    let piece = usize::from(*piece) + 1;

    let mut encoder = HpackEncoder::new();
    let mut decoder = HpackDecoder::new(1 << 16);
    if flags & 1 != 0 {
        encoder.disable_huffman();
    }
    if !crumble {
        encoder.disable_cookie_crumbling();
    }
    if flags & 4 != 0 {
        encoder.disable_compression();
    }
    if flags & 32 != 0 {
        let setting = 16 * u32::from(*setting);
        encoder.apply_header_table_size_setting(setting);
        decoder.apply_header_table_size_setting(setting);
    }
    if *bound != 255 {
        encoder.set_header_table_size_bound(16 * usize::from(*bound));
    }
    let heard: Rc<RefCell<Vec<Field>>> = Rc::default();
    let listener = heard.clone();
    encoder.set_header_listener(Box::new(move |name, value| {
        listener.borrow_mut().push((name.to_vec(), value.to_vec()))
    }));

    for list in &lists {
        for &setting in &list.settings {
            encoder.apply_header_table_size_setting(setting);
            decoder.apply_header_table_size_setting(setting);
        }
        let mut header_set = HttpHeaderBlock::new();
        for (name, value) in &list.fields {
            header_set.append_value_or_add_header(name, value);
        }
        let mut given = vec![];
        let block = match strategy {
            Strategy::HeaderBlock | Strategy::HeaderSet => {
                header_set.for_each(|name, value| given.push((name.to_vec(), value.to_vec())));
                if strategy == Strategy::HeaderBlock {
                    encoder.encode_header_block(&header_set)
                } else {
                    drain(encoder.encode_header_set(&header_set), piece)
                }
            }
            Strategy::Representations => {
                given.clone_from(&list.fields);
                let representations: Vec<(&[u8], &[u8])> = list
                    .fields
                    .iter()
                    .map(|(name, value)| (name.as_slice(), value.as_slice()))
                    .collect();
                drain(encoder.encode_representations(&representations), piece)
            }
        };
        let expected = expected(&given, strategy, crumble);
        assert_eq!(*heard.borrow(), expected, "the listener");
        heard.borrow_mut().clear();

        let mut recorder = Recorder::default();
        assert!(decoder.start_decoding_block(&mut recorder));
        let mut db = DecodeBuffer::new(&block);
        let decoded = decoder.decode_fragment(&mut db, &mut recorder);
        assert!(decoded, "{:?}", recorder.errors);
        assert!(
            decoder.end_decoding_block(&mut recorder),
            "{:?}",
            recorder.errors
        );
        assert_eq!(recorder.fields, expected, "the decoded list");
        assert_eq!(
            encoder.get_dynamic_table_size(),
            decoder.get_dynamic_table_size()
        );
    }
});
