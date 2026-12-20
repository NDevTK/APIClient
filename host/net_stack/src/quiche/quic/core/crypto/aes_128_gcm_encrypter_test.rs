//! quiche/quic/core/crypto/aes_128_gcm_encrypter_test.cc at 0b2bc13f, with the vectors quiche selected from
//! NIST's CAVP file gcmEncryptExtIV128.rsp.

use super::aes_128_gcm_encrypter::Aes128GcmEncrypter;
use super::quic_crypter::QuicCrypter;
use super::quic_encrypter::QuicEncrypter;
use crate::quiche::quic::test_tools::quic_test_utils::hex_string_to_bytes;

/// A group of vectors' key, IV, plaintext, AAD and tag lengths, in bits.
struct TestGroupInfo {
    key_len: usize,
    iv_len: usize,
    pt_len: usize,
    aad_len: usize,
    tag_len: usize,
}

/// A vector's six strings of hexadecimal digits, which may be empty.
struct TestVector {
    key: &'static str,
    iv: &'static str,
    pt: &'static str,
    aad: &'static str,
    ct: &'static str,
    tag: &'static str,
}

const TEST_GROUP_INFO: [TestGroupInfo; 6] = [
    TestGroupInfo {
        key_len: 128,
        iv_len: 96,
        pt_len: 0,
        aad_len: 0,
        tag_len: 128,
    },
    TestGroupInfo {
        key_len: 128,
        iv_len: 96,
        pt_len: 0,
        aad_len: 128,
        tag_len: 128,
    },
    TestGroupInfo {
        key_len: 128,
        iv_len: 96,
        pt_len: 128,
        aad_len: 0,
        tag_len: 128,
    },
    TestGroupInfo {
        key_len: 128,
        iv_len: 96,
        pt_len: 408,
        aad_len: 160,
        tag_len: 128,
    },
    TestGroupInfo {
        key_len: 128,
        iv_len: 96,
        pt_len: 408,
        aad_len: 720,
        tag_len: 128,
    },
    TestGroupInfo {
        key_len: 128,
        iv_len: 96,
        pt_len: 104,
        aad_len: 0,
        tag_len: 128,
    },
];

const TEST_GROUP_0: &[TestVector] = &[
    TestVector {
        key: "11754cd72aec309bf52f7687212e8957",
        iv: "3c819d9a9bed087615030b65",
        pt: "",
        aad: "",
        ct: "",
        tag: "250327c674aaf477aef2675748cf6971",
    },
    TestVector {
        key: "ca47248ac0b6f8372a97ac43508308ed",
        iv: "ffd2b598feabc9019262d2be",
        pt: "",
        aad: "",
        ct: "",
        tag: "60d20404af527d248d893ae495707d1a",
    },
];

const TEST_GROUP_1: &[TestVector] = &[
    TestVector {
        key: "77be63708971c4e240d1cb79e8d77feb",
        iv: "e0e00f19fed7ba0136a797f3",
        pt: "",
        aad: "7a43ec1d9c0a5a78a0b16533a6213cab",
        ct: "",
        tag: "209fcc8d3675ed938e9c7166709dd946",
    },
    TestVector {
        key: "7680c5d3ca6154758e510f4d25b98820",
        iv: "f8f105f9c3df4965780321f8",
        pt: "",
        aad: "c94c410194c765e3dcc7964379758ed3",
        ct: "",
        tag: "94dca8edfcf90bb74b153c8d48a17930",
    },
];

const TEST_GROUP_2: &[TestVector] = &[
    TestVector {
        key: "7fddb57453c241d03efbed3ac44e371c",
        iv: "ee283a3fc75575e33efd4887",
        pt: "d5de42b461646c255c87bd2962d3b9a2",
        aad: "",
        ct: "2ccda4a5415cb91e135c2a0f78c9b2fd",
        tag: "b36d1df9b9d5e596f83e8b7f52971cb3",
    },
    TestVector {
        key: "ab72c77b97cb5fe9a382d9fe81ffdbed",
        iv: "54cc7dc2c37ec006bcc6d1da",
        pt: "007c5e5b3e59df24a7c355584fc1518d",
        aad: "",
        ct: "0e1bde206a07a9c2c1b65300f8c64997",
        tag: "2b4401346697138c7a4891ee59867d0c",
    },
];

