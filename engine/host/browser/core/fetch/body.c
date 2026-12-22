/* THE BODY MIXIN — WHATWG Fetch §5.3 "Body mixin", which BOTH Request and Response include.
 *
 * It lived inside response.c, which is where it was first needed and not where it belongs: `Request` includes
 * the same mixin, so the alternative was a second copy of the single-use latch, the readers and the
 * promise-settling machine — and the latch is COW-captured state, so two copies would be two places for a
 * time-travel bug to live.
 *
 * WHAT IS LEFT HERE IS WHAT IS FETCH'S. The machine that turns bytes into a settled promise moved to
 * core/byte_reader.c when File API's Blob turned out to define the same three readers: `blob.text()` is
 * `response.text()`, and Fetch is the spec that depends on File API rather than the other way round. What stays
 * is the part no other spec shares — §5.3's "consume body" latch, the Content-Type dispatch `formData()`
 * performs, and the `bodyUsed` attribute. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "solver/concolic.h"
#include "solver/cow.h"
#include "core/agent_state.h"
#include "core/byte_reader.h"
#include "core/encoding/encoding.h"
#include "core/encoding/text_stream.h"
#include "core/fetch/body.h"
#include "core/idl_args.h"
#include "core/infra_json.h"       /* json()'s parse JSON bytes to a JavaScript value */
#include "core/realm.h"
#include "core/file/blob.h"
#include "core/html/form_data.h"
#include "core/url/url.h"
#include "core/streams/readable_stream.h"
#include "core/url/url_search_params.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

/* One interface that includes Body. There are two in the platform (Request and Response), so the table is
   fixed and full is a DCHECK rather than a growth path nobody exercises. */
#define BODY_IFACE_MAX 4
typedef struct {
    JSClassID    class_id;
    const BodyState *(*of)(JSValueConst v);
    char      *(*mime)(JSContext *ctx, JSValueConst v);
    char      *(*source)(JSContext *ctx, JSValueConst v);
    const char  *iface;
    int          reader_handle;
} BodyIface;

static BodyIface g_body_iface[BODY_IFACE_MAX];
static int g_body_iface_n;

/* WHAT A BodyState OWNS, ONCE — the list, and the KIND of each entry.
 *
 * Three consumers walk it: the step-machine DECLARATION (body_state_visit), the class-opaque FINALIZER
 * (body_state_free), and the collector's TRACE (body_state_mark). They were three hand-written lists and the
 * drift is recorded in this file's own history — two sites freed the bytes by hand and neither freed the
 * stream, which held a whole runtime graph on one Response, and the mark grew `unknown` after the free did.
 * A fourth field is one edit here and cannot reach one consumer without reaching all three.
 *
 * THE THREE ARMS ARE THREE KINDS BECAUSE THE OWNED THINGS ARE, and quickjs-step.h's visit operations are not
 * interchangeable. §2.2.4 "Bodies"' stream and §5.2 "BodyInit unions"' unknown `object` are VALUES. The
 * extracted bytes are ONE ALLOCATION WITH A SIZE, which is what `v->buf` copies whole. The §10.4.5.18 span
 * record is an ARRAY OF SUB-OBJECTS each owning two strings, which is what `v->array` is for — and it is an
 * operation rather than a loop a machine writes because its two consumers need OPPOSITE ORDER: the clone must
 * copy the storage before taking references into it and the teardown must release them before freeing it.
 *
 * ALL OF IT IS ON THE ENGINE'S ALLOCATOR AND THAT IS A REQUIREMENT OF THE DECLARATION RATHER THAN A TASTE:
 * `v->buf` and `v->array` copy with js_malloc and release with js_free, so a block grown with the C library's
 * realloc would be handed to the wrong allocator by the fork's own copy of it. The bytes already were; the
 * span record was not, and moving it is the whole of this file's part in deleting a fork refusal. */
#define BODY_STATE_OWNED(VAL, BUF, ARR)                                       \
    VAL(stream)                                                               \
    VAL(unknown)                                                              \
    BUF(bytes, b->bytes ? b->len + 1 : 0)                                     \
    ARR(span, sizeof *b->span, b->nspan, b->spancap, body_span_elem_visit)

/* …AND WHAT ONE SPAN OWNS, for the same reason: the element visit and the finalizer's loop walk this one list.
   Each is `char *` and none carries a length, which is why the visit reads one off the string. */
#define BODY_SPAN_OWNED(STR) STR(shape) STR(example) STR(root) STR(ident)

/* ONE SPAN'S OWN TWO STRINGS, declared to whichever consumer `v->array` is driving.
   THE LENGTH IS READ OFF THE STRING ITSELF, because `v->buf` copies a block of a STATED size and a span's
   strings carry no length field. It is read before the operation runs, so the clone's walk reads the
   ORIGINAL's length and every later walk reads the copy's — one number either way, since a block this walk
   copies is copied whole.
   `example` IS LEGITIMATELY NULL — body.h states that an unknown carrying no example still records a span —
   and 0 is the size a null slot is declared with: the clone returns early on it, the teardown frees nothing,
   and the fingerprint reads a null pointer beside a zero. `shape` is never NULL and is declared the same way
   rather than through an unguarded strlen, because the two differ in a fact body.h asserts and not in how
   they are owned. */
static void body_span_elem_visit(JSContext *ctx, void *elem, JSStepVisit *v)
{
    BodySpan *s = elem;

#define X(f) v->buf(ctx, (void **)&s->f, s->f ? strlen(s->f) + 1 : 0);
    BODY_SPAN_OWNED(X)
#undef X
}

/* RELEASE THE SPAN RECORD. It owns two strings per entry and the array; a state is refilled as well as freed,
   so both sites call this rather than spelling the loop twice.
   IT TAKES A RUNTIME, which is the one signature that serves both callers: body_state_free has one and no
   context, and body_state_set has a context to get one from. js_free_rt and js_free are the same allocator. */
static void body_spans_free(JSRuntime *rt, BodyState *b)
{
    int i;

    for (i = 0; i < b->nspan; i++) {
#define X(f) js_free_rt(rt, b->span[i].f);
        BODY_SPAN_OWNED(X)
#undef X
    }
    js_free_rt(rt, b->span);
    b->span = NULL;
    b->nspan = 0;
    b->spancap = 0;
}

static const JSRecordField BODY_SPAN_FIELDS[] = {
#define X(f) { offsetof(BodySpan, f), JS_REC_CSTR, 0, NULL, NULL },
    BODY_SPAN_OWNED(X)
#undef X
};
const JSRecordLayout body_span_layout = { sizeof(BodySpan), NULL, 0, BODY_SPAN_FIELDS,
                                          (int)(sizeof BODY_SPAN_FIELDS / sizeof BODY_SPAN_FIELDS[0]),
                                          .runtime_memory = true };
uint32_t body_state_bytes_count(const BodyState *b) { return b->bytes ? (uint32_t)(b->len + 1) : 0; }
uint32_t body_state_span_count(const BodyState *b) { return (uint32_t)b->spancap; }

void body_state_mark(JSRuntime *rt, BodyState *b, JS_MarkFunc *mark_func)
{
    /* THE VALUE ARMS ONLY, AND THE OTHER TWO ARMS ARE EMPTY ON PURPOSE. A buffer and the span record hold no
       reference the collector can reach — the span's two strings are bytes — so the list expands to exactly
       the two JS_MarkValue calls this used to spell by hand, and a THIRD value added to the struct cannot
       reach the free without reaching here. */
#define V(f)                       JS_MarkValue(rt, b->f, mark_func);
#define B(f, n)
#define A(f, sz, n, cap, each)
    BODY_STATE_OWNED(V, B, A)
#undef V
#undef B
#undef A
}

/* THE DECLARATION — what a STEP MACHINE carrying a BodyState by value owns, handed to the one list
 * quickjs-step.h's `visit` contract is about. A machine embedding a BodyState calls this from its own `visit`
 * and then MUST NOT call body_state_free: core/idl_args.c folds every declared slot's identity on each side of
 * a member's `release` and aborts when one moved, because a second list beside the declaration leaks whatever
 * the next field misses and double-frees whatever this one did not null.
 *
 * IT IS THE COUNTERPART OF body_state_mark AND THE ASYMMETRY WAS THE DEFECT. A class-opaque holder marks and
 * finalizes; a step state is BYTE-COPIED at a deep fork and re-takes only what a visit names, so a state
 * holding a body with no visit for it gave two arms one set of pointers and two frees of them — which is what
 * core/fetch/fetch.c's fork refusal had to exist for. There is no `has`/`bytes` test here and there must not
 * be: a declaration states what a slot owns, and every one of these operations is already a no-op on an empty
 * slot (a null buffer, a null array, and a JSValue that is the integer 0 a js_mallocz'd record starts with). */
void body_state_visit(JSContext *ctx, BodyState *b, JSStepVisit *v)
{
    DCHECK(b != NULL, "a §5.3 body was declared to a step machine's visit through a null pointer");
    DCHECK(v != NULL, "a §5.3 body was handed no visitor to declare itself to");
    /* THE SPAN RECORD'S POINTER, ITS LENGTH AND ITS CAPACITY ARE ONE FACT, and this walk is the consumer that
       cannot survive them disagreeing: `v->array` copies `cap` elements of storage and then takes references
       into the first `n` of them, so a length past the capacity reads and then releases past the allocation.
       body_state_spans asserts the pointer/length half for a reader that ITERATES the record; this is here
       because the declaration is reached on paths no reader is on — a deep fork and a teardown — and because
       the capacity is a number only this consumer is handed. */
    DCHECK(b->nspan <= b->spancap,
           "a §5.3 body's span record states more entries than its storage holds, at the walk that hands both "
           "numbers to `v->array` as the live length and the whole capacity");
    /* AND THE POINTER/COUNT PAIRING IS *NOT* ASSERTED HERE, WHICH IS A DECISION AND NOT AN OMISSION.
       body_state_spans asserts it, because a READER that iterates the record is reading this codebase's own
       logic. This walk is not: `js_step_visit_dup_array` answers NULL on an allocation failure and leaves the
       byte-copied `nspan` and `spancap` standing, so a clone that ran out of memory arrives holding a count
       with no array — and an assert on the pair here would fire on OOM rather than on a defect, which is a
       `DCHECK` standing on something this codebase did not compute. The count above is the one both consumers
       actually read and the one only a growth bug can falsify: the clone and the teardown return early on a
       null array, and `nspan <= spancap` is untouched by either. */
#define V(f)                       v->val(ctx, &b->f);
#define B(f, n)                    v->buf(ctx, (void **)&b->f, (n));
#define A(f, sz, n, cap, each)     v->array(ctx, (void **)&b->f, (sz), (n), (cap), (each));
    BODY_STATE_OWNED(V, B, A)
#undef V
#undef B
#undef A
}

