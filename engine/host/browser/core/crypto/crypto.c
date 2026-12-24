/* Web Cryptography API §10's Crypto interface: §10.2.1's `subtle`, §10.1.1's `getRandomValues` and §10.1.2's
 * `randomUUID`, the whole of the interface. What §10.1 returns is drawn from random_source.h. */
#include <stdint.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/crypto/crypto.h"
#include "core/crypto/random_source.h"
#include "core/crypto/subtle_crypto.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/cow.h"   /* a draw writes the page's buffer, which a sibling flow may share */
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

static JSClassID g_crypto_class;
static JSClassID g_obj_slot = JS_INVALID_CLASS_ID;
static int       g_id_get_random_values = -1;
static int       g_id_random_uuid = -1;

/* §10.1.1 STEP 1'S NINE TYPES ARE A RANGE OF JSTypedArrayEnum, AND THAT IS ASSERTED AT COMPILE TIME rather
   than by a DCHECK in the member. The relationship is between two constants, so a runtime check would be
   answering at the latest possible moment a question the compiler can settle — and it would be compiled out in
   release, which is the half where an upstream reordering would silently widen the set of views this member
   accepts. The enum's first nine ARE step 1's list ("Int8Array, Uint8Array, Uint8ClampedArray, Int16Array,
   Uint16Array, Int32Array, Uint32Array, BigInt64Array, or BigUint64Array") and the three float views follow
   them, which is the whole reason the test below can be `t > JS_TYPED_ARRAY_BIG_UINT64` instead of a list. */
_Static_assert(JS_TYPED_ARRAY_UINT8C == 0 && JS_TYPED_ARRAY_BIG_UINT64 == 8 && JS_TYPED_ARRAY_FLOAT16 == 9,
               "Web Cryptography §10.1.1 step 1's nine integer types are no longer the first nine values of "
               "JSTypedArrayEnum, so getRandomValues' range test no longer states step 1's list");

/* §10.1.1 The getRandomValues method. */
static JSValue js_crypto_get_random_values(JSContext *ctx, JSValueConst this_val,
                                           int argc, JSValueConst *argv, int magic)
{
    size_t off = 0, len = 0, size = 0;
    uint8_t *base;
    JSValue buf;
    int t;

    (void)argc; (void)magic;
    /* Web IDL §3.7.7 Operations' brand check. */
    if (JS_GetClassID(this_val) != g_crypto_class)
        return JS_ThrowTypeError(ctx, "getRandomValues was reached on something that is not a Crypto");

    /* STEP 1: "If array is not an Int8Array, Uint8Array, Uint8ClampedArray, Int16Array, Uint16Array,
       Int32Array, Uint32Array, BigInt64Array, or BigUint64Array, then throw a TypeMismatchError". Web IDL
       §4.1's ArrayBufferView typedef LISTS the three float views and DataView among its thirteen, so the
       declared type has already admitted them and this step is exactly their refusal — a DOMException where
       the conversion's would have been a TypeError, which is a difference a page tells apart.
       IT IS ASKED BEFORE STEPS 2-3, WHICH IS THE STANDARD'S ORDER AND IS OBSERVABLE: a Float32Array longer
       than 65536 bytes is step 1's TypeMismatchError and never step 3's QuotaExceededError, and the corpus
       asks for exactly that pair (`getRandomValues.any.js`, "Float32Array (too long)"). The range is stated
       once, at the _Static_assert above. */
    t = JS_GetTypedArrayType(argv[0]);
    if (t < 0 || t > JS_TYPED_ARRAY_BIG_UINT64)
        return JS_ThrowDOMException(ctx, "TypeMismatchError",
                                    "§10.1.1 step 1 takes an integer-typed view; a float view and a DataView "
                                    "are not among the nine types it lists");

    buf = JS_GetArrayBufferView(ctx, argv[0], &off, &len);
    if (JS_IsException(buf))
        return buf;

    /* STEPS 2-3: "Let byteLength be the byte length of array. If byteLength is greater than 65536, throw a
       QuotaExceededError and terminate the algorithm." */
    if (len > 65536) {
        JS_FreeValue(ctx, buf);
        return JS_ThrowDOMException(ctx, "QuotaExceededError",
                                    "§10.1.1 step 3: this method fills at most 65536 bytes and the view is %zu",
                                    len);
    }

    base = JS_GetArrayBuffer(ctx, &size, buf);
    /* THE WINDOW IS ASSERTED AGAINST THE BUFFER'S CURRENT SIZE, in front of a WRITE through `base + off`.
       IT IS A DCHECK AND IT USED TO BE A CHECK, and the reason it stopped being one is the whole of the fix
       it is left over from. It was written when Web IDL §3.2.26 Buffer source types' [AllowResizable] refusal
       was missing from core/idl_args.c, so a length-tracking view over a RESIZED buffer really did arrive here
       claiming a window it no longer had, and this line was the only thing between that and a write past the
       allocation — a live hazard, which is what a CHECK is for. Two things now stand ahead of it: the
       conversion refuses such a view outright, and JS_GetArrayBufferView answers a length-tracking view with
       ECMAScript §10.4.5.12 TypedArrayByteLength's derived length rather than the construction-time slot. What
       is left to assert is that those two hold — that the window one engine export gave and the size another
       gave are one fact — and an assertion about the engine's own logic is a DCHECK by definition. */
    DCHECK(off <= size && len <= size - off,
           "§10.1.1's view window is outside its own buffer: JS_GetArrayBufferView answered with a window "
           "JS_GetArrayBuffer's size does not contain, and §3.2.26's conversion had already refused every "
           "view whose buffer can change size under it");

    /* STEPS 4-6: "Let bytes be a byte sequence of length byteLength. Fill bytes with cryptographically secure
       random bytes. Write bytes into array."
       A zero-length view is no draw, and that is §10.1.1 read literally rather than an optimisation: step 4's
       byte sequence is empty, so there is nothing to fill and nothing to write, and the next draw is named as
       it would have been without this call. Guarded rather
       than left to the loop because `base` is legitimately NULL for a zero-length buffer that a component
       built through JS_NewArrayBuffer with no storage, and `base + off` would be arithmetic on it. */
    if (len > 0) {
        CHECK(base != NULL,
              "§10.1.1 reached a view with bytes to fill whose ArrayBuffer has no storage — "
              "JS_GetArrayBufferView had just accepted it as neither detached nor out of bounds");
        /* The bytes are the page's buffer, which a sibling flow may share: the running flow's delta records
           them before the draw writes them, as the engine's own byte writers do. */
        cow_capture_buffer(ctx, buf);
        random_source_draw(CONCOLIC_ENV_CALL_RANDOM_VALUES, base + off, len);
    }
    JS_FreeValue(ctx, buf);

    /* STEP 7: "Return array." THE SAME OBJECT, which is what `crypto.getRandomValues(b) === b` rests on and
       the only reason this member has a return value worth reading. */
    return JS_DupValue(ctx, argv[0]);
}

