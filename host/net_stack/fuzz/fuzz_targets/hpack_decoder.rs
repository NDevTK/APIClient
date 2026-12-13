//! quiche's HpackDecoder over a server's header blocks. The first byte is the number of cuts (mod 16), the second
//! the number of block boundaries (mod 4), the third picks the string size limit (even: 4096; odd: that byte
//! halved), and a non-zero fourth applies a SETTINGS_HEADER_TABLE_SIZE of 16 times it before the first block.
//! Then two bytes per cut and per boundary give its offset into the rest, which is the blocks, decoded in turn
//! by one decoder.
//!
//! Nothing panics, and each call returns true exactly when no error has been reported. The blocks decoded whole,
//! at the cuts, and a byte at a time reach the same outcome: the same header lists, the same first error and the
//! same dynamic table size. Only the first error is compared, since quiche itself can report two: when
//! HpackDecoderState has reported one (an indexed field of index 0, say) and HpackBlockDecoder then fails later
//! in the same fragment (a varint past the limit), HpackDecoder::DecodeFragment's ReportError finds its own error
//! still kOk, DetectError not having taken up the state's, so the listener hears both and error() is the second.
//! A cut between the two leaves the second undecoded. So error() is checked against the last error reported.

#![no_main]

use apiclient_net_stack::quiche::http2::decoder::decode_buffer::DecodeBuffer;
use apiclient_net_stack::quiche::http2::hpack::decoder::hpack_decoder::HpackDecoder;
use apiclient_net_stack::quiche::http2::hpack::decoder::hpack_decoder_listener::HpackDecoderListener;
use apiclient_net_stack::quiche::http2::hpack::decoder::hpack_decoding_error::hpack_decoding_error_to_string;

use libfuzzer_sys::fuzz_target;

#[derive(PartialEq, Debug)]
enum Event {
    HeaderListStart,
    Header(Vec<u8>, Vec<u8>),
    HeaderListEnd,
    HeaderErrorDetected(String),
}

/// The calls a listener received, up to and including the first error, and the errors' messages.
#[derive(Default)]
struct Recorder {
    events: Vec<Event>,
    errors: Vec<String>,
}

impl Recorder {
    fn event(&mut self, e: Event) {
        assert!(
            self.errors.is_empty(),
            "{e:?} after the error {:?}",
            self.errors
        );
        self.events.push(e);
    }
}

impl HpackDecoderListener for Recorder {
    fn on_header_list_start(&mut self) {
        self.event(Event::HeaderListStart);
    }
    fn on_header(&mut self, name: &[u8], value: &[u8]) {
        self.event(Event::Header(name.to_vec(), value.to_vec()));
    }
    fn on_header_list_end(&mut self) {
        self.event(Event::HeaderListEnd);
    }
    fn on_header_error_detected(&mut self, error_message: &str) {
        if self.errors.is_empty() {
            self.events
                .push(Event::HeaderErrorDetected(error_message.to_string()));
        }
        self.errors.push(error_message.to_string());
    }
}

struct Config {
    max_string_size: usize,
    header_table_size: Option<u32>,
}

/// A call returns true exactly when no error has been reported, by it or before it.
fn check(ok: bool, recorder: &Recorder) {
    assert_eq!(ok, recorder.errors.is_empty(), "{:?}", recorder.errors);
}

/// Decodes the blocks `stream` holds between `boundaries`, each in the fragments `cuts` make (both sorted
/// offsets); returns the calls recorded and the dynamic table size left.
fn decode(
    stream: &[u8],
    boundaries: &[usize],
    cuts: &[usize],
    config: &Config,
) -> (Vec<Event>, usize) {
    let mut decoder = HpackDecoder::new(config.max_string_size);
    if let Some(size) = config.header_table_size {
        decoder.apply_header_table_size_setting(size);
    }
    let mut recorder = Recorder::default();
    let mut block_start = 0;
    for block_end in boundaries.iter().copied().chain([stream.len()]) {
        let ok = decoder.start_decoding_block(&mut recorder);
        check(ok, &recorder);
        let mut start = block_start;
        for end in cuts
            .iter()
            .copied()
            .filter(|&c| block_start < c && c < block_end)
            .chain([block_end])
        {
            let mut db = DecodeBuffer::new(&stream[start..end]);
            let ok = decoder.decode_fragment(&mut db, &mut recorder);
            check(ok, &recorder);
            if ok {
                assert_eq!(
                    0,
                    db.remaining(),
                    "a fragment decoded without error is consumed"
                );
            }
            start = end;
        }
        let ok = decoder.end_decoding_block(&mut recorder);
        check(ok, &recorder);
        block_start = block_end;
    }
    match recorder.errors.last() {
        None => assert!(!decoder.detect_error()),
        Some(last) => assert_eq!(last, hpack_decoding_error_to_string(decoder.error())),
    }
    (recorder.events, decoder.get_dynamic_table_size())
}

/// Offsets into `stream`, two bytes each from `bytes`, sorted.
fn offsets(bytes: &[u8], stream: &[u8]) -> Vec<usize> {
    let mut v: Vec<usize> = bytes
        .chunks(2)
        .map(|c| usize::from(u16::from_be_bytes([c[0], c[1]])) % (stream.len() + 1))
        .collect();
    v.sort_unstable();
    v
}

fuzz_target!(|input: &[u8]| {
    let [ncuts, nboundaries, max, setting, rest @ ..] = input else {
        return;
    };
    let ncuts = usize::from(*ncuts % 16);
    let nboundaries = usize::from(*nboundaries % 4);
    if rest.len() < 2 * (ncuts + nboundaries) {
        return;
    }
    let (cut_bytes, rest) = rest.split_at(2 * ncuts);
    let (boundary_bytes, stream) = rest.split_at(2 * nboundaries);
    let config = Config {
        max_string_size: if max % 2 == 0 {
            4096
        } else {
            usize::from(max / 2)
        },
        header_table_size: (*setting != 0).then(|| 16 * u32::from(*setting)),
    };
    let cuts = offsets(cut_bytes, stream);
    let boundaries = offsets(boundary_bytes, stream);

    let whole = decode(stream, &boundaries, &[], &config);
    let pieces = decode(stream, &boundaries, &cuts, &config);
    assert_eq!(whole, pieces, "cuts {cuts:?}");
    let every_byte: Vec<usize> = (1..stream.len()).collect();
    let bytes = decode(stream, &boundaries, &every_byte, &config);
    assert_eq!(whole, bytes);
});