/* THE UNKNOWN'S OWN EXAMPLE AS TEXT, OR NOTHING. The three primitive kinds are named POSITIVELY rather than
   objects being excluded, and that is not a style choice: JS_ToCString THROWS for a Symbol, so a rule written
   as "not an object" would have converted one — and an example that cannot be spelled is a legitimate state
   here (§10.4.5.18 records a span for an unknown carrying no example at all), so there is nothing to gain by
   reaching further. Runs no page code: a primitive conversion invokes nothing. */
static char *body_span_example_text(JSContext *ctx, JSValueConst unknown)
{
    JSValue ex = concolic_example(ctx, unknown);
    char *r = NULL;

    if (JS_IsNumber(ex) || JS_IsString(ex) || JS_IsBool(ex)) {
        const char *s = JS_ToCString(ctx, ex);

        CHECK(s != NULL, "body: OOM rendering the example of an unknown byte of a request body");
        /* js_strdup, because a span is declared to a step machine's `visit` (body_state_visit) and the clone
           and the teardown that declaration drives are js_malloc and js_free — a libc `strdup` here would be
           handed to the wrong allocator by the fork's own copy of the record. */
        r = js_strdup(ctx, s);
        CHECK(r != NULL, "body: OOM copying the example of an unknown byte of a request body");
        JS_FreeCString(ctx, s);
    }
    JS_FreeValue(ctx, ex);
    return r;
}

/* Which bytes of the body the page did not determine, read off the buffer source's span record at the one
   moment the host still holds the page's object: one row per unknown run (JS_BufferSourceUnknowns, the
   recency and witness rules the element read applies), so a codec image is one row over its range, and an
   ArrayBuffer or DataView body is covered as a view is. An unknown-index write covers the whole buffer and so
   reads as one row over the body. Adjacent rows spelling one shape are one row: a page writing a field byte
   by byte derives every byte from one operand through one operation. A row keeps its example only for a
   single byte, because a run's example is bytes and a param value is a JSON string that truncates at a NUL
   and must be UTF-8 — see solver/endpoint.c's body_params. */
static void body_spans_capture(JSContext *ctx, BodyState *b, JSValueConst src)
{
    JSUnknownPiece *u = NULL;
    int n = JS_BufferSourceUnknowns(ctx, src, &u), i;

    for (i = 0; i < n; i++) {
        JSValue el = concolic_buffer_run(ctx, &u[i], (const uint8_t *)b->bytes);
        const char *shape = concolic_shape_c(el);
        size_t off = u[i].offset, len = u[i].length;

        /* ALWAYS FATAL for body_state_content's own reason one screen up: a live concolic is minted with its
           shape, and a fallback here would put the two characters an unnameable hole prints as onto the @H
           surface as the provenance of a byte range. */
        CHECK(shape != NULL, "an unknown byte of a request body reached the surface with no display shape — "
                             "the shape is the whole of what the span says about where those bytes came from");
        if (b->nspan > 0 && b->span[b->nspan - 1].off + b->span[b->nspan - 1].len == off &&
            !strcmp(b->span[b->nspan - 1].shape, shape)) {
            b->span[b->nspan - 1].len += len;
            js_free(ctx, b->span[b->nspan - 1].example);
            b->span[b->nspan - 1].example = NULL;
            js_free(ctx, b->span[b->nspan - 1].ident);   /* a run of several values is no one value */
            b->span[b->nspan - 1].ident = NULL;
        } else {
            BodySpan *s;

            if (b->nspan == b->spancap) {
                /* A CAPACITY, NOT AN EXACT FIT, AND THE FIELD IS WHAT MAKES THE DECLARATION CHECKABLE.
                   `v->array` is handed the live length and the whole capacity as two numbers, and this walk
                   used to realloc to exactly `nspan + 1` so the two were equal BY CONVENTION — a convention
                   with no field to compare, so a later growth strategy here would have made the fork's copy
                   short with nothing able to say so. body_state_visit asserts `nspan <= spancap` instead.
                   js_realloc for the allocator reason stated on BODY_STATE_OWNED. */
                int want = b->spancap ? b->spancap * 2 : 4;
                BodySpan *grown = js_realloc(ctx, b->span, (size_t)want * sizeof *b->span);

                /* A LOST SPAN IS A SILENT DE-TAINT, which is why this is fatal rather than a return: dropping
                   the record leaves an example byte in the body with nothing to say it is an example, and the
                   surface publishes it as a byte the request sends. quickjs.c's js_ab_span_push refuses the
                   same way for the same reason. */
                CHECK(grown != NULL, "body: OOM recording which bytes of a request body are unknown input");
                memset(grown + b->spancap, 0, (size_t)(want - b->spancap) * sizeof *grown);
                b->span = grown;
                b->spancap = want;
            }
            s = &b->span[b->nspan++];
            s->off = off;
            s->len = len;
            s->shape = js_strdup(ctx, shape);
            CHECK(s->shape != NULL, "body: OOM copying the provenance of an unknown byte of a request body");
            s->example = len == 1 ? body_span_example_text(ctx, el) : NULL;
            {
                const char *root = concolic_root_c(el);

                s->root = root ? js_strdup(ctx, root) : NULL;
                CHECK(!root || s->root, "body: OOM copying the root of an unknown byte of a request body");
            }
            {
                const char *ident = concolic_ident_c(el);

                s->ident = ident ? js_strdup(ctx, ident) : NULL;
                CHECK(!ident || s->ident, "body: OOM copying the identity of an unknown byte of a request body");
            }
        }
        JS_FreeValue(ctx, el);
    }
    JS_FreeBufferUnknowns(ctx, u, n);
    DCHECK(b->nspan == 0 || b->span[b->nspan - 1].off + b->span[b->nspan - 1].len <= b->len,
           "a request body's span record reaches past the bytes it describes — the walk above is over the "
           "same view the fill copied, so a span outside them means the two read different windows");
}

const BodySpan *body_state_spans(const BodyState *b, int *n)
{
    DCHECK(b != NULL, "a body was asked which of its bytes are unknown with no state to ask about");
    DCHECK((b->span == NULL) == (b->nspan == 0),
           "a body's span record holds a pointer and no count or a count and no pointer — the pair is one "
           "fact and a consumer reading either half alone walks a garbage array or reports no unknown bytes");
    DCHECK(b->nspan <= b->spancap,
           "a body's span record states more entries than its storage holds — the capacity is what the "
           "declaration copies and the count is what it then takes references into, so a count past it is a "
           "walk off the end of the allocation at every fork and every teardown");
    *n = b->nspan;
    return b->span;
}

void body_state_free(JSRuntime *rt, BodyState *b)
{
    JS_FreeValueRT(rt, b->stream);
    b->stream = JS_UNDEFINED;
    JS_FreeValueRT(rt, b->unknown);
    b->unknown = JS_UNDEFINED;
    js_free_rt(rt, b->bytes);
    b->bytes = NULL;
    b->len = 0;
    b->has = 0;
    b->source_null = 0;
    body_spans_free(rt, b);
}

/* The mixin's write doors. A body an including interface has published is shared baseline state for every world
   forked after it, and its record is written only here: each door captures the one member it writes into the
   running flow's delta, then writes it. These two are the members a flow writes after publication, §5.3's
   consume latch and the on-demand stream; the bytes, the unknown and the spans are set before publication and
   never after, so the read accessor's const view leaves no other write expressible. */
static const uint16_t BODY_STREAM_VALS[] = { 0 };
static const CowRecord BODY_STREAM_REC = { sizeof(JSValue), BODY_STREAM_VALS, 1 };

static void body_latch_used(JSContext *ctx, JSValueConst owner, const BodyState *b)
{
    BodyState *w = (BodyState *)b;

    cow_capture_host_state(ctx, owner, &w->used, sizeof w->used);
    w->used = 1;
}

/* Set `owner`'s body's stream to `stream`, which this takes. */
static void body_stream_publish(JSContext *ctx, JSValueConst owner, const BodyState *b, JSValue stream)
{
    BodyState *w = (BodyState *)b;

    DCHECK(readable_stream_is(stream), "a body's stream slot was written with something that is not a "
                                       "ReadableStream");
    cow_capture_host_record(owner, &w->stream, &BODY_STREAM_REC);
    cow_record_set(ctx, owner, &w->stream, &BODY_STREAM_REC, &w->stream, stream);
}

int body_state_set(JSContext *ctx, BodyState *b, const char *bytes, size_t len)
{
    /* THE STREAM SLOT IS SPELLED, not left zeroed. An including interface allocates its record with js_mallocz,
       and a zeroed JSValue is the INTEGER 0 — not JS_UNDEFINED — so "has a stream been built yet" read off the
       slot answers YES before one ever was. Every field of this state is set here, which is the one place a
       body is ever filled. */
    if (!b->has && !b->bytes && JS_VALUE_GET_TAG(b->stream) == JS_TAG_INT)
        b->stream = JS_UNDEFINED;
    js_free(ctx, b->bytes);
    b->bytes = NULL;
    b->len = 0;
    b->has = bytes != NULL;
    /* §5.2's `source` FOR EVERY ARM THAT NAMES ONE. This is the one place a body is filled from bytes, and
       every arm of the extraction that reaches it — Blob, byte sequence, BufferSource, FormData,
       URLSearchParams, scalar value string — sets source to something non-null; the ReadableStream arm does
       not come through here at all and states its own answer. A null body (`new Response()`) is never asked:
       §5.4 step 39 is guarded by "inputOrInitBody is non-null" before it reads this. */
    b->source_null = 0;
    /* A BODY FILLED FROM BYTES HAS NO UNKNOWN CONTENT. The two are the disjoint arms body_state_content tells
       apart, so the slot is RELEASED here rather than left standing beside bytes that disagree with it — and
       it needs no zeroed-state guard of its own, because freeing the INTEGER 0 a js_mallocz'd record starts
       with is a no-op where `JS_IsUndefined` on it would have answered a lie. */
    JS_FreeValue(ctx, b->unknown);
    b->unknown = JS_UNDEFINED;
    /* …AND THE SPAN RECORD GOES WITH THE BYTES IT DESCRIBES. A span names an OFFSET into these bytes, so one
       surviving a refill would point into a body it was never about — the stale-shadow failure §10.4.5.18's
       witness exists to prevent, arriving one level up where there is no witness to catch it. The capture runs
       AFTER this fill for exactly that reason. */
    body_spans_free(JS_GetRuntime(ctx), b);
    if (!bytes) return 0;
    /* +1 and a NUL past the end, so the bytes can still be handed to a C string consumer; `len` is what every
       read here uses, and it is what an interior NUL no longer truncates. */
    b->bytes = js_mallocz(ctx, len + 1);
    if (!b->bytes) return -1;
    if (len) memcpy(b->bytes, bytes, len);
    b->len = len;
    return 0;
}

