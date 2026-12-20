//! Chromium net/test/ct_test_util.cc at 155.0.8059.84: the certificate-transparency test vectors (from
//! code.google.com/p/certificate-transparency, except the fake OCSP response) and the helpers the CT unittests
//! share.

use std::sync::Arc;

use crate::base::time::{Time, TimeDelta};
use crate::cert::ct_serialization::{decode_digitally_signed, encode_sct_list_for_testing};
use crate::cert::merkle_tree_leaf::MerkleTreeLeaf;
use crate::cert::sct_status_flags::SctVerifyStatus;
use crate::cert::signed_certificate_timestamp::{
    DigitallySigned, HashAlgorithm, Origin, SignatureAlgorithm, SignedCertificateTimestamp,
    SignedEntryData,
};
use crate::cert::signed_certificate_timestamp_and_status::SignedCertificateTimestampAndStatusList;
use crate::cert::signed_tree_head::{STH_ROOT_HASH_LENGTH, SignedTreeHead};
use crate::ssl::bytestring::Cbs;

/// HexDecode: `hex`, whose digits must pair up.
pub fn hex_decode(hex: &str) -> Vec<u8> {
    assert!(
        hex.len().is_multiple_of(2),
        "{hex} has an odd number of digits"
    );
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("a test vector is hex"))
        .collect()
}

const DEFAULT_DER_CERT: &str = concat!(
    "308202ca30820233a003020102020106300d06092a864886f70d01010505003055310b3009",
    "06035504061302474231243022060355040a131b4365727469666963617465205472616e73",
    "706172656e6379204341310e300c0603550408130557616c65733110300e06035504071307",
    "4572772057656e301e170d3132303630313030303030305a170d3232303630313030303030",
    "305a3052310b30090603550406130247423121301f060355040a1318436572746966696361",
    "7465205472616e73706172656e6379310e300c0603550408130557616c65733110300e0603",
    "55040713074572772057656e30819f300d06092a864886f70d010101050003818d00308189",
    "02818100b1fa37936111f8792da2081c3fe41925008531dc7f2c657bd9e1de4704160b4c9f",
    "19d54ada4470404c1c51341b8f1f7538dddd28d9aca48369fc5646ddcc7617f8168aae5b41",
    "d43331fca2dadfc804d57208949061f9eef902ca47ce88c644e000f06eeeccabdc9dd2f68a",
    "22ccb09dc76e0dbc73527765b1a37a8c676253dcc10203010001a381ac3081a9301d060355",
    "1d0e041604146a0d982a3b62c44b6d2ef4e9bb7a01aa9cb798e2307d0603551d2304763074",
    "80145f9d880dc873e654d4f80dd8e6b0c124b447c355a159a4573055310b30090603550406",
    "1302474231243022060355040a131b4365727469666963617465205472616e73706172656e",
    "6379204341310e300c0603550408130557616c65733110300e060355040713074572772057",
    "656e82010030090603551d1304023000300d06092a864886f70d010105050003818100171c",
    "d84aac414a9a030f22aac8f688b081b2709b848b4e5511406cd707fed028597a9faefc2eee",
    "2978d633aaac14ed3235197da87e0f71b8875f1ac9e78b281749ddedd007e3ecf50645f8cb",
    "f667256cd6a1647b5e13203bb8582de7d6696f656d1c60b95f456b7fcf338571908f1c6972",
    "7d24c4fccd249295795814d1dac0e6",
);

const DEFAULT_ISSUER_KEY_HASH: &str =
    "02adddca08b8bf9861f035940c940156d8350fdff899a6239c6bd77255b8f8fc";

const DEFAULT_DER_TBS_CERT: &str = concat!(
    "30820233a003020102020107300d06092a864886f70d01010505003055310b300906035504",
    "061302474231243022060355040a131b4365727469666963617465205472616e7370617265",
    "6e6379204341310e300c0603550408130557616c65733110300e0603550407130745727720",
    "57656e301e170d3132303630313030303030305a170d3232303630313030303030305a3052",
    "310b30090603550406130247423121301f060355040a131843657274696669636174652054",
    "72616e73706172656e6379310e300c0603550408130557616c65733110300e060355040713",
    "074572772057656e30819f300d06092a864886f70d010101050003818d0030818902818100",
    "beef98e7c26877ae385f75325a0c1d329bedf18faaf4d796bf047eb7e1ce15c95ba2f80ee4",
    "58bd7db86f8a4b252191a79bd700c38e9c0389b45cd4dc9a120ab21e0cb41cd0e72805a410",
    "cd9c5bdb5d4927726daf1710f60187377ea25b1a1e39eed0b88119dc154dc68f7da8e30caf",
    "158a33e6c9509f4a05b01409ff5dd87eb50203010001a381ac3081a9301d0603551d0e0416",
    "04142031541af25c05ffd8658b6843794f5e9036f7b4307d0603551d230476307480145f9d",
    "880dc873e654d4f80dd8e6b0c124b447c355a159a4573055310b3009060355040613024742",
    "31243022060355040a131b4365727469666963617465205472616e73706172656e63792043",
    "41310e300c0603550408130557616c65733110300e060355040713074572772057656e8201",
    "0030090603551d1304023000",
);

