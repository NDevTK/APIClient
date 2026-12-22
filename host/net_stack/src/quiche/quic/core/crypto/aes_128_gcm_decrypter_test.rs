//! quiche/quic/core/crypto/aes_128_gcm_decrypter_test.cc at ac027f30, with the vectors quiche selected from
//! NIST's CAVP file gcmDecrypt128.rsp.

use super::aes_128_gcm_decrypter::Aes128GcmDecrypter;
use super::quic_crypter::QuicCrypter;
use super::quic_decrypter::QuicDecrypter;
use crate::quiche::quic::core::quic_data_reader::QuicDataReader;
use crate::quiche::quic::test_tools::quic_test_utils::hex_string_to_bytes;

/// A group of vectors' key, IV, plaintext, AAD and tag lengths, in bits.
struct TestGroupInfo {
    key_len: usize,
    iv_len: usize,
    pt_len: usize,
    aad_len: usize,
    tag_len: usize,
}

/// A vector's strings of hexadecimal digits, which may be empty; `pt` is None when decryption fails.
struct TestVector {
    key: &'static str,
    iv: &'static str,
    ct: &'static str,
    aad: &'static str,
    tag: &'static str,
    pt: Option<&'static str>,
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
        key: "cf063a34d4a9a76c2c86787d3f96db71",
        iv: "113b9785971864c83b01c787",
        ct: "",
        aad: "",
        tag: "72ac8493e3a5228b5d130a69d2510e42",
        pt: Some(""),
    },
    TestVector {
        key: "a49a5e26a2f8cb63d05546c2a62f5343",
        iv: "907763b19b9b4ab6bd4f0281",
        ct: "",
        aad: "",
        tag: "a2be08210d8c470a8df6e8fbd79ec5cf",
        pt: None,
    },
];

const TEST_GROUP_1: &[TestVector] = &[
    TestVector {
        key: "d1f6af919cde85661208bdce0c27cb22",
        iv: "898c6929b435017bf031c3c5",
        ct: "",
        aad: "7c5faa40e636bbc91107e68010c92b9f",
        tag: "ae45f11777540a2caeb128be8092468a",
        pt: None,
    },
    TestVector {
        key: "2370e320d4344208e0ff5683f243b213",
        iv: "04dbb82f044d30831c441228",
        ct: "",
        aad: "d43a8e5089eea0d026c03a85178b27da",
        tag: "2a049c049d25aa95969b451d93c31c6e",
        pt: Some(""),
    },
];

const TEST_GROUP_2: &[TestVector] = &[
    TestVector {
        key: "e98b72a9881a84ca6b76e0f43e68647a",
        iv: "8b23299fde174053f3d652ba",
        ct: "5a3c1cf1985dbb8bed818036fdd5ab42",
        aad: "",
        tag: "23c7ab0f952b7091cd324835043b5eb5",
        pt: Some("28286a321293253c3e0aa2704a278032"),
    },
    TestVector {
        key: "33240636cd3236165f1a553b773e728e",
        iv: "17c4d61493ecdc8f31700b12",
        ct: "47bb7e23f7bdfe05a8091ac90e4f8b2e",
        aad: "",
        tag: "b723c70e931d9785f40fd4ab1d612dc9",
        pt: Some("95695a5b12f2870b9cc5fdc8f218a97d"),
    },
    TestVector {
        key: "5164df856f1e9cac04a79b808dc5be39",
        iv: "e76925d5355e0584ce871b2b",
        ct: "0216c899c88d6e32c958c7e553daa5bc",
        aad: "",
        tag: "a145319896329c96df291f64efbe0e3a",
        pt: None,
    },
];

