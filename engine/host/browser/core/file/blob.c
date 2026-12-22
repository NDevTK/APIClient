/* THE Blob INTERFACE — W3C File API §3.
 *
 * A Blob is an IMMUTABLE byte sequence with a MIME type, and that immutability is the whole of what makes it
 * different from a body: it re-reads, it slices into another Blob that shares nothing, and nothing about it
 * changes after the constructor returns. So it is not the Body mixin with a flag — it declares the same three
 * readers into core/byte_reader.c with a `take` that has no latch, and that is the entire difference stated
 * once.
 *
 * WHY IT IS BUILT NOW. It is what four wpt files abort naming, it is `response.blob()`, it is the second arm of
 * FormData's `append` overload and the value a multipart part with a filename must carry, and it is what
 * `URL.createObjectURL` takes. Every one of those was a DFAIL naming this interface.
 *
 * §3.3.2 "The stream() method" IS BUILT and this paragraph used to deny it. It said `stream()` and
 * `textStream()` were both "ABSENT, honestly, until there is a ReadableStream", and the reason it gave stopped
 * being true when core/streams/readable_stream.c landed — which this file already knows, since it includes that
 * header and installs `stream` from it. A stale absence claim is the kind a reader does not check, so the
 * correction is kept rather than the claim.
 *
 * §3.3.6 "The textStream() method" IS BUILT TOO, and the residual that stood here — which named the two
 * exported entries it needed — is retired with it. What it asked for turned out to be THREE entries and not
 * two, and one of the three it named was the wrong operation: piping is Streams §9.5 Piping's "piped through",
 * the operation another standard performs over a TransformStream's internal slots, NOT §4.2.4's `pipeThrough`
 * member, whose first steps run Web IDL §3.2.17 over a page-supplied object. The third is Fetch §5.3 step 2's
 * set-up-and-CLOSED empty stream, which readable_stream_from_bytes cannot answer because it enqueues a chunk.
 * The member itself is below, and its last three steps are Fetch §5.3's steps 4-6 word for word, so those live
 * once in core/encoding/text_stream.c and both members call them. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "cutils.h"
#include "core/byte_reader.h"
#include "core/file/blob.h"
#include "core/file/file_list.h"
#include "core/idl_args.h"
#include "core/agent_state.h"
#include "core/realm.h"
#include "core/timing/hr_time.h"
#include "core/idl_iter.h"
#include "core/encoding/text_stream.h"
#include "core/streams/readable_stream.h"
#include "core/frame/location.h"
#include "core/dom/document.h"
#include "core/url/url.h"
#include <stdio.h>
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"
#include "solver/concolic.h"      /* the unknown a byte sequence of unknown external input is */

/* ONE STRUCT FOR BOTH INTERFACES, and one class id, because §4 says `interface File : Blob` — a File IS a Blob,
   so every brand test that accepts a Blob must accept it, and there is exactly one byte sequence for both to be
   about. What tells them apart is the PROTOTYPE the instance wears and `name` being non-NULL. */
typedef struct {
    char   *bytes;     /* the byte sequence; NULL only when `len` is 0 */
    size_t  len;
    char   *type;      /* §3.1's normalised MIME type, never NULL — "" is "no type" */
    char   *name;      /* §4.1's file name — NULL for a plain Blob, which is what tells the two apart */
    int64_t last_modified;
    /* WHERE THE BYTE SEQUENCE CAME FROM, when this engine did not compute it — NULL for every Blob a page
       built out of its own strings and buffers, and the source identity of the external input otherwise.
       A FILE'S CONTENTS ARE EXTERNAL INPUT IN THE SAME SENSE `location.hash` IS: the bytes are chosen by
       whoever put the file on the device, not by the page and not by this engine, so a page that reads one and
       puts it in a sink has an attacker-controlled path there. Carrying the identity on the Blob rather than
       minting a concolic for the bytes is what keeps the two halves separate: the BYTES stay real bytes (a
       `slice`, a multipart body and a `blob:` fetch all need them), and the READ that turns them into a value
       the page computes with is where the source is minted — per read, never once, because a candidate run
       substitutes a source at MINT time and a value minted once could never receive one (core/frame/location.c
       states the same rule for the same reason). */
    char   *src;
    char   *shape;
    /* The unknown whose UTF-8 encoding the byte sequence is, when any of its bytes are unknown external input:
       every reader answers from this value instead, and `bytes` are the example's (none where nothing holds
       one). JS_UNDEFINED for every Blob whose bytes are known. Owned and marked; fixed at creation, as §3 makes
       the byte sequence immutable, so no write of it needs a capture. */
    JSValue unknown;
} BlobObj;

static JSClassID g_blob_class;
/* §4's File HAS A CLASS ID AND NO INSTANCES OF ITS OWN: a File wears the Blob class (every brand test that
   accepts a Blob accepts a File, which is what the inheritance MEANS), so this id exists for the per-realm
   PROTOTYPE SLOT alone — the same store quickjs keeps for Blob, so the two are found the same way. */
static JSClassID g_file_class;
static int       g_blob_id_stream = -1, g_blob_id_slice = -1;
static int       g_blob_textstream_stepid = -1;
static int       g_file_ctor_stepid = -1;
static JSRuntime *g_blob_rt;
static int       g_blob_ctor_stepid = -1;
static int       g_blob_reader_handle = -1;

static JSValue blob_alloc(JSContext *ctx, JSValueConst proto, const char *bytes, size_t len,
                          const char *type, size_t type_len);

/* THE COLLECTOR RUNS AFTER THE RELEASE COLUMN, SO THIS MAY NOT LOOK THE CLASS ID UP. Every host's teardown is
   platform_agent_free(), JS_RunGC, JS_FreeRuntime in that order, and §3's class id is agent state the `blob`
   row's release now puts back at 0 — so `JS_GetOpaque(val, g_blob_class)` here would be
   `JS_GetOpaque(val, 0)`, NULL for every live Blob, and this would leak the record and all five malloc'd
   blocks it owns: silent in dev AND release, because a malloc'd block appears in neither of JS_FreeRuntime's
   censuses. The id is not needed — the collector dispatched here THROUGH the class, so it is a fact this
   function already has. See core/agent_state.h's closing paragraph. */
static void blob_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id = 0;
    BlobObj *b = JS_GetAnyOpaque(val, &id);

    (void)id;
    if (b) {
        JS_FreeValueRT(rt, b->unknown);
        free(b->bytes); free(b->type); free(b->name); free(b->src); free(b->shape); free(b);
    }
}

static void blob_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id = 0;
    BlobObj *b = JS_GetAnyOpaque(val, &id);

    if (b) JS_MarkValue(rt, b->unknown, mark_func);
}

bool blob_is(JSValueConst v)
{
    return g_blob_class != 0 && JS_GetOpaque(v, g_blob_class) != NULL;
}

const char *blob_bytes_of_at(JSValueConst v, size_t *plen, const char **ptype, const char *file, int line)
{
    BlobObj *b = g_blob_class ? JS_GetOpaque(v, g_blob_class) : NULL;
    if (!b) return NULL;
    if (!JS_IsUndefined(b->unknown) && plen != NULL)
        DFAILF("%s:%d read the bytes of a Blob holding unknown input: give that consumer its answer for an "
               "unknown byte sequence, from blob_unknown_of", file, line);
    return blob_example_bytes(v, plen, ptype);
}

const char *blob_example_bytes(JSValueConst v, size_t *plen, const char **ptype)
{
    const BlobObj *b = JS_GetOpaque(v, g_blob_class);

    DCHECK(b != NULL, "a Blob's example bytes were asked of a value that is not a Blob");
    if (plen)  *plen  = b->len;
    if (ptype) *ptype = b->type;
    return b->bytes ? b->bytes : "";
}

JSValueConst blob_unknown_of(JSValueConst v)
{
    const BlobObj *b = JS_GetOpaque(v, g_blob_class);

    DCHECK(b != NULL, "a Blob's unknown was asked of a value that is not a Blob");
    return b->unknown;
}

const char *blob_file_name_of(JSValueConst v)
{
    BlobObj *b = g_blob_class ? JS_GetOpaque(v, g_blob_class) : NULL;
    return b ? b->name : NULL;
}

int64_t blob_last_modified_of(JSValueConst v)
{
    BlobObj *b = g_blob_class ? JS_GetOpaque(v, g_blob_class) : NULL;
    return b ? b->last_modified : 0;
}

JSClassID blob_class_id(void)
{
    DCHECK(g_blob_class != 0,
           "a `Blob` IDL position was declared before blob_init built the class it brands against — the "
           "declaration would then brand against class id 0, which every object fails");
    return g_blob_class;
}

