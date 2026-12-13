//! quiche/http2/hpack/varint/hpack_varint_encoder.cc at 0b2bc13f: encodes an HPACK integer (RFC 7541 §5.1
//! Integer Representation).

/// Appends `varint` with its prefix in the low `prefix_length` (1 to 8) bits of the first byte, whose other bits
/// are `high_bits`: 1 to 11 bytes in all.
pub fn encode(high_bits: u8, prefix_length: u8, mut varint: u64, output: &mut Vec<u8>) {
    debug_assert!(
        (1..=8).contains(&prefix_length),
        "prefix_length {prefix_length}"
    );
    // The prefix's bits, all ones when an extension byte follows.
    let prefix_mask = ((1u16 << prefix_length) - 1) as u8;
    debug_assert_eq!(
        0,
        high_bits & prefix_mask,
        "high_bits {high_bits:#04x} overlap the prefix"
    );

    if varint < u64::from(prefix_mask) {
        output.push(high_bits | varint as u8);
        return;
    }

    output.push(high_bits | prefix_mask);
    varint -= u64::from(prefix_mask);
    while varint >= 128 {
        // The next seven bits, with the continuation bit set.
        output.push(0b1000_0000 | (varint % 128) as u8);
        varint >>= 7;
    }
    // The last seven bits, with the continuation bit clear.
    output.push(varint as u8);
}
