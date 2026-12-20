//! zstd's decompress/huf_decompress.c, the single-symbol (X1) decoder: a Huffman table built from a tree
//! description's weights (RFC 8878 §4.2.1.3 Conversion from Weights to Huffman Prefix Codes) and one or four
//! interleaved streams decoded with it (§4.2.2 Huffman-Coded Streams; §3.1.1.3.1.6 Jump_Table).
//!
//! Each stream must end exactly at its start (BIT_endOfDStream), as RFC 8878 §4.2.2 requires; see the
//! module doc of third_party/zstd for the fast loops that skip that check.

use crate::third_party::zstd::common::bitstream::{BitDStream, BitDStreamStatus};
use crate::third_party::zstd::common::entropy_common::{
    HUF_SYMBOLVALUE_MAX, HUF_TABLELOG_MAX, huf_read_stats,
};
use crate::third_party::zstd::common::zstd_internal::read_le16;
use crate::third_party::zstd::{ErrorCode, ZstdResult};

/// HUF_DECODER_FAST_TABLELOG: tables are widened to this log, which only changes their size.
const HUF_DECODER_FAST_TABLELOG: u32 = 11;

/// HUF_DEltX1: a cell's symbol and its code length.
#[derive(Clone, Copy, Debug, Default)]
struct DEltX1 {
    nb_bits: u8,
    byte: u8,
}

/// HUF_DTable sized HUF_DTABLE_SIZE(ZSTD_HUFFDTABLE_CAPACITY_LOG), as an X1 table: the header's maxTableLog
/// and tableLog, and 2^tableLog cells.
pub struct HufDTable {
    max_table_log: u32,
    table_log: u32,
    dt: Box<[DEltX1; 1 << HUF_TABLELOG_MAX]>,
}

impl HufDTable {
    /// A table of capacity log `max_table_log` (ZSTD_HUFFDTABLE_CAPACITY_LOG for the DCtx's), holding no code.
    pub fn new(max_table_log: u32) -> Self {
        Self {
            max_table_log,
            table_log: max_table_log,
            dt: Box::new([DEltX1::default(); 1 << HUF_TABLELOG_MAX]),
        }
    }

    /// HUF_readDTableX1_wksp: builds the table from the tree description `src` starts with and answers its
    /// size.
    pub fn read_dtable_x1(&mut self, src: &[u8]) -> ZstdResult<usize> {
        let mut huff_weight = [0u8; HUF_SYMBOLVALUE_MAX + 1];
        let mut rank_val = [0u32; HUF_TABLELOG_MAX as usize + 1];
        let (i_size, nb_symbols, mut table_log) =
            huf_read_stats(&mut huff_weight, &mut rank_val, src)?;

        let max_table_log = self.max_table_log + 1;
        let target_table_log = max_table_log.min(HUF_DECODER_FAST_TABLELOG);
        // HUF_rescaleStats: a shorter code is widened, every weight raised alike.
        if table_log < target_table_log {
            let scale = target_table_log - table_log;
            for w in &mut huff_weight[..nb_symbols as usize] {
                if *w != 0 {
                    *w += scale as u8;
                }
            }
            for s in (scale + 1..=target_table_log).rev() {
                rank_val[s as usize] = rank_val[(s - scale) as usize];
            }
            for s in (1..=scale).rev() {
                rank_val[s as usize] = 0;
            }
            table_log = target_table_log;
        }
        if table_log > max_table_log {
            return Err(ErrorCode::TableLogTooLarge);
        }
        self.table_log = table_log;

        // Symbols ordered by weight, and where each weight's cells start.
        let mut rank_start = [0u32; HUF_TABLELOG_MAX as usize + 2];
        let mut next_rank_start = 0;
        for n in 0..=table_log as usize {
            rank_start[n] = next_rank_start;
            next_rank_start += rank_val[n];
        }
        let mut symbols = [0u8; HUF_SYMBOLVALUE_MAX + 1];
        for (n, &w) in huff_weight[..nb_symbols as usize].iter().enumerate() {
            let w = usize::from(w);
            symbols[rank_start[w] as usize] = n as u8;
            rank_start[w] += 1;
        }

        // Weight w covers 2^(w-1) cells with a code of tableLog + 1 - w bits.
        let mut symbol = rank_val[0] as usize;
        let mut u_start = 0usize;
        for w in 1..=table_log {
            let symbol_count = rank_val[w as usize] as usize;
            let length = (1usize << w) >> 1;
            let nb_bits = (table_log + 1 - w) as u8;
            for &byte in &symbols[symbol..symbol + symbol_count] {
                self.dt[u_start..u_start + length].fill(DEltX1 { nb_bits, byte });
                u_start += length;
            }
            symbol += symbol_count;
        }
        Ok(i_size)
    }

    /// HUF_decodeSymbolX1.
    fn decode_symbol(&self, bit_d: &mut BitDStream<'_>) -> u8 {
        let val = bit_d.look_bits_fast(self.table_log) as usize;
        let d = self.dt[val];
        bit_d.skip_bits(u32::from(d.nb_bits));
        d.byte
    }