bool blob_source_of(JSValueConst v, const char **shape, const char **src)
{
    BlobObj *b = g_blob_class ? JS_GetOpaque(v, g_blob_class) : NULL;

    DCHECK(shape != NULL && src != NULL,
           "a byte sequence's SOURCE was asked for with nowhere to put half of it — the shape is what an @H "
           "record displays and the src is what a candidate delivery is keyed by, and a caller needs both");
    if (!b || !b->src)
        return false;
    DCHECK(b->shape != NULL,
           "a Blob carries a source identity with no display shape — blob_set_source records the pair or "
           "neither, so one without the other is a record something else wrote");
    *shape = b->shape;
    *src = b->src;
    return true;
}

void blob_set_source(JSContext *ctx, JSValueConst v, const char *shape, const char *src)
{
    BlobObj *b = g_blob_class ? JS_GetOpaque(v, g_blob_class) : NULL;

    (void)ctx;
    DCHECK(b != NULL, "a byte sequence's SOURCE was recorded on something that is not a Blob");
    DCHECK(shape != NULL && src != NULL, "a byte sequence's SOURCE was recorded with no identity — the shape is "
                                         "what an @H record displays and the src is what the flow's constraint "
                                         "and a candidate delivery are keyed by, and neither is optional");
    DCHECK(b == NULL || b->src == NULL,
           "a Blob's byte sequence was given a SECOND source identity — a byte sequence comes from one place, "
           "and a slice of a sourced Blob is a new Blob that must be given the source at its own mint");
    if (!b) return;
    b->shape = reclaim_strdup(shape);
    b->src = reclaim_strdup(src);
    CHECK(b->shape && b->src, "blob: OOM recording a byte sequence's source identity");
}

/* §3.1's TYPE NORMALISATION, which both the constructor and `slice` perform: a type carrying any character
   outside U+0020..U+007E is DROPPED entirely rather than sanitised, and what remains is ASCII-lowercased.
   Caller frees. */
static char *blob_normalize_type(const char *type, size_t len)
{
    char *out;
    size_t i;

    for (i = 0; i < len; i++)
        if ((unsigned char)type[i] < 0x20 || (unsigned char)type[i] > 0x7E) { len = 0; break; }
    out = lexbor_malloc(len + 1);
    CHECK(out, "blob: OOM normalising a MIME type");
    for (i = 0; i < len; i++)
        out[i] = (type[i] >= 'A' && type[i] <= 'Z') ? (char)(type[i] - 'A' + 'a') : type[i];
    out[len] = 0;
    return out;
}

JSValue blob_new(JSContext *ctx, const char *bytes, size_t len, const char *type)
{
    return blob_new_len(ctx, bytes, len, type ? type : "", type ? strlen(type) : 0);
}

/* THE SAME, WITH THE TYPE'S LENGTH. §3.1 drops a type carrying any character outside U+0020..U+007E, and NUL is
   one of them — a caller that has the type as a JS string must not lose the difference between `image/gif` and
   `image/gif\0` by handing over a C string. */
JSValue blob_new_len(JSContext *ctx, const char *bytes, size_t len, const char *type, size_t type_len)
{
    {
        JSValue proto = JS_GetClassProto(ctx, g_blob_class);
        JSValue obj;
        DCHECK(!JS_IsNull(proto), "a Blob was minted in a realm that never ran its install");
        obj = blob_alloc(ctx, proto, bytes, len, type, type_len);
        JS_FreeValue(ctx, proto);
        return obj;
    }
}

JSValue blob_new_unknown(JSContext *ctx, JSValueConst unknown, const char *type)
{
    JSValue obj;
    BlobObj *b;

    DCHECK(concolic_is(unknown), "a Blob of unknown bytes was built over a value that is not unknown input — "
                                 "known bytes build an ordinary Blob through blob_new");
    obj = blob_new(ctx, NULL, 0, type);
    if (JS_IsException(obj))
        return obj;
    b = JS_GetOpaque(obj, g_blob_class);
    b->unknown = JS_DupValue(ctx, unknown);
    return obj;
}

/* §4.1's File, which is §3.1's Blob wearing File.prototype and carrying a name. `name` is NOT optional here —
   a File without one is a Blob, and this is the one place that distinction is made. */
JSValue file_new(JSContext *ctx, const char *bytes, size_t len, const char *type, size_t type_len,
                 const char *name, size_t name_len, int64_t last_modified)
{
    JSValue proto = JS_GetClassProto(ctx, g_file_class);
    JSValue obj;

    DCHECK(!JS_IsNull(proto), "a File was minted in a realm that never ran its install");
    obj = blob_alloc(ctx, proto, bytes, len, type, type_len);
    JS_FreeValue(ctx, proto);
    BlobObj *b;

    if (JS_IsException(obj))
        return obj;
    b = JS_GetOpaque(obj, g_blob_class);
    b->name = lexbor_malloc(name_len + 1);
    CHECK(b->name, "blob: OOM naming a File");
    memcpy(b->name, name, name_len);
    b->name[name_len] = 0;
    b->last_modified = last_modified;
    return obj;
}

JSValue file_new_from_blob(JSContext *ctx, JSValueConst v, const char *name, size_t name_len)
{
    const BlobObj *b = JS_GetOpaque(v, g_blob_class);
    JSValue r;

    DCHECK(b != NULL, "a File was built from a value that is not a Blob");
    r = file_new(ctx, b->bytes ? b->bytes : "", b->len, b->type, strlen(b->type), name, name_len, b->last_modified);
    if (!JS_IsException(r))
        ((BlobObj *)JS_GetOpaque(r, g_blob_class))->unknown = JS_DupValue(ctx, b->unknown);
    return r;
}