const TEST_GROUP_3: &[TestVector] = &[
    TestVector {
        key: "fe47fcce5fc32665d2ae399e4eec72ba",
        iv: "5adb9609dbaeb58cbd6e7275",
        pt: "7c0e88c88899a779228465074797cd4c2e1498d259b54390b85e3eef1c02df60e743f1b840382c4bccaf3bafb4ca8429bea063",
        aad: "88319d6e1d3ffa5f987199166c8a9b56c2aeba5a",
        ct: "98f4826f05a265e6dd2be82db241c0fbbbf9ffb1c173aa83964b7cf5393043736365253ddbc5db8778371495da76d269e5db3e",
        tag: "291ef1982e4defedaa2249f898556b47",
    },
    TestVector {
        key: "ec0c2ba17aa95cd6afffe949da9cc3a8",
        iv: "296bce5b50b7d66096d627ef",
        pt: "b85b3753535b825cbe5f632c0b843c741351f18aa484281aebec2f45bb9eea2d79d987b764b9611f6c0f8641843d5d58f3a242",
        aad: "f8d00f05d22bf68599bcdeb131292ad6e2df5d14",
        ct: "a7443d31c26bdf2a1c945e29ee4bd344a99cfaf3aa71f8b3f191f83c2adfc7a07162995506fde6309ffc19e716eddf1a828c5a",
        tag: "890147971946b627c40016da1ecf3e77",
    },
];

const TEST_GROUP_4: &[TestVector] = &[
    TestVector {
        key: "2c1f21cf0f6fb3661943155c3e3d8492",
        iv: "23cb5ff362e22426984d1907",
        pt: "42f758836986954db44bf37c6ef5e4ac0adaf38f27252a1b82d02ea949c8a1a2dbc0d68b5615ba7c1220ff6510e259f06655d8",
        aad: "5d3624879d35e46849953e45a32a624d6a6c536ed9857c613b572b0333e701557a713e3f010ecdf9a6bd6c9e3e44b065208645aff4aabee611b391528514170084ccf587177f4488f33cfb5e979e42b6e1cfc0a60238982a7aec",
        ct: "81824f0e0d523db30d3da369fdc0d60894c7a0a20646dd015073ad2732bd989b14a222b6ad57af43e1895df9dca2a5344a62cc",
        tag: "57a3ee28136e94c74838997ae9823f3a",
    },
    TestVector {
        key: "d9f7d2411091f947b4d6f1e2d1f0fb2e",
        iv: "e1934f5db57cc983e6b180e7",
        pt: "73ed042327f70fe9c572a61545eda8b2a0c6e1d6c291ef19248e973aee6c312012f490c2c6f6166f4a59431e182663fcaea05a",
        aad: "0a8a18a7150e940c3d87b38e73baee9a5c049ee21795663e264b694a949822b639092d0e67015e86363583fcf0ca645af9f43375f05fdb4ce84f411dcbca73c2220dea03a20115d2e51398344b16bee1ed7c499b353d6c597af8",
        ct: "aaadbd5c92e9151ce3db7210b8714126b73e43436d242677afa50384f2149b831f1d573c7891c2a91fbc48db29967ec9542b23",
        tag: "21b51ca862cb637cdd03b99a0f93b134",
    },
];

const TEST_GROUP_5: &[TestVector] = &[
    TestVector {
        key: "fe9bb47deb3a61e423c2231841cfd1fb",
        iv: "4d328eb776f500a2f7fb47aa",
        pt: "f1cc3818e421876bb6b8bbd6c9",
        aad: "",
        ct: "b88c5c1977b35b517b0aeae967",
        tag: "43fd4727fe5cdb4b5b42818dea7ef8c9",
    },
    TestVector {
        key: "6703df3701a7f54911ca72e24dca046a",
        iv: "12823ab601c350ea4bc2488c",
        pt: "793cd125b0b84a043e3ac67717",
        aad: "",
        ct: "b2051c80014f42f08735a7b0cd",
        tag: "38e6bcd29962e5f2c13626b85a877101",
    },
];

const TEST_GROUP_ARRAY: [&[TestVector]; 6] = [
    TEST_GROUP_0,
    TEST_GROUP_1,
    TEST_GROUP_2,
    TEST_GROUP_3,
    TEST_GROUP_4,
    TEST_GROUP_5,
];

