/* core/crypto/random_source.c: see random_source.h. */
#include "core/crypto/random_source.h"

#include <string.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/crypto/hmac.h"
#include "solver/env_record.h"
#include "solver/flow.h"   /* flow_running: whose draw it is */

#define RANDOM_KEY_SIZE 32

/* HMAC's state with a key taken and no text, copied for each block: Math.random's and every other API's. */
static Hmac g_math, g_platform;
static int  g_ready;
/* The host's own draws of each API, which no path counts: a realm built before any flow runs. */
static uint32_t g_host_draws[CONCOLIC_ENV_CALL_N];

/* The APIs that draw, by the name their draws are made under, which a later build of the engine keeps. */
static const char *random_api_name(ConcolicEnvCall api)
{
    switch (api) {
    case CONCOLIC_ENV_CALL_MATH_RANDOM:        return "Math.random";
    case CONCOLIC_ENV_CALL_RANDOM_VALUES:      return "Crypto.getRandomValues";
    case CONCOLIC_ENV_CALL_RANDOM_UUID:        return "Crypto.randomUUID";
    case CONCOLIC_ENV_CALL_AES_KEY:            return "AES generate key";
    case CONCOLIC_ENV_CALL_LOCKS_CLIENT_ID:    return "Web Locks client id";
    case CONCOLIC_ENV_CALL_NAVIGATION_ID:      return "Performance Timeline navigation id";
    case CONCOLIC_ENV_CALL_HISTORY_ENTRY_UUID: return "session history entry UUID";
    case CONCOLIC_ENV_CALL_BLOB_URL:           return "blob URL";
    case CONCOLIC_ENV_CALL_FORM_BOUNDARY:      return "multipart/form-data boundary";
    case CONCOLIC_ENV_CALL_MEMORY_GROW:
    case CONCOLIC_ENV_CALL_TABLE_GROW:
    case CONCOLIC_ENV_CALL_N:                  break;
    }
    CHECK_FAIL("a random draw was asked of an API that draws no random value");
    return NULL;
}

const char *random_key_form(const char *v)
{
    return strlen(v) == 2 * RANDOM_KEY_SIZE && strspn(v, "0123456789abcdef") == 2 * RANDOM_KEY_SIZE
               ? NULL
               : "a random key that is not 64 lower-case hexadecimal digits";
}

char *random_key_draw(void)
{
    CHECK_FAIL("the host stated no random key, so every random value the page reads would be one anybody can compute; "
               "state it as `random-key 0 <64 hexadecimal digits>` in the environment the instance adopts before "
               "qjs_init");
    return NULL;
}

/* `m` keyed with `k` and ready for its text. */
static void random_hmac_keyed(Hmac *m, const uint8_t k[RANDOM_KEY_SIZE])
{
    hmac_begin(m, SECURE_HASH_SHA256, RANDOM_KEY_SIZE);
    hmac_key_update(m, k, RANDOM_KEY_SIZE);
    hmac_key_end(m);
}

/* `out` keyed with the key `label` names below `master`. */
static void random_key_derive(Hmac *out, const Hmac *master, const char *label)
{
    Hmac m = *master;
    uint8_t k[RANDOM_KEY_SIZE];

    hmac_text_update(&m, (const uint8_t *)label, strlen(label));
    hmac_finish(&m, k, sizeof k);
    random_hmac_keyed(out, k);
}

void random_source_key(const char *hex)
{
    uint8_t k[RANDOM_KEY_SIZE];
    Hmac master;

    DCHECK(!g_ready, "the random source was keyed twice in one agent");
    for (size_t i = 0; i < sizeof k; i++) {
        char hi = hex[2 * i], lo = hex[2 * i + 1];

        k[i] = (uint8_t)((hi <= '9' ? hi - '0' : hi - 'a' + 10) << 4 | (lo <= '9' ? lo - '0' : lo - 'a' + 10));
    }
    random_hmac_keyed(&master, k);
    random_key_derive(&g_math, &master, "Math.random");
    random_key_derive(&g_platform, &master, "platform");
    g_ready = 1;
}

void random_source_init(void)
{
    random_source_key(env_record_answer(ENV_RANDOM_KEY, 0));
    agent_state_flag("crypto", &g_ready, "the random source's keys, derived from the instance's");
}

void random_source_free(void)
{
    memset(&g_math, 0, sizeof g_math);
    memset(&g_platform, 0, sizeof g_platform);
    memset(g_host_draws, 0, sizeof g_host_draws);
    g_ready = 0;
}

static void put_le(uint8_t *p, uint32_t v)
{
    for (int i = 0; i < 4; i++) p[i] = (uint8_t)(v >> 8 * i);
}

uint32_t random_source_draw(ConcolicEnvCall api, uint8_t *out, size_t n)
{
    const char *name = random_api_name(api);
    const Hmac *key = api == CONCOLIC_ENV_CALL_MATH_RANDOM ? &g_math : &g_platform;
    const int path = flow_running() != NULL;
    uint32_t call;

    CHECK(g_ready, "a random value was drawn before the agent's key was derived");
    if (path) {
        call = concolic_env_call(api);
    } else {
        CHECK(g_host_draws[api] != UINT32_MAX, "the host's draws of a random API reached their last count");
        call = ++g_host_draws[api];
    }
    /* SP 800-108r1 §4.1: K(i) := PRF(K_IN, [i] || Label || 0x00 || Context || [L]); every field but the label has one
       length, so no two draws' inputs are one. */
    for (uint32_t block = 1; n > 0; block++) {
        uint8_t mac[RANDOM_KEY_SIZE], i[4], context[6];
        size_t take = n < sizeof mac ? n : sizeof mac;
        Hmac m = *key;

        put_le(i, block);
        context[0] = 0;
        context[1] = path ? 'p' : 'h';
        put_le(context + 2, call);
        hmac_text_update(&m, i, sizeof i);
        hmac_text_update(&m, (const uint8_t *)name, strlen(name));
        hmac_text_update(&m, context, sizeof context);
        hmac_finish(&m, mac, sizeof mac);
        memcpy(out, mac, take);
        out += take;
        n -= take;
    }
    return call;
}

void random_source_uuid(ConcolicEnvCall api, char out[RANDOM_UUID_SIZE])
{
    static const char HEX[] = "0123456789abcdef";
    uint8_t b[16];
    size_t n = 0;

    random_source_draw(api, b, sizeof b);
    b[6] = (uint8_t)((b[6] & 0x0F) | 0x40);   /* step 3: the version */
    b[8] = (uint8_t)((b[8] & 0x3F) | 0x80);   /* step 4: the variant */
    for (size_t i = 0; i < sizeof b; i++) {
        if (i == 4 || i == 6 || i == 8 || i == 10) out[n++] = '-';
        out[n++] = HEX[b[i] >> 4];
        out[n++] = HEX[b[i] & 0x0F];
    }
    out[n++] = 0;
    DCHECK(n == RANDOM_UUID_SIZE, "a UUID's string representation is 32 hexadecimal digits and 4 hyphens");
}