static JSValue blob_alloc(JSContext *ctx, JSValueConst proto, const char *bytes, size_t len,
                          const char *type, size_t type_len)
{
    BlobObj *b;
    JSValue obj;

    DCHECK(g_blob_class != 0, "a Blob was built before the class existed — blob_init runs at install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_blob_class);
    if (JS_IsException(obj))
        return obj;
    b = lexbor_calloc(1, sizeof *b);
    CHECK(b, "blob: OOM building a Blob");
    b->unknown = JS_UNDEFINED;
    if (len) {
        /* +1 and a NUL past the end so the bytes can still be handed to a C string consumer; `len` is what
           every read uses, and it is what an interior NUL no longer truncates. */
        b->bytes = lexbor_malloc(len + 1);
        CHECK(b->bytes, "blob: OOM copying a Blob's bytes");
        memcpy(b->bytes, bytes, len);
        b->bytes[len] = 0;
        b->len = len;
    }
    b->type = blob_normalize_type(type, type_len);
    JS_SetOpaque(obj, b);
    return obj;
}

/* ---- File API §8's BLOB URL STORE -------------------------------------------------------------------------
 *
 * §8.1 mints an entry and §8.2 removes one. The store holds a REFERENCE to each Blob, which is the whole of
 * what the URL is for: `URL.createObjectURL(blob)` is how a page keeps bytes alive under a name it can hand to
 * an <img> or a fetch, and revoking is how it stops.
 *
 * THE URL IS DERIVED, NOT DRAWN AT RANDOM. §8.1 says the path is a UUID, and a browser generates one; this
 * engine is deterministic on purpose — a time-travel resume must produce the byte-identical URL, or a flow that
 * stored one and a flow that resumes to read it disagree about which entry they mean. A counter is unique for
 * exactly as long as a random UUID is, and it is unique by construction rather than with high probability.
 *
 * AND THE STORE THAT SENTENCE IS ABOUT IS THE PART THAT COULD NOT RESUME. It was a `realloc`'d array of
 * `{ char *url; JSValue blob; }` with the counter beside it as a `static unsigned`, which is the shape
 * CLAUDE.md names in as many words: platform data a flow queues is a JS value, never malloc'd C. Every
 * consequence was live. `URL.createObjectURL` in one arm registered for EVERY arm and `revokeObjectURL` in one
 * revoked for every arm, so an arm that revoked eagerly broke a sibling's `<img src>`. The counter was one for
 * the agent, so two arms of a fork minting a URL at the SAME source line got DIFFERENT URLs — which is exactly
 * what the determinism above exists to prevent, stated and then defeated one line below. And the entries were
 * C memory reachable only from a static: parked to the cold tier they went nowhere, and freed with a delta
 * they would have been a leak the runtime's own GC walk cannot see.
 *
 * SO IT IS A HEAP OBJECT: an Array of `[url, blob, mint]` and the counter beside it, built at agent init so it
 * is BASELINE, and every mutation is a property write the per-flow COW delta captures. A revoked entry leaves
 * a hole the next mint reuses, so a page that creates and revokes in a loop does not grow the Array. */
static JSValue g_blob_url_store = JS_UNDEFINED;
static JSAtom  g_atom_urls = JS_ATOM_NULL, g_atom_url_next = JS_ATOM_NULL;

enum { BU_URL = 0, BU_BLOB, BU_MINT };

/* The store's entry list, OWNED. */
static JSValue blob_url_list(JSContext *ctx)
{
    JSValue q;

    DCHECK(JS_IsObject(g_blob_url_store),
           "File API §8's blob URL store was reached in an agent that never ran blob_init — the store has to "
           "be built there, which is pre-boot, or the first flow to mint a URL creates it inside its own delta "
           "and every sibling then looks in an object that is not there");
    q = JS_GetProperty(ctx, g_blob_url_store, g_atom_urls);
    DCHECK(JS_IsArray(q), "File API §8's blob URL store lost its entry list");
    return q;
}

static uint32_t blob_url_count(JSContext *ctx, JSValueConst q)
{
    JSValue len = JS_GetPropertyStr(ctx, q, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

/* WHICH ENTRY THIS URL NAMES, or -1. `q` is the list; the caller holds it.
 *
 * AND THIS IS WHERE THE ISOLATION IS ASSERTED, because it is the one place every entry a flow can see is
 * looked at. The list and the mint counter ride the SAME per-flow COW delta, so an entry a flow can see must
 * carry a mint number its OWN counter has already handed out; an entry from a sibling's timeline carries one
 * this flow never allocated. That is the exact statement of "a URL minted by one flow is not visible to
 * another", and it fires if either half of the pair is ever answered from outside the delta. */
static int blob_url_find(JSContext *ctx, JSValueConst q, const char *url, size_t len)
{
    uint32_t i, n = blob_url_count(ctx, q);
    double next = 0;
    JSValue nv = JS_GetProperty(ctx, g_blob_url_store, g_atom_url_next);
    int hit = -1;

    JS_ToFloat64(ctx, &next, nv);
    JS_FreeValue(ctx, nv);
    for (i = 0; i < n && hit < 0; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, q, i), u, m;
        const char *s;
        size_t slen = 0;
        double mint = 0;

        if (!JS_IsObject(e)) { JS_FreeValue(ctx, e); continue; }   /* a revoked entry's slot */
        m = JS_GetPropertyUint32(ctx, e, BU_MINT);
        JS_ToFloat64(ctx, &mint, m);
        JS_FreeValue(ctx, m);
        DCHECK(mint < next,
               "a flow reached a blob URL entry minted with a counter value this flow never allocated — "
               "File API §8's store and its mint counter ride the SAME per-flow COW delta, so an entry another "
               "flow's timeline created cannot be visible here. One of the two is being answered from outside "
               "the delta, and the effect is one arm's createObjectURL registering for every arm");
        u = JS_GetPropertyUint32(ctx, e, BU_URL);
        s = JS_ToCStringLen(ctx, &slen, u);
        if (s && slen == len && !memcmp(s, url, len))
            hit = (int)i;
        JS_FreeCString(ctx, s);
        JS_FreeValue(ctx, u);
        JS_FreeValue(ctx, e);
    }
    return hit;
}

char *blob_url_create(JSContext *ctx, JSValueConst obj)
{
    UrlRecord base;
    const char *base_str = document_url(ctx);
    char *origin = NULL, *url;
    size_t n;
    uint32_t mint = 0, slot, have;
    JSValue q, entry, nv;

    if (!blob_is(obj)) {
        JS_ThrowTypeError(ctx, "createObjectURL requires a Blob");
        return NULL;
    }
    /* §8.1: the URL's path is the ORIGIN of the settings object followed by the id. A document with no address
       has an opaque origin, which serializes to "null" — the same answer §4.7 gives, and the same one a page
       reading `location.origin` would see. */
    if (base_str) {
        url_record_init(&base);
        if (url_parse(&base, base_str, strlen(base_str), NULL))
            origin = url_serialize_origin(&base);
        url_record_free(&base);
    }
    q = blob_url_list(ctx);
    nv = JS_GetProperty(ctx, g_blob_url_store, g_atom_url_next);
    JS_ToUint32(ctx, &mint, nv);
    JS_FreeValue(ctx, nv);
    JS_SetProperty(ctx, g_blob_url_store, g_atom_url_next, JS_NewUint32(ctx, mint + 1));

    /* `blob:` + origin + `/` + a 36-character UUID + the NUL. It was 32 — the length of a UUID's HEX DIGITS
       rather than of a UUID, which truncated the last group and made the path fail the shape the spec gives
       it. */
    n = strlen("blob:") + strlen(origin ? origin : "null") + 1 + 36 + 1;
    url = lexbor_malloc(n);
    CHECK(url, "blob: OOM minting an object URL");
    snprintf(url, n, "blob:%s/%08x-0000-4000-8000-%012x", origin ? origin : "null", mint, mint);
    free(origin);

    entry = JS_NewArray(ctx);
    CHECK(!JS_IsException(entry), "blob: OOM recording an object URL");
    JS_DefinePropertyValueUint32(ctx, entry, BU_URL, JS_NewString(ctx, url), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, entry, BU_BLOB, JS_DupValue(ctx, obj), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, entry, BU_MINT, JS_NewUint32(ctx, mint), JS_PROP_C_W_E);
    have = blob_url_count(ctx, q);
    for (slot = 0; slot < have; slot++) {   /* reuse a revoked entry's slot before growing the list */
        JSValue e = JS_GetPropertyUint32(ctx, q, slot);
        int free_slot = !JS_IsObject(e);
        JS_FreeValue(ctx, e);
        if (free_slot) break;
    }
    JS_DefinePropertyValueUint32(ctx, q, slot, entry, JS_PROP_C_W_E);
    JS_FreeValue(ctx, q);
    return url;
}

void blob_url_revoke(JSContext *ctx, const char *url, size_t len)
{
    JSValue q = blob_url_list(ctx);
    /* §8.2: a URL that names no entry is a NO-OP, not an error — a page revoking twice is ordinary cleanup. */
    int i = blob_url_find(ctx, q, url, len);

    if (i >= 0)
        JS_DefinePropertyValueUint32(ctx, q, (uint32_t)i, JS_UNDEFINED, JS_PROP_C_W_E);
    JS_FreeValue(ctx, q);
}

/* OWNED, and it has to be: the entry lives in a heap Array now, so a borrowed reference would be one the next
   revoke or the next context switch can free under the caller. */
JSValue blob_url_lookup(JSContext *ctx, const char *url, size_t len)
{
    JSValue q = blob_url_list(ctx), blob = JS_UNDEFINED;
    int i = blob_url_find(ctx, q, url, len);

    if (i >= 0) {
        JSValue e = JS_GetPropertyUint32(ctx, q, (uint32_t)i);
        blob = JS_GetPropertyUint32(ctx, e, BU_BLOB);
        JS_FreeValue(ctx, e);
    }
    JS_FreeValue(ctx, q);
    return blob;
}

/* ---- §3.3's readers ---------------------------------------------------------------------------------------
 *
 * NO LATCH. §3.3 reads the Blob's byte sequence, which does not change and is not consumed — `await b.text()`
 * twice gives the text twice, where the same two calls on a Response are a TypeError. That one function is the
 * whole of what File API declares differently from Fetch. */
static int blob_take(JSContext *ctx, JSValueConst v, const char **bytes, size_t *len, JSValue *pstream,
                     JSValue *punknown)
{
    /* §3 makes a Blob an immutable byte sequence, never a stream; it is an unknown when blob_new_unknown built
       it, and its bytes otherwise. */
    *pstream = JS_UNDEFINED;
    *punknown = JS_UNDEFINED;
    BlobObj *b = JS_GetOpaque(v, g_blob_class);
    if (!b) {
        JS_ThrowTypeError(ctx, "not a Blob");
        return -1;
    }
    if (!JS_IsUndefined(b->unknown)) {
        *punknown = JS_DupValue(ctx, b->unknown);
        return 0;
    }
    *bytes = b->bytes ? b->bytes : "";
    *len = b->len;
    return 0;
}

/* §3.3's `stream()`. NOT a byte reader: those answer a PROMISE, and `stream()` answers the stream ITSELF,
   synchronously — a page writes `blob.stream().getReader()` on one line. A Blob's bytes are all present, so the
   stream carries them as one chunk and is closed, which is what a stream over an immutable byte sequence IS
   rather than a simplification of one. */
static JSValue js_blob_stream(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    size_t len = 0;
    const char *bytes = blob_bytes_of(this_val, &len, NULL);
    (void)argc; (void)argv; (void)magic;
    if (!bytes) return JS_ThrowTypeError(ctx, "not a Blob");
    return readable_stream_from_bytes(ctx, bytes, len);
}

/* §3.3.6's `textStream()`. FOUR STEPS, and the last three are Fetch §5.3's steps 4-6 word for word, so they are
   ONE operation in core/encoding/text_stream.c and what is here is step 1 and the call.
 *
 * NO UNUSABLE CHECK AND NO NULL ARM, which is the whole of what File API declares differently: §3 makes a Blob
 * an IMMUTABLE BYTE SEQUENCE, so there is nothing to consume and `get stream on this` answers a fresh stream
 * every time — `b.textStream()` twice gives the text twice, where the same two calls on a Response are a
 * TypeError. The same sentence the readers above are built on.
 *
 * ALWAYS UTF-8, WHATEVER THE BLOB'S `type` SAYS. §3.3.6's own note puts it against the older member: "This
 * differs from readAsText() in that it always uses the UTF-8 encoding" — a Blob whose type carries a `charset`
 * parameter is still decoded as UTF-8 here, and a page that wants otherwise pipes through its own decoder. */
#define BLT_STAGES(X) \
    X(BLT_ENTRY = IDL_STEP_FIRST, \
      "File API §3.3.6 textStream() step 1 (let stream be the result of calling get stream on this)") \
    X(BLT_DECODE, \
      "File API §3.3.6 textStream() steps 2-4 (a new TextDecoderStream set up with UTF-8, and the result of " \
      "calling stream, piped through decoder)") \
    X(BLT_DONE, "File API §3.3.6 textStream() (the member's ReadableStream is its result)")
enum { BLT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const BLT_STEPS[] = { BLT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint8_t phase;
    JSValue stream;   /* step 1's stream (owned) */
    JSValue cb[2];    /* step_call_run's buffer: [this, func] — the decode takes no arguments */
} JSBlobTextState;

static void js_blob_text_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSBlobTextState *s = st;
    int k;
    v->val(ctx, &s->stream);
    for (k = 0; k < 2; k++) v->val(ctx, &s->cb[k]);
}

static int js_blob_text_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSBlobTextState *s = st;
    int r;

    (void)argc; (void)argv;
    if (hdr->stage == BLT_ENTRY) {
        size_t len = 0;
        const char *bytes;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Every owned slot before anything that can throw — the failure path frees what the state holds. */
        s->stream = JS_UNDEFINED;
        s->cb[0] = s->cb[1] = JS_UNDEFINED;

        /* §3.3.6 step 1: "get stream on this", which §3.3.2's `stream()` is also defined as — the SAME
           operation, so it is the same bytes and the same one-chunk-then-close stream. */
        bytes = blob_bytes_of(hdr->this_val, &len, NULL);
        if (!bytes) return JS_ThrowTypeError(ctx, "not a Blob"), -1;
        s->stream = readable_stream_from_bytes(ctx, bytes, len);
        if (JS_IsException(s->stream)) { s->stream = JS_UNDEFINED; return -1; }
        STEP_GOTO(hdr->stage, BLT_DECODE, &s->phase, NULL);
    }

    if (hdr->stage == BLT_DECODE) {
        JSValue op = text_stream_decode_op(ctx);
        JSValue out;

        r = step_call_run(ctx, &s->phase, STEP_CB(s->cb), op, s->stream, 0, NULL,
                          cb_result, &out, out_cb, out_argc);
        JS_FreeValue(ctx, op);
        if (r > 0) return r;
        if (JS_IsException(out)) return -1;
        STEP_GOTO(hdr->stage, BLT_DONE, &s->phase, NULL);
        *presult = out;
        return 0;
    }

    DFAIL("File API §3.3.6's textStream() resumed at a stage it does not have");
    JS_FreeValue(ctx, cb_result);
    return -1;
}

static const IdlStepDecl js_blob_text_decl = {
    js_blob_text_step, sizeof(JSBlobTextState), js_blob_text_visit, NULL,
    "File API §3.3.6 textStream()", BLT_STEPS,
    /* `catches_abrupt` = 0: the decode's throw is the page's to see. `unforkable` = NULL: JSValues only. */
    0, NULL
};

/* WHERE A BLOB'S BYTES CAME FROM — the question the shared reader machine asks of every interface that holds
   a byte sequence, and this is Blob's answer. A READER OF THIS INTERFACE'S OWN THAT CALLED THE SHARED ONE AND
   WRAPPED WHAT CAME BACK IS ONE DOOR TOO MANY, and the cost is not this interface's: `text()` and `json()` are
   both readers whose value IS the content, File API declares only the first, and an interface that declares
   both then has to remember to wrap at two of its own copies — an interface that forgets hands the page a
   plain record, and `if (cfg.admin)` over a member the server did not send answers `undefined` with nothing to
   say a gate went unexplored. One question, asked at both content readers by the machine that owns them; each
   interface states its own answer and writes no reader for it.
 *
 * `true` because THESE bytes are attacker input: blob_set_source's only caller is the File System Access
 * component, whose source rows are declared deliveries (a file the user chose), and those are exactly the
 * values solver/concolic.h's read counter exists to count. A Blob the page BUILT carries no source, and NULL
 * says so — see ByteReaderIface.source for why that is a statement and not a hole. */
static char *blob_reader_source(JSContext *ctx, JSValueConst recv, bool *attacker)
{
    BlobObj *b = g_blob_class ? JS_GetOpaque(recv, g_blob_class) : NULL;
    char *src;

    (void)ctx;
    DCHECK(b != NULL, "a Blob was asked where its bytes came from and is not a Blob — the reader machine's own "
                      "receiver check has already answered for that, so a NULL here is this interface's `is` "
                      "and its opaque disagreeing");
    if (!b || !b->src)
        return NULL;
    DCHECK(b->shape != NULL,
           "a Blob carries a source identity with no display shape — blob_set_source records the pair or "
           "neither, so one without the other is that pair having come apart");
    *attacker = true;
    src = reclaim_strdup(b->src);
    CHECK(src != NULL, "blob: OOM stating where a byte sequence came from");
    return src;
}

/* §3.3's THREE READERS. `text()` is the one that turns a byte sequence into a VALUE the page computes with — a
   string it concatenates, tests, and hands to a sink — so it is the one the provenance above rides, and the
   shared implementation is what asks for it. The two below answer with the real bytes: an ArrayBuffer is a
   buffer of bytes and not a value the solver's domain is over, and handing back a concolic in its place would
   break `new Uint8Array(await f.arrayBuffer())`, which is the ordinary way a page reads one. */
/* Over a Blob of unknown bytes (core/byte_reader.h): the same answers the Body mixin's three readers give, since
   File API §3.3 and Fetch §5.3 define them by one "read all bytes". */
static const ByteReader BLOB_READERS[] = {
    { "text",        byte_reader_text,         BYTE_READER_UNKNOWN_SELF, NULL },
    { "arrayBuffer", byte_reader_array_buffer, BYTE_READER_UNKNOWN_IMAGE, NULL, byte_reader_array_buffer_unknown },
    { "bytes",       byte_reader_bytes,        BYTE_READER_UNKNOWN_IMAGE, NULL, byte_reader_bytes_unknown },
};

static const ByteReaderIface BLOB_READER_IFACE = {
    blob_is, blob_take, "Blob", BLOB_READERS, (int)(sizeof BLOB_READERS / sizeof BLOB_READERS[0]),
    blob_reader_source
};

/* ---- §3.1's attributes and slice() ------------------------------------------------------------------------ */

enum { BLOB_SIZE = 0, BLOB_TYPE, FILE_NAME, FILE_LAST_MODIFIED, FILE_WEBKIT_RELATIVE_PATH };

/* File API §3.2 Attributes' `size` of a byte sequence of unknown bytes: "the size of the byte sequence in number
   of bytes", derived from `unknown` (borrowed), whose UTF-8 encoding the bytes are. Its example is that
   encoding's length where the unknown holds a primitive example, and absent otherwise. */
static JSValue blob_size_unknown(JSContext *ctx, JSValueConst unknown)
{
    JSValue ex = concolic_example_string(ctx, unknown), example = JS_UNDEFINED, r;

    if (JS_IsString(ex)) {
        size_t n = 0;
        const char *s = JS_ToCStringLen(ctx, &n, ex);

        CHECK(s != NULL, "blob: OOM encoding the example of a byte sequence of unknown bytes");
        example = JS_NewInt64(ctx, (int64_t)n);
        JS_FreeCString(ctx, s);
    }
    JS_FreeValue(ctx, ex);
    r = concolic_new_derived(ctx, "File API §3.2 size", &unknown, 1, example);
    DCHECK(concolic_is(r), "a Blob's unknown byte sequence derived no unknown size");
    return r;
}

static JSValue js_blob_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    BlobObj *b = JS_GetOpaque(this_val, g_blob_class);
    if (!b) return JS_ThrowTypeError(ctx, "not a Blob");
    switch (magic) {
    case BLOB_SIZE:
        if (!JS_IsUndefined(b->unknown)) return blob_size_unknown(ctx, b->unknown);
        return JS_NewInt64(ctx, (int64_t)b->len);
    case BLOB_TYPE: return JS_NewString(ctx, b->type);
    /* §4's two attributes are on File.prototype, so a plain Blob cannot reach them through the chain — but
       `File.prototype.name` read off a Blob can, and that is the receiver check every IDL attribute makes. */
    case FILE_NAME:
        if (!b->name) return JS_ThrowTypeError(ctx, "not a File");
        return JS_NewString(ctx, b->name);
    /* FILE AND DIRECTORY ENTRIES API §4 "The File Interface"'s partial: "The webkitRelativePath getter steps
       are to return this's relative path, or the empty string if not specified." The empty string is the
       COMPUTED answer for every File this agent can produce, not a placeholder standing in for one: that
       standard specifies a relative path in exactly one place — FILE AND DIRECTORY ENTRIES API §5 "HTML:
       Forms" — where selecting a directory
       sets "the webkitRelativePath property of each File ... to a relative path starting from (and including)
       the selected directory to the file". No algorithm here selects a directory, so "not specified" holds of
       the whole population and this getter states the arm the standard gives for it.
       THE RECEIVER CHECK IS `b->name`, which is this component's established File discriminator rather than a
       second answer to the same question: §4's members live on File.prototype and a Blob shares the class id,
       so `File.prototype.webkitRelativePath` read off a Blob reaches here and Web IDL §3.7.6 Attributes
       requires a TypeError. It is a THROW and never a DCHECK, because the receiver is page-supplied input.
       NAMED RESIDUAL — a File whose relative path IS specified is not covered. THE NEXT DIFF BUILDS FILE AND
       DIRECTORY ENTRIES API §5 "HTML: Forms"'s `webkitdirectory` on HTMLInputElement together with the directory selection that sets each
       selected File's relative path; both that content attribute and `webkitEntries` beside it are absent
       here, so there is no path by which a specified one could reach this getter today. ITS ABSENCE WOULD SHOW
       as a directory upload reporting the empty string for every file where a browser reports a path carrying
       a separator, which is observable at any page that reads the attribute off a directory selection. */
    case FILE_WEBKIT_RELATIVE_PATH:
        if (!b->name) return JS_ThrowTypeError(ctx, "not a File");
        return JS_NewString(ctx, "");
    default:
        DCHECK(magic == FILE_LAST_MODIFIED,
               "a Blob attribute was declared with a magic this component does not answer");
        if (!b->name) return JS_ThrowTypeError(ctx, "not a File");
        return JS_NewInt64(ctx, b->last_modified);
    }
}