/// "foobar".
const DEFAULT_EXTENSIONS: &str = "666f6f626172";

const TEST_DIGITALLY_SIGNED: &str = concat!(
    "0403004730450220606e10ae5c2d5a1b0aed49dc4937f48de71a4e9784e9c208dfbfe9ef53",
    "6cf7f2022100beb29c72d7d06d61d06bdb38a069469aa86fe12e18bb7cc45689a2c0187ef5",
    "a5",
);

const TEST_SIGNED_CERTIFICATE_TIMESTAMP: &str = concat!(
    "00df1c2ec11500945247a96168325ddc5c7959e8f7c6d388fc002e0bbd3f74d7640000013d",
    "db27ded900000403004730450220606e10ae5c2d5a1b0aed49dc4937f48de71a4e9784e9c2",
    "08dfbfe9ef536cf7f2022100beb29c72d7d06d61d06bdb38a069469aa86fe12e18bb7cc456",
    "89a2c0187ef5a5",
);

const EC_P256_PUBLIC_KEY: &str = concat!(
    "3059301306072a8648ce3d020106082a8648ce3d0301070342000499783cb14533c0161a5a",
    "b45bf95d08a29cd0ea8dd4c84274e2be59ad15c676960cf0afa1074a57ac644b23479e5b3f",
    "b7b245eb4b420ef370210371a944beaceb",
);

const TEST_KEY_ID: &str = "df1c2ec11500945247a96168325ddc5c7959e8f7c6d388fc002e0bbd3f74d764";

const TEST_TIMESTAMP: i64 = 1396877277237;

const TEST_SCT_SIGNATURE_DATA: &str = concat!(
    "30450220606e10ae5c2d5a1b0aed49dc4937f48de71a4e9784e9c208dfbfe9ef536cf7f202",
    "2100beb29c72d7d06d61d06bdb38a069469aa86fe12e18bb7cc45689a2c0187ef5a5",
);

const TEST_SCT_PRECERT_SIGNATURE_DATA: &str = concat!(
    "30450220482f6751af35dba65436be1fd6640f3dbf9a41429495924530288fa3e5e23e0602",
    "2100e4edc0db3ac572b1e2f5e8ab6a680653987dcf41027dfeffa105519d89edbf08",
);

/// A well-formed OCSP response with fake SCT contents, about none of the certificates above, for extracting
/// the extension's contents.
const FAKE_OCSP_RESPONSE: &str = concat!(
    "3082016e0a0100a08201673082016306092b060105050730010104820154308201503081ba",
    "a21604144edfdf5ff9c90ffacfca66e7fbc436bc39ee3fc7180f3230313030313031303630",
    "3030305a30818e30818b3049300906052b0e03021a050004141833a1e6a4f09577cca0e64c",
    "e7d145ca4b93700904144edfdf5ff9c90ffacfca66e7fbc436bc39ee3fc7021001aef99bde",
    "e0bb58c6f2b816bc3ae02f8000180f32303130303130313036303030305aa011180f323033",
    "30303130313036303030305aa11830163014060a2b06010401d67902040504060404746573",
    "74300d06092a864886f70d0101050500038181003586ffcf0794e64eb643d52a3d570a1c93",
    "836395986a2f792dd4e9c70b05161186c55c1658e0607dc9ec0d0924ac37fb99506c870579",
    "634be1de62ba2fced5f61f3b428f959fcee9bddf6f268c8e14c14fdf3b447786e638a5c8cc",
    "b610893df17a60e4cff30f4780aeffe0086ef19910f0d9cd7414bc93d1945686f88ad0a3c",
    "3",
);

