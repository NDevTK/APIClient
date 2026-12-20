//! zstd's common/entropy_common.c: the FSE table description (RFC 8878 §4.1.1 FSE Table Description) and the
//! Huffman tree description's weights (§4.2.1 Huffman Tree Description).

use super::fse_decompress::fse_decompress_wksp;
use super::zstd_internal::{highbit32, read_le32};
use crate::third_party::zstd::{ErrorCode, ZstdResult};

/// FSE_MIN_TABLELOG and FSE_TABLELOG_ABSOLUTE_MAX.
pub const FSE_MIN_TABLELOG: u32 = 5;
pub const FSE_TABLELOG_ABSOLUTE_MAX: u32 = 15;

/// HUF_TABLELOG_MAX and HUF_SYMBOLVALUE_MAX.
pub const HUF_TABLELOG_MAX: u32 = 12;
pub const HUF_SYMBOLVALUE_MAX: usize = 255;

/// FSE_readNCount: reads the normalized counts `src` starts with into `normalized_counter` (`*max_sv` + 1
/// entries, the largest symbol allowed) and answers the bytes read. `*max_sv` becomes the largest symbol read
/// and `*table_log` the accuracy log.
pub fn fse_read_ncount(
    normalized_counter: &mut [i16],
    max_sv: &mut u32,
    table_log: &mut u32,
    src: &[u8],
) -> ZstdResult<usize> {
    if src.len() < 8 {
        // The body reads four-byte words; a short description is read from a zero-padded copy.
        let mut buffer = [0u8; 8];
        buffer[..src.len()].copy_from_slice(src);
        let count_size = fse_read_ncount(normalized_counter, max_sv, table_log, &buffer)?;
        if count_size > src.len() {
            return Err(ErrorCode::CorruptionDetected);
        }
        return Ok(count_size);
    }
    let iend = src.len();
    let mut ip = 0usize;
    let mut charnum = 0u32;
    let max_sv1 = *max_sv + 1;
    let mut previous0 = false;

    normalized_counter[..max_sv1 as usize].fill(0);
    let mut bit_stream = read_le32(src);
    let mut nb_bits = (bit_stream & 0xF) + FSE_MIN_TABLELOG;
    if nb_bits > FSE_TABLELOG_ABSOLUTE_MAX {
        return Err(ErrorCode::TableLogTooLarge);
    }
    bit_stream >>= 4;
    let mut bit_count: i32 = 4;
    *table_log = nb_bits;
    let mut remaining: i32 = (1 << nb_bits) + 1;
    let mut threshold: i32 = 1 << nb_bits;
    nb_bits += 1;

    // Moves `ip` by the whole bytes of `bit_count`, never closer than four bytes to the end, and reloads.
    let advance = |ip: &mut usize, bit_count: &mut i32| -> u32 {
        if *ip + 7 <= iend || *ip + (*bit_count >> 3) as usize + 4 <= iend {
            *ip += (*bit_count >> 3) as usize;
            *bit_count &= 7;
        } else {
            *bit_count -= 8 * (iend - 4 - *ip) as i32;
            *bit_count &= 31;
            *ip = iend - 4;
        }
        read_le32(&src[*ip..]) >> *bit_count
    };

    loop {
        if previous0 {
            // Each 0b11 repeat code is three more zero-count symbols.
            let mut repeats = ((!bit_stream) | 0x8000_0000).trailing_zeros() >> 1;
            while repeats >= 12 {
                charnum += 3 * 12;
                if ip + 7 <= iend {
                    ip += 3;
                } else {
                    bit_count -= 8 * (iend as i32 - 7 - ip as i32);
                    bit_count &= 31;
                    ip = iend - 4;
                }
                bit_stream = read_le32(&src[ip..]) >> bit_count;
                repeats = ((!bit_stream) | 0x8000_0000).trailing_zeros() >> 1;
            }
            charnum += 3 * repeats;
            bit_stream >>= 2 * repeats;
            bit_count += 2 * repeats as i32;
            // The final repeat code, which is not 0b11.
            debug_assert!(bit_stream & 3 < 3, "a repeat run ends below 0b11");
            charnum += bit_stream & 3;
            bit_count += 2;
            if charnum >= max_sv1 {
                break;
            }
            bit_stream = advance(&mut ip, &mut bit_count);
        }
        let max = (2 * threshold - 1) - remaining;
        let mut count: i32;
        if ((bit_stream & (threshold - 1) as u32) as i32) < max {
            count = (bit_stream & (threshold - 1) as u32) as i32;
            bit_count += nb_bits as i32 - 1;
        } else {
            count = (bit_stream & (2 * threshold - 1) as u32) as i32;
            if count >= threshold {
                count -= max;
            }
            bit_count += nb_bits as i32;
        }
        // The stored value is the count plus one; -1 is a "less than 1" probability.
        count -= 1;
        if count >= 0 {
            remaining -= count;
        } else {
            debug_assert_eq!(count, -1, "a count below -1");
            remaining += count;
        }
        normalized_counter[charnum as usize] = count as i16;
        charnum += 1;
        previous0 = count == 0;

        debug_assert!(threshold > 1, "a threshold of {threshold}");
        if remaining < threshold {
            if remaining <= 1 {
                break;
            }
            nb_bits = highbit32(remaining as u32) + 1;
            threshold = 1 << (nb_bits - 1);
        }
        if charnum >= max_sv1 {
            break;
        }
        bit_stream = advance(&mut ip, &mut bit_count);
    }
    if remaining != 1 {
        return Err(ErrorCode::CorruptionDetected);
    }
    // Only possible with too many zeros.
    if charnum > max_sv1 {
        return Err(ErrorCode::MaxSymbolValueTooSmall);
    }
    if bit_count > 32 {
        return Err(ErrorCode::CorruptionDetected);
    }
    *max_sv = charnum - 1;
    ip += ((bit_count + 7) >> 3) as usize;
    Ok(ip)
}