/* §3.1's slice(). The relative-index arithmetic is the spec's, and it is over the CONVERTED arguments — the
   `[Clamp] long long` conversion has already run in the args machine, so `slice(1.5)` arrives here as 2. */
static JSValue js_blob_slice(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    BlobObj *b = JS_GetOpaque(this_val, g_blob_class);
    int64_t size, start = 0, end, span;
    const char *ctype = "";
    size_t ctype_len = 0;
    JSValue r;

    (void)magic;
    if (!b) return JS_ThrowTypeError(ctx, "not a Blob");
    if (!JS_IsUndefined(b->unknown)) {
        DFAIL("File API §3.3.1 slice() over a Blob of unknown bytes: build a Blob whose unknown is derived from "
              "this one's over the normalized start and end, with relativeStart and relativeEnd forked on the "
              "unknown size");
        return JS_ThrowTypeError(ctx, "this engine cannot yet slice a Blob of unknown bytes");
    }
    size = (int64_t)b->len;
    end = size;
    if (argc > 0 && !JS_IsUndefined(argv[0])) {
        if (JS_ToInt64(ctx, &start, argv[0]) < 0) return JS_EXCEPTION;
        start = start < 0 ? (size + start > 0 ? size + start : 0) : (start < size ? start : size);
    }
    if (argc > 1 && !JS_IsUndefined(argv[1])) {
        if (JS_ToInt64(ctx, &end, argv[1]) < 0) return JS_EXCEPTION;
        end = end < 0 ? (size + end > 0 ? size + end : 0) : (end < size ? end : size);
    }
    span = end - start > 0 ? end - start : 0;
    if (argc > 2 && !JS_IsUndefined(argv[2])) {
        /* WITH ITS LENGTH, for the reason the constructor reads its type that way: §3.1 drops a content type
           carrying any character outside U+0020..U+007E, and NUL is one — read as a C string, `"te\0xt/plain"`
           is `te` and passes the check the spec fails it on. */
        ctype = JS_ToCStringLen(ctx, &ctype_len, argv[2]);
        if (!ctype) return JS_EXCEPTION;
    }
    /* The slice's bytes are COPIED, because a Blob owns its byte sequence: sharing the parent's storage would
       make one object's lifetime decide another's, and §3.1 gives no way to observe that they came from the
       same place. */
    r = blob_new_len(ctx, (b->bytes ? b->bytes : "") + start, (size_t)span, ctype, ctype_len);
    if (argc > 2 && !JS_IsUndefined(argv[2])) JS_FreeCString(ctx, ctype);
    return r;
}

