/* Web Cryptography API §14 "SubtleCrypto interface": digest, sign, verify, importKey, encrypt, decrypt,
   exportKey and generateKey, each a step machine. A method normalizes its algorithm (§18.4.4), refuses what
   §14.3 refuses, performs the operation and settles a promise. What a key or a cipher is lives in its own file:
   secure_hash.c, hmac.c, aes_gcm.c, aes_gcm_key.c, jwk.c, crypto_key.c.

   Every input is of the page's size, so each walk takes one block per turn and rests on JS_STEP_YIELD. The
   page's bytes are copied once the algorithm is normalized, before the walk, so a page that writes to its
   buffer after the call does not change the answer.

   A name that is unknown external input forks over the operation's registered algorithms and NotSupportedError;
   outcome 0 is a registered row, since step_fork_run's outcome 0 is the ordinary completion. A message that
   holds unknown bytes gives a result derived from them, whose example is the real result over their example. */

/* Named residual. Not covered: a settled promise as a task. §14.3's methods queue a global task on the crypto
   task source to resolve or reject; sc_resolve queues a microtask, and sc_reject rejects at once. Next diff
   builds: a crypto task source in core/timing/task_source.h and JS_EnqueueCallTask at both exits, except for a
   normalization error, which §14.3 returns already rejected. Absence shows as: a `then` on a digest runs before
   microtasks that were queued by microtasks already waiting. */

/* Named residual. Not covered: unknown bytes of a key. importKey copies the raw bytes and forgets which of them are
   unknown, so a MAC or ciphertext under that key is presented as known; a JWK whose `k` is unknown is refused with
   a DataError. Next diff builds: the operands of [[handle]] kept on the CryptoKey, joined to every result computed
   with it. Absence shows as: a request signed with a key taken from a reply states a concrete signature. */
#include <math.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/crypto/aes_gcm.h"
#include "core/crypto/aes_gcm_key.h"
#include "core/crypto/crypto_key.h"
#include "core/crypto/hmac.h"
#include "core/crypto/secure_hash.h"
#include "core/crypto/subtle_crypto.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/concolic.h"

static JSClassID g_subtle_class;
static JSClassID g_obj_slot = JS_INVALID_CLASS_ID;
static int       g_id_digest = -1;
static int       g_id_sign = -1;
static int       g_id_verify = -1;
static int       g_id_import_key = -1;
static int       g_id_export_key = -1;
static int       g_id_generate_key = -1;
static int       g_id_encrypt = -1;
static int       g_id_decrypt = -1;
static JSAtom    g_atom_name = JS_ATOM_NULL;
static JSAtom    g_atom_hash = JS_ATOM_NULL;
static JSAtom    g_atom_length = JS_ATOM_NULL;
static JSAtom    g_atom_iv = JS_ATOM_NULL;
static JSAtom    g_atom_additional_data = JS_ATOM_NULL;
static JSAtom    g_atom_tag_length = JS_ATOM_NULL;
/* The runtime the atoms were interned in, which subtle_crypto_free needs. */
static JSRuntime *g_rt;

/* The interface test Web IDL §3.7.7 "Operations" makes of `this` for every member (idl_this_iface), before any
   argument is converted: a wrong receiver is refused without running the page's `toString`. Nothing inherits
   from SubtleCrypto, so the class id is the whole test. */
static bool subtle_crypto_is(JSValueConst v)
{
    DCHECK(g_subtle_class != 0, "a SubtleCrypto member ran before subtle_crypto_init declared the class");
    return JS_GetClassID(v) == g_subtle_class;
}

/* §32.2's registered names for "digest", in the order the fork numbers its outcomes. The names themselves are
   secure_hash_name's. */
static const SecureHashAlgorithm SD_REGISTERED[] = {
    SECURE_HASH_SHA256, SECURE_HASH_SHA384, SECURE_HASH_SHA512, SECURE_HASH_SHA1
};
#define SD_REGISTERED_N ((int)(sizeof SD_REGISTERED / sizeof SD_REGISTERED[0]))
/* One outcome past the rows: §18.4.4's NotSupportedError. */
#define SD_FORK_OUTCOMES (SD_REGISTERED_N + 1)

/* step_fork_run borrows the operation string, so it is static. */
static const char SD_FORK_OP[] = "SubtleCrypto.digest/normalizeAlgorithm";

/* §18.4.4's case-insensitive string match, ASCII only; every registered name is ASCII. */
static bool sd_name_matches(const char *a, const char *b)
{
    size_t i;

    for (i = 0; a[i] && b[i]; i++) {
        char x = a[i], y = b[i];

        if (x >= 'a' && x <= 'z') x = (char)(x - 'a' + 'A');
        if (y >= 'a' && y <= 'z') y = (char)(y - 'a' + 'A');
        if (x != y) return false;
    }
    return a[i] == b[i];
}

/* The promise every §14.3 method returns, with its resolving functions. `started` rather than a stage guards
   its creation: a suspended request re-enters at the stage it parked on, and a fork can visit a state whose
   prologue has not run, where a zeroed JSValue is the integer 0. */
typedef struct {
    JSValue promise;    /* owned */
    JSValue funcs[2];   /* [resolve, reject] (owned) */
    uint8_t started;
} ScPromise;

static void sc_promise_visit(JSContext *ctx, ScPromise *p, JSStepVisit *v)
{
    if (!p->started)
        return;
    v->val(ctx, &p->promise);
    v->val(ctx, &p->funcs[0]);
    v->val(ctx, &p->funcs[1]);
}

/* "Let promise be a new Promise", made before anything can fail, so every exit settles the same promise. The
   page cannot see it before the method returns. */
static void sc_promise_begin(JSContext *ctx, ScPromise *p)
{
    JSValue funcs[2];

    DCHECK(!p->started, "a §14.3 method minted a second promise capability over its first — the prologue is "
                        "guarded by `started` and not by the stage, because a suspended request re-enters at "
                        "the stage it parked on");
    p->promise = p->funcs[0] = p->funcs[1] = JS_UNDEFINED;
    p->promise = JS_NewPromiseCapability(ctx, funcs);
    CHECK(!JS_IsException(p->promise),
          "a §14.3 method's promise capability could not be allocated — a member that answers with neither a "
          "promise nor a throw is a call a page can only hang on");
    p->funcs[0] = funcs[0];
    p->funcs[1] = funcs[1];
    p->started = 1;
}

/* Reject the promise with the pending exception and return it. */
static int sc_reject(JSContext *ctx, ScPromise *p, JSValue *presult)
{
    JSValue exc = JS_GetException(ctx);

    DCHECK(p->started, "a §14.3 method rejected before it created its promise — every failure step of these "
                       "algorithms settles the promise the method creates, so the capability is built before "
                       "the first thing that can fail rather than at the step the standard numbers it");
    if (JS_CallAsFlow(ctx, p->funcs[1], exc) < 0)
        JS_FreeValue(ctx, JS_GetException(ctx));
    JS_FreeValue(ctx, exc);
    *presult = p->promise;
    p->promise = JS_UNDEFINED;
    return JS_STEP_DONE;
}

/* Queue the resolution with `result`, which is consumed, and return the promise. */
static int sc_resolve(JSContext *ctx, ScPromise *p, JSValue result, JSValue *presult)
{
    JSValueConst args[1];

    DCHECK(p->started, "a §14.3 method resolved before it created its promise");
    args[0] = result;
    JS_EnqueueCallJob(ctx, p->funcs[0], 1, args);
    JS_FreeValue(ctx, result);
    *presult = p->promise;
    p->promise = JS_UNDEFINED;
    return JS_STEP_DONE;
}

#define SD_STAGES(X)                                                                                          \
    X(SD_NAME, "Web Cryptography §18.4.4 normalizing an algorithm step 2 (Get(alg, \"name\") — the required "  \
              "member of the Algorithm dictionary the object arm is converted to)")                           \
    X(SD_NAME_STR, "Web Cryptography §18.4.4 normalizing an algorithm step 2 (converting alg[\"name\"] to "    \
                   "its DOMString)")                                                                          \
    X(SD_SELECT, "Web Cryptography §18.4.4 normalizing an algorithm step 5 (the case-insensitive lookup of "   \
                 "algName in the \"digest\" operation's registeredAlgorithms, and §14.3.5 step 3's rejection " \
                 "for a name no row registers)")                                                              \
    X(SD_COPY, "Web Cryptography §14.3.5 step 4 (get a copy of the bytes held by the data parameter)")         \
    X(SD_BLOCK, "FIPS 180-4 §6.1.2 / §6.2.2 / §6.4.2 step 1-4 for ONE message block M(i), which is §32.3.1's " \
                "digest operation performed one block at a time")                                             \
    X(SD_FINISH, "Web Cryptography §14.3.5 steps 10-12 (queue a global task on the crypto task source to "     \
                 "create an ArrayBuffer in realm containing digest and resolve promise with it)")
enum { IDL_STEP_STAGE_BASE(SD_STAGES) SD_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SD_STEPS[] = { SD_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    ScPromise  p;
    JSValue    name_v;     /* alg["name"] as read, then its string, or the unknown itself (owned) */
    JSValue    bytes;      /* step 4's copy, an ArrayBuffer (owned) */
    SecureHash hash;       /* plain data: forks, parks and resumes copy its bytes */
    uint32_t   off;        /* how much of `bytes` is hashed */
    uint8_t    alg;        /* the SecureHashAlgorithm selected */
    uint8_t    has_example; /* every unknown run of the message holds its example */
    JSValue    operands;   /* the message's unknown runs (sc_operand_bytes), or JS_UNDEFINED (owned) */
} SdState;

static void sd_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    SdState *s = st;

    sc_promise_visit(ctx, &s->p, v);
    if (!s->p.started)
        return;
    v->val(ctx, &s->name_v);
    v->val(ctx, &s->bytes);
    v->val(ctx, &s->operands);
}

/* Web IDL §3.2.26 "Buffer source types", get a copy of the bytes held by the buffer source, as a new ArrayBuffer
   (owned) or an exception. `src` has passed the conversion, so its buffer is neither shared nor resizable. */
static JSValue sc_copy_buffer_source(JSContext *ctx, JSValueConst src)
{
    JSValue view_buf = JS_UNDEFINED;
    JSValueConst ab = src;
    size_t off = 0, len = 0;
    uint32_t whole = 0;
    const uint8_t *base;
    JSValue copy;

    /* Step 7, asked first: a detached buffer is the empty byte sequence, and JS_GetArrayBufferView refuses a
       view over one as out of bounds. */
    if (JS_IsDetachedBufferSource(src))
        return JS_NewArrayBufferCopy(ctx, (const uint8_t *)"", 0);

    if (!JS_IsArrayBuffer(src)) {
        view_buf = JS_GetArrayBufferView(ctx, src, &off, &len);
        DCHECK(!JS_IsException(view_buf),
               "§3.2.26's step 5 refused a view whose buffer is neither detached, nor shared, nor resizable — "
               "the IDL_BUFFERSOURCE conversion performs the brand test and both refusals once and step 7 is "
               "asked above, so the only remaining cause of an out-of-bounds view has grown a fourth case");
        ab = view_buf;
    }
    base = JS_GetBufferBytes(ab, &whole);
    if (JS_IsArrayBuffer(src)) {
        off = 0;
        len = whole;
    }
    DCHECK(base != NULL || whole == 0,
           "§3.2.26 reached a live buffer with no storage — step 7 answered for the detached case above, so a "
           "NULL here is a buffer that is neither detached nor allocated");
    DCHECK(off + len <= (size_t)whole,
           "a BufferSource's byte range reaches past its own buffer — the offset and the length come from the "
           "view and the size from the buffer, and the three are one fact");
    /* An empty buffer may have no storage. */
    copy = JS_NewArrayBufferCopy(ctx, base ? base + off : (const uint8_t *)"", len);
    JS_FreeValue(ctx, view_buf);
    return copy;
}

/* Append `label`, then `more` (consumed) — spread when it is an operand array — to the operand list `*ops`,
   which is created on first use. */
static void sc_ops_append(JSContext *ctx, JSValue *ops, const char *label, JSValue more, bool spread)
{
    int64_t k = 0, n = 0, i;

    if (JS_IsUndefined(*ops)) {
        *ops = JS_NewArray(ctx);
        CHECK(!JS_IsException(*ops), "OOM listing the unknown operands of a SubtleCrypto result");
    }
    CHECK(JS_GetLength(ctx, *ops, &k) == 0, "an operand list's length could not be read");
    CHECK(JS_DefinePropertyValueUint32(ctx, *ops, (uint32_t)k++, JS_NewString(ctx, label), JS_PROP_C_W_E) >= 0,
          "OOM listing the unknown operands of a SubtleCrypto result");
    if (!spread) {
        CHECK(JS_DefinePropertyValueUint32(ctx, *ops, (uint32_t)k, more, JS_PROP_C_W_E) >= 0,
              "OOM listing the unknown operands of a SubtleCrypto result");
        return;
    }
    CHECK(JS_GetLength(ctx, more, &n) == 0, "an operand list's length could not be read");
    for (i = 0; i < n; i++)
        CHECK(JS_DefinePropertyValueUint32(ctx, *ops, (uint32_t)k++, JS_GetPropertyUint32(ctx, more, (uint32_t)i),
                                           JS_PROP_C_W_E) >= 0,
              "OOM listing the unknown operands of a SubtleCrypto result");
    JS_FreeValue(ctx, more);
}

/* A copy of the bytes of the buffer source `v` (owned). Its unknown runs (concolic_buffer_operands) are appended
   to `*ops` after `label`, and `*has_example` is cleared where the copied bytes of a run are not its example. */
static JSValue sc_operand_bytes(JSContext *ctx, JSValueConst v, const char *label, JSValue *ops,
                                bool *has_example)
{
    JSValue copy = sc_copy_buffer_source(ctx, v), runs;
    const uint8_t *p;
    uint32_t len = 0;
    bool ex = true;

    if (JS_IsException(copy))
        return copy;
    p = JS_GetBufferBytes(copy, &len);
    runs = concolic_buffer_operands(ctx, v, p ? p : (const uint8_t *)"", len, false, &ex);
    if (!JS_IsUndefined(runs)) {
        sc_ops_append(ctx, ops, label, runs, true);
        if (!ex)
            *has_example = false;
    }
    return copy;
}

