//! BoringSSL pki/ip_util.cc: the netmask checks name constraints' iPAddress ranges use (RFC 5280 §4.2.1.10).

pub const IPV4_ADDRESS_SIZE: usize = 4;
pub const IPV6_ADDRESS_SIZE: usize = 16;

/// IsValidNetmask: whether `mask` is the length of an IPv4 or IPv6 address and is some ones followed by some
/// zeros.
pub fn is_valid_netmask(mask: &[u8]) -> bool {
    if mask.len() != IPV4_ADDRESS_SIZE && mask.len() != IPV6_ADDRESS_SIZE {
        return false;
    }
    match mask.iter().position(|&b| b != 0xff) {
        None => true,
        Some(i) => {
            // Ones then zeros within the byte, so its complement is zeros then ones; every later byte is zero.
            let inv = !mask[i];
            inv & inv.wrapping_add(1) == 0 && mask[i + 1..].iter().all(|&b| b == 0)
        }
    }
}

/// IPAddressMatchesWithNetmask: whether `addr1` and `addr2` are equal under `mask`, all three the same length.
pub fn ip_address_matches_with_netmask(addr1: &[u8], addr2: &[u8], mask: &[u8]) -> bool {
    addr1.len() == addr2.len()
        && addr1.len() == mask.len()
        && addr1
            .iter()
            .zip(addr2)
            .zip(mask)
            .all(|((a, b), m)| a & m == b & m)
}

/// pki/ip_util_unittest.cc at b780f192, case for case.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_valid_netmask_cases() {
        assert!(!is_valid_netmask(&[0xff, 0xff, 0xff]));
        assert!(is_valid_netmask(&[0; 4]));
        assert!(is_valid_netmask(&[0; 16]));
        for len in [4, 16] {
            for i in 0..len {
                for shift in 0..8 {
                    let mut addr = vec![0u8; len];
                    addr[..i].fill(0xff);
                    addr[i] = 0xff << shift;
                    assert!(is_valid_netmask(&addr), "{addr:02x?}");
                }
            }
        }
        let v6 = |head: &[u8], last: u8| {
            let mut a = [0u8; 16];
            a[..head.len()].copy_from_slice(head);
            a[15] = last;
            a
        };
        assert!(!is_valid_netmask(&[0xff, 0xff, 0x81, 0x00]));
        assert!(!is_valid_netmask(&v6(&[0xff, 0xff, 0x81], 0)));
        assert!(!is_valid_netmask(&[0xff, 0xff, 0x80, 0x01]));
        assert!(!is_valid_netmask(&v6(&[0xff, 0xff, 0x80], 1)));
        assert!(!is_valid_netmask(&[0x00, 0xff, 0x80, 0x00]));
        assert!(!is_valid_netmask(&v6(&[0x00, 0xff, 0x80], 1)));
    }

    #[test]
    fn ip_address_matches_with_netmask_cases() {
        let addr1 = [1, 2, 3, 4];
        let m = ip_address_matches_with_netmask;
        assert!(m(&addr1, &addr1, &[0; 4]));
        assert!(m(&addr1, &[255, 254, 253, 252], &[0; 4]));

        let all = [0xff; 4];
        assert!(m(&addr1, &addr1, &all));
        assert!(!m(&addr1, &[255, 254, 253, 252], &all));
        assert!(!m(&addr1, &[1, 2, 3, 5], &all));

        let mask = [0xff, 0xff, 0x80, 0x00];
        assert!(m(&addr1, &addr1, &mask));
        assert!(m(&addr1, &[1, 2, 0x7f, 0xff], &mask));
        assert!(!m(&addr1, &[2, 2, 3, 4], &mask));
    }
}