/* ---- §3.1's constructor -----------------------------------------------------------------------------------
 *
 * `constructor(optional sequence<BlobPart> blobParts, optional BlobPropertyBag options = {})`.
 *
 * BOTH ARGUMENTS ARRIVE CONVERTED. The sequence walk is `sequence<BlobPart>`'s own conversion and happens in the
 * args machine, in argument order, because that is where Web IDL puts it — driven from here it ran AFTER the
 * options dictionary was read, and `new Blob(throwingIterable, {get type(){…}})` called a getter the spec never
 * reaches. What is left is the part that is §3.1's and not Web IDL's: assembling the parts' bytes.
 *
 * STILL A MACHINE rather than a plain body, because it is the shape a member takes when the args machine cannot
 * finish its work — and because the `endings` transform below is over data of the page's size. */
/* WHERE THIS MACHINE RESTS. §3.1's constructor is three steps and §4.1's File constructor adds two — and none
   of them can reach the page's code, because the declaration has already driven the `sequence<BlobPart>`
   iterator and the BlobPropertyBag's members before the body is entered. So the assembly is one stage and the
   machine never returns to it. */
#define BLOB_CTOR_STAGES(X) \
    X(BLOB_CTOR_ASSEMBLE = IDL_STEP_FIRST, \
      "File API §3.1 new Blob(blobParts, options) steps 1-3 and §4.1 new File(fileBits, fileName, options) " \
      "steps 1-5 (the byte sequence the parts assemble to, the normalized type, and a File's name and " \
      "lastModified)")
