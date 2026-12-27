//! deflate against real Chrome 159: a page sent these messages over a WebSocket, and each message's joined frames had
//! the length and the Adler-32 below, once with the compression's context kept from message to message and once
//! begun again for each with a window of nine bits. The messages are words, noise, runs and lengths around the 4096
//! bytes that WebSocketDeflater takes at a time, all from the LCG below.

use super::Z_OK;
use super::adler32::adler32;
use super::deflate::{DeflateState, Flush};

struct Random(u64);

impl Random {
    fn next(&mut self) -> usize {
        self.0 = (self.0 * 1_103_515_245 + 12_345) % (1 << 31);
        (self.0 >> 16) as usize
    }

    fn noise(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next() as u8).collect()
    }
}

fn messages() -> Vec<Vec<u8>> {
    const WORDS: [&[u8]; 14] = [
        b"the ",
        b"quick ",
        b"brown ",
        b"fox ",
        b"jumps ",
        b"over ",
        b"lazy ",
        b"dog ",
        b"\n",
        b"zlib ",
        b"window ",
        b"\x00\xff ",
        b"0123456789 ",
        b"abcdefghijklmnopqrstuvwxyz ",
    ];
    let mut random = Random(1);
    let mut text = Vec::new();
    while text.len() < 150_000 {
        text.extend_from_slice(WORDS[random.next() % 14]);
    }
    let mut all = vec![
        text[..20_000].to_vec(),
        text.clone(),
        b"hello hello hello hello".to_vec(),
        Vec::new(),
        random.noise(70_000),
        (0..40_000u32).map(|i| ((i * i) >> 7) as u8 & 63).collect(),
        b"a".to_vec(),
        b"ab".to_vec(),
        b"abc".to_vec(),
        vec![b'a'; 100_000],
    ];
    all.extend((4060..4100).map(|n| random.noise(n)));
    all.extend((0..60).map(|i| text[i * 7..][..random.next() % 600].to_vec()));
    all
}

/// A message as WebSocketDeflater::AddBytes and Finish compress it.
fn sent(state: &mut DeflateState, message: &[u8]) -> Vec<u8> {
    if message.is_empty() {
        return vec![0];
    }
    let mut out = Vec::new();
    let mut room = [0; 4096];
    let mut input = message;
    for flush in [Flush::No, Flush::Sync] {
        loop {
            let (written, code) = state.deflate(&mut input, flush, &mut room);
            out.extend_from_slice(&room[..written]);
            if code != Z_OK {
                break;
            }
        }
    }
    out.truncate(out.len() - 4);
    out
}

fn check(window_bits: u32, takes_over: bool, expected: &[(usize, u32)]) {
    let mut state = DeflateState::new(window_bits);
    let messages = messages();
    assert_eq!(messages.len(), expected.len());
    for (n, (message, expected)) in messages.iter().zip(expected).enumerate() {
        let out = sent(&mut state, message);
        assert_eq!(
            (out.len(), adler32(1, &out)),
            *expected,
            "message {n} of {} bytes",
            message.len()
        );
        if !takes_over {
            state.reset();
        }
    }
}

#[test]
fn a_kept_context_is_chromes() {
    check(15, true, &KEPT);
}

#[test]
fn a_context_begun_again_is_chromes() {
    check(9, false, &BEGUN_AGAIN);
}

#[rustfmt::skip]
const KEPT: [(usize, u32); 110] = [
    (2953, 0xe42c_9735), (18164, 0x28ba_347a), (9, 0x1b2b_045e), (1, 0x0001_0001), (70026, 0x74eb_a029),
    (3133, 0x9932_6e6a), (3, 0x00e9_004f), (4, 0x0214_0099), (5, 0x0391_00e7), (115, 0xd526_0798), (4066,
    0x8465_ff0c), (4067, 0xb5cf_1c44), (4068, 0xfed7_f3c5), (4069, 0xaf68_e54e), (4070, 0x9d66_f85c), (4071,
    0xcbb9_e370), (4072, 0x7e5e_f8fa), (4073, 0x0c07_db4d), (4074, 0x8a6c_ec76), (4075, 0x8ca0_022c), (4076,
    0xde40_09dc), (4077, 0x6a1e_0b8e), (4078, 0x1a07_ddf4), (4079, 0x5e86_e90b), (4080, 0xf362_f90b), (4081,
    0x3d52_f0a7), (4082, 0x7548_1416), (4083, 0x84c5_021a), (4084, 0x7ec2_0172), (4085, 0x21a0_0c13), (4086,
    0x32e3_00b6), (4087, 0x30d8_e5ed), (4088, 0xeb29_0151), (4089, 0x1ed7_06ca), (4090, 0x1245_00a7), (4091,
    0xe73f_e5a3), (4097, 0xcb53_fde3), (4098, 0x092a_dce6), (4099, 0x065e_f714), (4100, 0x83b1_f5cf), (4101,
    0x03db_1018), (4097, 0x85c5_e646), (4098, 0x64df_09a1), (4099, 0xda5f_1c7e), (4100, 0x301b_f10c), (4101,
    0xaae0_0c28), (4102, 0x405e_feb3), (4103, 0x8ea7_0c8b), (4104, 0x0686_faf0), (4105, 0xa163_f88e), (73,
    0xba44_2226), (5, 0x0509_0150), (106, 0xae27_27ff), (8, 0x07db_01b1), (8, 0x10db_034a), (23, 0x6eab_08e9),
    (8, 0x0a2d_01ee), (5, 0x0432_0127), (8, 0x0c2f_025e), (5, 0x039a_00f8), (5, 0x06c4_019f), (8,
    0x0ab2_0219), (15, 0x2715_0498), (8, 0x0785_018f), (11, 0x18b3_03fa), (5, 0x032c_00d7), (8, 0x0812_01cd),
    (5, 0x0709_01c7), (8, 0x0e00_026e), (5, 0x07af_0200), (7, 0x0917_01e5), (8, 0x0665_0144), (5,
    0x02ca_00c0), (8, 0x0898_018b), (5, 0x04e5_0171), (5, 0x0686_0188), (26, 0x8536_090c), (8, 0x0d9f_029b),
    (5, 0x02f2_00d4), (8, 0x0918_0203), (5, 0x023f_00ac), (5, 0x00cc_0034), (7, 0x0c89_02b9), (5,
    0x072f_0206), (42, 0x5508_1010), (8, 0x0745_017d), (7, 0x0660_014f), (11, 0x1e83_048e), (7, 0x0546_0119),
    (5, 0x0484_011b), (8, 0x0bc8_0241), (7, 0x0520_0136), (5, 0x02af_00bc), (7, 0x0651_01b5), (10,
    0x1228_0313), (31, 0xc920_0af1), (7, 0x0742_018f), (5, 0x01bc_0079), (5, 0x08e6_024e), (8, 0x0a38_0194),
    (8, 0x1031_02cc), (5, 0x046a_0120), (5, 0x04a5_0157), (8, 0x0779_0171), (5, 0x06f0_01af), (11,
    0x1165_0305), (5, 0x06d7_01b3), (5, 0x0538_016b), (5, 0x0245_00a7), (8, 0x0b68_028f),
];