/* §10.1.2 The randomUUID method. */
static JSValue js_crypto_random_uuid(JSContext *ctx, JSValueConst this_val,
                                     int argc, JSValueConst *argv, int magic)
{
    char out[RANDOM_UUID_SIZE];

    (void)argc; (void)argv; (void)magic;
    if (JS_GetClassID(this_val) != g_crypto_class)
        return JS_ThrowTypeError(ctx, "randomUUID was reached on something that is not a Crypto");
    random_source_uuid(CONCOLIC_ENV_CALL_RANDOM_UUID, out);
    return JS_NewStringLen(ctx, out, sizeof out - 1);
}

/* §10.2.1's `[SecureContext] readonly attribute SubtleCrypto subtle`: "The subtle attribute provides an
   instance of the SubtleCrypto interface which provides low-level cryptographic primitives and algorithms."
   THE OBJECT IS THE REALM'S, asked of the component that owns it. `crypto.subtle === crypto.subtle` holds
   because that component keeps one per realm, not because this getter caches — a cache here would be a second
   statement of an identity, and the two would agree until one of them was reset. */
static JSValue crypto_get_subtle(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    /* WEB IDL §3.7.6 Attributes' BRAND CHECK on an attribute getter — "If jsValue does not implement target,
       then: … throw a TypeError". `Object.getOwnPropertyDescriptor(Crypto.prototype, 'subtle').get.call({})`
       is that throw, and the attribute's type is not a promise, so it THROWS rather than rejecting.
       THE NUMBER USED TO READ §3.7.5, WHICH IS "CONSTANTS" and has no brand check in it. */
    if (JS_GetClassID(this_val) != g_crypto_class)
        return JS_ThrowTypeError(ctx, "the `subtle` getter was reached on something that is not a Crypto");
    return subtle_crypto_object(ctx);
}

/* WindowOrWorkerGlobalScope's `[SameObject] readonly attribute Crypto crypto`. */
static JSValue crypto_get_crypto(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)this_val; (void)magic;
    return realm_value_get(ctx, g_obj_slot);
}

