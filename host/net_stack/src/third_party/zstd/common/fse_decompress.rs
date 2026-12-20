//! zstd's common/fse_decompress.c: an FSE decoding table built from normalized counts (RFC 8878 §4.1 FSE),
//! and the two-state byte decoder a Huffman tree description's weights are compressed with (§4.2.1.2 FSE
//! Compression of Huffman Weights).

use super::bitstream::{BitDStream, BitDStreamStatus};
use super::entropy_common::fse_read_ncount;
use super::zstd_internal::highbit32;
use crate::third_party::zstd::{ErrorCode, ZstdResult};

/// FSE_MAX_SYMBOL_VALUE and FSE_MAX_TABLELOG (FSE_MAX_MEMORY_USAGE 14).
pub const FSE_MAX_SYMBOL_VALUE: u32 = 255;
pub const FSE_MAX_TABLELOG: u32 = 12;

/// FSE_TABLESTEP: the stride symbols are spread with, coprime with every table size.
pub fn fse_tablestep(table_size: u32) -> u32 {
    (table_size >> 1) + (table_size >> 3) + 3
}

/// FSE_decode_t.
#[derive(Clone, Copy, Debug, Default)]
struct FseDecode {
    new_state: u16,
    symbol: u8,
    nb_bits: u8,
}

/// FSE_DTable: its header (tableLog, fastMode) and 2^tableLog cells.
struct FseDTable {
    table_log: u32,
    fast_mode: bool,
    cells: Vec<FseDecode>,
}

/// The sizes in bytes of FSE_DTABLE_SIZE, FSE_BUILD_DTABLE_WKSP_SIZE and FSE_DECOMPRESS_WKSP_SIZE, which
/// decide whether a description fits the workspace a caller gives.
fn dtable_size(table_log: u32) -> usize {
    (1 + (1usize << table_log)) * 4
}

fn build_dtable_wksp_size(table_log: u32, max_symbol_value: u32) -> usize {
    2 * (max_symbol_value as usize + 1) + (1usize << table_log) + 8
}

fn decompress_wksp_size(table_log: u32, max_symbol_value: u32) -> usize {
    let words = (1 + (1usize << table_log))
        + 1
        + build_dtable_wksp_size(table_log, max_symbol_value).div_ceil(4)
        + (FSE_MAX_SYMBOL_VALUE as usize).div_ceil(2)
        + 1;
    words * 4
}

/// FSE_buildDTable_internal, with `wksp_size` bytes of workspace.
fn build_dtable(
    normalized_counter: &[i16],
    max_symbol_value: u32,
    table_log: u32,
    wksp_size: usize,
) -> ZstdResult<FseDTable> {
    if build_dtable_wksp_size(table_log, max_symbol_value) > wksp_size {
        return Err(ErrorCode::MaxSymbolValueTooLarge);
    }
    if max_symbol_value > FSE_MAX_SYMBOL_VALUE {
        return Err(ErrorCode::MaxSymbolValueTooLarge);
    }
    if table_log > FSE_MAX_TABLELOG {
        return Err(ErrorCode::TableLogTooLarge);
    }
    let max_sv1 = max_symbol_value as usize + 1;
    let table_size = 1u32 << table_log;
    let mut cells = vec![FseDecode::default(); table_size as usize];
    let mut symbol_next = vec![0u16; max_sv1];
    let mut high_threshold = table_size - 1;

    // Low-probability symbols take the table's last cells.
    let large_limit = 1i16 << (table_log - 1);
    let mut fast_mode = true;
    for s in 0..max_sv1 {
        if normalized_counter[s] == -1 {
            cells[high_threshold as usize].symbol = s as u8;
            high_threshold = high_threshold.wrapping_sub(1);
            symbol_next[s] = 1;
        } else {
            if normalized_counter[s] >= large_limit {
                fast_mode = false;
            }
            symbol_next[s] = normalized_counter[s] as u16;
        }
    }

    // Spread the symbols over the other cells.
    let table_mask = table_size - 1;
    let step = fse_tablestep(table_size);
    let mut position = 0u32;
    for (s, &n) in normalized_counter[..max_sv1].iter().enumerate() {
        for _ in 0..n.max(0) {
            cells[position as usize].symbol = s as u8;
            position = (position + step) & table_mask;
            while position > high_threshold {
                position = (position + step) & table_mask;
            }
        }
    }
    // Every cell is reached once, or the counts are wrong. (zstd checks this only when low-probability
    // symbols exist; otherwise the counts' sum makes it hold.)
    if position != 0 {
        return Err(ErrorCode::Generic);
    }

    for cell in &mut cells {
        let symbol = usize::from(cell.symbol);
        let next_state = u32::from(symbol_next[symbol]);
        symbol_next[symbol] += 1;
        cell.nb_bits = (table_log - highbit32(next_state)) as u8;
        cell.new_state = ((next_state << cell.nb_bits) - table_size) as u16;
    }
    Ok(FseDTable {
        table_log,
        fast_mode,
        cells,
    })
}