const TEST_GROUP_3: &[TestVector] = &[
    TestVector {
        key: "af57f42c60c0fc5a09adb81ab86ca1c3",
        iv: "a2dc01871f37025dc0fc9a79",
        ct: "b9a535864f48ea7b6b1367914978f9bfa087d854bb0e269bed8d279d2eea1210e48947338b22f9bad09093276a331e9c79c7f4",
        aad: "41dc38988945fcb44faf2ef72d0061289ef8efd8",
        tag: "4f71e72bde0018f555c5adcce062e005",
        pt: Some(
            "3803a0727eeb0ade441e0ec107161ded2d425ec0d102f21f51bf2cf9947c7ec4aa72795b2f69b041596e8817d0a3c16f8fadeb",
        ),
    },
    TestVector {
        key: "ebc753e5422b377d3cb64b58ffa41b61",
        iv: "2e1821efaced9acf1f241c9b",
        ct: "069567190554e9ab2b50a4e1fbf9c147340a5025fdbd201929834eaf6532325899ccb9f401823e04b05817243d2142a3589878",
        aad: "b9673412fd4f88ba0e920f46dd6438ff791d8eef",
        tag: "534d9234d2351cf30e565de47baece0b",
        pt: Some(
            "39077edb35e9c5a4b1e4c2a6b9bb1fce77f00f5023af40333d6d699014c2bcf4209c18353a18017f5b36bfc00b1f6dcb7ed485",
        ),
    },
    TestVector {
        key: "52bdbbf9cf477f187ec010589cb39d58",
        iv: "d3be36d3393134951d324b31",
        ct: "700188da144fa692cf46e4a8499510a53d90903c967f7f13e8a1bd8151a74adc4fe63e32b992760b3a5f99e9a47838867000a9",
        aad: "93c4fc6a4135f54d640b0c976bf755a06a292c33",
        tag: "8ca4e38aa3dfa6b1d0297021ccf3ea5f",
        pt: None,
    },
];

const TEST_GROUP_4: &[TestVector] = &[
    TestVector {
        key: "da2bb7d581493d692380c77105590201",
        iv: "44aa3e7856ca279d2eb020c6",
        ct: "9290d430c9e89c37f0446dbd620c9a6b34b1274aeb6f911f75867efcf95b6feda69f1af4ee16c761b3c9aeac3da03aa9889c88",
        aad: "4cd171b23bddb3a53cdf959d5c1710b481eb3785a90eb20a2345ee00d0bb7868c367ab12e6f4dd1dee72af4eee1d197777d1d6499cc541f34edbf45cda6ef90b3c024f9272d72ec1909fb8fba7db88a4d6f7d3d925980f9f9f72",
        tag: "9e3ac938d3eb0cadd6f5c9e35d22ba38",
        pt: Some(
            "9bbf4c1a2742f6ac80cb4e8a052e4a8f4f07c43602361355b717381edf9fabd4cb7e3ad65dbd1378b196ac270588dd0621f642",
        ),
    },
    TestVector {
        key: "d74e4958717a9d5c0e235b76a926cae8",
        iv: "0b7471141e0c70b1995fd7b1",
        ct: "e701c57d2330bf066f9ff8cf3ca4343cafe4894651cd199bdaaa681ba486b4a65c5a22b0f1420be29ea547d42c713bc6af66aa",
        aad: "4a42b7aae8c245c6f1598a395316e4b8484dbd6e64648d5e302021b1d3fa0a38f46e22bd9c8080b863dc0016482538a8562a4bd0ba84edbe2697c76fd039527ac179ec5506cf34a6039312774cedebf4961f3978b14a26509f96",
        tag: "e192c23cb036f0b31592989119eed55d",
        pt: Some(
            "840d9fb95e32559fb3602e48590280a172ca36d9b49ab69510f5bd552bfab7a306f85ff0a34bc305b88b804c60b90add594a17",
        ),
    },
    TestVector {
        key: "1986310c725ac94ecfe6422e75fc3ee7",
        iv: "93ec4214fa8e6dc4e3afc775",
        ct: "b178ec72f85a311ac4168f42a4b2c23113fbea4b85f4b9dabb74e143eb1b8b0a361e0243edfd365b90d5b325950df0ada058f9",
        aad: "e80b88e62c49c958b5e0b8b54f532d9ff6aa84c8a40132e93e55b59fc24e8decf28463139f155d1e8ce4ee76aaeefcd245baa0fc519f83a5fb9ad9aa40c4b21126013f576c4272c2cb136c8fd091cc4539877a5d1e72d607f960",
        tag: "8b347853f11d75e81e8a95010be81f17",
        pt: None,
    },
];

