#include "core/crypto/random_source.h"

#include <string.h>

#include "check.h"
#include "test_forced_selftest.h"

/* The random source against draws an independent HMAC-SHA-256 computed (Python's hmac over random_source.c's fields),
   and what a page's secret rests on: another key draws other values, another call another value, and Math.random's key
   is not the key of the values that become secrets. */
static void random_source_selftest(void)
{
    static const char KEY[] = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    static const char OTHER[] = "010102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    static const uint8_t MATH_1[] = { 0xcb, 0x63, 0xc9, 0xe2, 0x61, 0x17, 0xcf, 0x12 };
    static const uint8_t VALUES_2[] = {
        0xf2, 0xc2, 0x3e, 0xe7, 0x51, 0xc4, 0xa2, 0x4d, 0xf5, 0x43, 0xe1, 0x98, 0xf0, 0xc4, 0xa6, 0xf9,
        0x24, 0x77, 0xcf, 0xb4, 0xfe, 0xc9, 0xd4, 0x03, 0xb7, 0x9c, 0xd4, 0x3e, 0x8e, 0xca, 0x6f, 0xf1,
        0x7d, 0x55, 0x9b, 0x2f, 0x1a, 0x73, 0xf6, 0x8d,
    };
    uint8_t math[8], one[40], two[40], b[40];
    char uuid[RANDOM_UUID_SIZE], again[RANDOM_UUID_SIZE];

    random_source_key(KEY);
    CHECK(random_source_draw(CONCOLIC_ENV_CALL_MATH_RANDOM, math, sizeof math) == 1 &&
              !memcmp(math, MATH_1, sizeof math),
          "the first Math.random draw is not HMAC-SHA-256 over its name under its key");
    random_source_draw(CONCOLIC_ENV_CALL_RANDOM_VALUES, one, sizeof one);
    CHECK(random_source_draw(CONCOLIC_ENV_CALL_RANDOM_VALUES, two, sizeof two) == 2 &&
              !memcmp(two, VALUES_2, sizeof two),
          "the second getRandomValues draw is not two blocks of HMAC-SHA-256 over its name under the platform's key");
    CHECK(memcmp(one, two, 8), "two getRandomValues draws answered one value");
    random_source_uuid(CONCOLIC_ENV_CALL_RANDOM_UUID, uuid);
    CHECK(strlen(uuid) == 36 && uuid[8] == '-' && uuid[14] == '4' && strchr("89ab", uuid[19]),
          "a drawn UUID is not a version 4 UUID");
    random_source_free();

    random_source_key(KEY);
    random_source_draw(CONCOLIC_ENV_CALL_RANDOM_VALUES, b, sizeof b);
    random_source_uuid(CONCOLIC_ENV_CALL_RANDOM_UUID, again);
    CHECK(!memcmp(b, one, sizeof b) && !strcmp(uuid, again), "the same key drew other values the second time");
    random_source_free();

    random_source_key(OTHER);
    random_source_draw(CONCOLIC_ENV_CALL_MATH_RANDOM, b, sizeof math);
    CHECK(memcmp(b, math, sizeof math), "another key's first Math.random draw is the same value");
    random_source_draw(CONCOLIC_ENV_CALL_RANDOM_VALUES, b, sizeof b);
    CHECK(memcmp(b, one, 8), "another key's first getRandomValues draw is the same value");
    random_source_free();

    CHECK(random_key_form(KEY) == NULL && random_key_form("00") != NULL && random_key_form("") != NULL &&
              random_key_form("0A0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f") != NULL,
          "a random key's form is not 64 lower-case hexadecimal digits");
}

TF_SELFTEST(random_source_selftest);
