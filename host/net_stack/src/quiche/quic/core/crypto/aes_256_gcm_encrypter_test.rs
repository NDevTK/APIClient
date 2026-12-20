//! quiche/quic/core/crypto/aes_256_gcm_encrypter_test.cc at 0b2bc13f, with the vectors quiche selected from
//! NIST's CAVP file gcmEncryptExtIV256.rsp.

use super::aes_256_gcm_encrypter::Aes256GcmEncrypter;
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
        key_len: 256,
        iv_len: 96,
        pt_len: 0,
        aad_len: 0,
        tag_len: 128,
    },
    TestGroupInfo {
        key_len: 256,
        iv_len: 96,
        pt_len: 0,
        aad_len: 128,
        tag_len: 128,
    },
    TestGroupInfo {
        key_len: 256,
        iv_len: 96,
        pt_len: 128,
        aad_len: 0,
        tag_len: 128,
    },
    TestGroupInfo {
        key_len: 256,
        iv_len: 96,
        pt_len: 408,
        aad_len: 160,
        tag_len: 128,
    },
    TestGroupInfo {
        key_len: 256,
        iv_len: 96,
        pt_len: 408,
        aad_len: 720,
        tag_len: 128,
    },
    TestGroupInfo {
        key_len: 256,
        iv_len: 96,
        pt_len: 104,
        aad_len: 0,
        tag_len: 128,
    },
];

const TEST_GROUP_0: &[TestVector] = &[
    TestVector {
        key: "b52c505a37d78eda5dd34f20c22540ea1b58963cf8e5bf8ffa85f9f2492505b4",
        iv: "516c33929df5a3284ff463d7",
        pt: "",
        aad: "",
        ct: "",
        tag: "bdc1ac884d332457a1d2664f168c76f0",
    },
    TestVector {
        key: "5fe0861cdc2690ce69b3658c7f26f8458eec1c9243c5ba0845305d897e96ca0f",
        iv: "770ac1a5a3d476d5d96944a1",
        pt: "",
        aad: "",
        ct: "",
        tag: "196d691e1047093ca4b3d2ef4baba216",
    },
];

const TEST_GROUP_1: &[TestVector] = &[
    TestVector {
        key: "78dc4e0aaf52d935c3c01eea57428f00ca1fd475f5da86a49c8dd73d68c8e223",
        iv: "d79cf22d504cc793c3fb6c8a",
        pt: "",
        aad: "b96baa8c1c75a671bfb2d08d06be5f36",
        ct: "",
        tag: "3e5d486aa2e30b22e040b85723a06e76",
    },
    TestVector {
        key: "4457ff33683cca6ca493878bdc00373893a9763412eef8cddb54f91318e0da88",
        iv: "699d1f29d7b8c55300bb1fd2",
        pt: "",
        aad: "6749daeea367d0e9809e2dc2f309e6e3",
        ct: "",
        tag: "d60c74d2517fde4a74e0cd4709ed43a9",
    },
];

const TEST_GROUP_2: &[TestVector] = &[
    TestVector {
        key: "31bdadd96698c204aa9ce1448ea94ae1fb4a9a0b3c9d773b51bb1822666b8f22",
        iv: "0d18e06c7c725ac9e362e1ce",
        pt: "2db5168e932556f8089a0622981d017d",
        aad: "",
        ct: "fa4362189661d163fcd6a56d8bf0405a",
        tag: "d636ac1bbedd5cc3ee727dc2ab4a9489",
    },
    TestVector {
        key: "460fc864972261c2560e1eb88761ff1c992b982497bd2ac36c04071cbb8e5d99",
        iv: "8a4a16b9e210eb68bcb6f58d",
        pt: "99e4e926ffe927f691893fb79a96b067",
        aad: "",
        ct: "133fc15751621b5f325c7ff71ce08324",
        tag: "ec4e87e0cf74a13618d0b68636ba9fa7",
    },
];

const TEST_GROUP_3: &[TestVector] = &[
    TestVector {
        key: "24501ad384e473963d476edcfe08205237acfd49b5b8f33857f8114e863fec7f",
        iv: "9ff18563b978ec281b3f2794",
        pt: "27f348f9cdc0c5bd5e66b1ccb63ad920ff2219d14e8d631b3872265cf117ee86757accb158bd9abb3868fdc0d0b074b5f01b2c",
        aad: "adb5ec720ccf9898500028bf34afccbcaca126ef",
        ct: "eb7cb754c824e8d96f7c6d9b76c7d26fb874ffbf1d65c6f64a698d839b0b06145dae82057ad55994cf59ad7f67c0fa5e85fab8",
        tag: "bc95c532fecc594c36d1550286a7a3f0",
    },
    TestVector {
        key: "fb43f5ab4a1738a30c1e053d484a94254125d55dccee1ad67c368bc1a985d235",
        iv: "9fbb5f8252db0bca21f1c230",
        pt: "34b797bb82250e23c5e796db2c37e488b3b99d1b981cea5e5b0c61a0b39adb6bd6ef1f50722e2e4f81115cfcf53f842e2a6c08",
        aad: "98f8ae1735c39f732e2cbee1156dabeb854ec7a2",
        ct: "871cd53d95a8b806bd4821e6c4456204d27fd704ba3d07ce25872dc604ea5c5ea13322186b7489db4fa060c1fd4159692612c8",
        tag: "07b48e4a32fac47e115d7ac7445d8330",
    },
];