/// FSE_DState_t.
struct FseDState {
    state: usize,
}

impl FseDState {
    /// FSE_initDState.
    fn new(bit_d: &mut BitDStream<'_>, dt: &FseDTable) -> Self {
        let state = bit_d.read_bits(dt.table_log) as usize;
        bit_d.reload();
        Self { state }
    }

    /// FSE_decodeSymbol, or FSE_decodeSymbolFast when no cell reads zero bits.
    fn decode_symbol(&mut self, bit_d: &mut BitDStream<'_>, dt: &FseDTable) -> u8 {
        let d_info = dt.cells[self.state];
        let low_bits = if dt.fast_mode {
            bit_d.read_bits_fast(u32::from(d_info.nb_bits))
        } else {
            bit_d.read_bits(u32::from(d_info.nb_bits))
        };
        self.state = usize::from(d_info.new_state) + low_bits as usize;
        d_info.symbol
    }
}

/// FSE_decompress_usingDTable_generic: two interleaved states over one stream, until it overflows.
fn decompress_using_dtable(dst: &mut [u8], c_src: &[u8], dt: &FseDTable) -> ZstdResult<usize> {
    let omax = dst.len() as isize;
    let olimit = omax - 3;
    let mut op = 0isize;
    let mut bit_d = BitDStream::new(c_src)?;
    let mut state1 = FseDState::new(&mut bit_d, dt);
    let mut state2 = FseDState::new(&mut bit_d, dt);
    if bit_d.reload() == BitDStreamStatus::Overflow {
        return Err(ErrorCode::CorruptionDetected);
    }

    // Four symbols a refill: 4 * FSE_MAX_TABLELOG + 7 bits fit the container.
    while bit_d.reload() == BitDStreamStatus::Unfinished && op < olimit {
        let o = op as usize;
        dst[o] = state1.decode_symbol(&mut bit_d, dt);
        dst[o + 1] = state2.decode_symbol(&mut bit_d, dt);
        dst[o + 2] = state1.decode_symbol(&mut bit_d, dt);
        dst[o + 3] = state2.decode_symbol(&mut bit_d, dt);
        op += 4;
    }

    // The tail ends once the stream overflows; each state's last symbol is its state's, read without bits.
    loop {
        if op > omax - 2 {
            return Err(ErrorCode::DstSizeTooSmall);
        }
        dst[op as usize] = state1.decode_symbol(&mut bit_d, dt);
        op += 1;
        if bit_d.reload() == BitDStreamStatus::Overflow {
            dst[op as usize] = state2.decode_symbol(&mut bit_d, dt);
            op += 1;
            break;
        }
        if op > omax - 2 {
            return Err(ErrorCode::DstSizeTooSmall);
        }
        dst[op as usize] = state2.decode_symbol(&mut bit_d, dt);
        op += 1;
        if bit_d.reload() == BitDStreamStatus::Overflow {
            dst[op as usize] = state1.decode_symbol(&mut bit_d, dt);
            op += 1;
            break;
        }
    }
    Ok(op as usize)
}

/// FSE_decompress_wksp: decodes the FSE description and stream `c_src` into `dst`, with an accuracy log of at
/// most `max_log` and `wksp_size` bytes of workspace. Answers the bytes decoded.
pub fn fse_decompress_wksp(
    dst: &mut [u8],
    c_src: &[u8],
    max_log: u32,
    wksp_size: usize,
) -> ZstdResult<usize> {
    let mut table_log = 0;
    let mut max_symbol_value = FSE_MAX_SYMBOL_VALUE;
    // FSE_DecompressWksp: one short per symbol.
    let ncount_size = 2 * (FSE_MAX_SYMBOL_VALUE as usize + 1);
    if wksp_size < ncount_size {
        return Err(ErrorCode::Generic);
    }
    let mut ncount = [0i16; FSE_MAX_SYMBOL_VALUE as usize + 1];
    let ncount_length = fse_read_ncount(&mut ncount, &mut max_symbol_value, &mut table_log, c_src)?;
    if table_log > max_log {
        return Err(ErrorCode::TableLogTooLarge);
    }
    if decompress_wksp_size(table_log, max_symbol_value) > wksp_size {
        return Err(ErrorCode::TableLogTooLarge);
    }
    let build_wksp = wksp_size - ncount_size - dtable_size(table_log);
    let dt = build_dtable(&ncount, max_symbol_value, table_log, build_wksp)?;
    decompress_using_dtable(dst, &c_src[ncount_length..], &dt)
}