enum { BLOB_CTOR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const BLOB_CTOR_STEPS[] = { BLOB_CTOR_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { int unused; } JSBlobCtorState;

static void js_blob_ctor_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

/* §3.1's "convert line endings to native", which `endings: "native"` asks for. The native ending on this host is
   LF, so every CRLF, lone CR and lone LF becomes one LF — which is a real transform and not a no-op, because a
   `\r\n` in the input is TWO bytes and comes out as one. Caller frees; `*out_len` is the result's length. */
static char *blob_native_endings(const char *s, size_t n, size_t *out_len)
{
    char *out = lexbor_malloc(n + 1);
    size_t i, w = 0;

    CHECK(out, "blob: OOM converting line endings");
    for (i = 0; i < n; i++) {
        if (s[i] == '\r') {
            out[w++] = '\n';
            if (i + 1 < n && s[i + 1] == '\n') i++;
        } else {
            out[w++] = s[i];
        }
    }
    out[w] = 0;
    *out_len = w;
    return out;
}

/* The text of a Blob being assembled, once a part is unknown: `*text` (JS_UNDEFINED until then) with `unknown`
   appended, or with the `n` known bytes at `bytes` where `unknown` is JS_UNDEFINED. `before` and `nbefore` are
   the bytes of the parts ahead of the first unknown one.

   Named residual. Not covered: known bytes that are not UTF-8 beside an unknown part, which join the text as
   U+FFFD; and `endings: "native"`, which is not applied to an unknown part. Next diff builds: the Blob's bytes as
   runs, known and unknown, as a buffer source's are (JS_BufferSourceUnknowns). Absence shows as: `new
   Blob([imageBytes, cfg.caption])` sending U+FFFD where the image's bytes were. */
static void blob_text_append(JSContext *ctx, JSValue *text, const char *before, size_t nbefore,
                             JSValueConst unknown, const char *bytes, size_t n)
{
    if (JS_IsUndefined(unknown)) {
        if (!JS_IsUndefined(*text) && n > 0)
            *text = concolic_string_concat(ctx, *text, JS_NewStringLen(ctx, bytes, n));
        return;
    }
    if (JS_IsUndefined(*text)) {
        /* a String alone is the text itself, and its ToString keeps its identity */
        if (nbefore == 0 && concolic_operand_types(unknown) == CONCOLIC_TYF_STRING) {
            *text = JS_DupValue(ctx, unknown);
            return;
        }
        *text = JS_NewStringLen(ctx, before ? before : "", nbefore);
    }
    *text = concolic_string_concat(ctx, *text, JS_DupValue(ctx, unknown));
    DCHECK(concolic_is(*text), "File API §3.1's parts holding an unknown assembled to a text that is not one");
}

static int js_blob_ctor_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    /* ONE MACHINE FOR BOTH CONSTRUCTORS. §4.1's File constructor IS §3.1's Blob constructor with a name
       argument in the middle and one more dictionary member — the parts walk, the endings transform and the
       type normalisation are the same steps, so they are the same code and the magic says which shape the
       arguments are in. */
    bool is_file = idl_step_magic(hdr) != 0;
    JSValueConst parts = argc > 0 ? argv[0] : JS_UNDEFINED;
    JSValueConst options = argc > (is_file ? 2 : 1) ? argv[is_file ? 2 : 1] : JS_UNDEFINED;
    JSValueConst fname = is_file && argc > 1 ? argv[1] : JS_UNDEFINED;
    JSValue type_v, endings_v, text = JS_UNDEFINED;
    const char *type = NULL, *endings = NULL;
    size_t type_len = 0;
    bool native;
    char *buf = NULL;
    size_t total = 0;
    uint32_t i, n = 0;

    (void)st; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == BLOB_CTOR_ASSEMBLE,
           "the Blob/File constructor resumed at a stage §3.1 and §4.1 do not have between them");
    /* NOTHING BELOW RUNS THE PAGE'S CODE: the parts list holds only strings, Blobs and BufferSources the args
       machine converted, and the options object is the engine-built one it filled. */
    type_v = idl_dict_get(ctx, options, "type");
    endings_v = idl_dict_get(ctx, options, "endings");
    if (!JS_IsUndefined(type_v)) {
        /* WITH ITS LENGTH. §3.1 drops a type carrying any character outside U+0020..U+007E, and NUL is one of
           them — read as a C string, `"image/gif\0"` is `image/gif` and passes the check the spec fails it on. */
        type = JS_ToCStringLen(ctx, &type_len, type_v);
        if (!type) { JS_FreeValue(ctx, type_v); JS_FreeValue(ctx, endings_v); return -1; }
    }
    if (!JS_IsUndefined(endings_v)) {
        endings = JS_ToCString(ctx, endings_v);
        if (!endings) {
            JS_FreeCString(ctx, type);
            JS_FreeValue(ctx, type_v); JS_FreeValue(ctx, endings_v);
            return -1;
        }
    }
    /* The args machine has already refused anything but the two values the enumeration lists. */
    native = endings && !strcmp(endings, "native");

    if (!JS_IsUndefined(parts)) {
        JSValue len_v = JS_GetPropertyStr(ctx, parts, "length");
        uint32_t count = 0;
        if (JS_ToUint32(ctx, &count, len_v) < 0) {
            JS_FreeValue(ctx, len_v);
            JS_FreeCString(ctx, type); JS_FreeCString(ctx, endings);
            JS_FreeValue(ctx, type_v); JS_FreeValue(ctx, endings_v);
            return -1;
        }
        JS_FreeValue(ctx, len_v);
        n = count;
    }
    for (i = 0; i < n; i++) {
        JSValue part = JS_GetPropertyUint32(ctx, parts, i);
        const uint8_t *bytes = NULL;
        size_t plen = 0, off = 0;
        char *owned = NULL;
        const char *cstr = NULL;
        JSValue view_buf = JS_UNDEFINED, unknown = JS_UNDEFINED;
        char *grown;

        if (concolic_is(part)) {
            /* the USVString arm over an unknown: its example, where it holds one, is this part's bytes */
            unknown = part;
            part = concolic_example_string(ctx, unknown);
            part = JS_IsString(part) ? JS_ToScalarValueString(ctx, part) : JS_NewString(ctx, "");
            CHECK(!JS_IsException(part), "blob: OOM converting the example of an unknown part");
        }
        if (JS_IsString(part)) {
            cstr = JS_ToCStringLen(ctx, &plen, part);
            if (!cstr) { JS_FreeValue(ctx, part); goto fail; }
            if (native) {
                owned = blob_native_endings(cstr, plen, &plen);
                bytes = (const uint8_t *)owned;
                JS_FreeCString(ctx, cstr);
                cstr = NULL;
            } else {
                bytes = (const uint8_t *)cstr;
            }
        } else if (blob_is(part)) {
            bytes = (const uint8_t *)blob_example_bytes(part, &plen, NULL);
            unknown = JS_DupValue(ctx, blob_unknown_of(part));
        } else if (JS_IsDetachedBufferSource(part)) {
            /* WEB IDL §3.2.26 Buffer source types' `get a copy of the bytes held by the buffer source` STEP 7:
               "If IsDetachedBuffer(jsArrayBuffer) is true, then return the empty byte sequence." File API
               §3.1.1 Constructor Parameters' `process blob parts` reaches this algorithm by name — "If element
               is a BufferSource, get a copy of the bytes held by the buffer source, and append those bytes to
               bytes" — so a detached part contributes NOTHING and the constructor still succeeds.
               IT IS ASKED HERE, ABOVE BOTH ARMS, BECAUSE NEITHER ARM CAN READ THE WINDOW FOR ONE. Steps 5-6
               read internal slots whose values step 7 discards, so asking step 7 first is not a reordering of
               anything observable; asking it second is unreachable, because an embedder's only routes to those
               slots are JS_GetArrayBuffer, which THROWS for a detached buffer, and JS_GetArrayBufferView, which
               refuses an out-of-bounds view — and a detached buffer makes every view over it out of bounds. So
               `new Blob([detachedBuffer])` threw a TypeError and `new Blob([viewOntoDetached])` aborted on the
               brand DCHECK below, which was a true sentence about a value that had passed that very test.
               The predicate answers for BOTH arms — §3.2.26's "underlying buffer" is V for an ArrayBuffer and
               V.[[ViewedArrayBuffer]] for a view — which is why one branch replaces two.
               THE BRAND HOLDS BEFORE IT IS ASKED: idl_args.c's `BlobPart` rule is a brand test that sends
               everything which is neither a BufferSource nor a Blob down the USVString arm, and the string and
               Blob arms are taken above, so the predicate's own always-fatal brand CHECK is this file's
               two-sided statement of that and replaces the DCHECK that used to stand below. */
            bytes = (const uint8_t *)"";
            plen = 0;
        } else if (JS_IsArrayBuffer(part)) {
            bytes = JS_GetArrayBuffer(ctx, &plen, part);
            DCHECK(bytes != NULL,
                   "§3.2.26's step 6 refused a buffer that is neither detached nor a non-buffer — the detach is "
                   "answered above and the brand test is the predicate's own, so JS_GetArrayBuffer has grown a "
                   "third refusal this arm does not know about");
            if (!bytes) { JS_FreeValue(ctx, part); goto fail; }
        } else {
            /* An ArrayBufferView, whose buffer is live: §3.2.26 step 7 is answered above. */
            size_t whole = 0;
            uint8_t *base;
            view_buf = JS_GetArrayBufferView(ctx, part, &off, &plen);
            DCHECK(!JS_IsException(view_buf),
                   "§3.2.26's step 5 refused a view whose buffer is not detached — step 7 is asked above and "
                   "the BlobPart conversion refuses a shared or resizable buffer, so the only remaining cause "
                   "of an out-of-bounds view has grown a fourth case");
            base = JS_GetArrayBuffer(ctx, &whole, view_buf);
            if (!base) { JS_FreeValue(ctx, view_buf); JS_FreeValue(ctx, part); goto fail; }
            /* THE `memcpy` BELOW READS `plen` BYTES FROM `base + off`, and those two numbers come from two
               different engine exports — the window from JS_GetArrayBufferView, the size from
               JS_GetArrayBuffer. They must describe one allocation, and there was a view for which they did
               not: a length-tracking one over a resized buffer, whose window JS_GetArrayBufferView answered
               out of the construction-time [[ByteLength]] slot, so `new Blob([v])` after `rab.resize(8)`
               reported `size: 64` and read 56 bytes past the allocation into the Blob's own bytes. */
            DCHECK(off <= whole && plen <= whole - off,
                   "a Blob part's view window is outside its own buffer — JS_GetArrayBufferView and "
                   "JS_GetArrayBuffer disagree about one allocation, and the copy below trusts the first");
            bytes = base + off;
        }
        blob_text_append(ctx, &text, buf, total, unknown, (const char *)bytes, plen);
        JS_FreeValue(ctx, unknown);
        grown = lexbor_realloc(buf, total + plen + 1);
        CHECK(grown, "blob: OOM assembling a Blob's bytes");
        buf = grown;
        if (plen) memcpy(buf + total, bytes, plen);
        total += plen;
        free(owned);
        if (cstr) JS_FreeCString(ctx, cstr);
        JS_FreeValue(ctx, view_buf);
        JS_FreeValue(ctx, part);
    }
    if (is_file) {
        /* File API §4.1 Constructor step 3.3: without `lastModified`, "set d to the current date and time
           represented as the number of milliseconds since the Unix Epoch (which is the equivalent of Date.now()
           [ECMA-262])" — ECMAScript's current time, so a File and Date.now() read one clock.
           Named residual. Not covered: the default as the unknown an exploring host makes the current time;
           the record holds its example. Next diff builds: the File record holding the time value as a JSValue.
           Absence shows as: a gate comparing a File's default lastModified with Date.now() forking both arms. */
        JSValue lm_v = idl_dict_get(ctx, options, "lastModified");
        int64_t lm = (int64_t)hr_time_current_time_value(ctx);
        size_t nlen = 0;
        const char *n_str;

        if (!JS_IsUndefined(lm_v) && JS_ToInt64(ctx, &lm, lm_v) < 0) {
            JS_FreeValue(ctx, lm_v);
            goto fail;
        }
        JS_FreeValue(ctx, lm_v);
        /* The declaration converted `fileName` to a USVString, so this is its bytes — with the LENGTH, because
           a name may carry an interior NUL exactly as a type may. */
        n_str = JS_ToCStringLen(ctx, &nlen, fname);
        if (!n_str) goto fail;
        *presult = file_new(ctx, buf ? buf : "", total, type ? type : "", type_len, n_str, nlen, lm);
        JS_FreeCString(ctx, n_str);
    } else {
        *presult = blob_new_len(ctx, buf ? buf : "", total, type ? type : "", type_len);
    }
    if (!JS_IsException(*presult))
        ((BlobObj *)JS_GetOpaque(*presult, g_blob_class))->unknown = JS_DupValue(ctx, text);
    JS_FreeValue(ctx, text);
    free(buf);
    JS_FreeCString(ctx, type);
    JS_FreeCString(ctx, endings);
    JS_FreeValue(ctx, type_v);
    JS_FreeValue(ctx, endings_v);
    return JS_IsException(*presult) ? -1 : 0;
fail:
    JS_FreeValue(ctx, text);
    free(buf);
    JS_FreeCString(ctx, type);
    JS_FreeCString(ctx, endings);
    JS_FreeValue(ctx, type_v);
    JS_FreeValue(ctx, endings_v);
    return -1;
}

