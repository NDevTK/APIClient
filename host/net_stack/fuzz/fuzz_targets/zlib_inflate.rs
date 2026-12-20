//! third_party/zlib's inflate over a server's `gzip` or `deflate` body, raw or with the zlib wrapper, as
//! GzipSourceStream feeds it. The first byte picks the window bits (raw -15, raw -8, zlib 15 or zlib 0) and the
//! number of cuts (its high nibble), the second the output room of the split decodes less one. Then two bytes per
//! cut give its offset into the stream, then the stream.
//!
//! Nothing panics, and the stream decoded whole, cut at the cuts, and a byte at a time (output in rooms of the
//! given size) reaches the same result. One that decodes, or stops for want of input, gives the same output and
//! consumes the same input however it is split. A failing one gives the output before its error, longer when
//! splitting pushed more out before the error was found, so its outputs agree up to the shorter. Each decode stops
//! after OUTPUT_LIMIT bytes, past which only the common output is compared.

#![no_main]

use apiclient_net_stack::third_party::zlib::contrib::optimizations::inflate::InflateState;
use apiclient_net_stack::third_party::zlib::{Z_BUF_ERROR, Z_OK, Z_STREAM_END};

use libfuzzer_sys::fuzz_target;

const OUTPUT_LIMIT: usize = 1 << 24;

struct Decoded {
    result: i32,
    output: Vec<u8>,
    consumed: usize,
    capped: bool,
}

/// Decodes `stream` handed over in the pieces `ends` closes (sorted offsets) into output room of `out_step`
/// bytes a call.
fn decode(window_bits: i32, stream: &[u8], ends: &[usize], out_step: usize) -> Decoded {
    let mut s = InflateState::new(window_bits).expect("valid window bits");
    let mut output = Vec::new();
    let mut ends = ends.iter().copied().chain([stream.len()]);
    let (mut in_pos, mut in_end) = (0, ends.next().expect("an end"));
    let mut room = vec![0u8; out_step];
    loop {
        let mut next_in = &stream[in_pos..in_end];
        let mut next_out = &mut room[..];
        let result = s.inflate(&mut next_in, &mut next_out);
        let written = out_step - next_out.len();
        in_pos = in_end - next_in.len();
        output.extend_from_slice(&room[..written]);
        let done = |result, capped| Decoded {
            result,
            output: output.clone(),
            consumed: in_pos,
            capped,
        };
        if output.len() >= OUTPUT_LIMIT {
            return done(result, true);
        }
        match result {
            Z_OK | Z_BUF_ERROR => {
                if written == out_step {
                    continue;
                }
                assert_eq!(in_pos, in_end, "stopping with input and output room left");
                match ends.next() {
                    Some(end) => in_end = end,
                    // Every byte handed over and the stream not ended: the outcome of wanting more input.
                    None => return done(Z_OK, false),
                }
            }
            r => return done(r, false),
        }
    }
}

fn offsets(bytes: &[u8], stream: &[u8]) -> Vec<usize> {
    let mut v: Vec<usize> = bytes
        .chunks(2)
        .map(|c| usize::from(u16::from_be_bytes([c[0], c[1]])) % (stream.len() + 1))
        .collect();
    v.sort_unstable();
    v
}

fn check(whole: &Decoded, split: &Decoded, how: &str) {
    if whole.capped || split.capped || whole.result < 0 {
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
    let [first, out_step, rest @ ..] = input else {
        return;
    };
    let window_bits = [-15, -8, 15, 0][usize::from(first & 3)];
    let ncuts = usize::from(first >> 4);
    let out_step = usize::from(*out_step) + 1;
    if rest.len() < 2 * ncuts {
        return;
    }
    let (cut_bytes, stream) = rest.split_at(2 * ncuts);
    let cuts = offsets(cut_bytes, stream);

    let whole = decode(window_bits, stream, &[stream.len()], 1 << 16);
    if whole.result == Z_STREAM_END {
        assert!(whole.consumed <= stream.len());
    }
    let pieces = decode(window_bits, stream, &cuts, out_step);
    check(
        &whole,
        &pieces,
        &format!("cuts {cuts:?}, output room {out_step}"),
    );
    let every_byte: Vec<usize> = (1..stream.len()).collect();
    let bytes = decode(window_bits, stream, &every_byte, out_step);
    check(
        &whole,
        &bytes,
        &format!("a byte at a time, output room {out_step}"),
    );
});