/// EncryptWithNonce: `plaintext` sealed by `encrypter` with `nonce`, its tag after it.
fn encrypt_with_nonce(
    encrypter: &Aes128GcmEncrypter,
    nonce: &[u8],
    associated_data: &[u8],
    plaintext: &[u8],
) -> Option<Vec<u8>> {
    let mut ciphertext = plaintext.to_vec();
    ciphertext.resize(encrypter.get_ciphertext_size(plaintext.len()), 0);
    encrypter
        .0
        .aead
        .encrypt(
            nonce.try_into().ok()?,
            associated_data,
            plaintext.len(),
            &mut ciphertext,
        )
        .then_some(ciphertext)
}

#[test]
fn encrypt() {
    for (i, (test_vectors, test_info)) in TEST_GROUP_ARRAY.iter().zip(&TEST_GROUP_INFO).enumerate()
    {
        for (j, test_vector) in test_vectors.iter().enumerate() {
            let key = hex_string_to_bytes(test_vector.key);
            let iv = hex_string_to_bytes(test_vector.iv);
            let pt = hex_string_to_bytes(test_vector.pt);
            let aad = hex_string_to_bytes(test_vector.aad);
            let ct = hex_string_to_bytes(test_vector.ct);
            let tag = hex_string_to_bytes(test_vector.tag);

            // The vector's lengths look sane; test_info's are in bits.
            assert_eq!(test_info.key_len, key.len() * 8, "{i} {j}");
            assert_eq!(test_info.iv_len, iv.len() * 8, "{i} {j}");
            assert_eq!(test_info.pt_len, pt.len() * 8, "{i} {j}");
            assert_eq!(test_info.aad_len, aad.len() * 8, "{i} {j}");
            assert_eq!(test_info.pt_len, ct.len() * 8, "{i} {j}");
            assert_eq!(test_info.tag_len, tag.len() * 8, "{i} {j}");

            let mut encrypter = Aes128GcmEncrypter::new();
            assert!(encrypter.set_key(&key));
            let encrypted =
                encrypt_with_nonce(&encrypter, &iv, &aad, &pt).expect("the vector encrypts");
            assert_eq!(ct.len() + tag.len(), encrypted.len());
            assert_eq!(ct, encrypted[..ct.len()], "ciphertext {i} {j}");
            assert_eq!(tag, encrypted[ct.len()..], "authentication tag {i} {j}");
        }
    }
}

#[test]
fn encrypt_packet() {
    let key = hex_string_to_bytes("d95a145250826c25a77b6a84fd4d34fc");
    let iv = hex_string_to_bytes("50c4431ebb18283448e276e2");
    let aad = hex_string_to_bytes("875d49f64a70c9cbe713278f44ff000005");
    let pt = hex_string_to_bytes("aa0003a250bd000000000001");
    let ct = hex_string_to_bytes("7dd4708b989ee7d38a013e3656e9b37beefd05808fe1ab41e3b4f2c0");
    let packet_num = 0x13278f44;

    let mut out = pt.clone();
    out.resize(ct.len(), 0);
    let mut encrypter = Aes128GcmEncrypter::new();
    assert!(encrypter.set_key(&key));
    assert!(encrypter.set_iv(&iv));
    let out_size = encrypter
        .encrypt_packet(packet_num, &aad, pt.len(), &mut out)
        .expect("the packet encrypts");
    assert_eq!(out_size, out.len());
    assert_eq!(ct, out, "ciphertext");
}

#[test]
fn get_max_plaintext_size() {
    let encrypter = Aes128GcmEncrypter::new();
    assert_eq!(1000, encrypter.get_max_plaintext_size(1016));
    assert_eq!(100, encrypter.get_max_plaintext_size(116));
    assert_eq!(10, encrypter.get_max_plaintext_size(26));
}

#[test]
fn get_ciphertext_size() {
    let encrypter = Aes128GcmEncrypter::new();
    assert_eq!(1016, encrypter.get_ciphertext_size(1000));
    assert_eq!(116, encrypter.get_ciphertext_size(100));
    assert_eq!(26, encrypter.get_ciphertext_size(10));
}

#[test]
fn generate_header_protection_mask() {
    let mut encrypter = Aes128GcmEncrypter::new();
    let key = hex_string_to_bytes("d9132370cb18476ab833649cf080d970");
    let sample = hex_string_to_bytes("d1d7998068517adb769b48b924a32c47");
    let expected_mask = hex_string_to_bytes("b132c37d6164da4ea4dc9b763aceec27");
    assert!(encrypter.set_header_protection_key(&key));
    let mask = encrypter.generate_header_protection_mask(&sample);
    assert_eq!(expected_mask, mask, "header protection mask");
}