/* WHAT THIS BODY IS — the four arms body.h declares, asked once so no consumer re-derives them from
   `bytes == NULL`. */
BodyContent body_state_content(const BodyState *b, const char **bytes, size_t *len)
{
    DCHECK(b != NULL, "a body was asked what its content is with no state to ask about");
    DCHECK(!(b->bytes && concolic_is(b->unknown)),
           "a body holds BOTH bytes and unknown external input — §5.2 BodyInit unions' arms are exclusive and "
           "these are the two representations this function exists to tell apart, so a state carrying both is "
           "a fill that did not release the one it superseded");
    DCHECK(b->has || !b->bytes,
           "a NULL body carries bytes — `has` is `bytes != NULL` at body_state_set, which is the one place a "
           "body is filled, so the two disagreeing is a field written past that fill");
    DCHECK(!concolic_is(b->unknown) || b->has,
           "a body holds unknown external input with `has` unset — §5.2's string arm produces a body, so an "
           "unknown body that reports itself absent is a fill that set one field and not the other");
    *bytes = NULL;
    *len = 0;
    if (!b->has)
        return BODY_NONE;
    if (b->bytes) {
        *bytes = b->bytes;
        *len = b->len;
        return BODY_BYTES;
    }
    if (concolic_is(b->unknown)) {
        /* ALWAYS FATAL rather than a DCHECK, and the promotion is this function's own doing: it is the ONE
           door every consumer of an unknown body reads its bytes through, so the pointer below is a RELEASE
           dereference at each of them. A live concolic always HAS a shape (solver/concolic.c mints it with the
           value); a fallback here would hand the @H surface the two characters an unnameable hole prints as
           and record that as the request the page made. */
        const char *sh = concolic_shape_c(b->unknown);
        CHECK(sh != NULL, "an unknown request body reached the surface with no display shape — the shape is "
                          "the whole of what an unknown payload contributes to what this tool reports");
        *bytes = sh;
        *len = strlen(sh);
        return BODY_SHAPE;
    }
    return BODY_STREAM;
}

/* A body whose stream is `stream` and which holds no bytes — see body.h. */
void body_state_set_stream(JSContext *ctx, BodyState *b, JSValueConst stream)
{
    DCHECK(readable_stream_is(stream), "a body was given a stream that is not a ReadableStream");
    JS_FreeValue(ctx, b->stream);
    b->stream = JS_DupValue(ctx, stream);
    /* js_free, because body_state_set allocates these with js_mallocz and body_state_free releases them with
       js_free_rt. */
    js_free(ctx, b->bytes);
    b->bytes = NULL;
    b->len = 0;
    b->has = 1;
}

/* §5.2's STRING ARM WHERE ITS OBJECT IS UNKNOWN — see body.h's `unknown`. */
int body_state_set_unknown(JSContext *ctx, BodyState *b, JSValueConst v)
{
    DCHECK(concolic_is(v),
           "a body was filled from an unknown with a value that is not one — this slot answers `concolic_is` "
           "and nothing else, so a plain value here would read as a stream-backed body at every consumer");
    /* THE BYTE FILL FIRST, for its clearing: it releases the previous `unknown`, drops any bytes, and states
       §5.2's `source`. What is left for this entry is the two fields that make the body the unknown one. */
    if (body_state_set(ctx, b, NULL, 0) < 0)
        return -1;
    b->unknown = JS_DupValue(ctx, v);
    b->has = 1;
    return 0;
}

/* §5.2's string arm over the held unknown's example — see body.h. */
char *body_state_example_bytes(JSContext *ctx, const BodyState *b, size_t *len)
{
    JSValue ex, str;
    const char *s;
    size_t n = 0;
    char *r;

    DCHECK(b != NULL && b->has && b->bytes == NULL && concolic_is(b->unknown),
           "a body's example bytes were asked of a body that holds no unknown — only §5.2's string arm over "
           "unknown input (BODY_SHAPE) has an example to extract");
    *len = 0;
    if (!concolic_example_present(b->unknown))
        return NULL;
    ex = concolic_example(ctx, b->unknown);
    /* Web IDL §3.2.25's union over the example: `null` and `undefined` take the nullable arm, so that world's
       request has a null body rather than the string "undefined". */
    if (JS_IsUndefined(ex) || JS_IsNull(ex)) {
        JS_FreeValue(ctx, ex);
        return NULL;
    }
    JS_FreeValue(ctx, ex);
    str = concolic_example_string(ctx, b->unknown);
    if (JS_IsUndefined(str))
        return NULL;
    str = JS_ToScalarValueString(ctx, str);
    CHECK(!JS_IsException(str), "body: OOM converting an unknown body's example to a scalar value string");
    s = JS_ToCStringLen(ctx, &n, str);
    CHECK(s != NULL, "body: OOM encoding an unknown body's example as UTF-8");
    r = js_malloc(ctx, n + 1);
    CHECK(r != NULL, "body: OOM holding an unknown body's example bytes");
    memcpy(r, s, n);
    r[n] = '\0';
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, str);
    *len = n;
    return r;
}

/* §2.2.4's "other members are copied from body" for a CONTENT copy — see body.h. */
int body_state_copy(JSContext *ctx, BodyState *dst, const BodyState *src)
{
    const char *bytes = NULL;
    size_t len = 0;

    switch (body_state_content(src, &bytes, &len)) {
    case BODY_NONE:  return body_state_set(ctx, dst, NULL, 0);
    case BODY_BYTES: {
        int i;

        if (body_state_set(ctx, dst, bytes, len) < 0)
            return -1;
        /* THE SPANS RIDE THE COPY, because §2.2.4 Bodies' "other members are copied from body" is about the
           BODY and a span is a fact about these bytes rather than about the object holding them. A clone that
           dropped them would report `r.clone()`'s payload as bytes the page composed and `r`'s as a set of
           unknown ranges, for one body. */
        for (i = 0; i < src->nspan; i++) {
            BodySpan *s;

            dst->span = lexbor_realloc(dst->span, (size_t)(dst->nspan + 1) * sizeof(*dst->span));
            CHECK(dst->span != NULL, "body: OOM copying which bytes of a body are unknown input");
            s = &dst->span[dst->nspan++];
            s->off = src->span[i].off;
            s->len = src->span[i].len;
            s->shape = reclaim_strdup(src->span[i].shape);
            CHECK(s->shape != NULL, "body: OOM copying the provenance of an unknown byte of a body");
            s->example = src->span[i].example ? reclaim_strdup(src->span[i].example) : NULL;
            CHECK(!src->span[i].example || s->example != NULL,
                  "body: OOM copying the example of an unknown byte of a body");
            s->root = src->span[i].root ? reclaim_strdup(src->span[i].root) : NULL;
            CHECK(!src->span[i].root || s->root != NULL, "body: OOM copying the root of an unknown byte of a body");
            s->ident = src->span[i].ident ? reclaim_strdup(src->span[i].ident) : NULL;
            CHECK(!src->span[i].ident || s->ident != NULL,
                  "body: OOM copying the identity of an unknown byte of a body");
        }
        return 0;
    }
    case BODY_SHAPE: return body_state_set_unknown(ctx, dst, src->unknown);
    case BODY_STREAM:
        DFAIL("a STREAM-BACKED body reached a content copy: §5.2 BodyInit unions' ReadableStream arm leaves "
              "the bytes in the stream and there is nothing here to copy. §5.4's clone() answered a body with "
              "NO CONTENT for one before this entry existed, so `new Request(u, {body: stream}).clone()` "
              "carried an empty POST. Build the full read — acquire a reader, read to the end, accumulate — "
              "as a stage of the machine that needs the bytes, and copy those");
        JS_ThrowTypeError(ctx, "this engine cannot yet copy the content of a stream-backed body");
        return -1;
    }
    DFAIL("body_state_content answered an arm this copy does not have");
    JS_ThrowTypeError(ctx, "unreachable body content");
    return -1;
}