static void crypto_install_realm(JSContext *ctx)
{
    JSValue proto, prev, global, obj, target;

    prev = JS_GetClassProto(ctx, g_crypto_class);
    DCHECK(JS_IsNull(prev), "crypto_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);
    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "Crypto.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "Crypto");
    /* THE MEMBER IS `[SecureContext]`, THE INTERFACE IS NOT. Web IDL §3.3.13 removes the member in a
       non-secure realm rather than making it throw, so `crypto.subtle` is `undefined` over plain http —
       which is exactly what real Chrome answers there and what a bundle's `crypto && crypto.subtle` guard
       is testing for. */
    idl_install_accessor_exposed(ctx, proto, "subtle", crypto_get_subtle, 0, -1, IDL_SECURE_CONTEXT);
    /* `ArrayBufferView getRandomValues(ArrayBufferView array)` — §10's one member carrying no exposure
       condition at all, so it is there over plain http exactly as it is in a real browser. */
    idl_install_method(ctx, proto, "getRandomValues", g_id_get_random_values);
    /* `[SecureContext] DOMString randomUUID()` — Web IDL §3.3.13 REMOVES the member in a non-secure realm
       rather than making it throw, so a bundle's `crypto.randomUUID ? crypto.randomUUID() : fallback()` takes
       the fallback there, which is the branch it is written to take. */
    idl_install_method_exposed(ctx, proto, "randomUUID", g_id_random_uuid, IDL_SECURE_CONTEXT);
    JS_SetClassProto(ctx, g_crypto_class, JS_DupValue(ctx, proto));

    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "Crypto", idl_interface_object(ctx, "Crypto", proto));

    obj = JS_NewObjectProtoClass(ctx, proto, g_crypto_class);
    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(obj), "this realm's Crypto could not be allocated");
    realm_value_set(ctx, g_obj_slot, obj);

    /* WEBCRYPTO §10's `[SameObject] readonly attribute Crypto crypto`, WHOSE DECLARING INTERFACE IS THE
       REALM'S. It is declared on a `partial interface mixin WindowOrWorkerGlobalScope`, and Web IDL §2.3
       "Interface mixins" makes a mixin's members the INCLUDING interface's own — "all objects implementing an
       interface I ... must additionally include the members of interface mixin M". HTML §8.2 states two
       includes: `Window includes WindowOrWorkerGlobalScope` and `WorkerGlobalScope includes
       WindowOrWorkerGlobalScope`. `Window` IS [Global] and `WorkerGlobalScope` is NOT, so §3.7.3's
       conditional sends this member to the global in one realm and to `WorkerGlobalScope.prototype` in the
       other, and a page reads the difference as `globalThis.hasOwnProperty("crypto")`.
       THE COMMENT THAT STOOD HERE SAID "the mixin's partial puts it on the global" AND IS REWRITTEN RATHER
       THAN DELETED, because it is what a reader re-derives from the partial alone: a mixin's partial says
       nothing whatever about placement — §3.7.3's [Global] conditional does, and it is asked of the INCLUDING
       interface, which the partial does not name. That sentence was true of every realm this engine built
       when it was written and became false the day a worker realm existed; the abort it produced named this
       line and the member.
       WHICH OBJECT IS NOT ASKED HERE AND MUST NOT BE. `idl_global_member_target` asks §3.7.3 against
       browser/idl_exposure.h's generated band, so the answer tracks the harvested IDL rather than a realm
       kind this component would have to enumerate — and `[SameObject]` is unaffected either way, since the
       VALUE is this realm's one Crypto in both arms. */
    target = idl_global_member_target(ctx, global, "crypto");
    idl_install_accessor(ctx, target, "crypto", crypto_get_crypto, 0, -1);
    JS_FreeValue(ctx, target);
    JS_FreeValue(ctx, global);
}

void crypto_init(JSContext *ctx)
{
    /* §10.1.1's `ArrayBufferView array` — Web IDL §4.1's typedef and NOT §4.2's BufferSource, so
       `crypto.getRandomValues(new ArrayBuffer(8))` is the conversion's TypeError while a float view reaches
       the algorithm and takes step 1's TypeMismatchError. core/idl_args.h's row states the difference. */
    static const IdlArgType GRV_ARGS[] = { IDL_ARRAYBUFFERVIEW };
    JSClassDef d = { "Crypto" };

    DCHECK(g_obj_slot == JS_INVALID_CLASS_ID, "crypto_init ran twice — the class and the slot are declared once per AGENT");
    /* §14's INTERFACE IS THIS COMPONENT'S DEPENDENCY and is declared here rather than by each host, for the
       reason core/realm.h gives: a host that installed Crypto and not SubtleCrypto would answer `subtle` with
       an object built in some other realm, or with nothing at all. core/realm.h runs the per-realm installs in
       DECLARATION order, so SubtleCrypto's prototype exists before this realm's `subtle` can answer with an
       instance of it. */
    subtle_crypto_init(ctx);
    random_source_init();
    JS_NewClassID(JS_GetRuntime(ctx), &g_crypto_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_crypto_class, &d) == 0,
          "Crypto: the per-realm prototype slot could not be declared");
    g_obj_slot = realm_value_declare(ctx, "Web Cryptography §10 this realm's Crypto object");
    g_id_get_random_values = idl_method_id(ctx, GRV_ARGS, 1, js_crypto_get_random_values, 0);
    g_id_random_uuid = idl_method_id(ctx, NULL, 0, js_crypto_random_uuid, 0);
    agent_state_realm_slot("crypto", &g_obj_slot, "§10's per-realm Crypto slot, and the declaration latch");
    agent_state_id("crypto", &g_id_get_random_values, "Web Cryptography §10.1.1's getRandomValues");
    agent_state_id("crypto", &g_id_random_uuid, "Web Cryptography §10.1.2's randomUUID");
    agent_state_class("crypto", &g_crypto_class,
                      "Web Cryptography §10 Crypto's per-realm prototype slot and brand");
    realm_declare_intrinsic(crypto_install_realm);
}

void crypto_free(void)
{
    g_obj_slot = JS_INVALID_CLASS_ID;
    g_id_get_random_values = -1;
    g_id_random_uuid = -1;
    g_crypto_class = 0;
    random_source_free();
    subtle_crypto_free();
}