const TEST_GROUP_4: &[TestVector] = &[
    TestVector {
        key: "148579a3cbca86d5520d66c0ec71ca5f7e41ba78e56dc6eebd566fed547fe691",
        iv: "b08a5ea1927499c6ecbfd4e0",
        pt: "9d0b15fdf1bd595f91f8b3abc0f7dec927dfd4799935a1795d9ce00c9b879434420fe42c275a7cd7b39d638fb81ca52b49dc41",
        aad: "e4f963f015ffbb99ee3349bbaf7e8e8e6c2a71c230a48f9d59860a29091d2747e01a5ca572347e247d25f56ba7ae8e05cde2be3c97931292c02370208ecd097ef692687fecf2f419d3200162a6480a57dad408a0dfeb492e2c5d",
        ct: "2097e372950a5e9383c675e89eea1c314f999159f5611344b298cda45e62843716f215f82ee663919c64002a5c198d7878fd3f",
        tag: "adbecdb0d5c2224d804d2886ff9a5760",
    },
    TestVector {
        key: "e49af19182faef0ebeeba9f2d3be044e77b1212358366e4ef59e008aebcd9788",
        iv: "e7f37d79a6a487a5a703edbb",
        pt: "461cd0caf7427a3d44408d825ed719237272ecd503b9094d1f62c97d63ed83a0b50bdc804ffdd7991da7a5b6dcf48d4bcd2cbc",
        aad: "19a9a1cfc647346781bef51ed9070d05f99a0e0192a223c5cd2522dbdf97d9739dd39fb178ade3339e68774b058aa03e9a20a9a205bc05f32381df4d63396ef691fefd5a71b49a2ad82d5ea428778ca47ee1398792762413cff4",
        ct: "32ca3588e3e56eb4c8301b009d8b84b8a900b2b88ca3c21944205e9dd7311757b51394ae90d8bb3807b471677614f4198af909",
        tag: "3e403d035c71d88f1be1a256c89ba6ad",
    },
];

const TEST_GROUP_5: &[TestVector] = &[
    TestVector {
        key: "82c4f12eeec3b2d3d157b0f992d292b237478d2cecc1d5f161389b97f999057a",
        iv: "7b40b20f5f397177990ef2d1",
        pt: "982a296ee1cd7086afad976945",
        aad: "",
        ct: "ec8e05a0471d6b43a59ca5335f",
        tag: "113ddeafc62373cac2f5951bb9165249",
    },
    TestVector {
        key: "db4340af2f835a6c6d7ea0ca9d83ca81ba02c29b7410f221cb6071114e393240",
        iv: "40e438357dd80a85cac3349e",
        pt: "8ddb3397bd42853193cb0f80c9",
        aad: "",
        ct: "b694118c85c41abf69e229cb0f",
        tag: "c07f1b8aafbd152f697eb67f2a85fe45",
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
    encrypter: &Aes256GcmEncrypter,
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

            let mut encrypter = Aes256GcmEncrypter::new();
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
fn get_max_plaintext_size() {
    let encrypter = Aes256GcmEncrypter::new();
    assert_eq!(1000, encrypter.get_max_plaintext_size(1016));
    assert_eq!(100, encrypter.get_max_plaintext_size(116));
    assert_eq!(10, encrypter.get_max_plaintext_size(26));
}

#[test]
fn get_ciphertext_size() {
    let encrypter = Aes256GcmEncrypter::new();
    assert_eq!(1016, encrypter.get_ciphertext_size(1000));
    assert_eq!(116, encrypter.get_ciphertext_size(100));
    assert_eq!(26, encrypter.get_ciphertext_size(10));
}

#[test]
fn generate_header_protection_mask() {
    let mut encrypter = Aes256GcmEncrypter::new();
    let key =
        hex_string_to_bytes("ed23ecbf54d426def5c52c3dcfc84434e62e57781d3125bb21ed91b7d3e07788");
    let sample = hex_string_to_bytes("4d190c474be2b8babafb49ec4e38e810");
    let expected_mask = hex_string_to_bytes("db9ed4e6ccd033af2eae01407199c56e");
    assert!(encrypter.set_header_protection_key(&key));
    let mask = encrypter.generate_header_protection_mask(&sample);
    assert_eq!(expected_mask, mask, "header protection mask");
}