/* §2.2.4 "Bodies"' "clone a body" — the tee, and the reason body.h gives for it being one. */
int body_clone_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst dst_obj, BodyState *dst,
                   JSValueConst src_obj, const BodyState *src, JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue out, b0, b1;
    int r;

    if (*phase == 0) {
        /* A NULL BODY IS NOT AN EMPTY ONE, and it has no stream to tee — §2.2.4's clone step is guarded by
           "if body is null, return null" and this is that guard. */
        if (!src->has) {
            JS_FreeValue(ctx, in);
            dst->has = 0;
            dst->source_null = 0;
            return 0;
        }
        /* In the spec a body IS a stream; here one is built on demand from the bytes, so the tee's operand has
           to exist before the tee can be asked for. Building it runs none of the page's code. */
        if (JS_IsUndefined(src->stream)) {
            const char *cb_bytes = NULL;
            size_t cb_len = 0;
            JSValue built;

            if (body_state_content(src, &cb_bytes, &cb_len) == BODY_SHAPE) {
                /* An unknown body's stream is one built on demand over `unknown` (body.h), and no stream has
                   been built yet, so the tee's two branches are two such streams over the one value: each
                   side holds it, both read as the same unknown with the same provenance, and the clone gets
                   its own latch. Enqueuing the DISPLAY SHAPE instead would hand the page a chunk it never
                   wrote. */
                JS_FreeValue(ctx, in);
                if (body_state_set_unknown(ctx, dst, src->unknown) < 0)
                    return -1;
                dst->used = 0;
                dst->source_null = src->source_null;
                return 0;
            }
            built = readable_stream_from_bytes(ctx, cb_bytes ? cb_bytes : "", cb_len);
            if (JS_IsException(built)) {
                JS_FreeValue(ctx, in);
                return -1;
            }
            body_stream_publish(ctx, src_obj, src, built);
        }
        /* The clone's scalars are written here, in the step its caller minted `dst` in, so the only write left
           after the tee, which may resume in a later step, is the stream slot through the write door.
           §2.2.4 Bodies' clone-a-body: "Return a body whose stream is out2 and other members are copied from
           body" — the source is one of those members, so a clone of a byte-sourced body still has a source
           though its content is the stream; `new Request(response.clone().body ...)` reads it. The clone gets
           its own single-use latch. */
        dst->bytes = NULL;
        dst->len = 0;
        dst->used = 0;
        dst->has = 1;
        dst->source_null = src->source_null;
    }
    {
        JSValue op = readable_stream_op(ctx, RS_OP_TEE_CLONE);   /* THIS realm's §4.9.1 tee */
        r = step_call_run(ctx, phase, cb, cb_cap, op, src->stream, 0, NULL,
                          in, &out, out_cb, out_argc);
        JS_FreeValue(ctx, op);
    }
    if (r > 0) return r;
    if (JS_IsException(out)) return -1;
    /* §4.2's `tee` answers a two-element Array this component built, so reading its indices runs no page code
       — the properties are the array's own, and no prototype getter is reached. */
    b0 = JS_GetPropertyUint32(ctx, out, 0);
    b1 = JS_GetPropertyUint32(ctx, out, 1);
    JS_FreeValue(ctx, out);
    DCHECK(readable_stream_is(b0) && readable_stream_is(b1),
           "a tee answered something other than two ReadableStreams");

    /* The source keeps out1 and its bytes: out1 yields exactly those bytes, so a consume that reads them
       answers what reading out1 would, as for a body whose stream body_stream_ensure built over them. */
    body_stream_publish(ctx, src_obj, src, b0);
    body_stream_publish(ctx, dst_obj, dst, b1);
    return 0;
}

/* Streams §9.5 Piping's "create a proxy" — "To create a proxy for a ReadableStream stream … The result will
   be a new ReadableStream object which pulls its data from stream, WHILE STREAM ITSELF BECOMES IMMEDIATELY
   LOCKED AND DISTURBED." Fetch §5.4 new Request(input, init) step 41 is the one caller: a Request built out of
   another Request takes its body, and the INPUT is unusable afterwards, which is why step 41 refuses an
   already-unusable one first.
   IT IS NOT THE TEE ABOVE, and reading the two as one is the mistake this exists to make impossible: §2.2.4's
   clone leaves BOTH sides readable, and a proxy leaves exactly one. `new Request(r); r.text()` must throw, and
   with a tee it would resolve.
   In this engine a body is BYTES with a stream built on demand, so the proxy is the bytes plus the source's
   disturbance latch — observably the same object graph, and it needs no identity transform and no park. */
int body_create_proxy(JSContext *ctx, JSValueConst src_obj, const BodyState *src, BodyState *dst)
{
    DCHECK(src->has, "§5.4 step 41 asked for a proxy of a NULL body — step 41 is guarded by \"inputBody is "
                     "non-null\", so a caller reaching here with none skipped that guard");
    DCHECK(src->bytes != NULL || concolic_is(src->unknown),
           "a STREAM-BACKED body reached Fetch §5.4 step 41's create-a-proxy: §5.2's ReadableStream arm leaves "
           "the bytes in the stream, and Streams §9.5 Piping's create-a-proxy pipes it through an identity "
           "TransformStream — which this engine has no body representation for. It is the SAME unbuilt "
           "capability fetch()'s host edge names: read the stream to the end as a stage of the machine that "
           "needs the bytes, and hand those bytes on");
    if (body_state_copy(ctx, dst, src) < 0)
        return -1;
    /* §5.2's `source` IS ONE OF THE MEMBERS A PROXY CARRIES OVER, and it is stated here rather than left to
       the byte fill above because the byte fill is this ENGINE's representation of a proxy and not the
       operation's answer. The DCHECK above makes the two agree today — a proxy of a stream-backed body
       aborts, so `src->source_null` is 0 at every reachable call — and the day that capability lands, step
       39 asks this question of the proxied body and must not be told a source exists because bytes were
       copied. */
    dst->source_null = src->source_null;
    /* "stream itself becomes immediately locked and disturbed" — the same latch a read sets, through the same
       door, because the source Request is shared baseline state for every sibling arm. */
    body_latch_used(ctx, src_obj, src);
    return 0;
}

/* §5.2'S "EXTRACT A BODY", ONCE, for both interfaces that take a BodyInit.
 *
 * It was written twice — in the Response constructor and in the Request one — and each copy knew TWO of the
 * union's six arms: a BufferSource, and everything else stringified. That is why `new Response(blob)` carried
 * the thirteen bytes of "[object Blob]" with a Content-Type of text/plain, and a FormData body carried
 * "[object FormData]". Six arms in one place is the point of a union having one rule.
 *
 * The MIME type is the extraction's second output, not the caller's guess: §5.2 gives each arm its own type or
 * none, and the constructor's only job with it is §5.5's "set Content-Type if the header list has none".
 * `*out_mime` is malloc'd, or NULL for an arm with no type. Returns -1 with a throw live. */
