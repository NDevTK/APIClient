//! quiche/quic/core/crypto/aes_256_gcm_decrypter_test.cc at 0b2bc13f, with the vectors quiche selected from
//! NIST's CAVP file gcmDecrypt256.rsp.

use super::aes_256_gcm_decrypter::Aes256GcmDecrypter;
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
        key: "f5a2b27c74355872eb3ef6c5feafaa740e6ae990d9d48c3bd9bb8235e589f010",
        iv: "58d2240f580a31c1d24948e9",
        ct: "",
        aad: "",
        tag: "15e051a5e4a5f5da6cea92e2ebee5bac",
        pt: Some(""),
    },
    TestVector {
        key: "e5a8123f2e2e007d4e379ba114a2fb66e6613f57c72d4e4f024964053028a831",
        iv: "51e43385bf533e168427e1ad",
        ct: "",
        aad: "",
        tag: "38fe845c66e66bdd884c2aecafd280e6",
        pt: None,
    },
];

const TEST_GROUP_1: &[TestVector] = &[
    TestVector {
        key: "6dfdafd6703c285c01f14fd10a6012862b2af950d4733abb403b2e745b26945d",
        iv: "3749d0b3d5bacb71be06ade6",
        ct: "",
        aad: "c0d249871992e70302ae008193d1e89f",
        tag: "4aa4cc69f84ee6ac16d9bfb4e05de500",
        pt: Some(""),
    },
    TestVector {
        key: "2c392a5eb1a9c705371beda3a901c7c61dca4d93b4291de1dd0dd15ec11ffc45",
        iv: "0723fb84a08f4ea09841f32a",
        ct: "",
        aad: "140be561b6171eab942c486a94d33d43",
        tag: "aa0e1c9b57975bfc91aa137231977d2c",
        pt: None,
    },
];

const TEST_GROUP_2: &[TestVector] = &[
    TestVector {
        key: "4c8ebfe1444ec1b2d503c6986659af2c94fafe945f72c1e8486a5acfedb8a0f8",
        iv: "473360e0ad24889959858995",
        ct: "d2c78110ac7e8f107c0df0570bd7c90c",
        aad: "",
        tag: "c26a379b6d98ef2852ead8ce83a833a7",
        pt: Some("7789b41cb3ee548814ca0b388c10b343"),
    },
    TestVector {
        key: "3934f363fd9f771352c4c7a060682ed03c2864223a1573b3af997e2ababd60ab",
        iv: "efe2656d878c586e41c539c4",
        ct: "e0de64302ac2d04048d65a87d2ad09fe",
        aad: "",
        tag: "33cbd8d2fb8a3a03e30c1eb1b53c1d99",
        pt: Some("697aff2d6b77e5ed6232770e400c1ead"),
    },
    TestVector {
        key: "c997768e2d14e3d38259667a6649079de77beb4543589771e5068e6cd7cd0b14",
        iv: "835090aed9552dbdd45277e2",
        ct: "9f6607d68e22ccf21928db0986be126e",
        aad: "",
        tag: "f32617f67c574fd9f44ef76ff880ab9f",
        pt: None,
    },
];

const TEST_GROUP_3: &[TestVector] = &[
    TestVector {
        key: "e9d381a9c413bee66175d5586a189836e5c20f5583535ab4d3f3e612dc21700e",
        iv: "23e81571da1c7821c681c7ca",
        ct: "a25f3f580306cd5065d22a6b7e9660110af7204bb77d370f7f34bee547feeff7b32a596fce29c9040e68b1589aad48da881990",
        aad: "6f39c9ae7b8e8a58a95f0dd8ea6a9087cbccdfd6",
        tag: "5b6dcd70eefb0892fab1539298b92a4b",
        pt: None,
    },
    TestVector {
        key: "6450d4501b1e6cfbe172c4c8570363e96b496591b842661c28c2f6c908379cad",
        iv: "7e4262035e0bf3d60e91668a",
        ct: "5a99b336fd3cfd82f10fb08f7045012415f0d9a06bb92dcf59c6f0dbe62d433671aacb8a1c52ce7bbf6aea372bf51e2ba79406",
        aad: "f1c522f026e4c5d43851da516a1b78768ab18171",
        tag: "fe93b01636f7bb0458041f213e98de65",
        pt: Some(
            "17449e236ef5858f6d891412495ead4607bfae2a2d735182a2a0242f9d52fc5345ef912dbe16f3bb4576fe3bcafe336dee6085",
        ),
    },
    TestVector {
        key: "90f2e71ccb1148979cb742efc8f921de95457d898c84ce28edeed701650d3a26",
        iv: "aba58ad60047ba553f6e4c98",
        ct: "3fc77a5fe9203d091c7916587c9763cf2e4d0d53ca20b078b851716f1dab4873fe342b7b301402f015d00263bf3f77c58a99d6",
        aad: "2abe465df6e5be47f05b92c9a93d76ae3611fac5",
        tag: "9cb3d04637048bc0bddef803ffbb56cf",
        pt: Some(
            "1d21639640e11638a2769e3fab78778f84be3f4a8ce28dfd99cb2e75171e05ea8e94e30aa78b54bb402b39d613616a8ed951dc",
        ),
    },
];

