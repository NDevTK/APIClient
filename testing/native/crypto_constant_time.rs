//! testing/net_stack_constant_time.sh's driver: a primitive of crypto/ or of host/net_stack's crypto run with its secrets marked
//! undefined to Valgrind's Memcheck, as BoringSSL's constant-time validation marks them (CONSTTIME_SECRET). Memcheck
//! reports a conditional jump, or a memory address, computed from an undefined value, so a run with no report shows
//! that the compiled code has no branch or index that depends on a secret. Outside Valgrind the requests are no-ops.
//!
//!   crypto_constant_time <mode>
//!
//! `decap` is ML-KEM-768's decapsulation with the whole decapsulation key, and `aes` is AES's key schedule, its CBC
//! both ways and its GCM with the key and the text, by the CPU's instructions as Valgrind has them and without them.
//! `chacha` is ChaCha20-Poly1305 with the key and texts of a few lengths, one for each way that a length takes.
//! `control` branches on a marked byte, which Memcheck must report: the positive control that the marking is
//! armed.

use apiclient_net_stack::crypto::fipsmodule::mlkem::{
    MLKEM768_CIPHERTEXT_BYTES, MLKEM768_PUBLIC_KEY_BYTES, Mlkem768PrivateKey, mlkem768_decap,
    mlkem768_generate_key_external_seed,
};
use crypto::aes::AesKey;
use crypto::aes::gcm::AesGcm;
use crypto::cipher::e_chacha20poly1305::ChaCha20Poly1305;

/// memcheck.h's VG_USERREQ__MAKE_MEM_UNDEFINED and VG_USERREQ__MAKE_MEM_DEFINED: VG_USERREQ_TOOL_BASE('M', 'C')
/// plus one and two.
const MAKE_MEM_UNDEFINED: u64 = ((b'M' as u64) << 24 | (b'C' as u64) << 16) + 1;
const MAKE_MEM_DEFINED: u64 = ((b'M' as u64) << 24 | (b'C' as u64) << 16) + 2;

/// valgrind.h's VALGRIND_DO_CLIENT_REQUEST_EXPR on amd64 Linux for `request` over `len` bytes at `addr`.
#[cfg(all(target_arch = "x86_64", target_os = "linux"))]
fn client_request(request: u64, addr: *const u8, len: usize) {
    let args: [u64; 6] = [request, addr as u64, len as u64, 0, 0, 0];
    // SAFETY: Valgrind's special instruction sequence. The four rotations of rdi total 128 bits, so rdi is
    // unchanged; the xchg of rbx with itself is a no-op outside Valgrind, which leaves rdx at its default.
    // Under Valgrind, Memcheck reads the six words at rax and changes only the definedness bits it tracks.
    unsafe {
        std::arch::asm!(
            "rol rdi, 3",
            "rol rdi, 13",
            "rol rdi, 61",
            "rol rdi, 51",
            "xchg rbx, rbx",
            in("rax") args.as_ptr(),
            inout("rdx") 0u64 => _,
            inout("rdi") 0u64 => _,
            options(nostack),
        );
    }
}

#[cfg(not(all(target_arch = "x86_64", target_os = "linux")))]
fn client_request(_: u64, _: *const u8, _: usize) {
    panic!("the Valgrind client request is written for amd64 Linux");
}

/// CONSTTIME_SECRET and CONSTTIME_DECLASSIFY over `value`'s bytes.
fn secret<T: ?Sized>(value: &T) {
    client_request(
        MAKE_MEM_UNDEFINED,
        std::ptr::from_ref(value).cast(),
        size_of_val(value),
    );
}

fn declassify<T: ?Sized>(value: &T) {
    client_request(
        MAKE_MEM_DEFINED,
        std::ptr::from_ref(value).cast(),
        size_of_val(value),
    );
}

fn aes() {
    let (nonce, ivec) = ([3u8; 12], [5u8; 16]);
    for size in [16, 32] {
        let key: Vec<u8> = (0..size).collect();
        secret(&key[..]);
        for make in [AesKey::new, AesKey::portable] {
            let key = make(&key).expect("a key of AES");
            let mut blocks = [[7u8; 16]; 11];
            secret(&blocks);
            key.cbc_encrypt(&ivec, &mut blocks);
            key.cbc_decrypt(&ivec, &mut blocks);
            key.encrypt(&mut blocks[0]);
            declassify(&blocks);
            println!("aes {size}: {:02x?}", &blocks[0][..8]);
        }
        for make in [AesGcm::new, AesGcm::portable] {
            let gcm = make(&key).expect("a key of AES");
            let mut text = [9u8; 300];
            secret(&text);
            let tag = gcm.seal(&nonce, b"header", &mut text);
            declassify(&text);
            declassify(&tag);
            println!("gcm {size}: {:02x?} {:02x?}", &text[..8], &tag[..8]);
        }
    }
}

fn chacha() {
    let key = [7u8; 32];
    secret(&key);
    let key = ChaCha20Poly1305::new(&key);
    for length in [20, 150, 1350] {
        let mut text = vec![9u8; length];
        secret(&text[..]);
        let tag = key.seal(&[3; 12], b"header", &mut text);
        declassify(&text[..]);
        declassify(&tag);
        println!("chacha {length}: {:02x?} {:02x?}", &text[..8], &tag[..8]);
    }
}

fn main() {
    let mode = std::env::args()
        .nth(1)
        .expect("usage: crypto_constant_time <mode>");
    let seed: [u8; 64] = std::array::from_fn(|i| i as u8);
    let mut public_key = [0u8; MLKEM768_PUBLIC_KEY_BYTES];
    let key: Box<Mlkem768PrivateKey> = mlkem768_generate_key_external_seed(&mut public_key, &seed);
    match mode.as_str() {
        "decap" => {
            let ciphertext = [0x5au8; MLKEM768_CIPHERTEXT_BYTES];
            secret(&*key);
            let shared_secret = std::hint::black_box(mlkem768_decap(&ciphertext, &key));
            declassify(&shared_secret);
            declassify(&*key);
            println!("decap: {:02x?}", &shared_secret[..8]);
        }
        "aes" => aes(),
        "chacha" => chacha(),
        "control" => {
            let mut byte = [seed[0]];
            secret(&byte);
            if std::hint::black_box(byte[0]) == 0 {
                byte[0] = 1;
            }
            declassify(&byte);
            println!("control: {}", byte[0]);
        }
        other => panic!("mode {other}"),
    }
}
