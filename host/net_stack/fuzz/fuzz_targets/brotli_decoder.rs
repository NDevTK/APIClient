//! third_party/brotli's decoder over a server's compressed body, fed as BrotliSourceStream feeds it, with an
//! optional raw dictionary (Compression Dictionary Transport's "dcb"). The first byte is the number of cuts (mod
//! 16), the second the output room of the split decodes less one, the next two the dictionary's length
//! (big-endian). Then two bytes per cut give its offset into the stream, then the dictionary, then the stream.
//!
//! Nothing panics, and the stream decoded whole, cut at the cuts, and a byte at a time (output in rooms of the
//! given size) reaches the same result. One that decodes, or ends early, gives the same output and consumes the
//! same input however it is split. A failing one gives the output before its error, longer when splitting
//! pushed more out before the error was found, so its outputs agree up to the shorter. As brotli's own
//! decode_fuzzer, each decode stops after OUTPUT_LIMIT bytes, past which only the common output is compared: a
//! stream's largest meta-block or window is 16 MiB.

#![no_main]

use apiclient_compression::brotli::dec::decode::BrotliDecoderResult;
use apiclient_compression::brotli::dec::state::BrotliDecoderState;

use libfuzzer_sys::fuzz_target;

const OUTPUT_LIMIT: usize = 1 << 24;

struct Decoded {
    result: BrotliDecoderResult,
    output: Vec<u8>,
    consumed: usize,
    /// Whether the decode stopped at OUTPUT_LIMIT.
    capped: bool,
}

/// Decodes `stream` handed over in the pieces `ends` closes (sorted offsets), into output room of `out_step`
/// bytes a call, draining what the decoder holds once the stream is all handed over.
fn decode(dictionary: &[u8], stream: &[u8], ends: &[usize], out_step: usize) -> Decoded {
    let mut s = BrotliDecoderState::new();
    if !dictionary.is_empty() {
        assert!(s.attach_dictionary(std::rc::Rc::from(dictionary)));
    }
    let mut output = Vec::new();
    let mut ends = ends.iter().copied().chain([stream.len()]);
    let (mut in_pos, mut in_end) = (0, ends.next().expect("an end"));
    let mut room = vec![0u8; out_step];
    loop {
        let mut next_in = &stream[in_pos..in_end];
        let mut next_out = &mut room[..];
        let result = s.decompress_stream(&mut next_in, &mut next_out);
        let written = out_step - next_out.len();
        in_pos = in_end - next_in.len();
        output.extend_from_slice(&room[..written]);
        if output.len() >= OUTPUT_LIMIT {
            return Decoded {
                result,
                output,
                consumed: in_pos,
                capped: true,
            };
        }
        match result {
            BrotliDecoderResult::NeedsMoreInput => {
                assert_eq!(
                    in_pos, in_end,
                    "needing more input before consuming all of it"
                );
                match ends.next() {
                    Some(end) => in_end = end,
                    None if written != 0 => {}
                    None => {
                        return Decoded {
                            result,
                            output,
                            consumed: in_pos,
                            capped: false,
                        };
                    }
                }
            }
            BrotliDecoderResult::NeedsMoreOutput => {
                assert_ne!(written, 0, "needing more output after writing none")
            }
            BrotliDecoderResult::Success | BrotliDecoderResult::Error => {
                return Decoded {
                    result,
                    output,
                    consumed: in_pos,
                    capped: false,
                };
            }
        }
    }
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

fn check(whole: &Decoded, split: &Decoded, how: &str) {
    if whole.capped || split.capped || whole.result == BrotliDecoderResult::Error {
        if !whole.capped && !split.capped {
            assert_eq!(split.result, whole.result, "{how}");
        }
        let n = whole.output.len().min(split.output.len());
        assert!(
            whole.output[..n] == split.output[..n],
            "{how}: the outputs differ"
        );
        return;
    }
    assert_eq!(split.result, whole.result, "{how}");
    assert_eq!(split.consumed, whole.consumed, "{how}");
    assert!(split.output == whole.output, "{how}: the outputs differ");
}

fuzz_target!(|input: &[u8]| {
    let [ncuts, out_step, dict_hi, dict_lo, rest @ ..] = input else {
        return;
    };
    let ncuts = usize::from(*ncuts % 16);
    let out_step = usize::from(*out_step) + 1;
    let dict_len = usize::from(u16::from_be_bytes([*dict_hi, *dict_lo]));
    if rest.len() < 2 * ncuts + dict_len {
        return;
    }
    let (cut_bytes, rest) = rest.split_at(2 * ncuts);
    let (dictionary, stream) = rest.split_at(dict_len);
    let cuts = offsets(cut_bytes, stream);

    let whole = decode(dictionary, stream, &[stream.len()], 1 << 16);
    let pieces = decode(dictionary, stream, &cuts, out_step);
    check(
        &whole,
        &pieces,
        &format!("cuts {cuts:?}, output room {out_step}"),
    );
    let every_byte: Vec<usize> = (1..stream.len()).collect();
    let bytes = decode(dictionary, stream, &every_byte, out_step);
    check(
        &whole,
        &bytes,
        &format!("a byte at a time, output room {out_step}"),
    );
});