const TEST_GROUP_4: &[TestVector] = &[
    TestVector {
        key: "e36aca93414b13f5313e76a7244588ee116551d1f34c32859166f2eb0ac1a9b7",
        iv: "e9e701b1ccef6bddd03391d8",
        ct: "5b059ac6733b6de0e8cf5b88b7301c02c993426f71bb12abf692e9deeacfac1ff1644c87d4df130028f515f0feda636309a24d",
        aad: "6a08fe6e55a08f283cec4c4b37676e770f402af6102f548ad473ec6236da764f7076ffd41bbd9611b439362d899682b7b0f839fc5a68d9df54afd1e2b3c4e7d072454ee27111d52193d28b9c4f925d2a8b451675af39191a2cba",
        tag: "43c7c9c93cc265fc8e192000e0417b5b",
        pt: None,
    },
    TestVector {
        key: "5f72046245d3f4a0877e50a86554bfd57d1c5e073d1ed3b5451f6d0fc2a8507a",
        iv: "ea6f5b391e44b751b26bce6f",
        ct: "0e6e0b2114c40769c15958d965a14dcf50b680e0185a4409d77d894ca15b1e698dd83b3536b18c05d8cd0873d1edce8150ecb5",
        aad: "9b3a68c941d42744673fb60fea49075eae77322e7e70e34502c115b6495ebfc796d6290807653c6b53cd84281bd0311656d0013f44619d2748177e99e8f8347c989a7b59f9d8dcf00f31db0684a4a83e037e8777bae55f799b0d",
        tag: "fdaaff86ceb937502cd9012d03585800",
        pt: Some(
            "b0a881b751cc1eb0c912a4cf9bd971983707dbd2411725664503455c55db25cdb19bc669c2654a3a8011de6bf7eff3f9f07834",
        ),
    },
    TestVector {
        key: "ab639bae205547607506522bd3cdca7861369e2b42ef175ff135f6ba435d5a8e",
        iv: "5fbb63eb44bd59fee458d8f6",
        ct: "9a34c62bed0972285503a32812877187a54dedbd55d2317fed89282bf1af4ba0b6bb9f9e16dd86da3b441deb7841262bc6bd63",
        aad: "1ef2b1768b805587935ffaf754a11bd2a305076d6374f1f5098b1284444b78f55408a786da37e1b7f1401c330d3585ef56f3e4d35eaaac92e1381d636477dc4f4beaf559735e902d6be58723257d4ac1ed9bd213de387f35f3c4",
        tag: "e0299e079bff46fd12e36d1c60e41434",
        pt: Some(
            "e5a3ce804a8516cdd12122c091256b789076576040dbf3c55e8be3c016025896b8a72532bfd51196cc82efca47aa0fd8e2e0dc",
        ),
    },
];

const TEST_GROUP_5: &[TestVector] = &[
    TestVector {
        key: "8b37c4b8cf634704920059866ad96c49e9da502c63fca4a3a7a4dcec74cb0610",
        iv: "cb59344d2b06c4ae57cd0ea4",
        ct: "66ab935c93555e786b775637a3",
        aad: "",
        tag: "d8733acbb564d8afaa99d7ca2e2f92a9",
        pt: None,
    },
    TestVector {
        key: "a71dac1377a3bf5d7fb1b5e36bee70d2e01de2a84a1c1009ba7448f7f26131dc",
        iv: "c5b60dda3f333b1146e9da7c",
        ct: "43af49ec1ae3738a20755034d6",
        aad: "",
        tag: "6f80b6ef2d8830a55eb63680a8dff9e0",
        pt: Some("5b87141335f2becac1a559e05f"),
    },
    TestVector {
        key: "dc1f64681014be221b00793bbcf5a5bc675b968eb7a3a3d5aa5978ef4fa45ecc",
        iv: "056ae9a1a69e38af603924fe",
        ct: "33013a48d9ea0df2911d583271",
        aad: "",
        tag: "5b8f9cc22303e979cd1524187e9f70fe",
        pt: Some("2a7e05612191c8bce2f529dca9"),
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
    decrypter: &mut Aes256GcmDecrypter,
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

            let mut decrypter = Aes256GcmDecrypter::new();
            assert!(decrypter.set_key(&key));
            let decrypted = decrypt_with_nonce(&mut decrypter, &iv, &aad, &ciphertext);
            assert_eq!(pt, decrypted, "plaintext {i} {j}");
        }
    }
}

#[test]
fn generate_header_protection_mask() {
    let mut decrypter = Aes256GcmDecrypter::new();
    let key =
        hex_string_to_bytes("ed23ecbf54d426def5c52c3dcfc84434e62e57781d3125bb21ed91b7d3e07788");
    let sample = hex_string_to_bytes("4d190c474be2b8babafb49ec4e38e810");
    let expected_mask = hex_string_to_bytes("db9ed4e6ccd033af2eae01407199c56e");
    let mut sample_reader = QuicDataReader::new(&sample);
    assert!(decrypter.set_header_protection_key(&key));
    let mask = decrypter.generate_header_protection_mask(&mut sample_reader);
    assert_eq!(expected_mask, mask, "header protection mask");
}