/// HUF_READ_STATS_WORKSPACE_SIZE: FSE_DECOMPRESS_WKSP_SIZE_U32(6, HUF_TABLELOG_MAX - 1) words, the room the
/// weights' FSE decoding is given, which bounds the descriptions it accepts.
pub const HUF_READ_STATS_WORKSPACE_SIZE: usize = 219 * 4;

/// HUF_readStats_wksp: reads the Huffman weights `src` starts with into `huff_weight` (its length is
/// hwSize), the last weight implied, and counts them by weight in `rank_stats`. Answers the bytes read, the
/// number of symbols and the table log.
pub fn huf_read_stats(
    huff_weight: &mut [u8],
    rank_stats: &mut [u32; HUF_TABLELOG_MAX as usize + 1],
    src: &[u8],
) -> ZstdResult<(usize, u32, u32)> {
    let hw_size = huff_weight.len();
    if src.is_empty() {
        return Err(ErrorCode::SrcSizeWrong);
    }
    let mut i_size = usize::from(src[0]);
    let o_size;
    if i_size >= 128 {
        // Weights stored directly, four bits each.
        o_size = i_size - 127;
        i_size = o_size.div_ceil(2);
        if i_size + 1 > src.len() {
            return Err(ErrorCode::SrcSizeWrong);
        }
        if o_size >= hw_size {
            return Err(ErrorCode::CorruptionDetected);
        }
        let ip = &src[1..];
        for n in (0..o_size).step_by(2) {
            huff_weight[n] = ip[n / 2] >> 4;
            huff_weight[n + 1] = ip[n / 2] & 15;
        }
    } else {
        // Weights compressed with FSE; at most hwSize - 1 are decoded, as the last is implied.
        if i_size + 1 > src.len() {
            return Err(ErrorCode::SrcSizeWrong);
        }
        o_size = fse_decompress_wksp(
            &mut huff_weight[..hw_size - 1],
            &src[1..1 + i_size],
            6,
            HUF_READ_STATS_WORKSPACE_SIZE,
        )?;
    }

    rank_stats.fill(0);
    let mut weight_total = 0u32;
    for &w in &huff_weight[..o_size] {
        if u32::from(w) > HUF_TABLELOG_MAX {
            return Err(ErrorCode::CorruptionDetected);
        }
        rank_stats[usize::from(w)] += 1;
        weight_total += (1 << w) >> 1;
    }
    if weight_total == 0 {
        return Err(ErrorCode::CorruptionDetected);
    }

    // The last weight is what brings the total to a power of 2.
    let table_log = highbit32(weight_total) + 1;
    if table_log > HUF_TABLELOG_MAX {
        return Err(ErrorCode::CorruptionDetected);
    }
    let rest = (1u32 << table_log) - weight_total;
    let verif = 1u32 << highbit32(rest);
    let last_weight = highbit32(rest) + 1;
    if verif != rest {
        return Err(ErrorCode::CorruptionDetected);
    }
    huff_weight[o_size] = last_weight as u8;
    rank_stats[last_weight as usize] += 1;

    // A tree has an even number, at least 2, of the longest codes.
    if rank_stats[1] < 2 || rank_stats[1] & 1 != 0 {
        return Err(ErrorCode::CorruptionDetected);
    }
    Ok((i_size + 1, o_size as u32 + 1, table_log))
}
