//! third_party/zstd's streaming decoder over a server's `zstd` or `dcz` body, as ZstdSourceStream drives it
//! (ZSTD_d_windowLogMax 23). The first byte's low bit loads a raw-content dictionary, and its high nibble is the
//! number of cuts; the second byte is the output room of the split decode, less one. Then two bytes per cut give
//! its offset into the stream, then the stream.
//!
//! Nothing panics. The stream decoded whole into rooms of one byte, and cut at the cuts into rooms of the given
//! size, agree: when both decode or both stop for want of input, on the output; when either fails, on the output
//! up to the shorter. Both rooms are at most 256 bytes, so a frame decoded in one pass (which zstd does when its
//! content fits the room) is a small one, whose output a window-wrapped decode would hold whole too. Each decode
//! stops after OUTPUT_LIMIT bytes, past which only the common output is compared. A third decode, whole into a
//! large room, may take the one-pass path for any frame; it must only not panic.

#![no_main]

use std::rc::Rc;

use apiclient_net_stack::third_party::zstd::ErrorCode;
use apiclient_net_stack::third_party::zstd::decompress::zstd_decompress::{
    DCtx, InBuffer, OutBuffer,
};

use libfuzzer_sys::fuzz_target;

const OUTPUT_LIMIT: usize = 1 << 22;

#[derive(Debug, PartialEq, Eq)]
enum End {
    /// Every byte consumed and the last frame ended.
    Done,
    /// Every byte handed over and the frame not ended.
    WantsInput,
    Error(ErrorCode),
    Capped,
}

fn dctx(dictionary: Option<&Rc<[u8]>>) -> DCtx {
    let mut d = DCtx::new();
    d.set_window_log_max(23).expect("23 is within bounds");
    if let Some(dict) = dictionary {
        d.load_dictionary_raw_content(dict.clone());
    }
    d
}

/// Decodes `stream` handed over in the pieces `ends` closes (sorted offsets) into output room of `out_step`
/// bytes a call, the way FilterSourceStream calls ZSTD_decompressStream.
fn decode(
    dict: Option<&Rc<[u8]>>,
    stream: &[u8],
    ends: &[usize],
    out_step: usize,
) -> (Vec<u8>, End) {
    let mut d = dctx(dict);
    let mut output = Vec::new();
    let mut ends = ends.iter().copied().chain([stream.len()]);
    let (mut fed, mut piece_end) = (0, ends.next().expect("an end"));
    let mut room = vec![0u8; out_step];
    let mut last;
    loop {
        let mut input = InBuffer {
            src: &stream[fed..piece_end],
            pos: 0,
        };
        let mut out = OutBuffer {
            dst: &mut room,
            pos: 0,
        };
        let result = d.decompress_stream(&mut out, &mut input);
        let (consumed, written) = (input.pos, out.pos);
        if let Err(e) = result {
            return (output, End::Error(e));
        }
        last = result;
        output.extend_from_slice(&room[..written]);
        fed += consumed;
        if output.len() >= OUTPUT_LIMIT {
            return (output, End::Capped);
        }
        if consumed == 0 && written == 0 {
            match ends.next() {
                Some(end) => piece_end = end.max(piece_end),
                None => break,
            }
        }
    }
    let end = if fed == stream.len() && last == Ok(0) {
        End::Done
    } else {
        End::WantsInput
    };
    (output, end)
}

fn offsets(bytes: &[u8], stream: &[u8]) -> Vec<usize> {
    let mut v: Vec<usize> = bytes
        .chunks(2)
        .map(|c| usize::from(u16::from_be_bytes([c[0], c[1]])) % (stream.len() + 1))
        .collect();
    v.sort_unstable();
    v
}

fuzz_target!(|input: &[u8]| {
    let [first, out_step, rest @ ..] = input else {
        return;
    };
    let dict: Option<Rc<[u8]>> = (first & 1 != 0).then(|| {
        (0..2000u32)
            .map(|i| b"zstd window offset literal match "[(i * 7 % 33) as usize])
            .collect()
    });
    let ncuts = usize::from(first >> 4);
    let out_step = usize::from(*out_step) + 1;
    if rest.len() < 2 * ncuts {
        return;
    }
    let (cut_bytes, stream) = rest.split_at(2 * ncuts);
    let cuts = offsets(cut_bytes, stream);

    let (whole, whole_end) = decode(dict.as_ref(), stream, &[], 1);
    let (split, split_end) = decode(dict.as_ref(), stream, &cuts, out_step);
    let both_ok = |e: &End| matches!(e, End::Done | End::WantsInput);
    if both_ok(&whole_end) && both_ok(&split_end) {
        assert_eq!(
            whole_end, split_end,
            "cuts {cuts:?}, output room {out_step}"
        );
        assert!(
            whole == split,
            "cuts {cuts:?}, output room {out_step}: the outputs differ"
        );
    } else {
        let n = whole.len().min(split.len());
        assert!(
            whole[..n] == split[..n],
            "cuts {cuts:?}, output room {out_step}: the outputs differ ({whole_end:?}, {split_end:?})"
        );
    }
    let _ = decode(dict.as_ref(), stream, &[], 1 << 20);
});