static int sd_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                   JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    SdState *s = st;
    JSValueConst alg  = argc > 0 ? argv[0] : JS_UNDEFINED;
    JSValueConst data = argc > 1 ? argv[1] : JS_UNDEFINED;
    int r;

    *presult = JS_UNDEFINED;

    /* Every slot is written, since a zeroed JSValue is the integer 0 and not JS_UNDEFINED. */
    if (!s->p.started) {
        s->name_v = s->bytes = s->operands = JS_UNDEFINED;
        s->off = 0;
        s->alg = (uint8_t)SECURE_HASH_SHA256;
        s->has_example = 1;
        sc_promise_begin(ctx, &s->p);
        DCHECK(argc >= 2, "§14.3.5's digest ran with fewer than its two declared arguments — Web IDL §3.6 "
                          "step 5 refuses that in the prologue and §3.7.7 turns the refusal into a rejection, "
                          "so the body is only ever entered with both");
    }
    /* A throw from the `name` read or its ToString reaches the helper that asked, as -1, which also ends the
       request. No other stage makes a request that can throw. */
    DCHECK(!JS_IsException(cb_result) || hdr->stage == SD_NAME || hdr->stage == SD_NAME_STR,
           "§14.3.5 was delivered an abrupt completion at a stage that parks on no request able to throw — "
           "only the `name` read and its ToString run the page's code, so this machine has grown a request "
           "kind it does not answer for, and the stage it arrived at frees the delivery and continues with "
           "the throw still live in the context");

    STEP_DISPATCH(SD_STAGES, hdr->stage, "Web Cryptography §14.3.5 digest(algorithm, data)", JS_STEP_ABRUPT);

    STEP_ARM(SD_NAME);
    /* A DOMString is the name itself (§18.4.4), and so is an unknown value. An object's `name` read can run the
       page's code. */
    if (JS_IsString(alg)) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->name_v = JS_DupValue(ctx, alg);
    } else if (concolic_is(alg)) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->name_v = JS_DupValue(ctx, alg);
    } else {
        r = step_getprop_run(ctx, hdr, alg, g_atom_name, cb_result, &s->name_v, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
    }
    STEP_GOTO(hdr->stage, SD_NAME_STR, &hdr->get_phase, &hdr->str_phase, NULL);

    STEP_ARM(SD_NAME_STR);
    /* Web IDL §3.2.17 "Dictionary types": an undefined required member is a TypeError. */
    if (JS_IsUndefined(s->name_v)) {
        JS_FreeValue(ctx, cb_result);
        JS_ThrowTypeError(ctx, "the algorithm passed to SubtleCrypto.digest has no `name`, which the Algorithm "
                               "dictionary declares as a required member");
        return sc_reject(ctx, &s->p, presult);
    }
    if (!JS_IsString(s->name_v) && !concolic_is(s->name_v)) {
        JSValue str;

        r = step_tostring_run(ctx, hdr, s->name_v, cb_result, &str, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        JS_FreeValue(ctx, s->name_v);
        s->name_v = str;
    } else {
        JS_FreeValue(ctx, cb_result);
    }
    cb_result = JS_UNDEFINED;
    STEP_GOTO(hdr->stage, SD_SELECT, &hdr->get_phase, &hdr->str_phase, NULL);

    STEP_ARM(SD_SELECT);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    if (concolic_is(s->name_v)) {
        int arm = 0;

        r = step_fork_run(ctx, hdr, s->name_v, SD_FORK_OP, SD_FORK_OUTCOMES, JS_OUTCOME_REAL_UNSTATED, &arm);
        if (r > 0) return r;
        DCHECK(arm >= 0 && arm < SD_FORK_OUTCOMES,
               "§18.4.4's registry fork answered with an outcome it did not declare");
        if (arm == SD_REGISTERED_N) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "%s",
                                 "the algorithm named is not a registered `digest` algorithm");
            return sc_reject(ctx, &s->p, presult);
        }
        s->alg = (uint8_t)SD_REGISTERED[arm];
    } else {
        const char *nm = JS_ToCString(ctx, s->name_v);
        int i;

        CHECK(nm != NULL, "§18.4.4's algName could not be read back as UTF-8 after its own ToString produced "
                          "it — the string exists and this cannot fail for a reason the algorithm has an "
                          "answer for");
        for (i = 0; i < SD_REGISTERED_N; i++)
            if (sd_name_matches(nm, secure_hash_name(SD_REGISTERED[i]))) break;
        if (i == SD_REGISTERED_N) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "'%s' is not a registered `digest` algorithm", nm);
            JS_FreeCString(ctx, nm);
            return sc_reject(ctx, &s->p, presult);
        }
        JS_FreeCString(ctx, nm);
        s->alg = (uint8_t)SD_REGISTERED[i];
    }
    STEP_GOTO(hdr->stage, SD_COPY, &hdr->get_phase, &hdr->str_phase, NULL);

    STEP_ARM(SD_COPY);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    /* Step 4. */
    {
        bool has_example = true;

        s->bytes = sc_operand_bytes(ctx, data, "data", &s->operands, &has_example);
        CHECK(!JS_IsException(s->bytes), "§14.3.5 step 4's copy of the message could not be allocated");
        s->has_example = has_example ? 1u : 0u;
    }
    secure_hash_init(&s->hash, (SecureHashAlgorithm)s->alg);
    s->off = 0;
    STEP_GOTO(hdr->stage, SD_BLOCK, &hdr->get_phase, &hdr->str_phase, NULL);

    STEP_ARM(SD_BLOCK);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    {
        uint32_t len = 0;
        const uint8_t *p = JS_GetBufferBytes(s->bytes, &len);
        size_t block = secure_hash_block_size((SecureHashAlgorithm)s->alg);
        size_t take;

        DCHECK(p != NULL || len == 0,
               "§14.3.5 step 4's own copy of the message is detached — nothing but this machine holds it, and "
               "the whole reason step 4 copies is that the page cannot reach these bytes");
        DCHECK(s->off <= len, "the message walk is past the end of its own copy");
        take = (size_t)len - s->off < block ? (size_t)len - s->off : block;
        if (take > 0) {
            secure_hash_update(&s->hash, p + s->off, take);
            s->off += (uint32_t)take;
            return JS_STEP_YIELD;
        }
        DCHECK(s->off == len, "the message walk stopped short of its own copy with a whole block still in it");
    }
    STEP_GOTO(hdr->stage, SD_FINISH, &hdr->get_phase, &hdr->str_phase, NULL);

    STEP_ARM(SD_FINISH);
    JS_FreeValue(ctx, cb_result);
    {
        uint8_t digest[SECURE_HASH_MAX_DIGEST];
        JSValue result;

        /* Steps 9 and 11. A C member runs in the realm that defined it, which is step 5's relevant realm of `this`. */
        secure_hash_finish(&s->hash, digest, sizeof digest);
        result = JS_NewArrayBufferCopy(ctx, digest, secure_hash_digest_size((SecureHashAlgorithm)s->alg));
        CHECK(!JS_IsException(result), "§14.3.5 step 11's ArrayBuffer could not be allocated");
        if (!JS_IsUndefined(s->operands)) {
            char op[64];

            snprintf(op, sizeof op, "digest(%s)", secure_hash_name((SecureHashAlgorithm)s->alg));
            if (!s->has_example) {
                JS_FreeValue(ctx, result);
                result = JS_UNDEFINED;
            }
            result = concolic_new_derived_list(ctx, op, s->operands, result);
            DCHECK(!JS_IsUninitialized(result), "the message was recorded as holding unknown bytes and the "
                                                "derivation found none — one fact read at two stages");
        }
        return sc_resolve(ctx, &s->p, result, presult);
    }
}

static const IdlStepDecl SD_DECL = {
    sd_step, sizeof(SdState), sd_visit, NULL,
    "Web Cryptography §14.3.5 digest(algorithm, data)", SD_STEPS,
    /* catches_abrupt: step 3 rejects for an error normalizing the algorithm, a throwing `name` getter included. */
    1
};

/* §14.3.3 "The sign method" and §14.3.4 "The verify method", one machine told apart by its magic. verify also
   copies a signature, and answers a boolean where sign answers the MAC. The key is walked a block at a time as
   well as the message: FIPS 198-1 §4 hashes a key longer than a block, and a page chooses its length. */

enum { SC_M_SIGN = 0, SC_M_VERIFY };

/* Static, since step_fork_run borrows the string and a replay matches on it. */
static const char SV_FORK_OP_SIGN[]   = "SubtleCrypto.sign/normalizeAlgorithm";
static const char SV_FORK_OP_VERIFY[] = "SubtleCrypto.verify/normalizeAlgorithm";

/* "sign" and "verify" register HMAC alone (§31.2). A short registry conforms: §18.5.1 requires no algorithm. */
#define SV_REGISTERED_N 1
#define SV_FORK_OUTCOMES (SV_REGISTERED_N + 1)

#define SV_STAGES(X)                                                                                          \
    X(SV_NAME, "Web Cryptography §18.4.4 normalizing an algorithm step 2 (Get(alg, \"name\") for the sign or "  \
               "verify operation)")                                                                            \
    X(SV_NAME_STR, "Web Cryptography §18.4.4 normalizing an algorithm step 2 (converting alg[\"name\"] to its " \
                   "DOMString)")                                                                               \
    X(SV_SELECT, "Web Cryptography §18.4.4 normalizing an algorithm step 5 (the case-insensitive lookup of "    \
                 "algName in the sign or verify operation's registeredAlgorithms)")                            \
    X(SV_CHECK, "Web Cryptography §14.3.3 steps 4 and 9-10 / §14.3.4 steps 4-5 and 10-11 (the copies of the "   \
                "message and the signature, and the two InvalidAccessError refusals over the key)")            \
    X(SV_KEY, "FIPS 198-1 §4 Table 1 steps 1-3 for ONE block of K, which is §31.6.1's MAC Generation reading "  \
              "the key represented by the [[handle]] internal slot one block at a time")                       \
    X(SV_TEXT, "FIPS 198-1 §4 Table 1 step 5 for ONE block of `text`, which is §31.6.1's MAC Generation "       \
               "appending the message one block at a time")                                                    \
    X(SV_FINISH, "Web Cryptography §14.3.3 steps 12-14 / §14.3.4 steps 13-14 (queue a global task on the "      \
                 "crypto task source and resolve promise)")
enum { IDL_STEP_STAGE_BASE(SV_STAGES) SV_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SV_STEPS[] = { SV_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    ScPromise p;
    JSValue   name_v;      /* alg["name"] as read, then its string, or the unknown itself (owned) */
    JSValue   handle;      /* the key's bytes, from [[handle]] (owned) */
    JSValue   bytes;       /* the message's copy (owned) */
    JSValue   sig;         /* verify's copy of the signature; JS_UNDEFINED for sign (owned) */
    Hmac      mac;         /* plain data: forks, parks and resumes copy its bytes */
    uint64_t  key_off;     /* how much of the key is read */
    uint32_t  off;         /* how much of `bytes` is read */
    uint8_t   alg;         /* the SecureHashAlgorithm of the key's `hash` */
    uint8_t   has_example; /* every unknown run of the operands holds its example */
    JSValue   operands;    /* the unknown runs of the signature and the message, or JS_UNDEFINED (owned) */
} SvState;

static void sv_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    SvState *s = st;

    sc_promise_visit(ctx, &s->p, v);
    if (!s->p.started)
        return;
    v->val(ctx, &s->name_v);
    v->val(ctx, &s->handle);
    v->val(ctx, &s->bytes);
    v->val(ctx, &s->sig);
    v->val(ctx, &s->operands);
}

/* §14.3.3 step 9, §14.3.4 step 10: whether the key is one of the named algorithm. The comparison is exact
   because this engine wrote both names: §18.4.4 replaces the page's spelling with the registered one. */
static bool sv_key_algorithm_is(JSContext *ctx, JSValueConst key, const char *name)
{
    JSValue slot = crypto_key_algorithm(ctx, key), v;
    const char *nm;
    bool same;

    v = JS_GetPropertyStr(ctx, slot, "name");
    JS_FreeValue(ctx, slot);
    nm = JS_ToCString(ctx, v);
    JS_FreeValue(ctx, v);
    CHECK(nm != NULL, "a CryptoKey's [[algorithm]].name could not be read back as UTF-8 — this engine wrote it "
                      "from a registered algorithm name");
    same = strcmp(nm, name) == 0;
    JS_FreeCString(ctx, nm);
    return same;
}