const TEST_GROUP_5: &[TestVector] = &[
    TestVector {
        key: "387218b246c1a8257748b56980e50c94",
        iv: "dd7e014198672be39f95b69d",
        ct: "cdba9e73eaf3d38eceb2b04a8d",
        aad: "",
        tag: "ecf90f4a47c9c626d6fb2c765d201556",
        pt: Some("48f5b426baca03064554cc2b30"),
    },
    TestVector {
        key: "294de463721e359863887c820524b3d4",
        iv: "3338b35c9d57a5d28190e8c9",
        ct: "2f46634e74b8e4c89812ac83b9",
        aad: "",
        tag: "dabd506764e68b82a7e720aa18da0abe",
        pt: Some("46a2e55c8e264df211bd112685"),
    },
    TestVector {
        key: "28ead7fd2179e0d12aa6d5d88c58c2dc",
        iv: "5055347f18b4d5add0ae5c41",
        ct: "142d8210c3fb84774cdbd0447a",
        aad: "",
        tag: "5fd321d9cdb01952dc85f034736c2a7d",
        pt: Some("3b95b981086ee73cc4d0cc1422"),
    },
    TestVector {
        key: "7d7b6c988137b8d470c57bf674a09c87",
        iv: "9edf2aa970d016ac962e1fd8",
        ct: "a85b66c3cb5eab91d5bdc8bc0e",
        aad: "",
        tag: "dc054efc01f3afd21d9c2484819f569a",
        pt: None,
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

/// DecryptWithNonce: `ciphertext` opened by `decrypter` with `nonce` as its IV and packet number 0.
fn decrypt_with_nonce(
    decrypter: &mut Aes128GcmDecrypter,
    nonce: &[u8],
    associated_data: &[u8],
    ciphertext: &[u8],
) -> Option<Vec<u8>> {
    decrypter.set_iv(nonce);
    let mut output = vec![0u8; ciphertext.len()];
    let output_length = decrypter.decrypt_packet(0, associated_data, ciphertext, &mut output)?;
    output.truncate(output_length);
    Some(output)
}

#[test]
fn decrypt() {
    for (i, (test_vectors, test_info)) in TEST_GROUP_ARRAY.iter().zip(&TEST_GROUP_INFO).enumerate()
    {
        for (j, test_vector) in test_vectors.iter().enumerate() {
            let key = hex_string_to_bytes(test_vector.key);
            let iv = hex_string_to_bytes(test_vector.iv);
            let ct = hex_string_to_bytes(test_vector.ct);
            let aad = hex_string_to_bytes(test_vector.aad);
            let tag = hex_string_to_bytes(test_vector.tag);
            let pt = test_vector.pt.map(hex_string_to_bytes);

            // The vector's lengths look sane; test_info's are in bits.
            assert_eq!(test_info.key_len, key.len() * 8, "{i} {j}");
            assert_eq!(test_info.iv_len, iv.len() * 8, "{i} {j}");
            assert_eq!(test_info.pt_len, ct.len() * 8, "{i} {j}");
            assert_eq!(test_info.aad_len, aad.len() * 8, "{i} {j}");
            assert_eq!(test_info.tag_len, tag.len() * 8, "{i} {j}");
            if let Some(pt) = &pt {
                assert_eq!(test_info.pt_len, pt.len() * 8, "{i} {j}");
            }
            let ciphertext = [ct, tag].concat();

            let mut decrypter = Aes128GcmDecrypter::new();
            assert!(decrypter.set_key(&key));
            let decrypted = decrypt_with_nonce(&mut decrypter, &iv, &aad, &ciphertext);
            assert_eq!(pt, decrypted, "plaintext {i} {j}");
        }
    }
}

#[test]
fn generate_header_protection_mask() {
    let mut decrypter = Aes128GcmDecrypter::new();
    let key = hex_string_to_bytes("d9132370cb18476ab833649cf080d970");
    let sample = hex_string_to_bytes("d1d7998068517adb769b48b924a32c47");
    let expected_mask = hex_string_to_bytes("b132c37d6164da4ea4dc9b763aceec27");
    let mut sample_reader = QuicDataReader::new(&sample);
    assert!(decrypter.set_header_protection_key(&key));
    let mask = decrypter.generate_header_protection_mask(&mut sample_reader);
    assert_eq!(expected_mask, mask, "header protection mask");
}
