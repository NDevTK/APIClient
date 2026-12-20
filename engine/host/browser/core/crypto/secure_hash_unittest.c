#include "core/crypto/secure_hash.h"

#include "check.h"
#include "test_forced_selftest.h"

/* FIPS PUB 180-4, CHECKED AGAINST PUBLISHED KNOWN ANSWERS — because a cryptographic primitive that agrees with
 * itself proves nothing at all. Every expected value below is transcribed from RFC 6234 §8.5's test driver,
 * which is the IETF's restatement of this standard and ships the vectors with it; the empty-message row is the
 * one this fixture adds, and its oracle is an independent implementation cross-checked against those same
 * eight published vectors before it was asked for the ninth.
 *
 * THE MESSAGES ARE CHOSEN FOR THE BLOCK BOUNDARY AND NOT FOR VARIETY. "abc" fits one block with room for the
 * padding. RFC 6234's TEST2_1 is 56 bytes, which for a 512-bit block leaves NO room for the 64-bit length —
 * so SHA-1 and SHA-256 must pad into a SECOND block, which is the case an implementation gets wrong. TEST2_2
 * is 112 bytes and does the same to the 1024-bit block of SHA-384 and SHA-512. The empty message exercises the
 * path where the padding is the entire message. */
static void secure_hash_selftest(void)
{
    static const char T1[]  = "abc";
    static const char T21[] = "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    static const char T22[] = "abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmn"
                              "hijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
    static const struct { SecureHashAlgorithm alg; const char *msg; size_t len; const char *hex; } KAT[] = {
        /* RFC 6234 §8.5, SHA1 tests 1 and 2 */
        { SECURE_HASH_SHA1,   T1,  sizeof T1 - 1,  "A9993E364706816ABA3E25717850C26C9CD0D89D" },
        { SECURE_HASH_SHA1,   T21, sizeof T21 - 1, "84983E441C3BD26EBAAE4AA1F95129E5E54670F1" },
        /* RFC 6234 §8.5, SHA256 tests 1 and 2 */
        { SECURE_HASH_SHA256, T1,  sizeof T1 - 1,
          "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD" },
        { SECURE_HASH_SHA256, T21, sizeof T21 - 1,
          "248D6A61D20638B8E5C026930C3E6039A33CE45964FF2167F6ECEDD419DB06C1" },
        /* RFC 6234 §8.5, SHA384 tests 1 and 2 */
        { SECURE_HASH_SHA384, T1,  sizeof T1 - 1,
          "CB00753F45A35E8BB5A03D699AC65007272C32AB0EDED163"
          "1A8B605A43FF5BED8086072BA1E7CC2358BAECA134C825A7" },
        { SECURE_HASH_SHA384, T22, sizeof T22 - 1,
          "09330C33F71147E83D192FC782CD1B4753111B173B3B05D2"
          "2FA08086E3B0F712FCC7C71A557E2DB966C3E9FA91746039" },
        /* RFC 6234 §8.5, SHA512 tests 1 and 2 */
        { SECURE_HASH_SHA512, T1,  sizeof T1 - 1,
          "DDAF35A193617ABACC417349AE20413112E6FA4E89A97EA2"
          "0A9EEEE64B55D39A2192992A274FC1A836BA3C23A3FEEBBD"
          "454D4423643CE80E2A9AC94FA54CA49F" },
        { SECURE_HASH_SHA512, T22, sizeof T22 - 1,
          "8E959B75DAE313DA8CF4F72814FC143F8F7779C6EB9F7FA1"
          "7299AEADB6889018501D289E4900F7E4331B99DEC4B5433A"
          "C7D329EEB6DD26545E96E55B874BE909" },
        /* The empty message: §5.1's padding is the whole of what is hashed. */
        { SECURE_HASH_SHA1,   "", 0, "DA39A3EE5E6B4B0D3255BFEF95601890AFD80709" },
        { SECURE_HASH_SHA256, "", 0,
          "E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855" },
        { SECURE_HASH_SHA384, "", 0,
          "38B060A751AC96384CD9327EB1B1E36A21FDB71114BE0743"
          "4C0CC7BF63F6E1DA274EDEBFE76F65FBD51AD2F14898B95B" },
        { SECURE_HASH_SHA512, "", 0,
          "CF83E1357EEFB8BDF1542850D66D8007D620E4050B5715DC"
          "83F4A921D36CE9CE47D0D13C5D85F2B0FF8318D2877EEC2F"
          "63B931BD47417A81A538327AF927DA3E" },
    };
    static const char HEX[] = "0123456789ABCDEF";
    size_t k;

    for (k = 0; k < sizeof KAT / sizeof KAT[0]; k++) {
        uint8_t out[SECURE_HASH_MAX_DIGEST];
        char got[2 * SECURE_HASH_MAX_DIGEST + 1];
        size_t n = secure_hash_digest_size(KAT[k].alg), i;
        SecureHash h;

        secure_hash_init(&h, KAT[k].alg);
        secure_hash_update(&h, (const uint8_t *)KAT[k].msg, KAT[k].len);
        secure_hash_finish(&h, out, sizeof out);
        for (i = 0; i < n; i++) { got[2 * i] = HEX[out[i] >> 4]; got[2 * i + 1] = HEX[out[i] & 15]; }
        got[2 * n] = 0;
        CHECK(strlen(KAT[k].hex) == 2 * n,
              "a known-answer row's digest is not the length FIPS 180-4 Figure 1 gives its algorithm — the row "
              "and the table disagree, and one of them is a transcription error");
        CHECK(strcmp(got, KAT[k].hex) == 0,
              "FIPS 180-4 answered a PUBLISHED known-answer vector wrongly — the port is wrong, and every "
              "digest this engine has ever produced is with it");
    }

    /* THE STREAMING SPLIT MUST NOT CHANGE THE ANSWER, which is the property the digest member depends on: it
       feeds ONE message block per turn and yields between them, so a partial-block buffer that mishandled a
       boundary would produce a different digest for the same message depending on how the scheduler sliced it.
       Every split of the 56-byte vector is taken, which is every state the buffer can be left in. */
    {
        size_t cut;

        for (cut = 0; cut <= sizeof T21 - 1; cut++) {
            uint8_t out[SECURE_HASH_MAX_DIGEST];
            char got[2 * SECURE_HASH_MAX_DIGEST + 1];
            size_t i;
            SecureHash h;

            secure_hash_init(&h, SECURE_HASH_SHA256);
            secure_hash_update(&h, (const uint8_t *)T21, cut);
            secure_hash_update(&h, (const uint8_t *)T21 + cut, (sizeof T21 - 1) - cut);
            secure_hash_finish(&h, out, sizeof out);
            for (i = 0; i < 32; i++) { got[2 * i] = HEX[out[i] >> 4]; got[2 * i + 1] = HEX[out[i] & 15]; }
            got[64] = 0;
            CHECK(strcmp(got, "248D6A61D20638B8E5C026930C3E6039A33CE45964FF2167F6ECEDD419DB06C1") == 0,
                  "a message split across two updates hashed differently from the same message in one — the "
                  "digest a page gets would then depend on where the scheduler happened to preempt the walk");
        }
    }
}

TF_SELFTEST(secure_hash_selftest);