static int sv_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                   JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    SvState *s = st;
    const int magic = idl_step_magic(hdr);
    const bool verifying = magic == SC_M_VERIFY;
    /* The two members differ only in where `data` stands. */
    JSValueConst alg  = argc > 0 ? argv[0] : JS_UNDEFINED;
    JSValueConst key  = argc > 1 ? argv[1] : JS_UNDEFINED;
    JSValueConst sig  = verifying ? (argc > 2 ? argv[2] : JS_UNDEFINED) : JS_UNDEFINED;
    JSValueConst data = verifying ? (argc > 3 ? argv[3] : JS_UNDEFINED) : (argc > 2 ? argv[2] : JS_UNDEFINED);
    int r;

    *presult = JS_UNDEFINED;

    if (!s->p.started) {
        s->name_v = s->handle = s->bytes = s->sig = s->operands = JS_UNDEFINED;
        s->key_off = 0;
        s->off = 0;
        s->alg = (uint8_t)SECURE_HASH_SHA256;
        s->has_example = 0;
        sc_promise_begin(ctx, &s->p);
        DCHECK(argc >= (verifying ? 4 : 3),
               "§14.3.3 or §14.3.4 ran with fewer than its declared arguments — Web IDL §3.6 step 5 refuses "
               "that in the prologue and §3.7.7 turns the refusal into a rejection, so the body is only ever "
               "entered with all of them");
        DCHECK(magic == SC_M_SIGN || magic == SC_M_VERIFY,
               "the sign/verify machine ran under a magic neither member declares");
    }
    /* Only the `name` read and its ToString make a request that can throw. */
    DCHECK(!JS_IsException(cb_result) || hdr->stage == SV_NAME || hdr->stage == SV_NAME_STR,
           "§14.3.3/§14.3.4 was delivered an abrupt completion at a stage that parks on no request able to "
           "throw — only the `name` read and its ToString run the page's code");

    STEP_DISPATCH(SV_STAGES, hdr->stage, "Web Cryptography §14.3.3 sign / §14.3.4 verify", JS_STEP_ABRUPT);

    STEP_ARM(SV_NAME);
    if (JS_IsString(alg) || concolic_is(alg)) {
        /* A DOMString is the name itself, and so is an unknown value. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->name_v = JS_DupValue(ctx, alg);
    } else {
        r = step_getprop_run(ctx, hdr, alg, g_atom_name, cb_result, &s->name_v, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
    }
    STEP_GOTO(hdr->stage, SV_NAME_STR, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(SV_NAME_STR);
    if (JS_IsUndefined(s->name_v)) {
        JS_FreeValue(ctx, cb_result);
        JS_ThrowTypeError(ctx, "the algorithm passed to SubtleCrypto.%s has no `name`, which the Algorithm "
                               "dictionary declares as a required member", verifying ? "verify" : "sign");
        return sc_reject(ctx, &s->p, presult);
    }
    if (!JS_IsString(s->name_v) && !concolic_is(s->name_v)) {
        JSValue str;

        r = step_tostring_run(ctx, hdr, s->name_v, cb_result, &str, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        JS_FreeValue(ctx, s->name_v);
        s->name_v = str;
    } else {
        JS_FreeValue(ctx, cb_result);
    }
    cb_result = JS_UNDEFINED;
    STEP_GOTO(hdr->stage, SV_SELECT, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(SV_SELECT);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    if (concolic_is(s->name_v)) {
        int arm = 0;

        r = step_fork_run(ctx, hdr, s->name_v, verifying ? SV_FORK_OP_VERIFY : SV_FORK_OP_SIGN,
                          SV_FORK_OUTCOMES, JS_OUTCOME_REAL_UNSTATED, &arm);
        if (r > 0) return r;
        DCHECK(arm >= 0 && arm < SV_FORK_OUTCOMES,
               "§18.4.4's registry fork answered with an outcome it did not declare");
        if (arm == SV_REGISTERED_N) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "the algorithm named is not a registered `%s` "
                                 "algorithm", verifying ? "verify" : "sign");
            return sc_reject(ctx, &s->p, presult);
        }
    } else {
        const char *nm = JS_ToCString(ctx, s->name_v);
        bool known;

        CHECK(nm != NULL, "§18.4.4's algName could not be read back as UTF-8 after its own ToString produced "
                          "it");
        known = sd_name_matches(nm, "HMAC");
        if (!known) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "'%s' is not a registered `%s` algorithm", nm,
                                 verifying ? "verify" : "sign");
            JS_FreeCString(ctx, nm);
            return sc_reject(ctx, &s->p, presult);
        }
        JS_FreeCString(ctx, nm);
    }
    STEP_GOTO(hdr->stage, SV_CHECK, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(SV_CHECK);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    {
        bool has_example = true;
        uint32_t handle_len = 0;

        /* The copies come before the two refusals below, as the steps do. */
        if (verifying) {
            s->sig = sc_operand_bytes(ctx, sig, "signature", &s->operands, &has_example);
            CHECK(!JS_IsException(s->sig), "§14.3.4 step 4's copy of the signature could not be allocated");
        }
        s->bytes = sc_operand_bytes(ctx, data, "data", &s->operands, &has_example);
        CHECK(!JS_IsException(s->bytes), "the copy of the message could not be allocated");
        s->has_example = (!JS_IsUndefined(s->operands) && has_example) ? 1 : 0;

        /* §14.3.3 step 9, §14.3.4 step 10. */
        if (!sv_key_algorithm_is(ctx, key, "HMAC")) {
            JS_ThrowDOMException(ctx, "InvalidAccessError", "%s",
                                 "the key was not created for the algorithm this call names");
            return sc_reject(ctx, &s->p, presult);
        }
        /* §14.3.3 step 10, §14.3.4 step 11. */
        if ((crypto_key_usages(ctx, key) &
             (uint32_t)(verifying ? CRYPTO_KEY_USAGE_VERIFY : CRYPTO_KEY_USAGE_SIGN)) == 0) {
            JS_ThrowDOMException(ctx, "InvalidAccessError", "the key's usages do not include '%s'",
                                 verifying ? "verify" : "sign");
            return sc_reject(ctx, &s->p, presult);
        }
        /* §31.6.1 and §31.6.2 step 1. */
        s->handle = crypto_key_handle(ctx, key);
        (void)JS_GetBufferBytes(s->handle, &handle_len);
        s->alg = (uint8_t)hmac_key_hash(ctx, key);
        hmac_begin(&s->mac, (SecureHashAlgorithm)s->alg, handle_len);
        s->key_off = 0;
        s->off = 0;
    }
    STEP_GOTO(hdr->stage, SV_KEY, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(SV_KEY);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    {
        uint32_t len = 0;
        const uint8_t *p = JS_GetBufferBytes(s->handle, &len);
        size_t block = hmac_block(&s->mac);
        size_t take;

        DCHECK(p != NULL || len == 0,
               "a CryptoKey's [[handle]] is detached — nothing but this engine holds it, and §31.6.4 step 9 "
               "copied the bytes into it precisely so no page can reach them");
        DCHECK(s->key_off <= (uint64_t)len, "the key walk is past the end of the [[handle]]");
        take = (size_t)((uint64_t)len - s->key_off) < block ? (size_t)((uint64_t)len - s->key_off) : block;
        if (take > 0) {
            hmac_key_update(&s->mac, p + s->key_off, take);
            s->key_off += (uint64_t)take;
            return JS_STEP_YIELD;
        }
        DCHECK(s->key_off == (uint64_t)len, "the key walk stopped short with a whole block still in it");
        hmac_key_end(&s->mac);
    }
    STEP_GOTO(hdr->stage, SV_TEXT, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(SV_TEXT);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    {
        uint32_t len = 0;
        const uint8_t *p = JS_GetBufferBytes(s->bytes, &len);
        size_t block = hmac_block(&s->mac);
        size_t take;

        DCHECK(p != NULL || len == 0, "this algorithm's own copy of the message is detached");
        DCHECK(s->off <= len, "the message walk is past the end of its own copy");
        take = (size_t)len - s->off < block ? (size_t)len - s->off : block;
        if (take > 0) {
            hmac_text_update(&s->mac, p + s->off, take);
            s->off += (uint32_t)take;
            return JS_STEP_YIELD;
        }
        DCHECK(s->off == len, "the message walk stopped short with a whole block still in it");
    }
    STEP_GOTO(hdr->stage, SV_FINISH, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(SV_FINISH);
    JS_FreeValue(ctx, cb_result);
    {
        uint8_t mac[SECURE_HASH_MAX_DIGEST];
        size_t mac_len = hmac_mac_size((SecureHashAlgorithm)s->alg);
        JSValue result;

        /* FIPS 198-1 §4 Table 1 steps 6 to 9. */
        hmac_finish(&s->mac, mac, sizeof mac);
        if (verifying) {
            /* §31.6.2 step 2, in constant time (hmac_mac_equal). */
            uint32_t sig_len = 0;
            const uint8_t *sp = JS_GetBufferBytes(s->sig, &sig_len);
            bool ok = hmac_mac_equal(mac, mac_len, sp ? sp : (const uint8_t *)"", sig_len);

            result = JS_NewBool(ctx, ok);
        } else {
            /* §14.3.3 step 13. */
            result = JS_NewArrayBufferCopy(ctx, mac, mac_len);
            CHECK(!JS_IsException(result), "§14.3.3 step 13's ArrayBuffer could not be allocated");
        }
        if (!JS_IsUndefined(s->operands)) {
            JSValue example = s->has_example ? result : JS_UNDEFINED;

            if (!s->has_example)
                JS_FreeValue(ctx, result);
            result = concolic_new_derived_list(ctx, verifying ? "verify" : "sign", s->operands, example);
            DCHECK(!JS_IsUninitialized(result),
                   "an argument was recorded as unknown external input and the derivation declined it — the "
                   "two are one fact read at two stages, and they have come apart");
        }
        return sc_resolve(ctx, &s->p, result, presult);
    }
}

static const IdlStepDecl SV_DECL = {
    sv_step, sizeof(SvState), sv_visit, NULL,
    "Web Cryptography §14.3.3 sign / §14.3.4 verify", SV_STEPS,
    /* catches_abrupt: step 3 rejects for an error normalizing the algorithm, a throwing `name` getter included. */
    1
};

/* §14.3.1 "The encrypt method" and §14.3.2 "The decrypt method", one machine told apart by its magic. AES-GCM
   (§29) is the one registered algorithm; the cipher is core/crypto/aes_gcm.c, which knows no JSContext, and
   §29.4.1's and §29.4.2's steps over page values are here. The IV, the additional data and the text are each of
   the page's size, so each is walked a block at a time. Their lengths and the tag are the page's values: a bad
   one is refused with §29.4's OperationError, never asserted on. */

/* Named residual. Not covered: decrypting unknown bytes. The tag is compared over the bytes held, so a
   ciphertext, IV or additional data without a true example is always the OperationError, and the code behind a
   successful decryption never runs. Next diff builds: a fork at EN_FINISH over the authentic and inauthentic
   outcomes when an operand is unknown, whose authentic arm answers the derived unknown with no example. Absence
   shows as: a page that decrypts its fragment or a stored value reaches only its catch handler. */

/* Named residual. Not covered: an unknown algorithm object. Each member read answers the object itself, whose
   example is no buffer, so the run stops at `additionalData` (en_member_bytes). Next diff builds: each member
   as its own unknown, with a fork over whether an optional one is present. Absence shows as: en_member_bytes's
   DFAIL naming `additionalData`. */

/* Named residual. Not covered: the order of the steps. §18.4.4 copies the buffer members in step 10, after
   every member has been converted, and §29.4.1 judges `tagLength` after the method's two InvalidAccessErrors;
   here each member is copied as it is read, and a bad `tagLength` is refused at once. Next diff builds: the
   conversions first, then the copies, with the seven lengths checked in EN_CHECK. Absence shows as: an
   OperationError for a `tagLength` of 33 with a key of another algorithm. */

/* Named residual. Not covered: `octet` as a declared type. core/idl_args.h has no row for it, so `tagLength`'s
   conversion is written out at EN_TAGLEN_NUM. Next diff builds: an enforcing octet row beside
   IDL_UNSIGNED_LONG_ENFORCE. Absence shows as: a second dictionary with an `octet` member converting it as a
   wider type. */

enum { SC_M_ENCRYPT = 0, SC_M_DECRYPT };

/* Static, since step_fork_run borrows the string and a replay matches on it. */
static const char EN_FORK_OP_ENC[]     = "SubtleCrypto.encrypt/normalizeAlgorithm";
static const char EN_FORK_OP_DEC[]     = "SubtleCrypto.decrypt/normalizeAlgorithm";
static const char EN_FORK_OP_TAG_ENC[] = "SubtleCrypto.encrypt/AesGcmParams.tagLength";
static const char EN_FORK_OP_TAG_DEC[] = "SubtleCrypto.decrypt/AesGcmParams.tagLength";

#define EN_REGISTERED_N 1
#define EN_FORK_OUTCOMES (EN_REGISTERED_N + 1)

/* The tag lengths §29.4.1 step 3 and §29.4.2 step 1 admit, in bits, and the fork's outcomes over an unknown one.
   128 is first because outcome 0 is the ordinary completion. Two refusals follow the seven: the OperationError
   for another octet, and the TypeError of [EnforceRange] (Web IDL §3.3.6) for a value that is no octet. */
static const uint16_t EN_TAG_BITS[] = { 128, 32, 64, 96, 104, 112, 120 };
#define EN_TAG_N ((int)COUNTOF(EN_TAG_BITS))
#define EN_TAG_OUTCOMES (EN_TAG_N + 2)

#define EN_STAGES(X)                                                                                          \
    X(EN_NAME, "Web Cryptography §18.4.4 normalizing an algorithm step 2 (Get(alg, \"name\") for the encrypt " \
               "or decrypt operation)")                                                                       \
    X(EN_NAME_STR, "Web Cryptography §18.4.4 normalizing an algorithm step 2 (converting alg[\"name\"] to its "\
                   "DOMString)")                                                                              \
    X(EN_SELECT, "Web Cryptography §18.4.4 normalizing an algorithm step 5 (the case-insensitive lookup of "   \
                 "algName in the encrypt or decrypt operation's registeredAlgorithms)")                        \
    X(EN_AAD, "Web Cryptography §18.4.4 normalizing an algorithm steps 6 and 10 (§29.3 AesGcmParams' "         \
              "`additionalData`, first of that dictionary's own members in Web IDL §3.2.17's read order)")      \
    X(EN_IV, "Web Cryptography §18.4.4 normalizing an algorithm steps 6 and 10 (§29.3 AesGcmParams' required " \
             "`iv`)")                                                                                          \
    X(EN_TAGLEN, "Web Cryptography §18.4.4 normalizing an algorithm step 6 (§29.3 AesGcmParams' `tagLength`, " \
                 "last of that dictionary's own members in Web IDL §3.2.17's read order)")                      \
    X(EN_TAGLEN_NUM, "Web IDL §3.2.4.9 Abstract operations' ConvertToInt under §3.3.6 [EnforceRange], over "   \
                     "§29.3's `tagLength` member, whose declared type is `octet`")                              \
    X(EN_CHECK, "Web Cryptography §14.3.1 steps 4 and 9-10 / §14.3.2 steps 4 and 9-10, then §29.4.1 steps "    \
                "1-5 / §29.4.2 steps 1-7 (the copy of `data`, the two InvalidAccessError refusals over the "    \
                "key, and this chapter's own refusals over the page's lengths)")                                \
    X(EN_IVWALK, "NIST SP 800-38D §7.1 step 2 / §7.2 step 3 for ONE block of the IV — J_0 being formed by "     \
                 "whichever of its two arms len(IV) selects")                                                   \
    X(EN_AADWALK, "NIST SP 800-38D §7.1 step 5 / §7.2 step 6 for ONE block of the A region")                     \
    X(EN_TEXT, "NIST SP 800-38D §7.1 steps 3 and 5 / §7.2 steps 4 and 6 for ONE block of the text region, "     \
               "interleaved under §7's own licence that \"equivalent sets of steps that produce the correct "   \
               "output are permitted\"")                                                                        \
    X(EN_FINISH, "Web Cryptography §14.3.1 steps 12-14 / §14.3.2 steps 12-14 (queue a global task on the "      \
                 "crypto task source, create the ArrayBuffer and resolve promise), over §7.1 step 6's T or "    \
                 "§7.2 step 8's comparison")
enum { IDL_STEP_STAGE_BASE(EN_STAGES) EN_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const EN_STEPS[] = { EN_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    ScPromise p;
    JSValue   name_v;      /* alg["name"] as read, then its string, or the unknown itself (owned) */
    JSValue   iv;          /* the copy of `iv` (owned) */
    JSValue   aad;         /* the copy of `additionalData`; JS_UNDEFINED when absent (owned) */
    JSValue   tag_v;       /* `tagLength` as read, before its conversion (owned) */
    JSValue   bytes;       /* the copy of `data` (owned) */
    JSValue   out;         /* the result's ArrayBuffer, filled a block at a time (owned) */
    /* The unknown operands of the result, each after the name of its member or argument, or JS_UNDEFINED (owned). */
    JSValue   operands;
    AesGcm    gcm;         /* plain data: forks, parks and resumes copy its bytes */
    uint64_t  iv_off;      /* how much of `iv` is read */
    uint32_t  aad_off;     /* how much of `aad` is read */
    uint32_t  off;         /* how much of the text is processed */
    uint32_t  text_len;    /* the text's length: `bytes` without its tag for decrypt, all of it for encrypt */
    uint16_t  tag_bits;    /* the tag's length in bits */
    uint8_t   has_example; /* every unknown operand holds its example */
} EnState;

static void en_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    EnState *s = st;

    sc_promise_visit(ctx, &s->p, v);
    if (!s->p.started)
        return;
    v->val(ctx, &s->name_v);
    v->val(ctx, &s->iv);
    v->val(ctx, &s->aad);
    v->val(ctx, &s->tag_v);
    v->val(ctx, &s->bytes);
    v->val(ctx, &s->out);
    v->val(ctx, &s->operands);
}

/* One BufferSource member of the algorithm: Web IDL §3.2.26's conversion and §18.4.4 step 10's copy. Returns 0
   with the copy in `*out` (owned; JS_UNDEFINED for an absent optional member), or -1 with an exception pending.

   Named residual. Not covered: a BufferSource member of any other dictionary. idl_args.c's member walk has no
   arm for the type and places the value unconverted, so the conversion is written out here. Next diff builds:
   that arm in idl_level_run, with idl_buffer_source_refuse. Absence shows as: such a member accepting a plain
   object, a SharedArrayBuffer or a resizable buffer. */
static int en_member_bytes(JSContext *ctx, EnState *s, JSValueConst v, const char *member, bool required,
                           JSValue *out)
{
    *out = JS_UNDEFINED;
    /* Web IDL §3.2.17: an undefined member is absent, and a TypeError if it is required. */
    if (JS_IsUndefined(v)) {
        if (!required)
            return 0;
        JS_ThrowTypeError(ctx, "the algorithm passed to SubtleCrypto has no `%s`, which §29.3 AesGcmParams "
                               "declares as a required member", member);
        return -1;
    }
    if (concolic_is(v)) {
        JSValue ex = concolic_example(ctx, v);
        bool holds = JS_IsArrayBuffer(ex) || JS_GetTypedArrayType(ex) >= 0 || JS_IsDataView(ex);

        /* An unknown has no bytes to copy but its example's. An empty sequence in their place would report an
           empty IV that the page never passed. */
        if (!holds) {
            JS_FreeValue(ctx, ex);
            DFAILF("§29.3 AesGcmParams' `%s` is unknown external input carrying no BufferSource example, and "
                   "§3.2.26 Buffer source types' \"get a copy of the bytes held by the buffer source\" has no "
                   "answer over an unknown. Build the bytes of an unknown BufferSource — the same world "
                   "core/idl_args.h's IDL_BUFFERSOURCE_OR_DICT row names at its outcome 1 — rather than "
                   "letting an empty sequence stand in for them, which would render as the page's own empty "
                   "`%s`", member, member);
            JS_ThrowDOMException(ctx, "OperationError",
                                 "AES-GCM's `%s` is unknown external input whose bytes this engine cannot "
                                 "supply", member);
            return -1;
        }
        sc_ops_append(ctx, &s->operands, member, JS_DupValue(ctx, v), false);
        *out = sc_copy_buffer_source(ctx, ex);
        JS_FreeValue(ctx, ex);
        CHECK(!JS_IsException(*out), "§18.4.4 step 10's copy of an unknown member's example could not be "
                                     "allocated");
        return 0;
    }
    /* Web IDL §3.2.26's brand test. */
    if (!JS_IsArrayBuffer(v) && JS_GetTypedArrayType(v) < 0 && !JS_IsDataView(v)) {
        JS_ThrowTypeError(ctx, "§29.3 AesGcmParams' `%s` is declared BufferSource, and Web IDL §3.2.26 Buffer "
                               "source types admits only an ArrayBuffer, a typed array or a DataView", member);
        return -1;
    }
    /* §3.2.26's two refusals, since BufferSource carries neither [AllowShared] nor [AllowResizable]. */
    if (JS_IsSharedBufferSource(v)) {
        JS_ThrowTypeError(ctx, "§3.2.26 Buffer source types refuses a SharedArrayBuffer to §29.3 AesGcmParams' "
                               "`%s`: §4.2 BufferSource carries no [AllowShared] extended attribute and cannot "
                               "carry one", member);
        return -1;
    }
    if (!JS_IsFixedLengthBufferSource(v)) {
        JS_ThrowTypeError(ctx, "§3.2.26 Buffer source types refuses a resizable buffer to §29.3 AesGcmParams' "
                               "`%s`: the position carries no §3.3.1 [AllowResizable] extended attribute", member);
        return -1;
    }
    {
        bool has_example = true;

        *out = sc_operand_bytes(ctx, v, member, &s->operands, &has_example);
        CHECK(!JS_IsException(*out), "§18.4.4 step 10's copy of a BufferSource member could not be allocated");
        if (!has_example)
            s->has_example = 0;
    }
    return 0;
}

/* §29.4.1 steps 1, 2 and 4 and §29.4.2 steps 2 and 3 refuse lengths that a buffer here cannot have, since its
   length is a uint32_t. The asserts hold that premise. */
_Static_assert((uint64_t)UINT32_MAX < UINT64_MAX,
               "§29.4.1 steps 1-2's \"greater than 2^64 - 1 bytes\" is discharged by the buffer length type, "
               "and that type is now wide enough to reach the bound — the two steps need real comparisons");
_Static_assert((uint64_t)UINT32_MAX < 549755813632ull,
               "§29.4.1 step 4's \"greater than 2^39 - 256 bytes\" is discharged by the buffer length type, "
               "and that type is now wide enough to reach the bound — the step needs a real comparison");

static int en_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                   JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    EnState *s = st;
    const int magic = idl_step_magic(hdr);
    const bool decrypting = magic == SC_M_DECRYPT;
    const char *const op = decrypting ? "decrypt" : "encrypt";
    JSValueConst alg  = argc > 0 ? argv[0] : JS_UNDEFINED;
    JSValueConst key  = argc > 1 ? argv[1] : JS_UNDEFINED;
    JSValueConst data = argc > 2 ? argv[2] : JS_UNDEFINED;
    int r;

    *presult = JS_UNDEFINED;

    if (!s->p.started) {
        s->name_v = s->iv = s->aad = s->tag_v = s->bytes = s->out = s->operands = JS_UNDEFINED;
        memset(&s->gcm, 0, sizeof s->gcm);
        s->iv_off = 0;
        s->aad_off = 0;
        s->off = 0;
        s->text_len = 0;
        s->tag_bits = 0;
        s->has_example = 1;
        sc_promise_begin(ctx, &s->p);
        DCHECK(argc >= 3,
               "§14.3.1 or §14.3.2 ran with fewer than its three declared arguments — Web IDL §3.6 step 5 "
               "refuses that in the prologue and §3.7.7 turns the refusal into a rejection, so the body is "
               "only ever entered with all of them");
        DCHECK(magic == SC_M_ENCRYPT || magic == SC_M_DECRYPT,
               "the encrypt/decrypt machine ran under a magic neither member declares");
    }
    /* The stages that can be handed a throw are those that read a member or coerce one, which runs the page's code. */
    DCHECK(!JS_IsException(cb_result) || hdr->stage == EN_NAME || hdr->stage == EN_NAME_STR ||
               hdr->stage == EN_AAD || hdr->stage == EN_IV || hdr->stage == EN_TAGLEN ||
               hdr->stage == EN_TAGLEN_NUM,
           "§14.3.1/§14.3.2 was delivered an abrupt completion at a stage that parks on no request able to "
           "throw — only the `name` read, its ToString, the three §29.3 member reads and `tagLength`'s own "
           "coercion run the page's code");

    STEP_DISPATCH(EN_STAGES, hdr->stage, "Web Cryptography §14.3.1 encrypt / §14.3.2 decrypt", JS_STEP_ABRUPT);

    STEP_ARM(EN_NAME);
    if (JS_IsString(alg) || concolic_is(alg)) {
        /* A DOMString is the name itself, and so is an unknown value. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->name_v = JS_DupValue(ctx, alg);
    } else {
        r = step_getprop_run(ctx, hdr, alg, g_atom_name, cb_result, &s->name_v, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
    }
    STEP_GOTO(hdr->stage, EN_NAME_STR, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(EN_NAME_STR);
    if (JS_IsUndefined(s->name_v)) {
        JS_FreeValue(ctx, cb_result);
        JS_ThrowTypeError(ctx, "the algorithm passed to SubtleCrypto.%s has no `name`, which the Algorithm "
                               "dictionary declares as a required member", op);
        return sc_reject(ctx, &s->p, presult);
    }
    if (!JS_IsString(s->name_v) && !concolic_is(s->name_v)) {
        JSValue str;

        r = step_tostring_run(ctx, hdr, s->name_v, cb_result, &str, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        JS_FreeValue(ctx, s->name_v);
        s->name_v = str;
    } else {
        JS_FreeValue(ctx, cb_result);
    }
    cb_result = JS_UNDEFINED;
    STEP_GOTO(hdr->stage, EN_SELECT, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(EN_SELECT);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    if (concolic_is(s->name_v)) {
        int arm = 0;

        r = step_fork_run(ctx, hdr, s->name_v, decrypting ? EN_FORK_OP_DEC : EN_FORK_OP_ENC,
                          EN_FORK_OUTCOMES, JS_OUTCOME_REAL_UNSTATED, &arm);
        if (r > 0) return r;
        DCHECK(arm >= 0 && arm < EN_FORK_OUTCOMES,
               "§18.4.4's registry fork answered with an outcome it did not declare");
        if (arm == EN_REGISTERED_N) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "the algorithm named is not a registered `%s` "
                                 "algorithm", op);
            return sc_reject(ctx, &s->p, presult);
        }
    } else {
        const char *nm = JS_ToCString(ctx, s->name_v);
        bool known;

        CHECK(nm != NULL, "§18.4.4's algName could not be read back as UTF-8 after its own ToString produced "
                          "it");
        known = sd_name_matches(nm, "AES-GCM");
        if (!known) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "'%s' is not a registered `%s` algorithm", nm, op);
            JS_FreeCString(ctx, nm);
            return sc_reject(ctx, &s->p, presult);
        }
        JS_FreeCString(ctx, nm);
    }
    STEP_GOTO(hdr->stage, EN_AAD, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    /* Web IDL §3.2.17 reads a dictionary's own members in lexicographical order, after the inherited `name`:
       additionalData, iv, tagLength. */
    STEP_ARM(EN_AAD);
    {
        JSValue raw = JS_UNDEFINED;

        if (concolic_is(alg)) {
            /* A member of an unknown object is unknown. */
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            raw = JS_DupValue(ctx, alg);
        } else if (JS_IsString(alg)) {
            /* §18.4.4 makes a string an Algorithm with a name and no other member, so EN_IV refuses it for its
               missing `iv`. */
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
        } else {
            r = step_getprop_run(ctx, hdr, alg, g_atom_additional_data, cb_result, &raw, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return sc_reject(ctx, &s->p, presult);
            cb_result = JS_UNDEFINED;
        }
        r = en_member_bytes(ctx, s, raw, "additionalData", false, &s->aad);
        JS_FreeValue(ctx, raw);
        if (r < 0) return sc_reject(ctx, &s->p, presult);
    }
    STEP_GOTO(hdr->stage, EN_IV, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(EN_IV);
    {
        JSValue raw = JS_UNDEFINED;

        if (concolic_is(alg)) {
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            raw = JS_DupValue(ctx, alg);
        } else if (JS_IsString(alg)) {
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
        } else {
            r = step_getprop_run(ctx, hdr, alg, g_atom_iv, cb_result, &raw, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return sc_reject(ctx, &s->p, presult);
            cb_result = JS_UNDEFINED;
        }
        r = en_member_bytes(ctx, s, raw, "iv", true, &s->iv);
        JS_FreeValue(ctx, raw);
        if (r < 0) return sc_reject(ctx, &s->p, presult);
    }
    STEP_GOTO(hdr->stage, EN_TAGLEN, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(EN_TAGLEN);
    if (concolic_is(alg)) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->tag_v = JS_DupValue(ctx, alg);
    } else if (JS_IsString(alg)) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->tag_v = JS_UNDEFINED;
    } else {
        r = step_getprop_run(ctx, hdr, alg, g_atom_tag_length, cb_result, &s->tag_v, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
    }
    STEP_GOTO(hdr->stage, EN_TAGLEN_NUM, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(EN_TAGLEN_NUM);
    /* An absent `tagLength` is 128 (§29.4.1 step 3). */
    if (JS_IsUndefined(s->tag_v)) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->tag_bits = 128;
    } else if (concolic_is(s->tag_v)) {
        int arm = 0;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        r = step_fork_run(ctx, hdr, s->tag_v, decrypting ? EN_FORK_OP_TAG_DEC : EN_FORK_OP_TAG_ENC,
                          EN_TAG_OUTCOMES, JS_OUTCOME_REAL_UNSTATED, &arm);
        if (r > 0) return r;
        DCHECK(arm >= 0 && arm < EN_TAG_OUTCOMES,
               "§29.4.1 step 3's tag-length fork answered with an outcome it did not declare");
        if (arm == EN_TAG_N) {
            JS_ThrowDOMException(ctx, "OperationError", "%s",
                                 "AES-GCM's `tagLength` must be one of 32, 64, 96, 104, 112, 120 or 128");
            return sc_reject(ctx, &s->p, presult);
        }
        if (arm == EN_TAG_N + 1) {
            JS_ThrowTypeError(ctx, "%s", "the `tagLength` of the algorithm passed to SubtleCrypto is not a "
                                         "finite number in the range of an octet, and its member enforces a "
                                         "range");
            return sc_reject(ctx, &s->p, presult);
        }
        s->tag_bits = EN_TAG_BITS[arm];
    } else {
        double d = 0.0;

        r = step_todouble_run(ctx, hdr, s->tag_v, cb_result, &d, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
        /* Web IDL §3.2.4.9's ConvertToInt with [EnforceRange], for an octet: 300 is a TypeError here, and 200
           the OperationError below. */
        if (!isfinite(d)) {
            JS_ThrowTypeError(ctx, "%s", "the `tagLength` of the algorithm passed to SubtleCrypto is not a "
                                         "finite number");
            return sc_reject(ctx, &s->p, presult);
        }
        d = (d < 0 ? -1.0 : 1.0) * floor(fabs(d));
        if (d < 0 || d > 255.0) {
            JS_ThrowTypeError(ctx, "%s", "the `tagLength` of the algorithm passed to SubtleCrypto is outside "
                                         "the range of an octet");
            return sc_reject(ctx, &s->p, presult);
        }
        {
            int i, found = -1;

            for (i = 0; i < EN_TAG_N; i++)
                if ((double)EN_TAG_BITS[i] == d) { found = i; break; }
            if (found < 0) {
                JS_ThrowDOMException(ctx, "OperationError", "%s",
                                     "AES-GCM's `tagLength` must be one of 32, 64, 96, 104, 112, 120 or 128");
                return sc_reject(ctx, &s->p, presult);
            }
            s->tag_bits = EN_TAG_BITS[found];
        }
    }
    STEP_GOTO(hdr->stage, EN_CHECK, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(EN_CHECK);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    {
        bool has_example = true;
        uint32_t data_len = 0, iv_len = 0, handle_len = 0;
        const uint8_t *kp;
        JSValue handle;
        size_t tag_bytes = (size_t)(s->tag_bits / 8u);
        uint64_t out_len;

        /* Step 4, before the two refusals below. */
        s->bytes = sc_operand_bytes(ctx, data, "data", &s->operands, &has_example);
        CHECK(!JS_IsException(s->bytes), "§14.3.1 step 4's copy of `data` could not be allocated");
        if (!has_example)
            s->has_example = 0;
        /* Step 9. */
        if (!sv_key_algorithm_is(ctx, key, "AES-GCM")) {
            JS_ThrowDOMException(ctx, "InvalidAccessError", "%s",
                                 "the key was not created for the algorithm this call names");
            return sc_reject(ctx, &s->p, presult);
        }
        /* Step 10. */
        if ((crypto_key_usages(ctx, key) &
             (uint32_t)(decrypting ? CRYPTO_KEY_USAGE_DECRYPT : CRYPTO_KEY_USAGE_ENCRYPT)) == 0) {
            JS_ThrowDOMException(ctx, "InvalidAccessError", "the key's usages do not include '%s'", op);
            return sc_reject(ctx, &s->p, presult);
        }
        (void)JS_GetBufferBytes(s->bytes, &data_len);
        (void)JS_GetBufferBytes(s->iv, &iv_len);
        /* §29.4.2 step 4. */
        if (decrypting && (uint64_t)data_len * 8u < (uint64_t)s->tag_bits) {
            JS_ThrowDOMException(ctx, "OperationError", "%s",
                                 "the ciphertext is shorter than the authentication tag it must end with");
            return sc_reject(ctx, &s->p, presult);
        }
        /* NIST SP 800-38D §5.2.1.1 needs an IV of at least one bit, which §29.4 does not restate. aes_gcm_begin
           asserts it. */
        if (iv_len == 0) {
            JS_ThrowDOMException(ctx, "OperationError", "%s",
                                 "AES-GCM's `iv` must hold at least one byte");
            return sc_reject(ctx, &s->p, presult);
        }
        /* Encrypt answers C | T (§29.4.1 step 7); decrypt's ciphertext ends with the tag (§29.4.2 steps 5 and 6). */
        s->text_len = decrypting ? (uint32_t)(data_len - (uint32_t)tag_bytes) : data_len;
        out_len = decrypting ? (uint64_t)s->text_len : (uint64_t)data_len + (uint64_t)tag_bytes;
        s->out = JS_NewArrayBufferCopy(ctx, NULL, (size_t)out_len);
        CHECK(!JS_IsException(s->out), "§14.3.1 step 13's ArrayBuffer could not be allocated");
        handle = crypto_key_handle(ctx, key);
        kp = JS_GetBufferBytes(handle, &handle_len);
        DCHECK(kp != NULL && (handle_len == 16u || handle_len == 24u || handle_len == 32u),
               "an AES-GCM CryptoKey's [[handle]] is detached or is not one of FIPS 197 §6.1's three key "
               "lengths — §29.4.4 Import Key refuses every other length, so this key was not minted by it");
        aes_gcm_begin(&s->gcm, kp, handle_len, (uint64_t)iv_len, tag_bytes, decrypting);
        JS_FreeValue(ctx, handle);
        s->iv_off = 0;
        s->aad_off = 0;
        s->off = 0;
    }
    STEP_GOTO(hdr->stage, EN_IVWALK, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(EN_IVWALK);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    {
        uint32_t len = 0;
        const uint8_t *p = JS_GetBufferBytes(s->iv, &len);
        uint64_t left = aes_gcm_iv_left(&s->gcm);
        size_t take;

        DCHECK(p != NULL, "this algorithm's own copy of the `iv` is detached");
        DCHECK(left == (uint64_t)len - s->iv_off, "the IV walk and the mode disagree about how much is left");
        take = left < (uint64_t)AES_BLOCK ? (size_t)left : (size_t)AES_BLOCK;
        if (take > 0) {
            aes_gcm_iv_update(&s->gcm, p + s->iv_off, take);
            s->iv_off += (uint64_t)take;
            return JS_STEP_YIELD;
        }
        aes_gcm_iv_end(&s->gcm);
    }
    STEP_GOTO(hdr->stage, EN_AADWALK, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(EN_AADWALK);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    {
        uint32_t len = 0;
        const uint8_t *p = JS_IsUndefined(s->aad) ? NULL : JS_GetBufferBytes(s->aad, &len);
        size_t take;

        /* §29.4.1 step 5: absent additional data is the empty byte sequence. */
        /* `p` is also null for a present but empty member. */
        DCHECK(p != NULL || len == 0, "this algorithm's own copy of `additionalData` is detached");
        DCHECK(s->aad_off <= len, "the additional-data walk is past the end of its own copy");
        take = (size_t)len - s->aad_off < AES_BLOCK ? (size_t)len - s->aad_off : (size_t)AES_BLOCK;
        if (take > 0) {
            aes_gcm_aad_update(&s->gcm, p + s->aad_off, take);
            s->aad_off += (uint32_t)take;
            return JS_STEP_YIELD;
        }
        aes_gcm_aad_end(&s->gcm);
    }
    STEP_GOTO(hdr->stage, EN_TEXT, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(EN_TEXT);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    {
        uint32_t len = 0;
        const uint8_t *in = JS_GetBufferBytes(s->bytes, &len);
        size_t out_n = 0;
        uint8_t *out = JS_GetArrayBuffer(ctx, &out_n, s->out);
        size_t take;

        DCHECK(in != NULL || len == 0, "this algorithm's own copy of `data` is detached");
        /* `out` is null when it is empty: a ciphertext that is only its tag decrypts to nothing. */
        DCHECK(out != NULL || out_n == 0,
               "§14.3.1 step 13's ArrayBuffer is detached — nothing but this algorithm holds it");
        DCHECK(s->off <= s->text_len && s->text_len <= len,
               "the text walk is past the end of the region §29.4.1 step 6 / §29.4.2 step 8 was given");
        take = (size_t)(s->text_len - s->off) < AES_BLOCK ? (size_t)(s->text_len - s->off)
                                                          : (size_t)AES_BLOCK;
        if (take > 0) {
            aes_gcm_text_update(&s->gcm, in + s->off, out + s->off, take);
            s->off += (uint32_t)take;
            return JS_STEP_YIELD;
        }
        DCHECK(s->off == s->text_len, "the text walk stopped short with a whole block still in it");
    }
    STEP_GOTO(hdr->stage, EN_FINISH, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(EN_FINISH);
    JS_FreeValue(ctx, cb_result);
    {
        size_t tag_bytes = (size_t)(s->tag_bits / 8u);
        JSValue result;

        if (decrypting) {
            uint32_t len = 0;
            const uint8_t *in = JS_GetBufferBytes(s->bytes, &len);

            DCHECK(in != NULL, "this algorithm's own copy of the ciphertext is detached");
            /* §29.4.2 step 8. The plaintext already written to `out` is dropped with the state: handing back
               unauthenticated bytes would make this a decryption oracle. */
            if (!aes_gcm_decrypt_verify(&s->gcm, in + s->text_len, tag_bytes)) {
                JS_ThrowDOMException(ctx, "OperationError", "%s",
                                     "the ciphertext did not authenticate under this key, iv and "
                                     "additionalData");
                return sc_reject(ctx, &s->p, presult);
            }
        } else {
            size_t out_n = 0;
            uint8_t *out = JS_GetArrayBuffer(ctx, &out_n, s->out);

            DCHECK(out != NULL && out_n == (size_t)s->text_len + tag_bytes,
                   "§29.4.1 step 7's C | T does not fill the buffer this algorithm sized for it");
            /* §29.4.1 step 7: T is written after C. */
            aes_gcm_encrypt_finish(&s->gcm, out + s->text_len, tag_bytes);
        }
        /* Step 13. */
        result = s->out;
        s->out = JS_UNDEFINED;
        if (!JS_IsUndefined(s->operands)) {
            JSValue example = s->has_example ? result : JS_UNDEFINED;

            if (!s->has_example)
                JS_FreeValue(ctx, result);
            result = concolic_new_derived_list(ctx, op, s->operands, example);
            DCHECK(!JS_IsUninitialized(result),
                   "an argument was recorded as unknown external input and the derivation declined it — the "
                   "two are one fact read at two stages, and they have come apart");
        }
        return sc_resolve(ctx, &s->p, result, presult);
    }
}

static const IdlStepDecl EN_DECL = {
    en_step, sizeof(EnState), en_visit, NULL,
    "Web Cryptography §14.3.1 encrypt / §14.3.2 decrypt", EN_STEPS,
    /* catches_abrupt: step 3 rejects for an error normalizing the algorithm, a throwing member getter included. */
    1
};

/* §14.3.9 "The importKey method". The algorithm's import operation is hmac.c's or aes_gcm_key.c's; the format
   check, the copy of the key data and the refusal of empty usages are the method's own.

   The stages follow §18.4.4's walk of the dictionary the selected algorithm registers. HMAC registers
   HmacImportParams, so `hash` and `length` are read after `name`, each a request that can run the page's code,
   and `hash` is itself normalized for "digest". AES-GCM registers none, so IK_SELECT goes to IK_DONE. */

static const char IK_FORK_OP[]      = "SubtleCrypto.importKey/normalizeAlgorithm";
static const char IK_FORK_OP_HASH[] = "SubtleCrypto.importKey/normalizeAlgorithm/hash";

/* The registered names for "importKey" (§31.2, §29.2), in the order the fork numbers its outcomes. A recorded
   path names an outcome by its number, so a new row goes at the end. */
typedef enum { IK_ALG_HMAC = 0, IK_ALG_AES_GCM } IkAlgorithm;
static const char *const IK_REGISTERED[] = { "HMAC", "AES-GCM" };
#define IK_REGISTERED_N ((int)COUNTOF(IK_REGISTERED))
/* One outcome past the rows: §18.4.4's NotSupportedError. */
#define IK_FORK_OUTCOMES (IK_REGISTERED_N + 1)
/* The fork answers a row index, which is read as an IkAlgorithm. */
_Static_assert(IK_REGISTERED_N == (int)IK_ALG_AES_GCM + 1,
               "IK_REGISTERED and IkAlgorithm have come apart — the fork's arm index is read as an "
               "IkAlgorithm, so every row of the table needs its enumerator");

#define IK_STAGES(X)                                                                                          \
    X(IK_NAME, "Web Cryptography §18.4.4 normalizing an algorithm step 2 (Get(alg, \"name\") for the "         \
               "importKey operation)")                                                                        \
    X(IK_NAME_STR, "Web Cryptography §18.4.4 normalizing an algorithm step 2 (converting alg[\"name\"] to its " \
                   "DOMString)")                                                                              \
    X(IK_SELECT, "Web Cryptography §18.4.4 normalizing an algorithm step 5 (the case-insensitive lookup of "   \
                 "algName in the importKey operation's registeredAlgorithms)")                                 \
    X(IK_HASH, "Web Cryptography §18.4.4 normalizing an algorithm step 10 (the per-member walk reaching "      \
               "§31.3 HmacImportParams' required `hash`, whose HashAlgorithmIdentifier arm normalizes with "   \
               "op set to \"digest\")")                                                                        \
    X(IK_HASH_NAME, "Web Cryptography §18.4.4 normalizing an algorithm step 2, recursively (Get(hash, "        \
                    "\"name\") when §31.3's `hash` member is an object rather than a DOMString)")              \
    X(IK_HASH_SELECT, "Web Cryptography §18.4.4 normalizing an algorithm step 5, recursively (the lookup of "  \
                      "the inner hash's name in the digest operation's registeredAlgorithms)")                 \
    X(IK_LENGTH, "Web Cryptography §18.4.4 normalizing an algorithm step 10 (the per-member walk reaching "    \
                 "§31.3 HmacImportParams' optional `length`)")                                                 \
    X(IK_LENGTH_NUM, "Web IDL §3.2.4.9 Abstract operations' ConvertToInt under §3.3.6 [EnforceRange], over "   \
                     "§31.3's `length` member")                                                               \
    X(IK_DONE, "Web Cryptography §14.3.9 steps 9-15 (perform §31.6.4 HMAC Import Key, apply steps 10-12's "    \
               "slots, and resolve promise with the key)")
enum { IDL_STEP_STAGE_BASE(IK_STAGES) IK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const IK_STEPS[] = { IK_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    ScPromise p;
    JSValue   name_v;      /* alg["name"], then its string, or the unknown itself (owned) */
    JSValue   hash_v;      /* `hash` as read, then its name (owned) */
    JSValue   len_v;       /* `length` as read (owned) */
    uint32_t  usages;      /* the normalized usages, a CryptoKeyUsage mask */
    uint32_t  length;      /* `length` converted, in bits */
    uint8_t   hash;        /* the SecureHashAlgorithm selected */
    uint8_t   alg;         /* the IkAlgorithm selected */
    uint8_t   has_length;
    uint8_t   extractable;
} IkState;

static void ik_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    IkState *s = st;

    sc_promise_visit(ctx, &s->p, v);
    if (!s->p.started)
        return;
    v->val(ctx, &s->name_v);
    v->val(ctx, &s->hash_v);
    v->val(ctx, &s->len_v);
}

/* §14.1's KeyUsage values, indexed by crypto_key.h's CryptoKeyUsage bits. */
IDL_ENUM_VALUES_EXTERN(CRYPTO_KEY_USAGE_NAMES, "encrypt", "decrypt", "sign", "verify", "deriveKey",
                       "deriveBits", "wrapKey", "unwrapKey");

/* §9's normalized value of a usages list, as a CryptoKeyUsage mask. The position is declared IDL_SEQUENCE_ENUM
   over CRYPTO_KEY_USAGE_NAMES, so the conversion has already refused any other string. */
static void sc_usages_normalize(JSContext *ctx, JSValueConst list, uint32_t *out)
{
    uint32_t n = 0, i;
    JSValue len_v;

    *out = 0;
    DCHECK(JS_IsArray(list), "§3.2.21's sequence conversion did not hand this member an Array — the position "
                             "is declared IDL_SEQUENCE_ENUM and that conversion builds one, over unknown input "
                             "too (idl_args.c's idl_seq_unknown)");
    len_v = JS_GetPropertyStr(ctx, list, "length");
    JS_ToUint32(ctx, &n, len_v);
    JS_FreeValue(ctx, len_v);
    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, list, i);
        const char *nm = JS_ToCString(ctx, e);
        int k;

        JS_FreeValue(ctx, e);
        CHECK(nm != NULL, "an element of a keyUsages sequence could not be read back as UTF-8 — §3.2.21's "
                          "conversion already produced a DOMString for every element");
        for (k = 0; CRYPTO_KEY_USAGE_NAMES[k]; k++)
            if (strcmp(nm, CRYPTO_KEY_USAGE_NAMES[k]) == 0) break;
        /* A CHECK, since an index past the list would set a permission bit that no page asked for. */
        CHECK(CRYPTO_KEY_USAGE_NAMES[k] != NULL,
              "a keyUsages element is not one of §14.1's KeyUsage values — the position is declared "
              "IDL_SEQUENCE_ENUM over THIS list, so Web IDL §3.2.18 step 2 refused every other string before "
              "this body ran");
        JS_FreeCString(ctx, nm);
        *out |= 1u << k;
    }
}

static int ik_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                   JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    IkState *s = st;
    JSValueConst format_v = argc > 0 ? argv[0] : JS_UNDEFINED;
    JSValueConst key_data = argc > 1 ? argv[1] : JS_UNDEFINED;
    JSValueConst alg      = argc > 2 ? argv[2] : JS_UNDEFINED;
    int r;

    *presult = JS_UNDEFINED;

    if (!s->p.started) {
        s->name_v = s->hash_v = s->len_v = JS_UNDEFINED;
        s->usages = 0;
        s->length = 0;
        s->hash = (uint8_t)SECURE_HASH_SHA256;
        s->alg = (uint8_t)IK_ALG_HMAC;
        s->has_length = 0;
        s->extractable = 0;
        sc_promise_begin(ctx, &s->p);
        DCHECK(argc >= 5, "§14.3.9's importKey ran with fewer than its five declared arguments — Web IDL §3.6 "
                          "step 5 refuses that in the prologue and §3.7.7 turns the refusal into a rejection");
        s->extractable = (uint8_t)(JS_ToBool(ctx, argc > 3 ? argv[3] : JS_UNDEFINED) != 0);
        sc_usages_normalize(ctx, argc > 4 ? argv[4] : JS_UNDEFINED, &s->usages);
    }
    DCHECK(!JS_IsException(cb_result) || hdr->stage == IK_NAME || hdr->stage == IK_NAME_STR ||
               hdr->stage == IK_HASH || hdr->stage == IK_HASH_NAME || hdr->stage == IK_LENGTH ||
               hdr->stage == IK_LENGTH_NUM,
           "§14.3.9 was delivered an abrupt completion at a stage that parks on no request able to throw — the "
           "member reads and their coercions are the only stages that run the page's code");

    STEP_DISPATCH(IK_STAGES, hdr->stage, "Web Cryptography §14.3.9 importKey(format, keyData, algorithm, "
                                         "extractable, keyUsages)", JS_STEP_ABRUPT);

    STEP_ARM(IK_NAME);
    if (JS_IsString(alg) || concolic_is(alg)) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->name_v = JS_DupValue(ctx, alg);
    } else {
        r = step_getprop_run(ctx, hdr, alg, g_atom_name, cb_result, &s->name_v, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
    }
    STEP_GOTO(hdr->stage, IK_NAME_STR, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(IK_NAME_STR);
    if (JS_IsUndefined(s->name_v)) {
        JS_FreeValue(ctx, cb_result);
        JS_ThrowTypeError(ctx, "%s", "the algorithm passed to SubtleCrypto.importKey has no `name`, which the "
                                     "Algorithm dictionary declares as a required member");
        return sc_reject(ctx, &s->p, presult);
    }
    if (!JS_IsString(s->name_v) && !concolic_is(s->name_v)) {
        JSValue str;

        r = step_tostring_run(ctx, hdr, s->name_v, cb_result, &str, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        JS_FreeValue(ctx, s->name_v);
        s->name_v = str;
    } else {
        JS_FreeValue(ctx, cb_result);
    }
    cb_result = JS_UNDEFINED;
    STEP_GOTO(hdr->stage, IK_SELECT, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(IK_SELECT);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    if (concolic_is(s->name_v)) {
        int arm = 0;

        r = step_fork_run(ctx, hdr, s->name_v, IK_FORK_OP, IK_FORK_OUTCOMES, JS_OUTCOME_REAL_UNSTATED, &arm);
        if (r > 0) return r;
        DCHECK(arm >= 0 && arm < IK_FORK_OUTCOMES,
               "§18.4.4's registry fork answered with an outcome it did not declare");
        if (arm == IK_REGISTERED_N) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "%s",
                                 "the algorithm named is not a registered `importKey` algorithm");
            return sc_reject(ctx, &s->p, presult);
        }
        s->alg = (uint8_t)arm;
    } else {
        const char *nm = JS_ToCString(ctx, s->name_v);
        int i;

        CHECK(nm != NULL, "§18.4.4's algName could not be read back as UTF-8");
        for (i = 0; i < IK_REGISTERED_N; i++)
            if (sd_name_matches(nm, IK_REGISTERED[i])) break;
        if (i == IK_REGISTERED_N) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "'%s' is not a registered `importKey` algorithm",
                                 nm);
            JS_FreeCString(ctx, nm);
            return sc_reject(ctx, &s->p, presult);
        }
        JS_FreeCString(ctx, nm);
        s->alg = (uint8_t)i;
    }
    /* STEP_JUMP, since the stages between are HmacImportParams' members and AES-GCM registers no dictionary: an
       AES-GCM import does not read a `hash`. */
    if ((IkAlgorithm)s->alg != IK_ALG_HMAC) {
        STEP_GOTO(hdr->stage, IK_DONE, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);
        STEP_JUMP(IK_DONE);
    }
    STEP_GOTO(hdr->stage, IK_HASH, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(IK_HASH);
    if (concolic_is(alg)) {
        /* A member of an unknown object is unknown. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->hash_v = JS_DupValue(ctx, alg);
    } else if (JS_IsString(alg)) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->hash_v = JS_UNDEFINED;
    } else {
        r = step_getprop_run(ctx, hdr, alg, g_atom_hash, cb_result, &s->hash_v, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
    }
    if (JS_IsUndefined(s->hash_v)) {
        JS_ThrowTypeError(ctx, "%s", "the algorithm passed to SubtleCrypto.importKey has no `hash`, which "
                                     "HmacImportParams declares as a required member");
        return sc_reject(ctx, &s->p, presult);
    }
    STEP_GOTO(hdr->stage, IK_HASH_NAME, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(IK_HASH_NAME);
    /* §18.4.4 for the inner algorithm: a string is the name, an object has one. */
    if (JS_IsString(s->hash_v) || concolic_is(s->hash_v)) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    } else if (JS_IsObject(s->hash_v)) {
        JSValue inner = JS_UNDEFINED;

        r = step_getprop_run(ctx, hdr, s->hash_v, g_atom_name, cb_result, &inner, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
        JS_FreeValue(ctx, s->hash_v);
        s->hash_v = inner;
        if (JS_IsUndefined(s->hash_v)) {
            JS_ThrowTypeError(ctx, "%s", "the `hash` of the algorithm passed to SubtleCrypto.importKey has no "
                                         "`name`, which the Algorithm dictionary declares as a required "
                                         "member");
            return sc_reject(ctx, &s->p, presult);
        }
    } else {
        /* Named residual. Not covered: a primitive `hash`. HashAlgorithmIdentifier is (object or DOMString), so
           Web IDL §3.2.25 makes a number or null its string, which names no algorithm. Next diff builds: the
           ToString here. Absence shows as: `hash: null` answering a TypeError and not a NotSupportedError. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        JS_ThrowTypeError(ctx, "%s", "the `hash` of the algorithm passed to SubtleCrypto.importKey is neither "
                                     "a string nor an object");
        return sc_reject(ctx, &s->p, presult);
    }
    if (!JS_IsString(s->hash_v) && !concolic_is(s->hash_v)) {
        JSValue str;

        r = step_tostring_run(ctx, hdr, s->hash_v, cb_result, &str, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        JS_FreeValue(ctx, s->hash_v);
        s->hash_v = str;
    }
    cb_result = JS_UNDEFINED;
    STEP_GOTO(hdr->stage, IK_HASH_SELECT, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(IK_HASH_SELECT);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    if (concolic_is(s->hash_v)) {
        int arm = 0;

        /* The inner lookup is the digest operation's registry. */
        r = step_fork_run(ctx, hdr, s->hash_v, IK_FORK_OP_HASH, SD_FORK_OUTCOMES, JS_OUTCOME_REAL_UNSTATED,
                          &arm);
        if (r > 0) return r;
        DCHECK(arm >= 0 && arm < SD_FORK_OUTCOMES,
               "§18.4.4's registry fork answered with an outcome it did not declare");
        if (arm == SD_REGISTERED_N) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "%s",
                                 "the inner hash named is not a registered `digest` algorithm");
            return sc_reject(ctx, &s->p, presult);
        }
        s->hash = (uint8_t)SD_REGISTERED[arm];
    } else {
        const char *nm = JS_ToCString(ctx, s->hash_v);
        int i;

        CHECK(nm != NULL, "the inner hash's algName could not be read back as UTF-8");
        for (i = 0; i < SD_REGISTERED_N; i++)
            if (sd_name_matches(nm, secure_hash_name(SD_REGISTERED[i]))) break;
        if (i == SD_REGISTERED_N) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "'%s' is not a registered `digest` algorithm", nm);
            JS_FreeCString(ctx, nm);
            return sc_reject(ctx, &s->p, presult);
        }
        JS_FreeCString(ctx, nm);
        s->hash = (uint8_t)SD_REGISTERED[i];
    }
    STEP_GOTO(hdr->stage, IK_LENGTH, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(IK_LENGTH);
    if (concolic_is(alg)) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->len_v = JS_DupValue(ctx, alg);
    } else if (JS_IsString(alg)) {
        /* §18.4.4 makes a string an Algorithm with a name and no other member. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->len_v = JS_UNDEFINED;
    } else {
        r = step_getprop_run(ctx, hdr, alg, g_atom_length, cb_result, &s->len_v, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
    }
    STEP_GOTO(hdr->stage, IK_LENGTH_NUM, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(IK_LENGTH_NUM);
    /* An undefined member is absent, and §31.6.4 steps 1 and 8 ask whether `length` is present. */
    if (JS_IsUndefined(s->len_v)) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->has_length = 0;
    } else if (concolic_is(s->len_v)) {
        JS_FreeValue(ctx, cb_result);
        DFAIL("§31.6.4 step 1 and step 8 BRANCH on HmacImportParams' `length`, and this one is unknown external "
              "input — the zero test, the greater-than test and the eight-below test are three feasible "
              "outcomes plus the arm that sets length, and deciding them against a shape would delete every "
              "arm but one. Declare a step_fork_run over those outcomes here, named "
              "\"SubtleCrypto.importKey/HmacImportParams.length\", exactly as IK_SELECT declares §18.4.4 step "
              "5's; a comparison in C is what must NOT appear at this site");
        return JS_STEP_ABRUPT;
    } else {
        double d = 0.0;

        r = step_todouble_run(ctx, hdr, s->len_v, cb_result, &d, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
        /* Web IDL §3.2.4.9's ConvertToInt with [EnforceRange], for an unsigned long. */
        if (!isfinite(d)) {
            JS_ThrowTypeError(ctx, "%s", "the `length` of the algorithm passed to SubtleCrypto.importKey is "
                                         "not a finite number");
            return sc_reject(ctx, &s->p, presult);
        }
        d = trunc(d);
        if (d < 0 || d > 4294967295.0) {
            JS_ThrowTypeError(ctx, "%s", "the `length` of the algorithm passed to SubtleCrypto.importKey is "
                                         "outside the range of an unsigned long");
            return sc_reject(ctx, &s->p, presult);
        }
        s->length = (uint32_t)d;
        s->has_length = 1;
    }
    STEP_GOTO(hdr->stage, IK_DONE, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(IK_DONE);
    JS_FreeValue(ctx, cb_result);
    {
        const char *format = JS_ToCString(ctx, format_v);
        JSValue key, data;

        CHECK(format != NULL, "§14.1's KeyFormat could not be read back as UTF-8 — the argument conversion "
                              "already checked it against the enumeration's four values");
        /* Step 4. The conversion left the page's own buffer or a dictionary it built, so the buffer test tells
           which arm of the union it took; an unknown that crossed is one of the buffer's. */
        {
            bool is_buffer = concolic_is(key_data) || JS_IsArrayBuffer(key_data) || JS_IsDataView(key_data) ||
                             JS_GetTypedArrayType(key_data) >= 0;

            if ((strcmp(format, "jwk") == 0) == is_buffer) {
                JS_FreeCString(ctx, format);
                JS_ThrowTypeError(ctx, "%s", is_buffer
                                  ? "importKey was given a BufferSource for the \"jwk\" format, which takes "
                                    "a JsonWebKey dictionary"
                                  : "importKey was given a JsonWebKey dictionary for a format that takes a "
                                    "BufferSource");
                return sc_reject(ctx, &s->p, presult);
            }
            if (concolic_is(key_data)) {
                JS_FreeCString(ctx, format);
                DFAIL("importKey's \"raw\" key is an unknown BufferSource, whose copy (Web IDL §3.2.26) is a byte "
                      "sequence of unknown length: build key material over unknown bytes, whose length HMAC's and "
                      "AES's import steps fork over");
                JS_ThrowDOMException(ctx, "DataError", "%s", "the key's bytes are unknown external input");
                return sc_reject(ctx, &s->p, presult);
            }
            /* The bytes are copied before the operation reads them. */
            data = is_buffer ? sc_copy_buffer_source(ctx, key_data) : JS_DupValue(ctx, key_data);
            if (JS_IsException(data)) {
                JS_FreeCString(ctx, format);
                return sc_reject(ctx, &s->p, presult);
            }
        }
        /* Steps 9, 11 and 12. The extractable and usages slots are arguments of the mint, so no key exists
           without them. */
        switch ((IkAlgorithm)s->alg) {
        case IK_ALG_HMAC: {
            HmacImportParams params;

            params.hash = (SecureHashAlgorithm)s->hash;
            params.has_length = s->has_length != 0;
            params.length = s->length;
            key = hmac_import_key(ctx, format, data, &params, s->extractable != 0, s->usages);
            break;
        }
        case IK_ALG_AES_GCM:
            key = aes_gcm_import_key(ctx, format, data, s->extractable != 0, s->usages);
            break;
        default:
            JS_FreeCString(ctx, format);
            DFAILF("§18.4.4 step 5 selected registry row %u, which IkAlgorithm does not name — the fork "
                   "declared IK_FORK_OUTCOMES over IK_REGISTERED and this row is in neither",
                   (unsigned)s->alg);
            JS_FreeValue(ctx, data);
            /* sc_reject settles with the pending exception, so a release build throws one. */
            JS_ThrowDOMException(ctx, "NotSupportedError", "%s",
                                 "the algorithm named is not a registered `importKey` algorithm");
            return sc_reject(ctx, &s->p, presult);
        }
        JS_FreeCString(ctx, format);
        JS_FreeValue(ctx, data);
        if (JS_IsException(key))
            return sc_reject(ctx, &s->p, presult);
        /* Step 10. It reads the mask, since both rows mint a secret key; a row that mints a public one must
           read [[type]]. */
        if (s->usages == 0) {
            JS_FreeValue(ctx, key);
            JS_ThrowDOMException(ctx, "SyntaxError", "%s",
                                 "a secret key must be imported with at least one usage");
            return sc_reject(ctx, &s->p, presult);
        }
        /* Steps 13 to 15. */
        return sc_resolve(ctx, &s->p, key, presult);
    }
}

static const IdlStepDecl IK_DECL = {
    ik_step, sizeof(IkState), ik_visit, NULL,
    "Web Cryptography §14.3.9 importKey(format, keyData, algorithm, extractable, keyUsages)", IK_STEPS,
    /* catches_abrupt: step 3 rejects for an error normalizing the algorithm, a throwing member getter included. */
    1
};

/* §14.3.10 "The exportKey method". It takes no algorithm: both arguments are settled by their conversion and
   step 6 reads the key's own [[algorithm]], which this engine wrote. So nothing here runs the page's code or
   forks, and the machine has one stage. */

/* The algorithms registered for "exportKey" (§31.2, §29.2). The lookup answers a row index, which is read as an
   XkAlgorithm. A registry belongs to one operation, so this is not IK_REGISTERED. */
typedef enum { XK_ALG_HMAC = 0, XK_ALG_AES_GCM = 1 } XkAlgorithm;
static const char *const XK_REGISTERED[] = { "HMAC", "AES-GCM" };
#define XK_REGISTERED_N ((int)COUNTOF(XK_REGISTERED))
_Static_assert(XK_REGISTERED_N == (int)XK_ALG_AES_GCM + 1,
               "XK_REGISTERED and XkAlgorithm have come apart — step 6's lookup answers with a row index and "
               "step 8's dispatch reads it as an XkAlgorithm, so a name in one and not the other is a row "
               "performed as its neighbour");

#define XK_STAGES(X)                                                                                          \
    X(XK_DONE, "Web Cryptography §14.3.10 steps 6-11 (the registered-algorithm lookup over the key's own "     \
               "[[algorithm]], the [[extractable]] refusal, the export key operation, and the resolve)")
enum { IDL_STEP_STAGE_BASE(XK_STAGES) XK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const XK_STEPS[] = { XK_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    ScPromise p;
} XkState;

static void xk_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    XkState *s = st;

    sc_promise_visit(ctx, &s->p, v);
}

static int xk_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                   JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    XkState *s = st;
    JSValueConst format_v = argc > 0 ? argv[0] : JS_UNDEFINED;
    JSValueConst key      = argc > 1 ? argv[1] : JS_UNDEFINED;

    *presult = JS_UNDEFINED;

    if (!s->p.started) {
        /* Steps 3 and 4. */
        sc_promise_begin(ctx, &s->p);
        DCHECK(argc >= 2, "§14.3.10's exportKey ran with fewer than its two declared arguments — Web IDL §3.6 "
                          "step 5 refuses that in the prologue and §3.7.7 turns the refusal into a rejection");
    }
    DCHECK(!JS_IsException(cb_result),
           "§14.3.10 was delivered an abrupt completion, and it parks on no request at all — the method takes "
           "an enumeration and an interface, both settled by §3.6's conversion before step 1, so there is "
           "nothing between the prologue and the resolve that can run a page's code");

    STEP_DISPATCH(XK_STAGES, hdr->stage, "Web Cryptography §14.3.10 exportKey(format, key)", JS_STEP_ABRUPT);

    STEP_ARM(XK_DONE);
    JS_FreeValue(ctx, cb_result);
    {
        const char *format = JS_ToCString(ctx, format_v);
        JSValue algorithm, name;
        const char *nm;
        int row;
        JSValue result;

        CHECK(format != NULL, "§14.1's KeyFormat could not be read back as UTF-8 — the argument conversion "
                              "already checked it against the enumeration's four values");

        /* Step 6. */
        algorithm = crypto_key_algorithm(ctx, key);
        DCHECK(JS_IsObject(algorithm),
               "§14.3.10 step 6 read a key whose [[algorithm]] slot is not a dictionary — §13.3 declares the "
               "slot on every key and crypto_key_new is its only writer");
        name = JS_GetPropertyStr(ctx, algorithm, "name");
        JS_FreeValue(ctx, algorithm);
        nm = JS_ToCString(ctx, name);
        JS_FreeValue(ctx, name);
        CHECK(nm != NULL, "a CryptoKey's [[algorithm]] `name` could not be read back as UTF-8 — this engine "
                          "wrote it from the registration section of the chapter that minted the key");
        for (row = 0; row < XK_REGISTERED_N; row++)
            if (sd_name_matches(nm, XK_REGISTERED[row])) break;
        if (row == XK_REGISTERED_N) {
            /* A page reaches this with a key whose algorithm registers no export. */
            JS_ThrowDOMException(ctx, "NotSupportedError",
                                 "'%s' is not a registered `exportKey` algorithm", nm);
            JS_FreeCString(ctx, nm);
            JS_FreeCString(ctx, format);
            return sc_reject(ctx, &s->p, presult);
        }
        JS_FreeCString(ctx, nm);

        /* Step 7, after step 6: a page can tell the two errors apart. */
        if (!crypto_key_extractable(ctx, key)) {
            JS_ThrowDOMException(ctx, "InvalidAccessError", "%s",
                                 "this key was created non-extractable, so its key material cannot be "
                                 "exported");
            JS_FreeCString(ctx, format);
            return sc_reject(ctx, &s->p, presult);
        }

        /* Step 8. */
        switch ((XkAlgorithm)row) {
        case XK_ALG_HMAC:
            result = hmac_export_key(ctx, format, key);
            break;
        case XK_ALG_AES_GCM:
            result = aes_gcm_export_key(ctx, format, key);
            break;
        default:
            /* No row reaches this: the loop above is bounded by the table. */
            JS_FreeCString(ctx, format);
            DFAILF("§14.3.10 step 6 selected registry row %d, which XkAlgorithm does not name — the lookup "
                   "ranges over XK_REGISTERED and the dispatch over XkAlgorithm, and this row is in neither",
                   row);
            /* sc_reject settles with the pending exception, so a release build throws one. */
            JS_ThrowDOMException(ctx, "NotSupportedError", "%s",
                                 "this key's algorithm is not a registered `exportKey` algorithm");
            return sc_reject(ctx, &s->p, presult);
        }
        JS_FreeCString(ctx, format);
        if (JS_IsException(result))
            return sc_reject(ctx, &s->p, presult);
        /* Steps 9 to 11. The operation already built the ArrayBuffer or the JsonWebKey object in this realm. */
        return sc_resolve(ctx, &s->p, result, presult);
    }
}

static const IdlStepDecl XK_DECL = {
    xk_step, sizeof(XkState), xk_visit, NULL,
    "Web Cryptography §14.3.10 exportKey(format, key)", XK_STEPS,
    /* catches_abrupt is 0: this machine makes no request. */
    0
};

/* §14.3.6 "The generateKey method". The key material comes from this realm's Crypto (crypto_random_bytes), the
   one stream that getRandomValues draws from.

   AES-GCM is the one registered algorithm. The asymmetric ones, which return a CryptoKeyPair, need bignum or
   curve arithmetic that the engine does not have. An unregistered name is a NotSupportedError. */

static const char GK_FORK_OP[] = "SubtleCrypto.generateKey/normalizeAlgorithm";

/* The algorithms registered for "generateKey" (§29.2). The fork answers a row index, which is read as a
   GkAlgorithm. */
typedef enum { GK_ALG_AES_GCM = 0 } GkAlgorithm;
static const char *const GK_REGISTERED[] = { "AES-GCM" };
#define GK_REGISTERED_N ((int)COUNTOF(GK_REGISTERED))
/* One outcome past the rows: §18.4.4's NotSupportedError. */
#define GK_FORK_OUTCOMES (GK_REGISTERED_N + 1)
_Static_assert(GK_REGISTERED_N == (int)GK_ALG_AES_GCM + 1,
               "GK_REGISTERED and GkAlgorithm have come apart — the fork's arm index is read as a "
               "GkAlgorithm, so every row of the table needs its enumerator");

#define GK_STAGES(X)                                                                                          \
    X(GK_NAME, "Web Cryptography §18.4.4 normalizing an algorithm step 2 (Get(alg, \"name\") for the "        \
               "generateKey operation)")                                                                      \
    X(GK_NAME_STR, "Web Cryptography §18.4.4 normalizing an algorithm step 2 (converting alg[\"name\"] to "    \
                   "its DOMString)")                                                                          \
    X(GK_SELECT, "Web Cryptography §18.4.4 normalizing an algorithm step 5 (the case-insensitive lookup of "   \
                 "algName in the generateKey operation's registeredAlgorithms)")                               \
    X(GK_LENGTH, "Web Cryptography §18.4.4 normalizing an algorithm step 10 (the per-member walk reaching "    \
                 "§27.5 AesKeyGenParams' required `length`)")                                                  \
    X(GK_LENGTH_NUM, "Web IDL §3.2.4.9 Abstract operations' ConvertToInt under §3.3.6 [EnforceRange], over "   \
                     "§27.5's `length` member, whose declared type is `unsigned short`")                       \
    X(GK_DONE, "Web Cryptography §14.3.6 steps 8-12 (perform §29.4.3 AES-GCM Generate Key, apply step 9's "    \
               "empty-usages test and resolve promise with the key)")
enum { IDL_STEP_STAGE_BASE(GK_STAGES) GK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const GK_STEPS[] = { GK_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    ScPromise p;
    JSValue   name_v;      /* alg["name"], then its string, or the unknown itself (owned) */
    JSValue   len_v;       /* `length` as read (owned) */
    uint32_t  usages;      /* the normalized usages, a CryptoKeyUsage mask */
    uint32_t  length;      /* `length` converted, in bits */
    uint8_t   alg;         /* the GkAlgorithm selected */
    uint8_t   extractable;
} GkState;

static void gk_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    GkState *s = st;

    sc_promise_visit(ctx, &s->p, v);
    if (!s->p.started)
        return;
    v->val(ctx, &s->name_v);
    v->val(ctx, &s->len_v);
}

static int gk_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                   JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    GkState *s = st;
    JSValueConst alg = argc > 0 ? argv[0] : JS_UNDEFINED;
    int r;

    *presult = JS_UNDEFINED;

    if (!s->p.started) {
        s->name_v = s->len_v = JS_UNDEFINED;
        s->usages = 0;
        s->length = 0;
        s->alg = (uint8_t)GK_ALG_AES_GCM;
        s->extractable = 0;
        sc_promise_begin(ctx, &s->p);
        DCHECK(argc >= 3, "§14.3.6's generateKey ran with fewer than its three declared arguments — Web IDL "
                          "§3.6 step 5 refuses that in the prologue and §3.7.7 turns the refusal into a "
                          "rejection");
        s->extractable = (uint8_t)(JS_ToBool(ctx, argc > 1 ? argv[1] : JS_UNDEFINED) != 0);
        sc_usages_normalize(ctx, argc > 2 ? argv[2] : JS_UNDEFINED, &s->usages);
    }
    DCHECK(!JS_IsException(cb_result) || hdr->stage == GK_NAME || hdr->stage == GK_NAME_STR ||
               hdr->stage == GK_LENGTH || hdr->stage == GK_LENGTH_NUM,
           "§14.3.6 was delivered an abrupt completion at a stage that parks on no request able to throw — the "
           "member reads and their coercions are the only stages that run the page's code");

    STEP_DISPATCH(GK_STAGES, hdr->stage, "Web Cryptography §14.3.6 generateKey(algorithm, extractable, "
                                         "keyUsages)", JS_STEP_ABRUPT);

    STEP_ARM(GK_NAME);
    if (JS_IsString(alg) || concolic_is(alg)) {
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->name_v = JS_DupValue(ctx, alg);
    } else {
        r = step_getprop_run(ctx, hdr, alg, g_atom_name, cb_result, &s->name_v, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
    }
    STEP_GOTO(hdr->stage, GK_NAME_STR, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(GK_NAME_STR);
    if (JS_IsUndefined(s->name_v)) {
        JS_FreeValue(ctx, cb_result);
        JS_ThrowTypeError(ctx, "%s", "the algorithm passed to SubtleCrypto.generateKey has no `name`, which "
                                     "the Algorithm dictionary declares as a required member");
        return sc_reject(ctx, &s->p, presult);
    }
    if (!JS_IsString(s->name_v) && !concolic_is(s->name_v)) {
        JSValue str;

        r = step_tostring_run(ctx, hdr, s->name_v, cb_result, &str, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        JS_FreeValue(ctx, s->name_v);
        s->name_v = str;
    } else {
        JS_FreeValue(ctx, cb_result);
    }
    cb_result = JS_UNDEFINED;
    STEP_GOTO(hdr->stage, GK_SELECT, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(GK_SELECT);
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    if (concolic_is(s->name_v)) {
        int arm = 0;

        r = step_fork_run(ctx, hdr, s->name_v, GK_FORK_OP, GK_FORK_OUTCOMES, JS_OUTCOME_REAL_UNSTATED, &arm);
        if (r > 0) return r;
        DCHECK(arm >= 0 && arm < GK_FORK_OUTCOMES,
               "§18.4.4's registry fork answered with an outcome it did not declare");
        if (arm == GK_REGISTERED_N) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "%s",
                                 "the algorithm named is not a registered `generateKey` algorithm");
            return sc_reject(ctx, &s->p, presult);
        }
        s->alg = (uint8_t)arm;
    } else {
        const char *nm = JS_ToCString(ctx, s->name_v);
        int i;

        CHECK(nm != NULL, "§18.4.4's algName could not be read back as UTF-8");
        for (i = 0; i < GK_REGISTERED_N; i++)
            if (sd_name_matches(nm, GK_REGISTERED[i])) break;
        if (i == GK_REGISTERED_N) {
            JS_ThrowDOMException(ctx, "NotSupportedError", "'%s' is not a registered `generateKey` algorithm",
                                 nm);
            JS_FreeCString(ctx, nm);
            return sc_reject(ctx, &s->p, presult);
        }
        JS_FreeCString(ctx, nm);
        s->alg = (uint8_t)i;
    }
    STEP_GOTO(hdr->stage, GK_LENGTH, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(GK_LENGTH);
    /* AesKeyGenParams (§27.5) has one member, a required `length`. */
    if (concolic_is(alg)) {
        /* A member of an unknown object is unknown. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->len_v = JS_DupValue(ctx, alg);
    } else if (JS_IsString(alg)) {
        /* §18.4.4 makes a string an Algorithm with a name and no other member, so it is refused for its missing
           `length`. */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->len_v = JS_UNDEFINED;
    } else {
        r = step_getprop_run(ctx, hdr, alg, g_atom_length, cb_result, &s->len_v, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
    }
    if (JS_IsUndefined(s->len_v)) {
        JS_ThrowTypeError(ctx, "%s", "the algorithm passed to SubtleCrypto.generateKey has no `length`, which "
                                     "AesKeyGenParams declares as a required member");
        return sc_reject(ctx, &s->p, presult);
    }
    STEP_GOTO(hdr->stage, GK_LENGTH_NUM, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(GK_LENGTH_NUM);
    if (concolic_is(s->len_v)) {
        JS_FreeValue(ctx, cb_result);
        DFAIL("§29.4.3 step 2 BRANCHES on AesKeyGenParams' `length`, and this one is unknown external input — "
              "the three admitted lengths and the OperationError are four feasible outcomes, and deciding "
              "them against a shape would delete every arm but one. Declare a step_fork_run over those "
              "outcomes here, named \"SubtleCrypto.generateKey/AesKeyGenParams.length\", exactly as GK_SELECT "
              "declares §18.4.4 step 5's; a comparison in C is what must NOT appear at this site");
        return JS_STEP_ABRUPT;
    } else {
        double d = 0.0;

        r = step_todouble_run(ctx, hdr, s->len_v, cb_result, &d, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return sc_reject(ctx, &s->p, presult);
        cb_result = JS_UNDEFINED;
        /* Web IDL §3.2.4.9's ConvertToInt with [EnforceRange], for an unsigned short: narrower than
           HmacImportParams' `length`. */
        if (!isfinite(d)) {
            JS_ThrowTypeError(ctx, "%s", "the `length` of the algorithm passed to SubtleCrypto.generateKey is "
                                         "not a finite number");
            return sc_reject(ctx, &s->p, presult);
        }
        d = trunc(d);
        if (d < 0 || d > 65535.0) {
            JS_ThrowTypeError(ctx, "%s", "the `length` of the algorithm passed to SubtleCrypto.generateKey is "
                                         "outside the range of an unsigned short");
            return sc_reject(ctx, &s->p, presult);
        }
        s->length = (uint32_t)d;
    }
    STEP_GOTO(hdr->stage, GK_DONE, &hdr->get_phase, &hdr->str_phase, &hdr->num_phase, NULL);

    STEP_ARM(GK_DONE);
    JS_FreeValue(ctx, cb_result);
    {
        JSValue key;

        /* Step 8. */
        switch ((GkAlgorithm)s->alg) {
        case GK_ALG_AES_GCM:
            key = aes_gcm_generate_key(ctx, s->length, s->extractable != 0, s->usages);
            break;
        default:
            DFAILF("§18.4.4 step 5 selected registry row %u, which GkAlgorithm does not name — the fork "
                   "declared GK_FORK_OUTCOMES over GK_REGISTERED and this row is in neither",
                   (unsigned)s->alg);
            /* sc_reject settles with the pending exception, so a release build throws one. */
            JS_ThrowDOMException(ctx, "NotSupportedError", "%s",
                                 "the algorithm named is not a registered `generateKey` algorithm");
            return sc_reject(ctx, &s->p, presult);
        }
        if (JS_IsException(key))
            return sc_reject(ctx, &s->p, presult);
        /* Step 9. It reads the mask, since the one row mints a secret key; a row that mints a CryptoKeyPair
           must read the private key's [[usages]]. */
        if (s->usages == 0) {
            JS_FreeValue(ctx, key);
            JS_ThrowDOMException(ctx, "SyntaxError", "%s",
                                 "a secret key must be generated with at least one usage");
            return sc_reject(ctx, &s->p, presult);
        }
        /* Steps 10 to 12. */
        return sc_resolve(ctx, &s->p, key, presult);
    }
}

static const IdlStepDecl GK_DECL = {
    gk_step, sizeof(GkState), gk_visit, NULL,
    "Web Cryptography §14.3.6 generateKey(algorithm, extractable, keyUsages)", GK_STEPS,
    /* catches_abrupt: step 3 rejects for an error normalizing the algorithm, a throwing member getter included. */
    1
};

JSValue subtle_crypto_object(JSContext *ctx)
{
    return realm_value_get(ctx, g_obj_slot);
}

static void subtle_crypto_install_realm(JSContext *ctx)
{
    JSValue proto, prev, global, obj;

    prev = JS_GetClassProto(ctx, g_subtle_class);
    DCHECK(JS_IsNull(prev), "subtle_crypto_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);
    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "SubtleCrypto.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "SubtleCrypto");
    /* §14's interface is [SecureContext], and Web IDL §3.3.13 leaves such a member out of a realm that is not
       secure. */
    idl_install_method_exposed(ctx, proto, "encrypt", g_id_encrypt, IDL_SECURE_CONTEXT);
    idl_install_method_exposed(ctx, proto, "decrypt", g_id_decrypt, IDL_SECURE_CONTEXT);
    idl_install_method_exposed(ctx, proto, "digest", g_id_digest, IDL_SECURE_CONTEXT);
    idl_install_method_exposed(ctx, proto, "sign", g_id_sign, IDL_SECURE_CONTEXT);
    idl_install_method_exposed(ctx, proto, "verify", g_id_verify, IDL_SECURE_CONTEXT);
    idl_install_method_exposed(ctx, proto, "importKey", g_id_import_key, IDL_SECURE_CONTEXT);
    idl_install_method_exposed(ctx, proto, "exportKey", g_id_export_key, IDL_SECURE_CONTEXT);
    idl_install_method_exposed(ctx, proto, "generateKey", g_id_generate_key, IDL_SECURE_CONTEXT);
    JS_SetClassProto(ctx, g_subtle_class, JS_DupValue(ctx, proto));

    global = JS_GetGlobalObject(ctx);
    idl_install_interface_object_exposed(ctx, global, "SubtleCrypto", proto, IDL_SECURE_CONTEXT);
    JS_FreeValue(ctx, global);

    obj = JS_NewObjectProtoClass(ctx, proto, g_subtle_class);
    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(obj), "this realm's SubtleCrypto could not be allocated");
    realm_value_set(ctx, g_obj_slot, obj);
}

void subtle_crypto_init(JSContext *ctx)
{
    JSClassDef d = { "SubtleCrypto" };
    static const IdlArgType SD_ARGS[] = { IDL_STRING_UNLESS_OBJECT, IDL_BUFFERSOURCE };
    static const IdlArgType EN_ARGS[] = { IDL_STRING_UNLESS_OBJECT, IDL_INTERFACE, IDL_BUFFERSOURCE };
    static const IdlArgType SV_ARGS_SIGN[]   = { IDL_STRING_UNLESS_OBJECT, IDL_INTERFACE, IDL_BUFFERSOURCE };
    static const IdlArgType SV_ARGS_VERIFY[] = { IDL_STRING_UNLESS_OBJECT, IDL_INTERFACE, IDL_BUFFERSOURCE,
                                                 IDL_BUFFERSOURCE };
    /* importKey's `keyData` is (BufferSource or JsonWebKey). */
    static const IdlArgType IK_ARGS[] = { IDL_ENUM, IDL_BUFFERSOURCE_OR_DICT, IDL_STRING_UNLESS_OBJECT,
                                          IDL_BOOLEAN, IDL_SEQUENCE_ENUM };
    static const IdlArgType XK_ARGS[] = { IDL_ENUM, IDL_INTERFACE };
    /* §15 "JsonWebKey dictionary" and its RsaOtherPrimesInfo. Members stand in lexicographical order, which is
       the order the conversion reads them in and a page can observe. */
    static const IdlDictMember RSA_OTHER_PRIMES_MEMBERS[] = {
        { "d", IDL_DOMSTRING, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
        { "r", IDL_DOMSTRING, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
        { "t", IDL_DOMSTRING, false, NULL, 0, NULL, IDL_DEFAULT_NONE, NULL },
    };
    static const IdlDictDecl RSA_OTHER_PRIMES_DECL = {
        "RsaOtherPrimesInfo", RSA_OTHER_PRIMES_MEMBERS,
        (int)(sizeof RSA_OTHER_PRIMES_MEMBERS / sizeof *RSA_OTHER_PRIMES_MEMBERS)
    };
    /* `ext` has no default: §31.6.4 step 9 of the jwk arm tells an absent one from false. `pub` and `priv` come
       from a partial dictionary. */
    static const IdlDictMember JWK_MEMBERS[] = {
        { "alg",     IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "crv",     IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "d",       IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "dp",      IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "dq",      IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "e",       IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "ext",     IDL_BOOLEAN_NO_DEFAULT,  false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "k",       IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "key_ops", IDL_SEQUENCE_DOMSTRING,  false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "kty",     IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "n",       IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "oth",     IDL_SEQUENCE_DICT,       false, NULL, 0, &RSA_OTHER_PRIMES_DECL, IDL_DEFAULT_NONE, NULL },
        { "p",       IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "priv",    IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "pub",     IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "q",       IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "qi",      IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "use",     IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "x",       IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
        { "y",       IDL_DOMSTRING,           false, NULL, 0, NULL,                   IDL_DEFAULT_NONE, NULL },
    };
    /* §14.1's KeyFormat, for importKey and exportKey. */
    IDL_ENUM_VALUES(KEY_FORMATS, "raw", "spki", "pkcs8", "jwk");

    DCHECK(g_obj_slot == JS_INVALID_CLASS_ID, "subtle_crypto_init ran twice — the class, the slot and the member's pool id are "
                           "the AGENT's");
    /* CryptoKey is declared first: realms install interfaces in declaration order, and these methods take and
       return one. */
    crypto_key_init(ctx);
    g_rt = JS_GetRuntime(ctx);
    JS_NewClassID(JS_GetRuntime(ctx), &g_subtle_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_subtle_class, &d) == 0,
          "SubtleCrypto: the per-realm prototype slot could not be declared");
    g_obj_slot = realm_value_declare(ctx, "Web Cryptography §10.2.1 this realm's SubtleCrypto");
    /* The dictionary members' names, interned once because a read holds its atom across a suspension. */
    g_atom_name = JS_NewAtom(ctx, "name");
    CHECK(g_atom_name != JS_ATOM_NULL, "the Algorithm dictionary's `name` could not be interned");
    g_atom_hash = JS_NewAtom(ctx, "hash");
    CHECK(g_atom_hash != JS_ATOM_NULL, "HmacImportParams' `hash` could not be interned");
    g_atom_length = JS_NewAtom(ctx, "length");
    CHECK(g_atom_length != JS_ATOM_NULL, "HmacImportParams' `length` could not be interned");
    g_atom_iv = JS_NewAtom(ctx, "iv");
    CHECK(g_atom_iv != JS_ATOM_NULL, "AesGcmParams' `iv` could not be interned");
    g_atom_additional_data = JS_NewAtom(ctx, "additionalData");
    CHECK(g_atom_additional_data != JS_ATOM_NULL, "AesGcmParams' `additionalData` could not be interned");
    g_atom_tag_length = JS_NewAtom(ctx, "tagLength");
    CHECK(g_atom_tag_length != JS_ATOM_NULL, "AesGcmParams' `tagLength` could not be interned");
    g_id_digest = idl_method_id_step(ctx, SD_ARGS, 2, NULL, 0, &SD_DECL, 0);
    /* A method that returns a promise turns every throw, its receiver and argument checks included, into a
       rejection (Web IDL §3.7.7). */
    idl_returns_promise();
    idl_this_iface(subtle_crypto_is, "SubtleCrypto");
    g_id_sign = idl_method_id_step(ctx, SV_ARGS_SIGN, 3, NULL, 0, &SV_DECL, SC_M_SIGN);
    idl_returns_promise();
    idl_this_iface(subtle_crypto_is, "SubtleCrypto");
    /* The class the `key` argument must have. */
    idl_iface_brand(crypto_key_class());
    g_id_verify = idl_method_id_step(ctx, SV_ARGS_VERIFY, 4, NULL, 0, &SV_DECL, SC_M_VERIFY);
    idl_returns_promise();
    idl_this_iface(subtle_crypto_is, "SubtleCrypto");
    idl_iface_brand(crypto_key_class());
    g_id_import_key = idl_method_id_step(ctx, IK_ARGS, 5, JWK_MEMBERS,
                                        (int)(sizeof JWK_MEMBERS / sizeof *JWK_MEMBERS), &IK_DECL, 0);
    idl_returns_promise();
    idl_this_iface(subtle_crypto_is, "SubtleCrypto");
    /* The value lists of `format` and of the elements of `keyUsages`. */
    idl_arg_enum(0, KEY_FORMATS);
    idl_arg_enum(4, CRYPTO_KEY_USAGE_NAMES);
    g_id_encrypt = idl_method_id_step(ctx, EN_ARGS, 3, NULL, 0, &EN_DECL, SC_M_ENCRYPT);
    idl_returns_promise();
    idl_this_iface(subtle_crypto_is, "SubtleCrypto");
    idl_iface_brand(crypto_key_class());
    g_id_decrypt = idl_method_id_step(ctx, EN_ARGS, 3, NULL, 0, &EN_DECL, SC_M_DECRYPT);
    idl_returns_promise();
    idl_this_iface(subtle_crypto_is, "SubtleCrypto");
    idl_iface_brand(crypto_key_class());
    /* The last three positions of importKey's list. */
    static const IdlArgType GK_ARGS[] = { IDL_STRING_UNLESS_OBJECT, IDL_BOOLEAN, IDL_SEQUENCE_ENUM };
    g_id_export_key = idl_method_id_step(ctx, XK_ARGS, 2, NULL, 0, &XK_DECL, 0);
    idl_returns_promise();
    idl_this_iface(subtle_crypto_is, "SubtleCrypto");
    idl_iface_brand(crypto_key_class());
    idl_arg_enum(0, KEY_FORMATS);
    g_id_generate_key = idl_method_id_step(ctx, GK_ARGS, 3, NULL, 0, &GK_DECL, 0);
    idl_returns_promise();
    idl_this_iface(subtle_crypto_is, "SubtleCrypto");
    idl_arg_enum(2, CRYPTO_KEY_USAGE_NAMES);
    /* Declared under "crypto", whose release calls subtle_crypto_free (core/platform.c). */
    agent_state_class("crypto", &g_subtle_class,
                      "§14's SubtleCrypto class — the per-realm prototype slot and the brand subtle_crypto_is "
                      "compares against");
    agent_state_realm_slot("crypto", &g_obj_slot, "§10.2.1's per-realm SubtleCrypto slot, and the declaration latch");
    agent_state_id("crypto", &g_id_digest, "§14.3.5's digest machine");
    agent_state_id("crypto", &g_id_sign, "§14.3.3's sign machine");
    agent_state_id("crypto", &g_id_verify, "§14.3.4's verify machine");
    agent_state_id("crypto", &g_id_import_key, "§14.3.9's importKey machine");
    agent_state_id("crypto", &g_id_export_key, "§14.3.10's exportKey machine");
    agent_state_id("crypto", &g_id_generate_key, "§14.3.6's generateKey machine");
    agent_state_id("crypto", &g_id_encrypt, "§14.3.1's encrypt machine");
    agent_state_id("crypto", &g_id_decrypt, "§14.3.2's decrypt machine");
    agent_state_atom("crypto", &g_atom_name, "the Algorithm dictionary's `name` member name");
    agent_state_atom("crypto", &g_atom_hash, "HmacImportParams' `hash` member name");
    agent_state_atom("crypto", &g_atom_length, "the `length` member name of §31.3's HmacImportParams and "
                                               "of §27.5's AesKeyGenParams — ONE atom because it is one "
                                               "string, and TWO dictionaries because the declared types "
                                               "differ: §31.3's is `unsigned long` and §27.5's is `unsigned "
                                               "short`, so their [EnforceRange] ranges are not the same and "
                                               "neither machine may read the other's");
    agent_state_atom("crypto", &g_atom_iv, "AesGcmParams' `iv` member name");
    agent_state_atom("crypto", &g_atom_additional_data, "AesGcmParams' `additionalData` member name");
    agent_state_atom("crypto", &g_atom_tag_length, "AesGcmParams' `tagLength` member name");
    agent_state_ptr("crypto", &g_rt, "the runtime that `name` was interned in");
    realm_declare_intrinsic(subtle_crypto_install_realm);
}

void subtle_crypto_free(void)
{
    crypto_key_free();
    if (g_obj_slot == JS_INVALID_CLASS_ID)
        return;
    DCHECK(g_rt != NULL, "SubtleCrypto was declared without recording the runtime its atoms belong to");
    JS_FreeAtomRT(g_rt, g_atom_name);
    JS_FreeAtomRT(g_rt, g_atom_hash);
    JS_FreeAtomRT(g_rt, g_atom_length);
    JS_FreeAtomRT(g_rt, g_atom_iv);
    JS_FreeAtomRT(g_rt, g_atom_additional_data);
    JS_FreeAtomRT(g_rt, g_atom_tag_length);
    g_atom_name = g_atom_hash = g_atom_length = JS_ATOM_NULL;
    g_atom_iv = g_atom_additional_data = g_atom_tag_length = JS_ATOM_NULL;
    g_obj_slot = JS_INVALID_CLASS_ID;
    g_subtle_class = 0;
    g_id_digest = -1;
    g_id_sign = -1;
    g_id_verify = -1;
    g_id_import_key = -1;
    g_id_export_key = -1;
    g_id_generate_key = -1;
    g_id_encrypt = -1;
    g_id_decrypt = -1;
    g_rt = NULL;
}
