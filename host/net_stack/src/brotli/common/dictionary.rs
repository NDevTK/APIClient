//! brotli common/dictionary.h and dictionary.c: the static dictionary (RFC 7932 §8 Static Dictionary, its words
//! in Appendix A Static Dictionary Data).
//!
//! The words are data, embedded at compile time with include_bytes! from dictionary.bin: brotli's
//! c/common/dictionary.bin at the pinned revision, whose 122,784 bytes are the kBrotliDictionaryData array
//! Chromium's dictionary_inc.h compiles in, and whose CRC-32 is the 0x5136cb04 Appendix A states (checked by
//! decode_test's rfc7932_dictionary).

/// The RFC 7932 dictionary, as BrotliDictionary: the words bucketed by length, each bucket holding 2^bits words.
pub struct BrotliDictionary {
    /// The number of bits that index a word of each length; 0 for the lengths that have no words (0..3 and
    /// 25..31).
    pub size_bits_by_length: [u8; 32],
    /// The offset of each length's bucket in `data`: offsets_by_length[i + 1] is offsets_by_length[i] plus
    /// i << size_bits_by_length[i] when that is not 0.
    pub offsets_by_length: [u32; 32],
    pub data: &'static [u8; 122784],
}

/// kBrotliDictionary, BrotliGetDictionary's value.
pub static BROTLI_DICTIONARY: BrotliDictionary = BrotliDictionary {
    size_bits_by_length: [
        0, 0, 0, 0, 10, 10, 11, 11, 10, 10, 10, 10, 10, 9, 9, 8, 7, 7, 8, 7, 7, 6, 6, 5, 5, 0, 0,
        0, 0, 0, 0, 0,
    ],
    offsets_by_length: [
        0, 0, 0, 0, 0, 4096, 9216, 21504, 35840, 44032, 53248, 63488, 74752, 87040, 93696, 100864,
        104704, 106752, 108928, 113536, 115968, 118528, 119872, 121280, 122016, 122784, 122784,
        122784, 122784, 122784, 122784, 122784,
    ],
    data: include_bytes!("dictionary.bin"),
};

/// The shortest and longest word a backward reference past the window can name (SHARED_BROTLI_MIN_ and
/// MAX_DICTIONARY_WORD_LENGTH); a length the RFC 7932 dictionary has no words of fails as a format error.
pub const SHARED_BROTLI_MIN_DICTIONARY_WORD_LENGTH: i32 = 4;
pub const SHARED_BROTLI_MAX_DICTIONARY_WORD_LENGTH: i32 = 31;

/// SHARED_BROTLI_MAX_COMPOUND_DICTS: the most raw prefixes BrotliDecoderAttachDictionary takes.
pub const SHARED_BROTLI_MAX_COMPOUND_DICTS: usize = 15;