const FAKE_OCSP_RESPONSE_CERT: &str = concat!(
    "3082022930820192a003020102021001aef99bdee0bb58c6f2b816bc3ae02f300d06092a86",
    "4886f70d01010505003015311330110603550403130a54657374696e67204341301e170d31",
    "30303130313036303030305a170d3332313230313036303030305a30373112301006035504",
    "0313093132372e302e302e31310b300906035504061302585831143012060355040a130b54",
    "657374696e67204f726730819d300d06092a864886f70d010101050003818b003081870281",
    "8100a71998f2930bfe73d031a87f133d2f378eeeeed52a77e44d0fc9ff6f07ff32cbf3da99",
    "9de4ed65832afcb0807f98787506539d258a0ce3c2c77967653099a9034a9b115a876c39a8",
    "c4e4ed4acd0c64095946fb39eeeb47a0704dbb018acf48c3a1c4b895fc409fb4a340a986b1",
    "afc45519ab9eca47c30185c771c64aa5ecf07d020103a35a3058303a06082b060105050701",
    "01010100042b3029302706082b06010505073001861b687474703a2f2f3132372e302e302e",
    "313a35353038312f6f637370301a0603551d200101000410300e300c060a2b06010401d679",
    "020401300d06092a864886f70d01010505000381810065e04fadd3484197f3412479d917e1",
    "9d8f7db57b526f2d0e4c046f86cebe643bf568ea0cd6570b228842aa057c6a7c79f209dfcd",
    "3419a4d93b1ecfb1c0224f33083c7d4da023499fbd00d81d6711ad58ffcf65f1545247fe9d",
    "83203425fd706b4fc5e797002af3d88151be5901eef56ec30aacdfc404be1bd35865ff1943",
    "2516",
);

const FAKE_OCSP_RESPONSE_ISSUER_CERT: &str = concat!(
    "308201d13082013aa003020102020101300d06092a864886f70d0101050500301531133011",
    "0603550403130a54657374696e67204341301e170d3130303130313036303030305a170d33",
    "32313230313036303030305a3015311330110603550403130a54657374696e672043413081",
    "9d300d06092a864886f70d010101050003818b0030818702818100a71998f2930bfe73d031",
    "a87f133d2f378eeeeed52a77e44d0fc9ff6f07ff32cbf3da999de4ed65832afcb0807f9878",
    "7506539d258a0ce3c2c77967653099a9034a9b115a876c39a8c4e4ed4acd0c64095946fb39",
    "eeeb47a0704dbb018acf48c3a1c4b895fc409fb4a340a986b1afc45519ab9eca47c30185c7",
    "71c64aa5ecf07d020103a333303130120603551d130101ff040830060101ff020100301b06",
    "03551d200101000411300f300d060b2b06010401d6790201ce0f300d06092a864886f70d01",
    "01050500038181003f4936f8d00e83fbdde331f2c64335dcf7dec8b1a2597683edeed61af0",
    "fa862412fad848938fe7ab77f1f9a43671ff6fdb729386e26f49e7aca0c0ea216e5970d933",
    "3ea1e11df2ccb357a5fed5220f9c6239e8946b9b7517707631d51ab996833d58a022cff5a6",
    "2169ac9258ec110efee78da9ab4a641e3b3c9ee5e8bd291460",
);

/// "test".
const FAKE_OCSP_EXTENSION_VALUE: &str = "74657374";

/// The sample STH's root hash.
const SAMPLE_STH_SHA256_ROOT_HASH: [u8; STH_ROOT_HASH_LENGTH] = [
    0x72, 0x64, 0x67, 0x21, 0x61, 0x67, 0x39, 0x7b, 0xab, 0xca, 0x29, 0x3d, 0xca, 0x39, 0x8e, 0x4c,
    0xe6, 0xb6, 0x21, 0xb1, 0x8b, 0x9b, 0xc4, 0x2f, 0x30, 0xc9, 0x00, 0xd1, 0xf9, 0x2a, 0xc1, 0xe4,
];

const SAMPLE_STH_TREE_HEAD_SIGNATURE: &str = concat!(
    "0403004730450220365a91a2a88f2b9332f41d8959fa7086da7e6d634b7b089bc9da066426",
    "6c7a20022100e38464f3c0fd066257b982074f7ac87655e0c8f714768a050b4be9a7b441cb",
    "d3",
);

const SAMPLE_STH_TREE_SIZE: u64 = 21;

/// The SHA-256 of the empty string, an empty tree's root hash.
const EMPTY_STH_SHA256_ROOT_HASH: [u8; STH_ROOT_HASH_LENGTH] = [
    0xe3, 0xb0, 0xc4, 0x42, 0x98, 0xfc, 0x1c, 0x14, 0x9a, 0xfb, 0xf4, 0xc8, 0x99, 0x6f, 0xb9, 0x24,
    0x27, 0xae, 0x41, 0xe4, 0x64, 0x9b, 0x93, 0x4c, 0xa4, 0x95, 0x99, 0x1b, 0x78, 0x52, 0xb8, 0x55,
];