static const IdlStepDecl js_blob_ctor_decl = {
    js_blob_ctor_step, sizeof(JSBlobCtorState), js_blob_ctor_visit, NULL,
    "File API §3.1 new Blob(blobParts, options) / §4.1 new File(fileBits, fileName, options)", BLOB_CTOR_STEPS
};

/* ---- install ---------------------------------------------------------------------------------------------- */

IDL_ENUM_VALUES(BLOB_ENDINGS, "transparent", "native");
/* LEXICOGRAPHIC, because Web IDL §3.2.17 reads a dictionary's members in that order and not in the order the IDL writes
   them — `new Blob([], {get endings(){…}, get type(){…}})` observes which getter runs first, and BlobPropertyBag
   declares `type` before `endings`. The declaration machinery asserts the order rather than trusting it. */
static const IdlDictMember BLOB_OPTIONS[] = {
    { "endings", IDL_ENUM, false, BLOB_ENDINGS },
    { "type",    IDL_DOMSTRING },
};

/* §4's `dictionary FilePropertyBag : BlobPropertyBag`. Web IDL §3.2.17 reads the INHERITED members first — endings and
   type, sorted among themselves — and only then the derived dictionary's own, which is why `lastModified` comes
   last despite sorting before `type`. The level is what states that. */
static const IdlDictMember FILE_OPTIONS[] = {
    { "endings",      IDL_ENUM, false, BLOB_ENDINGS, 0 },
    { "type",         IDL_DOMSTRING, false, NULL, 0 },
    { "lastModified", IDL_LONG_LONG, false, NULL, 1 },
};

void blob_init(JSContext *ctx)
{
    JSClassDef def = { "Blob", .finalizer = blob_finalizer, .gc_mark = blob_gc_mark };
    JSRuntime *rt = JS_GetRuntime(ctx);
    static const IdlArgType CTOR_ARGS[2] = { IDL_SEQUENCE_BLOBPART, IDL_DICT };
    static const IdlArgType FILE_CTOR_ARGS[3] = { IDL_SEQUENCE_BLOBPART, IDL_USVSTRING, IDL_DICT };
    static const IdlArgType SLICE_ARGS[3] = { IDL_LONG_LONG_CLAMP, IDL_LONG_LONG_CLAMP, IDL_DOMSTRING };

    DCHECK(g_blob_rt == NULL || g_blob_rt == rt,
           "Blob was installed into a second runtime — its class id and step ids belong to the first, and one "
           "WASM instance is one document");
    if (g_blob_rt == rt)
        return;
    g_blob_rt = rt;
    /* §8's STORE, BUILT AT AGENT INIT, which is pre-boot and therefore BASELINE — the same rule §8.7 Timers's map of
       active timers and §8.12 Animation frames's map of animation frame callbacks are built under. Built lazily on the first
       `createObjectURL` instead, it would belong to whichever FLOW minted the first URL and every sibling
       would be registering into an object created inside another flow's delta. */
    g_atom_urls = JS_NewAtom(ctx, "blobUrlStore");
    g_atom_url_next = JS_NewAtom(ctx, "blobUrlCounter");
    CHECK(g_atom_urls != JS_ATOM_NULL && g_atom_url_next != JS_ATOM_NULL,
          "blob: the URL store's own keys could not be interned");
    g_blob_url_store = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(g_blob_url_store), "blob: File API §8's URL store could not be allocated");
    {
        JSValue q = JS_NewArray(ctx);
        CHECK(!JS_IsException(q), "blob: File API §8's URL store could not be allocated");
        JS_SetProperty(ctx, g_blob_url_store, g_atom_urls, q);
    }
    JS_SetProperty(ctx, g_blob_url_store, g_atom_url_next, JS_NewUint32(ctx, 0));
    JS_NewClassID(rt, &g_blob_class);
    JS_NewClass(rt, g_blob_class, &def);
    /* `blob` IS THIS FILE'S OWN ROW, which is only worth saying because the row beneath it is not: §5's class
       is declared under this same name from core/file/file_list.c, whose release this one reaches. */
    agent_state_class("blob", &g_blob_class,
                      "File API §3's Blob class — the brand every BlobPart and BodyInit position reads, and "
                      "the class §4's File wears too");
    {
        JSClassDef fdef = { "File" };
        JS_NewClassID(rt, &g_file_class);
        JS_NewClass(rt, g_file_class, &fdef);
        /* §4's id NAMES NO INSTANCE and is agent state all the same: it is a handle into the runtime's class
           table, and JS_NewClassID in this fork opens `if (class_id == 0)` and otherwise RETURNS THE NUMBER
           IT IS HANDED — so an id carried into a second agent is never re-minted. It names a class in a
           runtime that is gone while the new runtime's allocator restarts at JS_CLASS_INIT_COUNT and hands
           the same number to somebody else. It is also inside the window core/platform.c's declare column
           brackets with `minted == declared`. */
        agent_state_class("blob", &g_file_class, "File API §4's File per-realm prototype slot");
    }
    g_blob_id_stream = idl_method_id(ctx, SLICE_ARGS, 0, js_blob_stream, 0);
    g_blob_textstream_stepid = idl_method_id_step(ctx, NULL, 0, NULL, 0, &js_blob_text_decl, 0);
    g_blob_id_slice  = idl_method_id(ctx, SLICE_ARGS, 3, js_blob_slice, 0);
    idl_optional_from(0);   /* §3.1: all three of slice's arguments are optional */

    g_blob_reader_handle = byte_reader_declare(ctx, &BLOB_READER_IFACE);

    g_blob_ctor_stepid = idl_method_id_step(ctx, CTOR_ARGS, 2, BLOB_OPTIONS,
                                            (int)(sizeof BLOB_OPTIONS / sizeof BLOB_OPTIONS[0]),
                                            &js_blob_ctor_decl, 0);
    idl_optional_from(0);   /* §3.1: both constructor arguments are optional */

    g_file_ctor_stepid = idl_method_id_step(ctx, FILE_CTOR_ARGS, 3, FILE_OPTIONS,
                                            (int)(sizeof FILE_OPTIONS / sizeof FILE_OPTIONS[0]),
                                            &js_blob_ctor_decl, 1);
    idl_optional_from(2);   /* §4.1: `fileBits` and `fileName` are REQUIRED; only `options` is optional */
    realm_declare_intrinsic(blob_install_protos);
    /* §5's FileList, declared from here because §3, §4 and §5 are ONE component and this is its declaration
       point — the same reason html_form_declare declares §4.10.22.10's SubmitEvent. It declares its own
       per-realm intrinsic, so its prototype and interface object are built in every realm this one is. */
    file_list_init(ctx);
}