int body_extract(JSContext *ctx, BodyState *b, JSValueConst init, bool keepalive, char **out_mime)
{
    const UrlEncodedList *list;
    size_t len = 0;
    int r = -1;

    *out_mime = NULL;
    if (JS_IsNull(init) || JS_IsUndefined(init))
        return body_state_set(ctx, b, NULL, 0);

    /* §5.2's UNION OVER UNKNOWN EXTERNAL INPUT — RESOLVED HERE, WHERE THE UNION'S ONE RULE LIVES, AND NOT AT
     * THE ARM IT USED TO FALL INTO. `fetch(u, {method:"POST", body: cfg.payload})` is the commonest POST a
     * bundle writes, and `cfg.payload` is unknown wherever the state that carries it is server-injected or an
     * uncalled function's argument, so this is the ordinary case rather than an exotic one.
     *
     * ITS ARM IS DECIDED AND THERE IS NOTHING HERE TO FORK. Web IDL §3.2.25 Union types walks the value's own
     * type: an unknown wears an ordinary Object with no brand and no @@iterator, so it matches none of step
     * 11's sub-arms and control reaches step 15 — "If types includes a string type, then return the result of
     * converting V to that type" — which for `BodyInit` is the USVString arm. That is the same answer
     * core/frame/navigator_beacon.c's §3 step 6 already gives an unknown `data`, and the arm being determined
     * is why this states a MISSING CAPABILITY rather than a set of feasible worlds.
     *
     * WHAT WAS WRONG BEFORE WAS THE DIAGNOSIS AND NOT ONLY THE ROUTE. A concolic satisfied `JS_IsObject`, fell
     * into the BufferSource arm below, and aborted there under a message blaming a CALLER FOR HAVING NO
     * DECLARATION: its words are that fetch(input, init) reads init["body"] with a raw property get and never
     * runs the union's rule. That sentence is true of a plain object and FALSE of this population: `new Request(u,
     * {body: x})` declares IDL_BODYINIT_NULLABLE, whose rule crosses unknown external input UNCONVERTED on
     * purpose so that opacity survives the boundary, and it reproduces the identical abort. A reader obeying
     * that message would have built fetch()'s missing declaration and watched the abort stay exactly where it
     * was. CLAUDE.md rates a wrong diagnosis above a missing one, so the union's own rule answers first.
     *
     * THE ARM'S OWN STEP IS THE ONE THING THAT CANNOT BE PERFORMED: "Set source to the UTF-8 encoding of
     * object". §2.2.4 Bodies states the source's type — "null, a byte sequence, a Blob object, or a FormData
     * object" — so the source is a BYTE SEQUENCE, and the UTF-8 encoding of a value nobody knows is not one.
     * The value itself is held instead (core/fetch/body.h's `unknown`), which is what an engine can carry
     * where a `char *` cannot, and every consumer that needs bytes asks body_state_content for the DISPLAY
     * SHAPE — the same answer solver/endpoint.c already gives a concolic URL.
     *
     * THE TYPE IS THE ARM'S, NOT AN INVENTION: §5.2's string arm sets it to `text/plain;charset=UTF-8`
     * unconditionally, and it does so before knowing anything about the string, so it is as true of an
     * unknown one as of a literal. core/frame/navigator_beacon.c held a second copy of this arm — its own
     * `concolic_is(data)` pre-check, its own shape read and its own BEACON_STRING_MIME — and that copy is
     * DELETED with this diff: the union's rule is answered here, once, which is the argument this file's own
     * header makes for the extraction existing at all. */
    if (concolic_is(init)) {
        r = body_state_set_unknown(ctx, b, init);
        *out_mime = strdup("text/plain;charset=UTF-8");
        CHECK(*out_mime != NULL, "body: OOM naming §5.2's string arm type");
        return r;
    }

    if (blob_is(init)) {
        size_t blen = 0;
        const char *btype = NULL;
        const char *bytes = blob_example_bytes(init, &blen, &btype);
        JSValueConst unknown = blob_unknown_of(init);

        /* §5.2: a Blob's type is the Content-Type, and a Blob with no type contributes none, so an empty type
           gives a NULL mime and not an empty header. */
        if (btype && *btype) *out_mime = reclaim_strdup(btype);
        return JS_IsUndefined(unknown) ? body_state_set(ctx, b, bytes, blen)
                                       : body_state_set_unknown(ctx, b, unknown);
    }
    if (form_data_is(init)) {
        char boundary[FORM_DATA_BOUNDARY_MAX];
        /* Fetch §5.2 "BodyInit unions"' extract runs it "with object's entry list and UTF-8". */
        char *body = form_data_serialize_multipart(ctx, init, encoding_utf8(), boundary, &len);
        size_t n;
        if (!body) return -1;
        n = strlen(boundary) + sizeof("multipart/form-data; boundary=");
        r = body_state_set(ctx, b, body, len);
        free(body);
        *out_mime = malloc(n);
        CHECK(*out_mime, "body: OOM naming a multipart boundary");
        snprintf(*out_mime, n, "multipart/form-data; boundary=%s", boundary);
        return r;
    }
    if ((list = usp_list_of(init)) != NULL) {
        /* §5.2's URLSearchParams arm, "the result of running the application/x-www-form-urlencoded serializer
           with object's list": over a list derived from unknown input that serialization is the unknown its
           stringification derives, carried as §5.2's string arm carries an unknown, with this arm's type. */
        JSValue unknown = usp_unknown_serialization(ctx, init);
        if (!JS_IsUndefined(unknown)) {
            r = body_state_set_unknown(ctx, b, unknown);
            JS_FreeValue(ctx, unknown);
            *out_mime = strdup("application/x-www-form-urlencoded;charset=UTF-8");
            CHECK(*out_mime != NULL, "body: OOM naming §5.2's URLSearchParams arm type");
            return r;
        }
    }
    if (list != NULL) {
        char *body = url_encoded_serialize(list, encoding_utf8(), &len);
        r = body_state_set(ctx, b, body, len);
        free(body);
        *out_mime = strdup("application/x-www-form-urlencoded;charset=UTF-8");
        return r;
    }
    /* §5.2's BufferSource ARM SAYS "Set source to a copy of the bytes held by object", and "copy of the bytes"
       is a LINK: Web IDL §3.2.26 Buffer source types' `get a copy of the bytes held by the buffer source`,
       whose STEP 7 is "If IsDetachedBuffer(jsArrayBuffer) is true, then return the empty byte sequence." So
       `new Request(u, {body: detached})` carries an EMPTY body and does not throw.
       ASKED ONCE, ABOVE BOTH SHAPES, BECAUSE THE WINDOW IS WHAT CANNOT BE READ FOR A DETACHED ONE — steps 5-6
       read internal slots step 7 discards, and this engine's two routes to them both refuse: JS_GetArrayBuffer
       throws for a detached buffer, JS_GetArrayBufferView refuses an out-of-bounds view and a detached buffer
       makes every view over it out of bounds. The arm below returned -1 with that TypeError live, and the view
       arm further down aborted on a DCHECK about the UNION, which is a true sentence about a value that had
       already satisfied it.
       THE BRAND TEST IS THIS CALLER'S, not the predicate's, because this function's last arm deliberately
       accepts a plain object: `fetch(u, {body: {...}})` reads init["body"] with a raw property get and has no
       declaration to convert it (see the DCHECK there). Asking a buffer-source predicate about such a value
       would be an ALWAYS-FATAL brand CHECK in release for a page that merely wrote a wrong body. */
    if (JS_IsArrayBuffer(init) || JS_GetTypedArrayType(init) >= 0 || JS_IsDataView(init)) {
        if (JS_IsDetachedBufferSource(init))
            return body_state_set(ctx, b, NULL, 0);              /* §5.2: a BufferSource has no type */
    }
    if (JS_IsArrayBuffer(init)) {
        size_t n = 0;
        const uint8_t *base = JS_GetArrayBuffer(ctx, &n, (JSValue)init);
        if (!base) return -1;
        r = body_state_set(ctx, b, (const char *)base, n);       /* §5.2: a BufferSource has no type */
        if (r == 0) body_spans_capture(ctx, b, init);
        return r;
    }
    if (readable_stream_is(init)) {
        /* §5.2's first arm: the body's stream IS this one. There are no bytes until it is read, and `.body`
           answers the very stream the page handed in — which is what makes `new Response(rs).body === rs`
           behave and what a page teeing a response's body depends on. A stream has no Content-Type. */
        /* THE ARM'S OWN REFUSAL, which is a step of the extraction and not a caller's guard: "If object is
           disturbed or locked, then throw a TypeError." A stream someone already holds a reader on has no
           bytes left to give this body — `const r = rs.getReader(); new Response(rs)` must throw where the
           page wrote it, and without this it succeeded and handed back a Response whose body could never be
           read, the failure arriving later at a `text()` nothing in the page connected to the constructor.
           Both slots are read through the INTERNAL operations: `locked` is "[[reader]] is not undefined" and
           `disturbed` is §4.2's flag, so a page that patched `ReadableStream.prototype.locked` cannot decide
           whether its own stream is acceptable as a body. */
        /* …AND THE ARM'S OTHER REFUSAL, which §5.2 lists FIRST and which is why this function takes the flag:
           "If keepalive is true, then throw a TypeError." A keepalive request may outlive the environment
           settings object, and Fetch §4.6's quota is stated over a body whose LENGTH is known — a stream has
           no length until it is read, so there is nothing for the quota to be computed against. Beacon §3
           step 6.1 extracts with the flag set, so `navigator.sendBeacon(u, stream)` throws where the page
           wrote it rather than composing a request out of bytes that do not exist yet. It is checked BEFORE
           disturbed/locked because that is the order §5.2 lists the two steps in, and a page that hands over
           an already-locked stream to a keepalive request must see the keepalive TypeError. */
        bool locked = false;
        if (keepalive) {
            JS_ThrowTypeError(ctx, "a ReadableStream cannot be the body of a keepalive request");
            return -1;
        }
        readable_stream_query(init, NULL, &locked);
        if (locked || readable_stream_disturbed(init)) {
            JS_ThrowTypeError(ctx, "a body cannot be extracted from a ReadableStream that is disturbed or "
                                   "locked");
            return -1;
        }
        body_state_set_stream(ctx, b, init);
        /* §5.2's SWITCH GIVES THIS ARM NO `source` LINE, and that silence is the whole of what step 39 reads.
           "Let source be null" opens the algorithm and every other arm assigns over it; a ReadableStream body
           has no bytes to name, so its source stays null and Fetch §5.4 new Request(input, init) step 39
           demands `duplex` before it will carry one. It is set HERE and not left to body_state_set, which
           this arm deliberately does not call. */
        b->source_null = 1;
        return 0;
    }
    if (JS_IsObject(init)) {
        size_t off = 0, n = 0, whole = 0;
        JSValue buf = JS_GetArrayBufferView(ctx, init, &off, &n);
        uint8_t *base;
        /* Every object reaching here has passed the BodyInit union: idl_args.c's idl_bodyinit_arm sends an
           object that is none of the interface or buffer arms to the USVString arm, at the argument boundary
           (`new Response(body)`) and at the dictionary member (RequestInit's `body`, which `new Request` and
           `fetch()` both declare). An unknown is answered at the top of this function. */
        DCHECK(!JS_IsException(buf),
               "the BodyInit union let through an object that is none of its arms — idl_bodyinit_arm converts "
               "such an object to the USVString arm at both of its boundaries, so this caller reached extract "
               "a body without a declared BodyInit");
        base = JS_GetArrayBuffer(ctx, &whole, buf);
        if (!base) { JS_FreeValue(ctx, buf); return -1; }
        r = body_state_set(ctx, b, (const char *)base + off, n);
        /* AND WHICH OF THOSE BYTES THE PAGE DID NOT DETERMINE, taken here because here is the last place the
           page's VIEW exists: what this arm copies is a block of uint8_t, and the record saying some of them
           are an unknown's example lives on the buffer rather than in them. Without it a payload a serializer
           built out of unknown input arrives indistinguishable from one the page computed. */
        if (r == 0) body_spans_capture(ctx, b, init);
        JS_FreeValue(ctx, buf);
        return r;
    }
    {
        /* The USVString arm: the declaration already ran ToString, so this is the string's bytes.
           ITS TYPE IS LOAD-BEARING DOWNSTREAM AND IS STATED ONCE, HERE. core/frame/navigator_beacon.c held a
           second spelling of it and recorded, beside it, why: solver/endpoint.c reads `text/plain;charset=
           UTF-8` as an UNDECLARED body and runs the real JSON parser over the bytes, which is what makes
           `sendBeacon(u, JSON.stringify(x))` and `fetch(u, {body: JSON.stringify(x)})` contribute their
           FIELDS and not just their address. That copy is gone; the argument is not, so it lives at the one
           arm that decides the type. */
        const char *str = JS_ToCStringLen(ctx, &len, init);
        if (!str) return -1;
        r = body_state_set(ctx, b, str, len);
        JS_FreeCString(ctx, str);
        *out_mime = strdup("text/plain;charset=UTF-8");
        return r;
    }
}

/* WHICH INCLUDING INTERFACE the receiver belongs to. The reader machine finds the interface the same way and
   for the same reason; this is the Fetch-side table, which knows about the latch and the headers. */
static const BodyIface *body_iface_of(JSValueConst v)
{
    int i;
    for (i = 0; i < g_body_iface_n; i++)
        if (g_body_iface[i].of(v)) return &g_body_iface[i];
    return NULL;
}

static bool body_iface_is(JSValueConst v) { return body_iface_of(v) != NULL; }

/* A MIME type PARAMETER, which §5.3 needs exactly one of: `boundary`. Quoted or a token, and it must follow a
   `;` so `boundary` does not match inside a longer parameter name. NULL when absent. */
static const char *body_mime_param(const char *s, size_t n, const char *key, size_t *out_len)
{
    size_t klen = strlen(key), i;
    for (i = 0; i + klen + 1 <= n; i++) {
        size_t j;
        if (strncasecmp(s + i, key, klen) || s[i + klen] != '=') continue;
        j = i;
        while (j > 0 && (s[j - 1] == ' ' || s[j - 1] == '\t')) j--;
        if (j == 0 || s[j - 1] != ';') continue;
        {
            const char *v = s + i + klen + 1;
            size_t rest = n - (size_t)(v - s);
            if (rest && *v == '"') {
                const char *q = memchr(v + 1, '"', rest - 1);
                if (!q) return NULL;
                *out_len = (size_t)(q - (v + 1));
                return v + 1;
            }
            *out_len = strcspn(v, ";");
            if (*out_len > rest) *out_len = rest;
            return v;
        }
    }
    return NULL;
}