#[rustfmt::skip]
const BEGUN_AGAIN: [(usize, u32); 110] = [
    (4354, 0xdce5_582d), (32075, 0xdadc_721b), (11, 0x25ee_04f9), (1, 0x0001_0001), (70179, 0x86de_b9f9),
    (27106, 0x690c_99ad), (3, 0x00e9_004f), (4, 0x0214_0099), (5, 0x0391_00e7), (115, 0xb88a_0728), (4099,
    0x287b_14d3), (4103, 0x9ca0_0e38), (4109, 0x77fa_3b99), (4109, 0x52a3_0ea6), (4111, 0x67cf_2c08), (4110,
    0xc6cd_2513), (4108, 0x6dfa_2f95), (4111, 0xef07_1b35), (4114, 0x6d53_1e3c), (4114, 0x3114_286b), (4111,
    0xa677_f16c), (4117, 0x60d7_17a3), (4115, 0x3f35_20a4), (4118, 0x73ef_2403), (4119, 0xb0a6_2e3e), (4118,
    0x2827_1943), (4123, 0xba0d_3381), (4121, 0xff78_1f6b), (4122, 0xec7a_308f), (4121, 0xc9b4_14f0), (4125,
    0x4c43_56b2), (4126, 0xb2d9_1d69), (4128, 0xa3d6_2774), (4127, 0xf615_24d3), (4130, 0x7235_2da3), (4130,
    0x7116_367d), (4129, 0x8508_28d2), (4130, 0x70e2_3aba), (4135, 0x51c0_1a2e), (4137, 0x94eb_30fa), (4136,
    0xd99c_49fc), (4134, 0x6e0f_31ee), (4136, 0x6721_2875), (4138, 0x822f_3411), (4139, 0x6e31_3900), (4137,
    0x8d86_3350), (4140, 0x1c2c_1dca), (4137, 0x8134_27cc), (4146, 0x4a8b_2eaa), (4139, 0x59fc_277b), (73,
    0xba44_2226), (47, 0xd986_1361), (164, 0xce8b_4fb9), (159, 0x2c09_4e3e), (146, 0x9e2f_4694), (174,
    0xc85c_56d7), (154, 0xc7d7_4ba5), (98, 0xc27d_2dfc), (154, 0xfad3_4540), (85, 0x1bb5_2359), (57,
    0xd853_17da), (115, 0xe296_2d31), (174, 0xd525_5643), (152, 0xc794_4b9f), (169, 0x6c4c_5399), (92,
    0xba8a_264c), (144, 0x5e54_427b), (76, 0xf2c7_2113), (149, 0xbf0e_4bbe), (70, 0xa8e1_2121), (130,
    0xb781_4214), (134, 0x8183_3fb4), (77, 0x2b65_2ac9), (89, 0x3f6b_31ed), (81, 0xade1_2d56), (55,
    0x8667_16e9), (165, 0xc63d_4bcc), (149, 0xac43_48fb), (72, 0xd03a_206e), (115, 0x19c7_3213), (68,
    0x155e_1c6a), (108, 0x9fee_38f0), (107, 0x06ec_32fb), (101, 0xc298_2cd6), (183, 0x4882_5aab), (158,
    0xf58a_4c23), (135, 0x59d9_41fc), (178, 0x94b3_576d), (128, 0xfa21_3b6a), (116, 0xb24f_399d), (150,
    0xf540_48fd), (126, 0xcfbc_39b4), (40, 0x6ffa_13a3), (135, 0xee55_3f9e), (172, 0xc872_55de), (191,
    0x9dcc_550b), (128, 0xbf2a_3a84), (92, 0x369b_2833), (74, 0xbf16_1f00), (125, 0x6970_3c5b), (140,
    0x75cd_4066), (102, 0x07e0_2f43), (99, 0x7c8c_2caa), (112, 0x23c3_32cc), (77, 0x2d8c_2223), (169,
    0xe3b6_4972), (73, 0x617f_1fa5), (96, 0xa98d_2df3), (93, 0x9e56_2d20), (119, 0x2110_3933),
];