/// `ms` milliseconds after the Unix epoch.
fn time_ms(ms: i64) -> Time {
    Time::UNIX_EPOCH + TimeDelta::from_milliseconds(ms)
}

/// A DigitallySigned's encoding, which must decode with nothing after it.
fn decode_whole_digitally_signed(encoded: &[u8]) -> DigitallySigned {
    let mut cbs = Cbs::new(encoded);
    let signature = decode_digitally_signed(&mut cbs).expect("the vector decodes");
    assert!(cbs.is_empty(), "the vector holds one DigitallySigned");
    signature
}

/// GetX509CertSignedEntry.
pub fn get_x509_cert_signed_entry() -> SignedEntryData {
    SignedEntryData::X509 {
        leaf_certificate: hex_decode(DEFAULT_DER_CERT),
    }
}

/// GetX509CertTreeLeaf.
pub fn get_x509_cert_tree_leaf() -> MerkleTreeLeaf {
    MerkleTreeLeaf {
        signed_entry: get_x509_cert_signed_entry(),
        timestamp: Time::from_milliseconds_since_unix_epoch(TEST_TIMESTAMP),
        extensions: hex_decode(DEFAULT_EXTENSIONS),
    }
}

/// GetDerEncodedX509Cert.
pub fn get_der_encoded_x509_cert() -> Vec<u8> {
    hex_decode(DEFAULT_DER_CERT)
}

/// GetPrecertSignedEntry.
pub fn get_precert_signed_entry() -> SignedEntryData {
    SignedEntryData::Precert {
        issuer_key_hash: hex_decode(DEFAULT_ISSUER_KEY_HASH)
            .try_into()
            .expect("a SHA-256"),
        tbs_certificate: hex_decode(DEFAULT_DER_TBS_CERT),
    }
}

/// GetPrecertTreeLeaf.
pub fn get_precert_tree_leaf() -> MerkleTreeLeaf {
    MerkleTreeLeaf {
        signed_entry: get_precert_signed_entry(),
        timestamp: Time::from_milliseconds_since_unix_epoch(TEST_TIMESTAMP),
        extensions: hex_decode(DEFAULT_EXTENSIONS),
    }
}

/// GetTestDigitallySigned.
pub fn get_test_digitally_signed() -> Vec<u8> {
    hex_decode(TEST_DIGITALLY_SIGNED)
}

/// GetTestSignedCertificateTimestamp.
pub fn get_test_signed_certificate_timestamp() -> Vec<u8> {
    hex_decode(TEST_SIGNED_CERTIFICATE_TIMESTAMP)
}

/// GetTestPublicKey: the test log's P-256 SubjectPublicKeyInfo.
pub fn get_test_public_key() -> Vec<u8> {
    hex_decode(EC_P256_PUBLIC_KEY)
}

/// GetTestPublicKeyId.
pub fn get_test_public_key_id() -> Vec<u8> {
    hex_decode(TEST_KEY_ID)
}

/// The test log's SCT with `timestamp_ms` and signature `signature_data`, as GetX509CertSCT and GetPrecertSCT
/// make it; its origin is SignedCertificateTimestamp's default.
fn test_sct(timestamp_ms: i64, signature_data: &str) -> Arc<SignedCertificateTimestamp> {
    Arc::new(SignedCertificateTimestamp {
        log_id: hex_decode(TEST_KEY_ID),
        timestamp: time_ms(timestamp_ms),
        extensions: Vec::new(),
        signature: DigitallySigned {
            hash_algorithm: HashAlgorithm::Sha256,
            signature_algorithm: SignatureAlgorithm::Ecdsa,
            signature_data: hex_decode(signature_data),
        },
        origin: Origin::Embedded,
        log_description: String::new(),
    })
}

/// GetX509CertSCT: issued Fri Apr 5 10:04:16.089 2013.
pub fn get_x509_cert_sct() -> Arc<SignedCertificateTimestamp> {
    test_sct(1365181456089, TEST_SCT_SIGNATURE_DATA)
}

/// GetPrecertSCT: issued Fri Apr 5 10:04:16.275 2013.
pub fn get_precert_sct() -> Arc<SignedCertificateTimestamp> {
    test_sct(1365181456275, TEST_SCT_PRECERT_SIGNATURE_DATA)
}

/// GetDefaultIssuerKeyHash.
pub fn get_default_issuer_key_hash() -> Vec<u8> {
    hex_decode(DEFAULT_ISSUER_KEY_HASH)
}

/// GetDerEncodedFakeOCSPResponse.
pub fn get_der_encoded_fake_ocsp_response() -> Vec<u8> {
    hex_decode(FAKE_OCSP_RESPONSE)
}