/* §5.3 "consume body": the latch is per object and the second read is a TypeError — a page's retry path tests
   exactly that, so answering the body twice would hide the branch it takes. It is the whole of what Fetch's
   read does differently from File API's, which is why the shared machine asks for it rather than holding it.
   THE LATCH IS PER FLOW, TOO. It lives in the including component's class opaque, which no property hook and no
   engine hook can see, so setting it was a write that did not time-travel: a Response created before a fork and
   read in one arm came back CONSUMED in the sibling, whose own first read then threw `body stream already
   read`. Every other kind of shared state a flow writes rides its COW delta, and so does this one — the capture
   goes immediately before the write, so the bytes the delta records are the ones this flow found. */
/* Whether the body's stream has errored — Fetch §5.6's abort steps error a body the page has not read, and the
   bytes it was made from are then no longer the answer: the read rejects with the stream's stored error. */
static bool body_stream_errored(const BodyState *b)
{
    ReadableStreamState state;
    bool locked;

    return !JS_IsUndefined(b->stream) && readable_stream_query(b->stream, &state, &locked) &&
           state == RS_ERRORED;
}

static int body_take(JSContext *ctx, JSValueConst this_val, const char **pbody, size_t *plen,
                     JSValue *pstream, JSValue *punknown)
{
    const BodyIface *f = body_iface_of(this_val);
    const BodyState *b;
    int unknown;

    *pstream = JS_UNDEFINED;
    *punknown = JS_UNDEFINED;
    if (!f) {
        JS_ThrowTypeError(ctx, "not a Request or a Response");
        return -1;
    }
    b = f->of(this_val);
    {
        const char *tb = NULL;
        size_t tlen = 0;

        /* An unknown body is handed over as its value (core/byte_reader.h), never as its display shape, which
           would resolve the page's promise with characters it never wrote. */
        unknown = body_state_content(b, &tb, &tlen) == BODY_SHAPE;
        /* THE EMPTY STRING RATHER THAN NULL for the arms that have no bytes, because the readers below run §6's
           UTF-8 decode over whatever this hands them and a NULL is not a zero-length byte sequence. */
        *pbody = unknown || !tb ? "" : tb;
        *plen  = unknown ? 0 : tlen;
    }
    /* A NULL BODY IS NEVER DISTURBED. §5.3's consume returns an empty byte sequence without touching the
       stream when the body is null, so `new Response()` reads as "" as many times as it is asked and its
       `bodyUsed` stays FALSE — where `new Response("")`, whose body is EMPTY rather than null, latches on the
       first read. The two are the same zero bytes and different objects, which is exactly the distinction
       `has` exists to keep. */
    if (!b->has)
        return 0;
    if (b->used) {
        JS_ThrowTypeError(ctx, "body stream already read");
        return -1;
    }
    /* §5.3's unusable test for the arm that answers without reading the stream: a stream-backed body meets it
       when the reader is acquired, and an unknown body's built stream (if any) is asked here instead. */
    if (unknown && !JS_IsUndefined(b->stream)) {
        bool locked = false;

        readable_stream_query(b->stream, NULL, &locked);
        if (locked || readable_stream_disturbed(b->stream)) {
            JS_ThrowTypeError(ctx, "the body is unusable");
            return -1;
        }
    }
    body_latch_used(ctx, this_val, b);
    /* §5.2's FIRST union arm: a body can BE a ReadableStream, and then there are no bytes to hand back — the
       stream is fully read first. The latch is set either way, because it is set by the CONSUME and not by the
       bytes arriving. */
    /* An unknown body answers its value before its stream: the only stream it can have is the one
       body_stream_ensure built over that value, and reading it whole yields the same unknown. */
    if (unknown)
        *punknown = JS_DupValue(ctx, b->unknown);
    else if (!JS_IsUndefined(b->stream) && readable_stream_is(b->stream) && (!b->bytes || body_stream_errored(b)))
        *pstream = JS_DupValue(ctx, b->stream);
    return 0;
}

/* §5.3's formData(): WHICH PARSER runs is decided by the Content-Type, and a body whose type is neither of the
   two form encodings is a TypeError rather than an empty FormData — a page that calls formData() on a JSON reply
   has a bug, and answering with no entries would hide it. Fetch's own reader, which is why it is declared here
   and not beside the four that every byte sequence answers. */
static JSValue body_read_form_data(JSContext *ctx, JSValueConst recv, const char *body, size_t len)
{
    const BodyIface *f = body_iface_of(recv);
    char *mime;
    const char *essence;
    size_t elen;
    JSValue r = JS_EXCEPTION;

    DCHECK(f != NULL, "formData() reached its reader with a receiver of no including interface");
    mime = f->mime ? f->mime(ctx, recv) : NULL;
    essence = mime ? mime : "";
    elen = strcspn(essence, ";");
    while (elen && (essence[elen - 1] == ' ' || essence[elen - 1] == '\t')) elen--;

    if (elen == (sizeof("application/x-www-form-urlencoded") - 1) &&
        !strncasecmp(essence, "application/x-www-form-urlencoded", elen)) {
        UrlEncodedList entries = { 0 };
        url_encoded_parse(&entries, body, len);
        r = form_data_new(ctx, &entries);
        url_encoded_list_free(&entries);
    } else if (elen == (sizeof("multipart/form-data") - 1) &&
               !strncasecmp(essence, "multipart/form-data", elen)) {
        /* The BOUNDARY is the Content-Type's own parameter; without one there is nothing to split on and §5.3
           says failure, which is the same TypeError a wrong type gives. */
        size_t blen = 0;
        const char *bd = body_mime_param(essence, strlen(essence), "boundary", &blen);
        if (bd)
            r = form_data_parse_multipart(ctx, body, len, bd, blen);
        else
            JS_ThrowTypeError(ctx, "the multipart Content-Type names no boundary");
    } else {
        JS_ThrowTypeError(ctx, "the body's Content-Type is not a form encoding");
    }
    free(mime);
    return r;
}

/* §5.3's READERS. `blob()` is declared here too, and is the same read as `arrayBuffer()` with a Blob around the
   bytes — its MIME type comes from the including object's Content-Type, which is why File API cannot declare it
   and Fetch can. */
static JSValue body_read_blob(JSContext *ctx, JSValueConst recv, const char *bytes, size_t len)
{
    const BodyIface *f = body_iface_of(recv);
    char *mime;
    JSValue r;

    DCHECK(f != NULL, "blob() reached its reader with a receiver of no including interface");
    mime = f->mime ? f->mime(ctx, recv) : NULL;
    r = blob_new(ctx, bytes, len, mime ? mime : "");
    free(mime);
    return r;
}

/* The same step over a body of unknown bytes: a Blob whose contents are the unknown's byte sequence. */
static JSValue body_read_blob_unknown(JSContext *ctx, JSValueConst recv, JSValueConst unknown)
{
    const BodyIface *f = body_iface_of(recv);
    char *mime;
    JSValue r;

    DCHECK(f != NULL, "blob() reached its unknown answer with a receiver of no including interface");
    mime = f->mime ? f->mime(ctx, recv) : NULL;
    r = blob_new_unknown(ctx, unknown, mime ? mime : "");
    free(mime);
    return r;
}

/* Over an unknown body (core/byte_reader.h): text() resolves with the unknown, json() parses it as it parses
   bytes, by a call of %JSON.parse%, and the three containers hold its byte sequence. formData() has no answer
   for one yet. */
static const ByteReader BODY_READERS[] = {
    { "text",        byte_reader_text,         BYTE_READER_UNKNOWN_SELF, NULL },
    { "json",        byte_reader_json_string,  BYTE_READER_UNKNOWN_CALL, infra_json_parse_fn },
    { "arrayBuffer", byte_reader_array_buffer, BYTE_READER_UNKNOWN_IMAGE, NULL, byte_reader_array_buffer_unknown },
    { "bytes",       byte_reader_bytes,        BYTE_READER_UNKNOWN_IMAGE, NULL, byte_reader_bytes_unknown },
    { "blob",        body_read_blob,           BYTE_READER_UNKNOWN_IMAGE, NULL, body_read_blob_unknown },
    { "formData",    body_read_form_data,      BYTE_READER_UNKNOWN_NONE, NULL },
};

/* WHERE A BODY'S BYTES CAME FROM — core/byte_reader.h's question, and the MIXIN's answer to it is to ask the
   INCLUDING INTERFACE, exactly as `formData()` asks it for the Content-Type. Only that interface knows: a
   Response was filled by a server at an address it holds, and a Request's body is bytes the PAGE composed and
   handed to `fetch()`, which is the NULL this returns as a statement rather than a hole.
   `false` because a reply is server-injected state and NOT a declared attacker delivery — solver/concolic.h's
   read counter is over deliveries the attacker authors, and counting a reply there would report a page that
   read no attacker source as one that read many. */
static char *body_reader_source(JSContext *ctx, JSValueConst v, bool *attacker)
{
    const BodyIface *f = body_iface_of(v);

    DCHECK(f != NULL, "a body was asked where its bytes came from with a receiver of no including interface — "
                      "the reader machine checks the receiver before it calls a reader at all, so a NULL here "
                      "is this mixin's `is` and its own table disagreeing");
    if (!f || !f->source)
        return NULL;
    *attacker = false;
    return f->source(ctx, v);
}

static const ByteReaderIface BODY_READER_IFACE = {
    body_iface_is, body_take, "Body", BODY_READERS,
    (int)(sizeof BODY_READERS / sizeof BODY_READERS[0]),
    body_reader_source
};


/* §5.3's `bodyUsed`: the body is non-null AND its stream is DISTURBED. The latch this component sets when a
   reader consumes the bytes is one way to disturb it; reading the `body` stream directly is the other, and a
   page that does the second and asks the first must be told the truth. */
static JSValue js_body_get_used(JSContext *ctx, JSValueConst this_val, int magic)
{
    const BodyIface *f = &g_body_iface[magic];
    const BodyState *b = f->of(this_val);
    if (!b) return JS_ThrowTypeError(ctx, "not a %s", f->iface);
    return JS_NewBool(ctx, b->used != 0 || readable_stream_disturbed(b->stream));
}

/* THE BODY'S STREAM, BUILT ON FIRST DEMAND AND THEN THE SAME ONE FOR EVER. In the spec a body IS a stream;
   here it is bytes with a stream made when something first needs one, and "the same one" is the load-bearing
   half: a second would give the page two independent readers over one byte sequence, so `response.body ===
   response.body` and the stream `textStream()` decodes is the stream `bodyUsed` reports the disturbance of.
   ONE PLACE, because there are now two members that need it and the second copy is where they would drift.
   `b` is the body `owner` holds. Returns 0, or -1 with a throw live. The caller has already established the
   body is non-null. */
