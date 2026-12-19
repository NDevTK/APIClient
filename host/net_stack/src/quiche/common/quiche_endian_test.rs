//! quiche/common/quiche_endian_test.cc at 0b2bc13f, case for case.

use super::quiche_endian::QuicheEndian;

const K16_BIT_TEST_DATA: u16 = 0xaabb;
const K16_BIT_SWAPPED_TEST_DATA: u16 = 0xbbaa;
const K32_BIT_TEST_DATA: u32 = 0xaabb_ccdd;
const K32_BIT_SWAPPED_TEST_DATA: u32 = 0xddcc_bbaa;
const K64_BIT_TEST_DATA: u64 = 0xaabb_ccdd_4433_2211;
const K64_BIT_SWAPPED_TEST_DATA: u64 = 0x1122_3344_ddcc_bbaa;

#[test]
fn portable() {
    assert_eq!(
        K16_BIT_SWAPPED_TEST_DATA,
        QuicheEndian::portable_byte_swap(K16_BIT_TEST_DATA)
    );
    assert_eq!(
        K32_BIT_SWAPPED_TEST_DATA,
        QuicheEndian::portable_byte_swap(K32_BIT_TEST_DATA)
    );
    assert_eq!(
        K64_BIT_SWAPPED_TEST_DATA,
        QuicheEndian::portable_byte_swap(K64_BIT_TEST_DATA)
    );
}

// The host is little endian on every target the tests run on, so host-to-network is a swap.
#[test]
fn host_to_net() {
    assert_eq!(
        K16_BIT_SWAPPED_TEST_DATA,
        QuicheEndian::host_to_net16(K16_BIT_TEST_DATA)
    );
    assert_eq!(
        K32_BIT_SWAPPED_TEST_DATA,
        QuicheEndian::host_to_net32(K32_BIT_TEST_DATA)
    );
    assert_eq!(
        K64_BIT_SWAPPED_TEST_DATA,
        QuicheEndian::host_to_net64(K64_BIT_TEST_DATA)
    );
}

#[test]
fn net_to_host() {
    assert_eq!(
        K16_BIT_TEST_DATA,
        QuicheEndian::net_to_host16(K16_BIT_SWAPPED_TEST_DATA)
    );
    assert_eq!(
        K32_BIT_TEST_DATA,
        QuicheEndian::net_to_host32(K32_BIT_SWAPPED_TEST_DATA)
    );
    assert_eq!(
        K64_BIT_TEST_DATA,
        QuicheEndian::net_to_host64(K64_BIT_SWAPPED_TEST_DATA)
    );
}