/// GetFakeOCSPExtensionValue.
pub fn get_fake_ocsp_extension_value() -> Vec<u8> {
    hex_decode(FAKE_OCSP_EXTENSION_VALUE)
}

/// GetDerEncodedFakeOCSPResponseCert.
pub fn get_der_encoded_fake_ocsp_response_cert() -> Vec<u8> {
    hex_decode(FAKE_OCSP_RESPONSE_CERT)
}

/// GetDerEncodedFakeOCSPResponseIssuerCert.
pub fn get_der_encoded_fake_ocsp_response_issuer_cert() -> Vec<u8> {
    hex_decode(FAKE_OCSP_RESPONSE_ISSUER_CERT)
}

/// GetSampleSignedTreeHead: a valid tree head of 21 leaves.
pub fn get_sample_signed_tree_head() -> SignedTreeHead {
    SignedTreeHead {
        timestamp: time_ms(TEST_TIMESTAMP),
        tree_size: SAMPLE_STH_TREE_SIZE,
        sha256_root_hash: SAMPLE_STH_SHA256_ROOT_HASH,
        signature: get_sample_sth_tree_head_decoded_signature(),
        log_id: get_test_public_key_id(),
    }
}

/// GetSampleEmptySignedTreeHead: a valid tree head of no leaves.
pub fn get_sample_empty_signed_tree_head() -> SignedTreeHead {
    SignedTreeHead {
        timestamp: time_ms(1450443594920),
        tree_size: 0,
        sha256_root_hash: EMPTY_STH_SHA256_ROOT_HASH,
        signature: decode_whole_digitally_signed(&hex_decode(concat!(
            "040300463044022046c26401de9416403da54762dc1f1687c38eafd791b15e484ab4c5f7",
            "f52721fe02201bf537a3bbea47109fc76c2273fe0f3349f493a07de9335c266330105fb0",
            "2a4a",
        ))),
        log_id: get_test_public_key_id(),
    }
}

/// GetBadEmptySignedTreeHead: a signed tree head of no leaves whose root hash is not the empty string's.
pub fn get_bad_empty_signed_tree_head() -> SignedTreeHead {
    SignedTreeHead {
        timestamp: time_ms(1450870952897),
        tree_size: 0,
        sha256_root_hash: [b'f'; STH_ROOT_HASH_LENGTH],
        signature: decode_whole_digitally_signed(&hex_decode(concat!(
            "04030046304402207cab04c62dee5d1cbc95fec30cd8417313f71587b75f133ad2e6f324",
            "74f164d702205e2f3a9bce46f87d7e20e951a4e955da3cb502f8717a22fabd7c5d7e1bef",
            "46ea",
        ))),
        log_id: get_test_public_key_id(),
    }
}

/// GetSampleSTHSHA256RootHash.
pub fn get_sample_sth_sha256_root_hash() -> [u8; STH_ROOT_HASH_LENGTH] {
    SAMPLE_STH_SHA256_ROOT_HASH
}

/// GetSampleSTHTreeHeadDecodedSignature.
pub fn get_sample_sth_tree_head_decoded_signature() -> DigitallySigned {
    decode_whole_digitally_signed(&hex_decode(SAMPLE_STH_TREE_HEAD_SIGNATURE))
}

/// GetSCTListForTesting: the test SCT as a one-item list.
pub fn get_sct_list_for_testing() -> Vec<u8> {
    encode_sct_list_for_testing(&[get_test_signed_certificate_timestamp()]).expect("a short list")
}

/// GetSCTListWithInvalidSCT: the test SCT with a byte of its log ID changed, so no test log issued it.
pub fn get_sct_list_with_invalid_sct() -> Vec<u8> {
    let mut sct = get_test_signed_certificate_timestamp();
    sct[15] = b't';
    encode_sct_list_for_testing(&[sct]).expect("a short list")
}

/// CheckForSingleVerifiedSCTInResult.
pub fn check_for_single_verified_sct_in_result(
    scts: &SignedCertificateTimestampAndStatusList,
    log_description: &str,
) -> bool {
    scts.len() == 1
        && scts[0].status == SctVerifyStatus::Ok
        && scts[0].sct.log_description == log_description
}

/// CheckForSCTOrigin: whether an SCT that verified came from `origin`.
pub fn check_for_sct_origin(
    scts: &SignedCertificateTimestampAndStatusList,
    origin: Origin,
) -> bool {
    scts.iter()
        .any(|s| s.status == SctVerifyStatus::Ok && s.sct.origin == origin)
}