static int body_stream_ensure(JSContext *ctx, JSValueConst owner, const BodyState *b)
{
    const char *sb = NULL;
    size_t slen = 0;
    JSValue stream;

    DCHECK(b->has, "a null body was asked for its stream — §5.3 answers null for one, and every caller of this "
                   "checks `has` first because that is the distinction the flag exists to keep");
    if (!JS_IsUndefined(b->stream)) return 0;
    if (body_state_content(b, &sb, &slen) == BODY_SHAPE) {
        /* Fetch §5.2 extracts the string arm's source as "the UTF-8 encoding of object" and its stream
           enqueues "a Uint8Array wrapping an ArrayBuffer containing" those bytes; over an unknown object that
           chunk is the image `bytes()` answers for this body (core/byte_reader.h), never the display shape,
           which the page would read as characters it never wrote. */
        JSValue chunk = byte_reader_bytes_unknown(ctx, JS_UNDEFINED, b->unknown);

        if (JS_IsException(chunk)) return -1;
        stream = readable_stream_from_chunk(ctx, chunk);
        JS_FreeValue(ctx, chunk);
    } else {
        stream = readable_stream_from_bytes(ctx, sb ? sb : "", slen);
    }
    if (JS_IsException(stream)) return -1;
    body_stream_publish(ctx, owner, b, stream);
    return 0;
}

/* §5.3's `body`. NULL for a null body — which is not an empty one — and otherwise the SAME stream every time,
   because a second would give the page two independent readers over one byte sequence. */
JSValue body_readable_stream(JSContext *ctx, JSValueConst obj)
{
    const BodyIface *f = body_iface_of(obj);
    const BodyState *b;
    ReadableStreamState state;
    bool locked;

    DCHECK(f != NULL, "body_readable_stream was handed an object that includes no Body — Fetch §5.6's abort "
                      "steps hand it the Response their own processResponse made");
    b = f->of(obj);
    if (!b->has) return JS_UNDEFINED;
    if (JS_IsUndefined(b->stream)) {
        if (b->used) return JS_UNDEFINED;
        if (body_stream_ensure(ctx, obj, b) < 0) return JS_EXCEPTION;
    }
    if (!readable_stream_query(b->stream, &state, &locked) || state != RS_READABLE) return JS_UNDEFINED;
    return JS_DupValue(ctx, b->stream);
}

static JSValue js_body_get_body(JSContext *ctx, JSValueConst this_val, int magic)
{
    const BodyIface *f = &g_body_iface[magic];
    const BodyState *b = f->of(this_val);
    if (!b) return JS_ThrowTypeError(ctx, "not a %s", f->iface);
    if (!b->has) return JS_NULL;
    if (body_stream_ensure(ctx, this_val, b) < 0) return JS_EXCEPTION;
    return JS_DupValue(ctx, b->stream);
}

/* §5.3's `[NewObject] ReadableStream textStream()`, for BOTH including interfaces.
 *
 * IT IS THE ONE MEMBER OF THIS MIXIN THAT THROWS RATHER THAN REJECTING, and that is not an accident of this
 * implementation: its IDL return type is `ReadableStream` and not `Promise<…>`, so Web IDL has no promise to
 * reject into and step 1's TypeError arrives where the page wrote the call. Every other reader here answers a
 * rejected promise for the same condition. A page can tell those apart with a bare `try`.
 *
 * STEPS 4-6 ARE NOT HERE. They are File API §3.3.6's steps 2-4 word for word, so they are one operation in
 * core/encoding/text_stream.c and this member performs its own steps 1-3 and then calls it.
 *
 * THE RESIDUAL THAT STOOD HERE NAMED TWO EXPORTED ENTRIES AND WAS WRONG ABOUT BOTH HALVES OF THAT, which is
 * worth keeping because its next-diff clause is the kind only the person acting on it ever reads. It said the
 * pipe was Streams §4.2.4 "Constructor, methods, and properties"' `pipeThrough`; that member converts a
 * ReadableWritablePair out of a page-supplied object and reads a StreamPipeOptions off another, and driving a
 * host's own bytes through it would let a patched accessor choose the destination. The operation is §9.5
 * Piping's "piped through", which reads `transform.[[writable]]` and `[[readable]]` as slots and whose first
 * two steps are ASSERTS. And it counted two entries where there are three: step 2's empty stream must be SET
 * UP AND CLOSED, and readable_stream_from_bytes cannot answer it — that one enqueues a chunk, so a
 * zero-length call hands back `{ value: Uint8Array(0), done: false }` where step 2's stream answers `done`. */
#define BTS_STAGES(X) \
    X(BTS_ENTRY = IDL_STEP_FIRST, \
      "Fetch §5.3 textStream() steps 1-3 (the unusable check, the null-body arm's set-up-and-closed stream, " \
      "and this's body's stream)") \
    X(BTS_DECODE, \
      "Fetch §5.3 textStream() steps 4-6 (a new TextDecoderStream set up with UTF-8, and the result of " \
      "stream piped through it)") \
    X(BTS_DONE, "Fetch §5.3 textStream() (the member's ReadableStream is its result)")
enum { BTS_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const BTS_STEPS[] = { BTS_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint8_t phase;
    JSValue stream;    /* §5.3 step 3's "this's body's stream" (owned) */
    JSValue cb[2];     /* step_call_run's buffer: [this, func] — the decode takes no arguments */
} JSBodyTextState;

static void js_body_text_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSBodyTextState *s = st;
    int k;
    v->val(ctx, &s->stream);
    for (k = 0; k < 2; k++) v->val(ctx, &s->cb[k]);
}

static int js_body_text_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSBodyTextState *s = st;
    int r;

    (void)argc; (void)argv;
    if (hdr->stage == BTS_ENTRY) {
        const BodyIface *f;
        const BodyState *b;
        bool locked = false;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Every owned slot before anything that can throw — the failure path frees what the state holds. */
        s->stream = JS_UNDEFINED;
        s->cb[0] = s->cb[1] = JS_UNDEFINED;

        f = body_iface_of(hdr->this_val);
        if (!f) return JS_ThrowTypeError(ctx, "not a Request or a Response"), -1;
        b = f->of(hdr->this_val);
        DCHECK(b != NULL, "the Body mixin's own table matched a receiver its `of` then had no state for");

        /* §5.3 step 1: "If this is unusable, then throw a TypeError." §5.3 defines unusable as "its body is
           non-null and its body's stream is disturbed or locked" — BOTH halves, where `bodyUsed` is the
           disturbed half alone, which is why this asks the question again rather than reading that getter.
           The consume latch is one way to disturb the stream and reading it directly is the other, so the
           three conditions are asked together. Both slots go through the INTERNAL operations, so a page that
           patched `ReadableStream.prototype.locked` cannot decide whether its own body is usable. */
        readable_stream_query(b->stream, NULL, &locked);
        if (b->has && (b->used || locked || readable_stream_disturbed(b->stream)))
            return JS_ThrowTypeError(ctx, "the body is unusable"), -1;

        /* §5.3 step 2: a NULL body — which is not an empty one — answers a stream that is set up and CLOSED,
           so its first read is `done` with no chunk. It returns that stream directly: no decoder is made and
           nothing is piped, because there is nothing to decode. */
        if (!b->has) {
            *presult = readable_stream_closed_empty(ctx);
            if (JS_IsException(*presult)) return -1;
            STEP_GOTO(hdr->stage, BTS_DONE, &s->phase, NULL);
            return 0;
        }

        /* §5.3 step 3: "Let stream be this's body's stream." */
        if (body_stream_ensure(ctx, hdr->this_val, b) < 0) return -1;
        s->stream = JS_DupValue(ctx, b->stream);
        STEP_GOTO(hdr->stage, BTS_DECODE, &s->phase, NULL);
    }

    if (hdr->stage == BTS_DECODE) {
        JSValue op = text_stream_decode_op(ctx);
        JSValue out;

        r = step_call_run(ctx, &s->phase, STEP_CB(s->cb), op, s->stream, 0, NULL,
                          cb_result, &out, out_cb, out_argc);
        JS_FreeValue(ctx, op);
        if (r > 0) return r;
        if (JS_IsException(out)) return -1;
        STEP_GOTO(hdr->stage, BTS_DONE, &s->phase, NULL);
        *presult = out;
        return 0;
    }

    DFAIL("Fetch §5.3's textStream() resumed at a stage it does not have");
    JS_FreeValue(ctx, cb_result);
    return -1;
}

static const IdlStepDecl js_body_text_decl = {
    js_body_text_step, sizeof(JSBodyTextState), js_body_text_visit, NULL,
    "Fetch §5.3 textStream()", BTS_STEPS,
    /* `catches_abrupt` = 0: this member PROPAGATES. Step 1's TypeError is thrown before any request has been
       made, and the decode's own abrupt — a throwing `enqueue` the page put on the controller prototype, a
       transform that errored — is the page's to see at the call it wrote. There is nothing here for a body to
       do with a throw that the epilogue does not already do. `unforkable` = NULL: every slot this state holds
       is a JSValue the visit above names, so a fork copies it whole. */
    0, NULL
};

/* ONE MACHINE FOR BOTH INCLUDING INTERFACES, like the readers above: the member finds its receiver's state
   through the mixin's own table rather than through a magic, so the two prototypes install the same
   declaration and there is one algorithm to be right about. */
static int g_body_text_stepid = -1;