/* FILE API §3 "The Blob Interface and Binary Data"' AND §4 "The File Interface"' INTERFACE PROTOTYPE OBJECTS
   *AND* THEIR INTERFACE OBJECTS, FOR ONE REALM.
   BOTH NAMES ARE PLACED HERE AND NOT FROM A PER-DOCUMENT INSTALL. §3 declares
   `[Exposed=(Window,Worker), Serializable] interface Blob` and §4 `[Exposed=(Window,Worker), Serializable]
   interface File : Blob`, and Web IDL §3.8 "Platform objects implementing interfaces"' `define the global
   property references` is "To define the global property references on target, given realm realm" whose step 1
   is "Let interfaces be a list that contains every interface that is exposed in realm" — a REALM, and the
   algorithm names no Document. A realm that reaches no platform_document_install therefore got neither name:
   a worker realm always, and a Window realm until a Document was installed over it. §5's FileList already did
   it this way (file_list_install_protos), which is the shape routed to here rather than re-invented.
   THE TWO GO TOGETHER BECAUSE ONE FUNCTION PLACES BOTH — an edit that carried `Blob` across and left `File`
   behind is the sibling-drop core/events/message_port.c records for MessagePort/MessageChannel, and
   `File.prototype` chains to `Blob.prototype` here, so the survivor would go on answering every member and
   only the page-visible constructor name would be gone. */
void blob_install_protos(JSContext *ctx)
{
    JSValue blob_p, file_p, prev, ctor, global;

    DCHECK(g_blob_class != 0, "a realm asked for Blob.prototype before the class was declared");
    DCHECK(g_blob_ctor_stepid >= 0, "a realm asked for Blob before blob_init declared its constructor");
    DCHECK(g_file_ctor_stepid >= 0, "a realm asked for File before blob_init declared its constructor");
    prev = JS_GetClassProto(ctx, g_blob_class);
    DCHECK(JS_IsNull(prev), "blob_install_protos ran twice in one realm");
    JS_FreeValue(ctx, prev);

    blob_p = JS_NewObject(ctx);
    CHECK(!JS_IsException(blob_p), "Blob.prototype could not be allocated");
    idl_interface_tag(ctx, blob_p, "Blob");
    idl_install_accessor(ctx, blob_p, "size", js_blob_get, BLOB_SIZE, -1);
    idl_install_accessor(ctx, blob_p, "type", js_blob_get, BLOB_TYPE, -1);
    idl_install_method(ctx, blob_p, "stream", g_blob_id_stream);
    /* §4: File.prototype CHAINS to this one, so installing here is what gives a File the member too —
       the same inheritance that gives it `slice` and `text`.
       THROUGH idl_install_method AND NOT THE STEP INSTALLER, because this member has a POOL ENTRY. The two
       installers are not interchangeable and the pool is what tells them apart: a member declared with
       idl_method_id_step has a declared argument list, so Web IDL §3.7.7 Operations' `length` is DERIVED from
       it and there is no number to pass; idl_install_step_method exists for the components that register a
       raw JS_RegisterStepDef with no pool entry, where the number at the call site is the only statement of
       the arity. Installing a declared member through the raw path asserts at the origin, which is exactly
       what it did here. */
    idl_install_method(ctx, blob_p, "textStream", g_blob_textstream_stepid);
    idl_install_method(ctx, blob_p, "slice", g_blob_id_slice);
    byte_reader_install(ctx, blob_p, g_blob_reader_handle);

    /* §4: `interface File : Blob`. The prototype CHAINS to Blob.prototype, so a File's `slice`, `text` and
       `size` are the same functions rather than copies — and its instances wear the same class id, so every
       brand test that accepts a Blob accepts a File, which is what the inheritance MEANS. */
    file_p = JS_NewObjectProto(ctx, blob_p);
    CHECK(!JS_IsException(file_p), "File.prototype could not be allocated");
    idl_interface_tag(ctx, file_p, "File");
    idl_install_accessor(ctx, file_p, "name", js_blob_get, FILE_NAME, -1);
    idl_install_accessor(ctx, file_p, "lastModified", js_blob_get, FILE_LAST_MODIFIED, -1);
    idl_install_accessor(ctx, file_p, "webkitRelativePath", js_blob_get, FILE_WEBKIT_RELATIVE_PATH, -1);

    /* §3's AND §4's INTERFACE OBJECTS, on THIS realm's global. Both are minted while the two prototypes are
       still LOCALS: JS_SetClassProto TAKES the reference, so the Web IDL §3.7.1 Interface object pairing reads
       what this function owns rather than a class slot it has already given away. */
    global = JS_GetGlobalObject(ctx);
    ctor = idl_step_constructor(ctx, "Blob", g_blob_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the Blob interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, blob_p);
    idl_define_global_property_reference(ctx, global, "Blob", ctor);

    ctor = idl_step_constructor(ctx, "File", g_file_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the File interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, file_p);
    idl_interface_object_inherit(ctx, ctor, file_p);   /* `interface File : Blob` */
    idl_define_global_property_reference(ctx, global, "File", ctor);
    JS_FreeValue(ctx, global);

    JS_SetClassProto(ctx, g_blob_class, blob_p);
    JS_SetClassProto(ctx, g_file_class, file_p);
}

/* IT TAKES THE RUNTIME BECAUSE IT IS ON core/platform.h's RELEASE COLUMN NOW, and the parameter does not go
   away: this release genuinely READ the context it used to take, for a JS_FreeValue of §8's store and two
   JS_FreeAtoms of the keys that store is read by. All three are AGENT-lifetime values, so each has an exact
   runtime-scoped spelling and the column already holds the runtime to pass. A release that wanted a JSContext
   would be a per-realm component in the wrong column; this one wanted a JS_FreeValue and was spelling it per
   realm. */
void blob_free(JSRuntime *rt)
{
    if (!g_blob_rt)
        return;
    /* The ENTRIES are the flows' — each arm's are in the delta that captured them, and the collector owns the
       bytes. What the agent owns is the record itself and the two keys it is read by. */
    JS_FreeValueRT(rt, g_blob_url_store);
    g_blob_url_store = JS_UNDEFINED;
    JS_FreeAtomRT(rt, g_atom_urls);
    JS_FreeAtomRT(rt, g_atom_url_next);
    g_atom_urls = g_atom_url_next = JS_ATOM_NULL;
    file_list_free(rt);
    /* the prototypes are the REALMS' — released with their contexts */
    g_blob_rt = NULL;
    g_blob_ctor_stepid = g_file_ctor_stepid = -1;
    /* §3's AND §4's CLASS IDS, PUT BACK BESIDE THE HANDLES ABOVE. This row hand-resets rather than ending in
       agent_state_undo, and core/agent_state.h states why that stays a checked shape: a row that hand-resets
       leaves a dropped member's slots SET for agent_state_check_released to find, so there is no wrong reset
       for the undo's precondition to refuse and no agent_state_reached is owed by core/file/file_list.c
       below. What the two lines buy is that the ids do not survive this agent: JS_NewClassID in this fork
       returns the number it is handed whenever that number is not 0, so a carried id is never re-minted and
       names a class in a runtime that is gone. */
    g_blob_class = g_file_class = 0;
}