    /// HUF_decodeStreamX1: fills `dst[p..p_end]` from `bit_d`, four symbols a refill while bits remain.
    fn decode_stream(
        &self,
        dst: &mut [u8],
        mut p: usize,
        p_end: usize,
        bit_d: &mut BitDStream<'_>,
    ) {
        if p_end - p > 3 {
            while bit_d.reload() == BitDStreamStatus::Unfinished && p < p_end - 3 {
                for _ in 0..4 {
                    dst[p] = self.decode_symbol(bit_d);
                    p += 1;
                }
            }
        } else {
            bit_d.reload();
        }
        // The rest needs no refill: a 64-bit container holds them.
        while p < p_end {
            dst[p] = self.decode_symbol(bit_d);
            p += 1;
        }
    }

    /// HUF_decompress1X1_usingDTable_internal: `dst` from the one stream `c_src`.
    pub fn decompress_1x1_using_dtable(&self, dst: &mut [u8], c_src: &[u8]) -> ZstdResult<usize> {
        let mut bit_d = BitDStream::new(c_src)?;
        self.decode_stream(dst, 0, dst.len(), &mut bit_d);
        if !bit_d.end_of_stream() {
            return Err(ErrorCode::CorruptionDetected);
        }
        Ok(dst.len())
    }

    /// HUF_decompress4X1_usingDTable_internal_body: `dst` in four segments from the four streams `c_src`
    /// holds after its jump table.
    pub fn decompress_4x1_using_dtable(&self, dst: &mut [u8], c_src: &[u8]) -> ZstdResult<usize> {
        if c_src.len() < 10 {
            return Err(ErrorCode::CorruptionDetected);
        }
        let dst_size = dst.len();
        if dst_size < 6 {
            return Err(ErrorCode::CorruptionDetected);
        }
        let length1 = read_le16(c_src) as usize;
        let length2 = read_le16(&c_src[2..]) as usize;
        let length3 = read_le16(&c_src[4..]) as usize;
        let length4 = c_src.len().wrapping_sub(length1 + length2 + length3 + 6);
        if length4 > c_src.len() {
            return Err(ErrorCode::CorruptionDetected);
        }
        let istart1 = 6;
        let istart2 = istart1 + length1;
        let istart3 = istart2 + length2;
        let istart4 = istart3 + length3;
        let segment_size = dst_size.div_ceil(4);
        let op_start2 = segment_size;
        let op_start3 = op_start2 + segment_size;
        let op_start4 = op_start3 + segment_size;
        if op_start4 > dst_size {
            return Err(ErrorCode::CorruptionDetected);
        }
        let mut bit_d = [
            BitDStream::new(&c_src[istart1..istart2])?,
            BitDStream::new(&c_src[istart2..istart3])?,
            BitDStream::new(&c_src[istart3..istart4])?,
            BitDStream::new(&c_src[istart4..])?,
        ];
        let mut op = [0, op_start2, op_start3, op_start4];
        let olimit = dst_size as isize - 3;

        // Sixteen symbols a round, four per stream, while every stream refills in full.
        if dst_size - op[3] >= 8 {
            let mut end_signal = true;
            while end_signal && (op[3] as isize) < olimit {
                for _ in 0..4 {
                    for (o, b) in op.iter_mut().zip(bit_d.iter_mut()) {
                        dst[*o] = self.decode_symbol(b);
                        *o += 1;
                    }
                }
                for b in &mut bit_d {
                    end_signal &= b.reload_fast() == BitDStreamStatus::Unfinished;
                }
            }
        }

        if op[0] > op_start2 || op[1] > op_start3 || op[2] > op_start4 {
            return Err(ErrorCode::CorruptionDetected);
        }
        let ends = [op_start2, op_start3, op_start4, dst_size];
        for i in 0..4 {
            self.decode_stream(dst, op[i], ends[i], &mut bit_d[i]);
        }
        if !bit_d.iter().all(BitDStream::end_of_stream) {
            return Err(ErrorCode::CorruptionDetected);
        }
        Ok(dst_size)
    }

    /// HUF_decompress1X1_DCtx_wksp: the tree description and then one stream.
    pub fn decompress_1x1(&mut self, dst: &mut [u8], c_src: &[u8]) -> ZstdResult<usize> {
        let h_size = self.read_dtable_x1(c_src)?;
        if h_size >= c_src.len() {
            return Err(ErrorCode::SrcSizeWrong);
        }
        self.decompress_1x1_using_dtable(dst, &c_src[h_size..])
    }

    /// HUF_decompress4X_hufOnly_wksp, as HUF_FORCE_DECOMPRESS_X1 selects: the tree description and then four
    /// streams.
    pub fn decompress_4x_huf_only(&mut self, dst: &mut [u8], c_src: &[u8]) -> ZstdResult<usize> {
        if dst.is_empty() {
            return Err(ErrorCode::DstSizeTooSmall);
        }
        if c_src.is_empty() {
            return Err(ErrorCode::CorruptionDetected);
        }
        let h_size = self.read_dtable_x1(c_src)?;
        if h_size >= c_src.len() {
            return Err(ErrorCode::SrcSizeWrong);
        }
        self.decompress_4x1_using_dtable(dst, &c_src[h_size..])
    }
}