int body_declare(JSContext *ctx, JSClassID class_id, const BodyState *(*of)(JSValueConst v),
                 char *(*mime)(JSContext *ctx, JSValueConst v),
                 char *(*source)(JSContext *ctx, JSValueConst v), const char *iface)
{
    int handle = g_body_iface_n;
    BodyIface *f;

    DCHECK(g_body_iface_n < BODY_IFACE_MAX,
           "more interfaces included Body than this table holds — grow it, the count is fixed because the "
           "platform's is");
    f = &g_body_iface[handle];
    f->class_id = class_id;
    f->of = of;
    f->mime = mime;
    f->source = source;
    f->iface = iface;
    g_body_iface_n++;
    /* ONE reader declaration for the mixin, shared by every including interface: the readers find their
       receiver's bytes through the one `take` above, which is the mixin's own algorithm and not either
       interface's. The declaration is made on the FIRST include and reused, so the two prototypes install the
       same behaviour under their own function objects. */
    if (handle == 0) {
        f->reader_handle = byte_reader_declare(ctx, &BODY_READER_IFACE);
        /* §5.3's `textStream()` is declared on the same include and for the same reason: one algorithm, whose
           receiver decides which interface it is running for. */
        g_body_text_stepid = idl_method_id_step(ctx, NULL, 0, NULL, 0, &js_body_text_decl, 0);
        /* THE MIXIN'S OWN AGENT STATE, DECLARED ON THE FIRST INCLUDE — core/agent_state.h. The ROW IS
           `request` AND NOT THIS FILE'S NAME, because a row is a DECLARE and a RELEASE core/platform.c
           itself calls and this file is on neither column: it is reached only through the two interfaces
           that include it. Of those two, `request` is the row whose release GIVES THIS BACK, which is a
           claim body_agent_free below makes true and which the trace settles both ways — core/platform.c's
           list runs the declare column forward and the release column in REVERSE, `request` stands above
           `response` on it, so `request` is the first to declare (which is why the mint above is in its
           init, as handle 0) and the LAST to release (which is why the table may be given back there
           without response_free reading a cleared one).
           WHAT A CARRIED COUNTER COSTS, WHICH IS WHY THIS IS NOT BOOKKEEPING. g_body_iface_n is the handle
           the next include is given. Left set, a second agent's Request comes back as handle 2, so the
           `handle == 0` arm above never runs again: g_body_text_stepid keeps an index into a member pool
           idl_args_pool_free has already put back at 0 (idl_args_free gives back the interned atoms and leaves
           the count standing — naming that one was naming the wrong of two releases).
           THIS PARAGRAPH USED TO END "and body_install's own DCHECK on it PASSES, installing whatever member
           the next agent's pool has grown into that slot under `textStream`", AND THAT SENTENCE IS RETIRED BY
           A CONSTRUCTION RATHER THAN BY ANYBODY DISAGREEING WITH IT. It was exactly right and it was the only
           place in this tree that had written the failure down: core/idl_args.c's `idl_member` guarded
           `i / IDL_POOL_CHUNK < g_nchunks`, which is the pool's CAPACITY, while its own message claimed to
           test "an index the pool never made" — so a carried id landed in the gap between the blocks the pool
           OWNS and the members anybody DECLARED, and was admitted. That guard now tests `i < g_n` and the
           read ABORTS, naming the file that owes core/agent_state.h a line. The wording is kept because a
           reader who re-derives it from a capacity test will re-add it; what changed is the guard, not the
           reasoning. The third
           agent in one process reaches 4 and the table-full DCHECK above fires, naming a platform that has
           two including interfaces in it. */
        agent_state_flag("request", &g_body_iface_n,
                         "Fetch §5.3 Body mixin's count of including interfaces — the handle the next "
                         "include is given, and what decides whether the one-time declarations below are "
                         "made again");
        agent_state_id("request", &g_body_text_stepid,
                       "Fetch §5.3 Body mixin's `textStream()` machine, declared once for both including "
                       "interfaces");
        /* THE TABLE ITSELF, AND NOT ONLY THE COUNT — core/agent_state.h's agent_state_zeroed. The record at
           `handle` is filled above, which is why this stands here: a declaration belongs below the line that
           sets the slot. It is the one aggregate in this file and it takes the OBJECT rather than its
           address, because `&` and `sizeof` are then two readings of one spelling.
           WHY IT IS DECLARED AT ALL, GIVEN THE COUNT BESIDE IT ALREADY HIDES A STALE RECORD: the count is
           what makes a carried record unREADABLE, and this is what makes the clearing CHECKED. Those are two
           different obligations and only one of them had anything standing under it — the clearing was a
           hand-written memset in body_agent_free, so it could be deleted and no run of this engine, at any
           revision, would have reported the difference. A record holds a dead runtime's class id and a dead
           agent's byte-reader handle; a dropped clearing is what §Offensive-programming's closing paragraph
           calls silent, since neither of JS_FreeRuntime's censuses has anything to say about a number. */
        agent_state_zeroed("request", g_body_iface,
                           "Fetch §5.3 Body mixin's table of including interfaces — each record's class id, "
                           "its three §5.4/§5.5 accessors and its byte-reader handle");
    } else {
        f->reader_handle = g_body_iface[0].reader_handle;
    }
    return handle;
}

/* §5.3's AGENT-LIFETIME STATE, GIVEN BACK — CALLED FROM THE RELEASE OF THE ROW THE DECLARATIONS ABOVE NAME.
 *
 * IT SAYS THE CASCADE REACHED THIS FILE AND RESETS NOTHING, which is core/agent_state.h's split: the reset is
 * agent_state_undo at the row's LAST line, in request.c, and this entry is the precondition that undo may not
 * put a slot back without — because a row is declared from several files and one undo resets every slot
 * carrying the row's name, so an owner that dropped this call would have the mixin's handles put back by a
 * release that never reached it.
 *
 * THE TABLE IS CLEARED BY THE UNDO AND NOT HERE, AND THIS PARAGRAPH SAID THE OPPOSITE — it is rewritten
 * rather than deleted, because its reasoning is what a reader re-derives. It read: the undo resets HANDLES
 * and never what a handle names, g_body_iface is an ARRAY OF RECORDS and has no kind in that registry at all,
 * so the count above is the only part of this pair the registry can hold. The first clause is still the rule
 * and the second was a fact about the registry that a diff moved: a record holds no reference — a class id, a
 * byte-reader handle and three function pointers into this file are each a NUMBER or an address of code, so
 * there is nothing here to free and the whole of the reset is a handle reset, which is exactly what the undo
 * is for. What the clearing stops is a record naming a dead runtime's class id and a dead agent's byte-reader
 * handle from outliving the count that hides it.
 * NOTHING READS EITHER AFTER THIS: §5.4's and §5.5's finalizers and gc_marks run after core/platform.c's
 * release column and reach body_state_free and body_state_mark, which take the BodyState directly and
 * consult no static of this file's.
 *
 * THE NAMED RESIDUAL THAT STOOD HERE IS RETIRED — THE KIND IS BUILT, AS core/agent_state.h's
 * agent_state_zeroed, AND THE MEMSET IS GONE WITH IT. The reset is the undo's now, at request_free's last
 * line, which is one call further on than this function and reads nothing in between.
 * ITS NOT-COVERED AND ITS HOW-ITS-ABSENCE-WOULD-SHOW CLAUSES WERE BOTH EXACT, and the second is what the
 * declaration above now answers: the clearing could be deleted and the end-of-column check's report was
 * byte-identical either way.
 * ITS NEXT-DIFF CLAUSE WAS WRONG IN ONE CLAUSE AND IS RECORDED RATHER THAN DELETED, because a next-diff
 * clause is read ONCE, by somebody who has already decided to build it, so a wrong one is not caught — it is
 * executed. It said to read the slot as BYTES AGAINST A ZERO BLOCK and to call the kind an AGGREGATE. That is
 * exactly right for THIS table, whose C declaration carries no initialiser, and it is wrong for the general
 * shape it named: core/dom/node.c declares three arrays of pool entries as `{ -1, … }`, and a zero image
 * pointed at one of those is wrong in BOTH directions at once — the READ reports a release that put the array
 * back at `-1` as one that never ran, and the WRITE puts an id at `0`, which every `>= 0` gate in this engine
 * reads as a valid pool entry. The kind is therefore named for the property it ASSERTS (the object carries no
 * initialiser) and not for the shape of the thing it takes.
 * AND ITS SECOND HALF NAMED A GAP THAT WAS NOT ONE: an array of slots of an EXISTING kind needs no kind at
 * all, because that registry is keyed on a slot's ADDRESS, so N declarations in a loop give each element the
 * arms its own kind already carries and get an id's `-1` right by construction. What genuinely had no kind is
 * the RECORD — a struct whose members share no kind between them — which is what this table is.
 * THE TELL THE WRONG CLAUSE CARRIED IS THE ONE TO COPY: it generalised from the ONE subject in front of it to
 * a POPULATION it had not enumerated, which is the shape CLAUDE.md rates as a hypothesis wearing a
 * measurement's clothes. The subject was right and the population was a guess. */
void body_agent_free(void)
{
    DCHECK(g_body_iface_n > 0,
           "Fetch §5.3's Body mixin was released in an agent in which no interface included it — this runs "
           "from the release of the row its declarations name, and that release only runs if its init did");
    /* THE TABLE IS NOT CLEARED HERE ANY MORE. It is declared under `request`, whose release ends in
       agent_state_undo — one reset, computed from the registry that already holds this table's address, its
       kind and its extent. A memset here as well would be a SECOND resetter beside that one, which is the
       pair core/agent_state.h's undo exists to stop being kept by hand. Nothing between this line and that
       undo reads a record: this call is the LAST statement of request_free before it. */
    agent_state_reached("request");
}

void body_install(JSContext *ctx, JSValueConst proto, int handle)
{
    DCHECK(handle >= 0 && handle < g_body_iface_n, "Body was installed with a handle nothing declared");
    DCHECK(g_body_text_stepid >= 0,
           "the Body mixin was installed into a realm before body_declare declared its textStream machine — "
           "the declaration is made on the FIRST include and every realm's install reads it");
    byte_reader_install(ctx, proto, g_body_iface[handle].reader_handle);
    /* THROUGH idl_install_method, because this member has a POOL ENTRY — see the same note in
       core/file/blob.c. `textStream()` is declared with idl_method_id_step, so its §3.7.7 `length` is derived
       from the declaration and the raw step installer (whose caller must state a number) asserts on it. */
    idl_install_method(ctx, proto, "textStream", g_body_text_stepid);
    {
        JSCFunctionListEntry e[2] = {
            JS_CGETSET_MAGIC_DEF("bodyUsed", js_body_get_used, NULL, 0),
            JS_CGETSET_MAGIC_DEF("body", js_body_get_body, NULL, 0),
        };
        e[0].magic = e[1].magic = (int16_t)handle;
        JS_SetPropertyFunctionList(ctx, (JSValue)proto, e, 2);
    }
}
