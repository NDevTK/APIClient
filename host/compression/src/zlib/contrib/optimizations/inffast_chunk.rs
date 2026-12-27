//! Chromium's contrib/optimizations/inffast_chunk.c: inflate's fast loop, which decodes literals and
//! length/distance pairs without checking for input or output between them while at least
//! INFLATE_FAST_MIN_INPUT bytes of input and INFLATE_FAST_MIN_OUTPUT bytes of room remain. It writes what
//! inflate()'s own states would; its 64-bit refills and chunked copies are speed choices, and here the
//! accumulator is refilled a byte at a time as inffast.c does.

use super::inflate::{InflateState, Mode, copy_lapped};

/// INFLATE_FAST_MIN_INPUT: the input a length/distance pair can take (48 bits), plus the 64-bit refill's reach,
/// as Chrome's build sets it.
pub(super) const INFLATE_FAST_MIN_INPUT: usize = 15;

/// INFLATE_FAST_MIN_OUTPUT: the longest match (258) plus two literals.
pub(super) const INFLATE_FAST_MIN_OUTPUT: usize = 260;

/// inflate_fast_chunk_: decodes from `inp[*next..]` into `out[*put..]` until the end of a block, an error, or
/// too little input or room for another pair. Preconditions (asserted): the state is in Len, at least
/// INFLATE_FAST_MIN_INPUT bytes of input and INFLATE_FAST_MIN_OUTPUT of room remain, and the accumulator holds
/// fewer bits than the next code has: at most 14, where the last input ended within a code of 15. So reading that
/// code leaves nothing of an earlier input in it. On return the state is in Len, Type (the block ended) or Bad, and
/// whole bytes the accumulator did not use are handed back to the input.
#[allow(clippy::too_many_arguments)]
pub(super) fn inflate_fast(
    state: &mut InflateState,
    inp: &[u8],
    next: &mut usize,
    have: &mut usize,
    out: &mut [u8],
    put: &mut usize,
    left: &mut usize,
) {
    assert!(state.mode == Mode::Len, "the fast loop starts at a code");
    assert!(*have >= INFLATE_FAST_MIN_INPUT && *left >= INFLATE_FAST_MIN_OUTPUT);
    debug_assert!(state.bits < 15 && state.hold >> state.bits == 0);
    let mut in_pos = *next;
    let last = in_pos + (*have - (INFLATE_FAST_MIN_INPUT - 1));
    let mut out_pos = *put;
    let end = out_pos + (*left - (INFLATE_FAST_MIN_OUTPUT - 1));
    let wsize = state.wsize;
    let whave = state.whave;
    // A full window written up to its end reads as written up to wsize, so its bytes are contiguous.
    let wnext = if state.wnext == 0 && whave >= wsize {
        wsize
    } else {
        state.wnext
    };
    let mut hold = state.hold;
    let mut bits = state.bits;
    let lcode = state.lencode;
    let dcode = state.distcode;
    let lmask = (1u64 << state.lenbits) - 1;
    let dmask = (1u64 << state.distbits) - 1;
    let mut error: Option<&'static str> = None;
    let mut end_of_block = false;
    {
        let table = state.table();
        let window = &state.window;
        macro_rules! pull {
            () => {{
                hold += u64::from(inp[in_pos]) << bits;
                in_pos += 1;
                bits += 8;
            }};
        }
        'decode: loop {
            if bits < 15 {
                pull!();
                pull!();
            }
            let mut here = table[lcode + (hold & lmask) as usize];
            // dolen.
            loop {
                let op = u32::from(here.bits);
                hold >>= op;
                bits -= op;
                let op = u32::from(here.op);
                if op == 0 {
                    out[out_pos] = here.val as u8;
                    out_pos += 1;
                    break;
                }
                if op & 16 != 0 {
                    // A length base.
                    let mut len = usize::from(here.val);
                    let op = op & 15;
                    if op != 0 {
                        if bits < op {
                            pull!();
                        }
                        len += (hold & ((1 << op) - 1)) as usize;
                        hold >>= op;
                        bits -= op;
                    }
                    if bits < 15 {
                        pull!();
                        pull!();
                    }
                    let mut here = table[dcode + (hold & dmask) as usize];
                    // dodist.
                    loop {
                        let op = u32::from(here.bits);
                        hold >>= op;
                        bits -= op;
                        let op = u32::from(here.op);
                        if op & 16 != 0 {
                            // A distance base.
                            let mut dist = usize::from(here.val);
                            let op = op & 15;
                            if bits < op {
                                pull!();
                                if bits < op {
                                    pull!();
                                }
                            }
                            dist += (hold & ((1 << op) - 1)) as usize;
                            hold >>= op;
                            bits -= op;
                            if dist > out_pos {
                                // Back into the window.
                                let mut op = dist - out_pos;
                                if op > whave {
                                    debug_assert!(state.sane, "inflateUndermine is not ported");
                                    error = Some("invalid distance too far back");
                                    break 'decode;
                                }
                                let mut from;
                                if wnext >= op {
                                    from = wnext - op;
                                } else {
                                    // Wrapped: some from the window's end, then from its start.
                                    op -= wnext;
                                    from = wsize - op;
                                    if op < len {
                                        len -= op;
                                        out[out_pos..out_pos + op]
                                            .copy_from_slice(&window[from..from + op]);
                                        out_pos += op;
                                        from = 0;
                                        op = wnext;
                                    }
                                }
                                if op < len {
                                    // The rest from this call's output.
                                    out[out_pos..out_pos + op]
                                        .copy_from_slice(&window[from..from + op]);
                                    out_pos += op;
                                    len -= op;
                                    copy_lapped(out, out_pos, dist, len);
                                } else {
                                    out[out_pos..out_pos + len]
                                        .copy_from_slice(&window[from..from + len]);
                                }
                                out_pos += len;
                            } else {
                                copy_lapped(out, out_pos, dist, len);
                                out_pos += len;
                            }
                            break;
                        } else if op & 64 == 0 {
                            // A second-level distance code.
                            here = table
                                [dcode + usize::from(here.val) + (hold & ((1 << op) - 1)) as usize];
                        } else {
                            error = Some("invalid distance code");
                            break 'decode;
                        }
                    }
                    break;
                } else if op & 64 == 0 {
                    // A second-level length code.
                    here = table[lcode + usize::from(here.val) + (hold & ((1 << op) - 1)) as usize];
                } else if op & 32 != 0 || state.reserved_code_ends_block() {
                    end_of_block = true;
                    break 'decode;
                } else {
                    error = Some("invalid literal/length code");
                    break 'decode;
                }
            }
            if !(in_pos < last && out_pos < end) {
                break;
            }
        }
    }
    if let Some(msg) = error {
        state.msg = Some(msg);
        state.mode = Mode::Bad;
    } else if end_of_block {
        state.mode = Mode::Type;
    }
    // Whole bytes the accumulator holds go back to the input (on entry it held fewer than 8 bits, so they are
    // all from this call's input).
    let unused = (bits >> 3) as usize;
    in_pos -= unused;
    bits -= (unused as u32) << 3;
    hold &= (1u64 << bits) - 1;
    *have -= in_pos - *next;
    *next = in_pos;
    *left -= out_pos - *put;
    *put = out_pos;
    state.hold = hold;
    state.bits = bits;
}
