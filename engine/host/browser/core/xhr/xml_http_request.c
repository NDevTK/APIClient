/* XMLHttpRequest Standard §3 "Interface XMLHttpRequest". One record per object (XhrData) holds the five-state
   machine and every associated value, and each member reads it.

   The record is C behind a class opaque, where no property hook sees a write, so a write takes it through
   xhr_of_for_write, which captures it into the running flow's delta; a read through xhr_of captures nothing.
   Every field a flow changes that owns memory is a JSValue, since a raw pointer would leak or dangle when a
   delta reverts it. The header lists are JS Arrays for the same reason.

   A synchronous send() blocks its flow on the zone's answer (engine_host_request) while siblings run. An
   asynchronous one places the same request and is answered by a task. The component states each request in full
   and decides none of SOP, CORS or credentials, which are the trusted zone's (SECURITY.md).

   An unsuccessful XML parse leaves `responseXML` null (§3.6.6), where HTML §8.5.1's parseFromString builds a
   `parsererror` document from the same report. A request body is transmitted in one piece, so the upload object
   fires one `progress`. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/html/html.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/json_buf.h"
#include "core/realm.h"
#include "core/dom/document.h"
#include "core/encoding/encoding.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/fetch/body.h"
#include "core/fetch/scheme_fetch.h"
#include "core/fetch/fetch.h"
#include "core/html/parse_url.h"   /* XHR §3.5.1 step 5 encoding-parses the URL, as Chrome does */
#include "core/fetch/headers.h"
#include "core/fetch/port_blocking.h"
#include "core/fetch/reply_source.h"   /* the spelling of a reply's source identity, shared with Fetch */
#include "core/fetch/request.h"
#include "core/file/blob.h"
#include "core/html/form_data.h"
#include "core/html/html_encoding_sniff.h"
#include "core/infra_json.h"
#include "core/html/html_parse.h"   /* the one place a Document is parsed */
#include "core/mime/mime_type.h"
#include "core/url/url.h"
#include "core/url/url_search_params.h"
#include "core/xhr/progress_event.h"
#include "core/timing/event_loop.h"
#include "core/timing/resource_timing.h"
#include "core/xhr/xml_http_request.h"
#include "core/timing/timer.h"
#include "solver/request_observe.h"
#include "solver/solve.h"
#include "solver/c_alloc.h"
#include "solver/concolic.h"
#include "core/idl_lang_types.h"
#include "solver/cow.h"
#include "solver/endpoint.h"   /* the @H surface: each request records one endpoint */
#include "solver/engine.h"
#include "solver/reply_decode.h"   /* what a reply body teaches (xhr_take_reply) */
#include "core/dom/node_interface.h"
#include "core/xml/xml_parse.h"        /* shared with HTML §8.5.1 and §7.5.3 */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

/* §3's five states, in the order the constants number them. */
enum { XHR_UNSENT = 0, XHR_OPENED, XHR_HEADERS_RECEIVED, XHR_LOADING, XHR_DONE };

/* §3's `XMLHttpRequestResponseType`, in the order the IDL lists it: the setter's declared enumeration, and the
   name of each `response_type` the getter returns. */
enum { RT_EMPTY = 0, RT_ARRAYBUFFER, RT_BLOB, RT_DOCUMENT, RT_JSON, RT_TEXT };
IDL_ENUM_VALUES(RT_NAME, "", "arraybuffer", "blob", "document", "json", "text");

typedef struct {
    /* §3's associated values. */
    JSValue upload;            /* the XMLHttpRequestUpload object (owned) */
    /* The request method: a JS string, JS_NULL before open(), or the unknown §3.5.1 step 4 derives from an
       unknown argument (OPEN_METHOD_OP). A reader states what it does with an unknown and never defaults it. */
    JSValue method;
    JSValue url;               /* request URL, serialized — a JS string, JS_NULL before open() */
    /* The address argument as the page computed it, for the @H surface: the concolic whose parse `url` holds,
       or JS_NULL where open() was given a plain string. */
    JSValue url_src;
    /* author request headers — an Array of [name, value, root, example, shape]: core/fetch/headers.h's
       HeaderEntry as JS values. `shape` is true where `value` is an unknown's display shape; `root` is that
       unknown's delivery root, the first one a combine kept; `example` is the value on the examples of every
       unknown combined into it. `root` and `example` are undefined where there is none. */
    JSValue author_headers;
    /* §3.5.6 step 4's request body: an ArrayBuffer of the bytes §5.2 extracted, or JS_NULL for a null body. For
       a body built out of unknown external input those bytes are core/fetch/body.h's display shape, which
       `request_body_is_shape` says and `request_body_class` (core/fetch/fetch.h's FetchBodyClass) grades, so
       a host is told what the bytes are and never sends a shape. */
    JSValue request_body;
    /* the unknown a shape body (`request_body_is_shape`) spells, else JS_UNDEFINED */
    JSValue request_body_unknown;
    uint8_t  request_body_class;
    uint8_t  request_body_is_shape;
    JSValue override_mime;     /* override MIME type — a JS string, or JS_NULL */
    JSValue response_headers;  /* the response's header list — an Array of [name, value] */
    JSValue status_text;       /* the response's status message — a JS string */
    JSValue sent_at;           /* the moment a synchronous send() fetched at, for its resource timing entry; else undefined */
    JSValue response_url;      /* the response's URL — a JS string */
    JSValue received;          /* §3's received bytes, undecoded: §3.6.6 "get a text response" decodes them with
                                  the final encoding. */
    JSValue response_object;   /* the response object — an object, or JS_NULL for §3's null */
    /* §3's timeout, in milliseconds: the Number §3.5.3's setter placed, or the unknown its `unsigned long`
       conversion derived (core/idl_args.h's IDL_CONCOLIC_DERIVES). */
    JSValue timeout;
    int32_t  status;           /* the response's status */
    uint8_t  state;
    uint8_t  send_invoked;
    uint8_t  synchronous;
    uint8_t  upload_complete;
    uint8_t  upload_listener;
    uint8_t  timed_out;
    uint8_t  cross_origin_credentials;
    uint8_t  response_type;
    uint8_t  response_object_failure;   /* §3's response object being `failure` rather than an object */
    uint8_t  network_error;             /* the response is §3's initial "network error" */
    uint8_t  aborted;                   /* the response's aborted flag */
    /* The received bytes are the attacker's server's, written through the world's serve act
       (fetch_reply_attacker_served_is), so they are that attacker source's delivered value (xhr_reply_content). */
    uint8_t  attacker_served;
    /* §3's fetch controller for an ASYNCHRONOUS send in flight: its rendezvous's machine name
       (solver/engine.h's engine_host_request_async), 0 when none. On the object, so §3.5.7's abort() and
       §3.5.1's open() reach it; per flow, as the record is (xhr_of). A synchronous send's controller is the
       lifecycle machine's `req`, since its flow runs no page code until the answer. */
    uint32_t controller;
    /* §3.5.6's timeout wait for that send, as HTML §8.7's "run steps after a timeout" (timer_after): its timer
       key, armed while `timeout_armed` is set. The wait ends when the response arrives or the controller is
       withdrawn, so both cancel it. */
    int32_t  timeout_timer;
    uint8_t  timeout_armed;
    /* What §3.5.6 step 6's request is evidence of: one of solver/pending.h's PROV_*, taken once where the
       request is composed, because its reply lands on a later turn. Every consumer reads it from here. -1 until
       a request is composed, since 0 is PROV_OBSERVED, the strongest grade. */
    int8_t   request_prov;
    /* Whether that request's address may rest on a witness the engine chose (engine_pinned_of_running_path),
       taken with the grade. -1 until then, since 0 is `unpinned`, which lets a widened origin send the request. */
    int8_t   request_pinned;
    /* Whose act the request is (engine_driven_of_running_path), taken with the grade; -1 until then, since 0
       (`undriven`) would let a drive's request fire as the page's own. */
    int8_t   request_driven;
    /* Whether `url` is bytes the request may be sent to (core/fetch/fetch.h's FetchAddressClass), decided by
       §3.5.1 step 5's parse. An argument composed from unknown input is parsed from its example where it has
       one, and is otherwise UNKNOWN, `url` then being the parse of its display shape and only the request's
       identity. 0 before open(). */
    uint8_t  url_address;
} XhrData;

static JSClassID g_xhr_class;
static JSClassID g_upload_class;   /* the class exists for its per-REALM prototype slot; the object wears it */
static JSClassID g_xhr_et_class;   /* XMLHttpRequestEventTarget: a prototype slot and nothing else */
static JSRuntime *g_xhr_rt;
static int g_ready;

static int g_ctor_stepid = -1, g_open_stepid = -1, g_send_stepid = -1, g_abort_stepid = -1;
static int g_id_set_request_header = -1, g_id_get_response_header = -1, g_id_get_all = -1,
           g_id_override_mime = -1;
static int g_set_timeout_id = -1, g_set_with_credentials_id = -1, g_set_response_type_id = -1;
static int g_response_getter_id = -1, g_response_xml_getter_id = -1;
static int g_run_stepid = -1;      /* the fetch/response lifecycle machine, minted as a closure per send() */

/* Every field is state a flow writes, so a write goes through the capturing accessor. The finalizer and gc_mark
   walk the same offsets. */
#define XO(f) (uint16_t)offsetof(XhrData, f)
static const uint16_t XHR_VALS[] = {
    XO(upload), XO(method), XO(url), XO(url_src), XO(author_headers), XO(request_body), XO(request_body_unknown),
    XO(override_mime),
    XO(response_headers), XO(status_text), XO(sent_at), XO(response_url), XO(received), XO(response_object), XO(timeout),
};
static const CowRecord XHR_REC = { sizeof(XhrData), XHR_VALS, (int)(sizeof(XHR_VALS) / sizeof(XHR_VALS[0])) };

/* §3.2 "Garbage collection": an XMLHttpRequest with a registered listener and a send in progress must not be
   collected. This function answers the send-in-progress half, which §3.5.7 abort() step 2 asks too.

   The lifecycle machine's closure (XHR_CD_OBJECT) references the object until its request is over, held by the
   scheduler or by the calling machine, so the object outlives the window whether or not a listener is registered.
   Do not narrow that to the listener condition: §3.2 forbids collecting and never requires it, and a synchronous
   send with no listener still needs the object. js_xhr_run_fini implements §3.2's second paragraph. */
static bool xhr_gc_window(const XhrData *d)
{
    return (d->state == XHR_OPENED && d->send_invoked) || d->state == XHR_HEADERS_RECEIVED ||
           d->state == XHR_LOADING;
}

/* The bytes an argument crosses as: a String's own, or an unknown's display shape, since Web IDL's string
   conversions pass unknown input through unconverted and ToString over it has no answer. `plen` may be NULL.
   Release with JS_FreeCString. */
static const char *xhr_arg_cstring(JSContext *ctx, JSValueConst v, size_t *plen)
{
    const char *sh, *r;
    JSValue sv;

    if (!concolic_is(v))
        return JS_ToCStringLen(ctx, plen, v);
    sh = concolic_shape_c(v);
    DCHECK(sh != NULL, "unknown external input reached an XMLHttpRequest argument with no display shape — the "
                       "shape is what this edge uses in place of bytes it cannot know, so a value that has "
                       "lost it would be requested at an address spelled as an unnameable hole");
    sv = JS_NewString(ctx, sh);
    r = JS_ToCStringLen(ctx, plen, sv);
    JS_FreeValue(ctx, sv);
    return r;
}

/* The address this request is named by on the @H surface: the page's own concolic where there is one, else the
   serialized `url`. The two differ because a parse percent-encodes a shape's braces, and solver/endpoint.c
   recomputes the key from the shape. `url` answers the other question, which origin the request reaches, and is
   what the zone is sent. Project it with xhr_arg_cstring, which spells the shape as endpoint.c does. */
static JSValueConst xhr_request_address(const XhrData *d)
{
    DCHECK(!JS_IsNull(d->url),
           "an XMLHttpRequest was asked for the address its request is filed under before XHR §3.5.1 The "
           "open() method step 11.3 stored one — every caller runs on an `opened` object, so an absent URL "
           "here is a route that reached the @H surface or the reply register without one");
    DCHECK(JS_IsNull(d->url_src) || concolic_is(d->url_src),
           "an XMLHttpRequest holds a request-address argument that is not unknown external input — §3.5.1 "
           "The open() method stores one ONLY where it carries something the serialization does not, and a "
           "plain string here would make this identity a second copy of `url` that is free to drift from it");
    return JS_IsNull(d->url_src) ? d->url : d->url_src;
}

static const XhrData *xhr_of(JSValueConst v)
{
    const XhrData *d = JS_GetOpaque(v, g_xhr_class);
    return d;
}

static XhrData *xhr_of_for_write(JSValueConst v)
{
    XhrData *d = JS_GetOpaque(v, g_xhr_class);
    if (d) cow_capture_host_record(v, d, &XHR_REC);
    return d;
}

/* Writes one JSValue slot of a captured record (solver/cow.h). The constructor alone assigns slots directly,
   because its record is not yet reachable. `file` and `line` are the caller's, for cow.h's asserts. */
static void xhr_set_at(JSContext *ctx, JSValueConst owner, XhrData *d, JSValue *slot, JSValue v,
                       const char *file, int line)
{
    cow_record_set_at(ctx, owner, d, &XHR_REC, slot, v, file, line);
}
#define xhr_set(ctx_, owner_, d_, slot_, v_) xhr_set_at((ctx_), (owner_), (d_), (slot_), (v_), __FILE__, __LINE__)
/* One slot written through the write accessor, for a getter that memoizes: the record is captured at the memo. */
#define xhr_set_w(ctx_, owner_, field_, v_)                                                              \
    do {                                                                                                 \
        XhrData *xhr_set_w_d_ = xhr_of_for_write(owner_);                                                \
                                                                                                         \
        xhr_set((ctx_), (owner_), xhr_set_w_d_, &xhr_set_w_d_->field_, (v_));                            \
    } while (0)

/* The asynchronous send's fetch is over for this object: its timeout wait ends, and with `withdraw` its
   controller is also aborted or terminated (engine_host_withdraw): the request stays with the zone, which was
   handed it at send() (Fetch §4.1 "Main fetch" runs in parallel), and its response reaches no flow. */
static void xhr_end_fetch(JSContext *ctx, XhrData *d, bool withdraw)
{
    if (d->timeout_armed) {
        timer_cancel(ctx, d->timeout_timer);
        d->timeout_armed = 0;
    }
    if (withdraw && d->controller) {
        engine_host_withdraw(ctx, d->controller);
        d->controller = 0;
    }
}

/* The collector's entries read the record with JS_GetAnyOpaque, never through g_xhr_class: they run after
   platform_agent_free has returned the class id to 0 (core/agent_state.h). A NULL record is legitimate here,
   since the constructor allocates between making the object and setting its opaque. */
static void xhr_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id = 0;
    XhrData *d = JS_GetAnyOpaque(val, &id);
    size_t i;

    (void)id;
    if (!d) return;
    for (i = 0; i < sizeof(XHR_VALS) / sizeof(XHR_VALS[0]); i++)
        JS_FreeValueRT(rt, *(JSValue *)((char *)d + XHR_VALS[i]));
    c_free_record(d);
}

static void xhr_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id = 0;
    const XhrData *d = JS_GetAnyOpaque(val, &id);
    size_t i;

    (void)id;
    if (!d) return;
    /* The upload object is commonly in a cycle with this one, through a listener that closes over the request. */
    for (i = 0; i < sizeof(XHR_VALS) / sizeof(XHR_VALS[0]); i++)
        JS_MarkValue(rt, *(JSValue *)((char *)d + XHR_VALS[i]), mark_func);
}

/* Fetch §2.2.2 "Headers"'s header list as a JS Array of tuples. The name keeps the page's spelling, and every
   comparison is ASCII case-insensitive. */

static uint32_t hl_len(JSContext *ctx, JSValueConst arr)
{
    JSValue v = JS_GetPropertyStr(ctx, arr, "length");
    uint32_t n = 0;
    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

/* The index of the first entry whose name matches, or -1. */
static int hl_find(JSContext *ctx, JSValueConst arr, const char *name)
{
    uint32_t n = hl_len(ctx, arr), i;

    for (i = 0; i < n; i++) {
        JSValue pair = JS_GetPropertyUint32(ctx, arr, i);
        JSValue nv = JS_GetPropertyUint32(ctx, pair, 0);
        const char *s = JS_ToCString(ctx, nv);
        int hit = s && header_name_match(s, name);
        if (s) JS_FreeCString(ctx, s);
        JS_FreeValue(ctx, nv);
        JS_FreeValue(ctx, pair);
        if (hit) return (int)i;
    }
    return -1;
}

static void hl_push(JSContext *ctx, JSValueConst arr, const char *name, const char *value,
                    const HeaderUnknown *unk)
{
    JSValue pair = JS_NewArray(ctx);

    if (JS_IsException(pair)) return;
    JS_DefinePropertyValueUint32(ctx, pair, 0, JS_NewString(ctx, name), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, pair, 1, JS_NewString(ctx, value), JS_PROP_C_W_E);
    if (unk && unk->root) JS_DefinePropertyValueUint32(ctx, pair, 2, JS_NewString(ctx, unk->root), JS_PROP_C_W_E);
    if (unk && unk->example) JS_DefinePropertyValueUint32(ctx, pair, 3, JS_NewString(ctx, unk->example), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, pair, 4, JS_NewBool(ctx, unk != NULL), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, (JSValue)arr, hl_len(ctx, arr), pair, JS_PROP_C_W_E);
}

/* One author header as core/fetch/headers.h's HeaderEntry, its strings borrowed from the tuple until
   hl_entry_release. */
static void hl_entry_borrow(JSContext *ctx, JSValueConst pair, HeaderEntry *e)
{
    JSValue nv = JS_GetPropertyUint32(ctx, pair, 0), vv = JS_GetPropertyUint32(ctx, pair, 1);
    JSValue rv = JS_GetPropertyUint32(ctx, pair, 2), xv = JS_GetPropertyUint32(ctx, pair, 3);
    JSValue sv = JS_GetPropertyUint32(ctx, pair, 4);

    e->name = (char *)JS_ToCString(ctx, nv);
    e->value = (char *)JS_ToCString(ctx, vv);
    e->root = JS_IsUndefined(rv) ? NULL : (char *)JS_ToCString(ctx, rv);
    e->example = JS_IsUndefined(xv) ? NULL : (char *)JS_ToCString(ctx, xv);
    e->shape = JS_VALUE_GET_TAG(sv) == JS_TAG_BOOL && JS_VALUE_GET_BOOL(sv);
    CHECK(e->name != NULL && e->value != NULL, "XMLHttpRequest: OOM reading an author request header");
    JS_FreeValue(ctx, nv); JS_FreeValue(ctx, vv); JS_FreeValue(ctx, rv); JS_FreeValue(ctx, xv);
    JS_FreeValue(ctx, sv);
}

static void hl_entry_release(JSContext *ctx, HeaderEntry *e)
{
    JS_FreeCString(ctx, e->name);
    JS_FreeCString(ctx, e->value);
    if (e->root) JS_FreeCString(ctx, e->root);
    if (e->example) JS_FreeCString(ctx, e->example);
}

/* §5.1 "get a header": the entries with this name joined by ", ", or NULL when the list has none.
   Caller frees. */
static char *hl_get(JSContext *ctx, JSValueConst arr, const char *name)
{
    uint32_t n = hl_len(ctx, arr), i;
    char *out = NULL;
    size_t len = 0;

    for (i = 0; i < n; i++) {
        JSValue pair = JS_GetPropertyUint32(ctx, arr, i);
        JSValue nv = JS_GetPropertyUint32(ctx, pair, 0), vv = JS_GetPropertyUint32(ctx, pair, 1);
        const char *nm = JS_ToCString(ctx, nv), *val = JS_ToCString(ctx, vv);
        if (nm && val && header_name_match(nm, name)) {
            size_t add = strlen(val), sep = out ? 2 : 0;
            char *g = lexbor_realloc(out, len + sep + add + 1);
            CHECK(g != NULL, "XMLHttpRequest: OOM joining a header value");
            out = g;
            if (sep) { memcpy(out + len, ", ", 2); len += 2; }
            memcpy(out + len, val, add);
            len += add;
            out[len] = 0;
        }
        if (nm) JS_FreeCString(ctx, nm);
        if (val) JS_FreeCString(ctx, val);
        JS_FreeValue(ctx, nv); JS_FreeValue(ctx, vv); JS_FreeValue(ctx, pair);
    }
    return out;
}

/* Fetch §2.2.2's combine: append `, value` to the first entry with this name, or append a new entry. */
static char *hl_join(const char *a, const char *b)
{
    char *joined = lexbor_malloc(strlen(a) + strlen(b) + 3);

    CHECK(joined != NULL, "XMLHttpRequest: OOM combining a request header");
    sprintf(joined, "%s, %s", a, b);
    return joined;
}

static void hl_combine(JSContext *ctx, JSValueConst arr, const char *name, const char *value,
                       const HeaderUnknown *unk)
{
    int at = hl_find(ctx, arr, name);
    JSValue pair;
    HeaderEntry old;
    /* What each half is on its example: its bytes, or its unknown's example, or nothing. */
    const char *old_bytes, *new_bytes = unk ? unk->example : value;
    char *joined;

    if (at < 0) { hl_push(ctx, arr, name, value, unk); return; }
    pair = JS_GetPropertyUint32(ctx, arr, (uint32_t)at);
    hl_entry_borrow(ctx, pair, &old);
    old_bytes = old.shape ? old.example : old.value;
    if (unk && unk->root && !old.root) JS_DefinePropertyValueUint32(ctx, pair, 2, JS_NewString(ctx, unk->root),
                                                                    JS_PROP_C_W_E);
    /* The combined value is a shape when either half is, and has an example only when both halves have bytes. */
    if (old.shape || unk) {
        if (old_bytes && new_bytes) {
            joined = hl_join(old_bytes, new_bytes);
            JS_DefinePropertyValueUint32(ctx, pair, 3, JS_NewString(ctx, joined), JS_PROP_C_W_E);
            free(joined);
        } else {
            JS_DefinePropertyValueUint32(ctx, pair, 3, JS_UNDEFINED, JS_PROP_C_W_E);
        }
        JS_DefinePropertyValueUint32(ctx, pair, 4, JS_TRUE, JS_PROP_C_W_E);
    }
    joined = hl_join(old.value, value);
    JS_DefinePropertyValueUint32(ctx, pair, 1, JS_NewString(ctx, joined), JS_PROP_C_W_E);
    free(joined);
    hl_entry_release(ctx, &old);
    JS_FreeValue(ctx, pair);
}

/* §5.1 "set (name, value)": replace the first matching entry's value and drop the rest. */
static void hl_set(JSContext *ctx, JSValueConst arr, const char *name, const char *value)
{
    int at = hl_find(ctx, arr, name);
    JSValue pair;

    if (at < 0) { hl_push(ctx, arr, name, value, NULL); return; }
    pair = JS_GetPropertyUint32(ctx, arr, (uint32_t)at);
    JS_DefinePropertyValueUint32(ctx, pair, 1, JS_NewString(ctx, value), JS_PROP_C_W_E);
    /* The value set is bytes this engine wrote: no root, no example, no shape. */
    JS_DefinePropertyValueUint32(ctx, pair, 2, JS_UNDEFINED, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, pair, 3, JS_UNDEFINED, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, pair, 4, JS_FALSE, JS_PROP_C_W_E);
    JS_FreeValue(ctx, pair);
}

/* The same list as the shape a FetchRequest carries. The request the host is handed is built from this, so the
   solver's endpoint surface and the trusted zone see one list rather than two representations of it. */
static void hl_to_header_list(JSContext *ctx, JSValueConst arr, HeaderList *out)
{
    uint32_t n = hl_len(ctx, arr), i;

    for (i = 0; i < n; i++) {
        JSValue pair = JS_GetPropertyUint32(ctx, arr, i);
        HeaderEntry e;
        HeaderUnknown unk;

        hl_entry_borrow(ctx, pair, &e);
        header_list_append_unknown(out, e.name, e.value, header_entry_unknown(&e, &unk));
        hl_entry_release(ctx, &e);
        JS_FreeValue(ctx, pair);
    }
}

/* §3.6.6's MIME operations over core/mime/mime_type.h's record. The override MIME type is stored as its MIME
   Sniffing §4.5 serialization, because a field a flow changes is a JSValue, and each read parses it back. */

/* A MIME type the standard names as a literal, built by parsing it. */
static void xhr_mime_literal(MimeType *out, const char *literal)
{
    bool ok;

    mime_type_free(out);
    ok = mime_type_parse(out, literal, strlen(literal));
    DCHECK(ok, "a MIME type literal the standard names as a substitute did not parse — §4.4 accepts every one "
               "of them, so a failure here is this engine's parser disagreeing with the standard");
    (void)ok;
}

/* The record a stored serialization names. */
static void xhr_mime_stored(MimeType *out, const char *serialized)
{
    if (!mime_type_parse(out, serialized, strlen(serialized))) {
        DFAIL("a stored MIME type serialization did not parse back to a record — §4.4 and §4.5 are inverses "
              "over a parsed record, and the only strings stored here are ones §4.5 produced");
        xhr_mime_literal(out, "application/octet-stream");
    }
}

/* §3.6.6 "get a response MIME type": Fetch §2.2.2 "Headers"'s "extract a MIME type" over the response's header list, and
   `text/xml` when that is failure. `out` always ends holding a record. */
static void xhr_response_mime(JSContext *ctx, const XhrData *d, MimeType *out)
{
    char *ct = hl_get(ctx, d->response_headers, "content-type");
    bool ok = mime_type_extract(out, ct);

    free(ct);
    if (!ok) xhr_mime_literal(out, "text/xml");
}

/* §3.6.6 "get a final MIME type": the override MIME type if there is one, else the response's. */
static void xhr_final_mime(JSContext *ctx, const XhrData *d, MimeType *out)
{
    mime_type_init(out);
    if (!JS_IsNull(d->override_mime)) {
        const char *s = JS_ToCString(ctx, d->override_mime);
        CHECK(s != NULL, "XMLHttpRequest: OOM reading the override MIME type back");
        xhr_mime_stored(out, s);
        JS_FreeCString(ctx, s);
        return;
    }
    xhr_response_mime(ctx, d, out);
}

/* §3.6.6 "get a final encoding": the RESPONSE MIME type's charset, overridden by the OVERRIDE MIME type's, and
   `null` (returned as -1) when neither names one or the label is not an encoding. The standard's own note says
   this deliberately does not use the final MIME type, "as it would not be web compatible" — so the two records
   are read separately here rather than through xhr_final_mime. */
static int xhr_final_encoding(JSContext *ctx, const XhrData *d)
{
    MimeType resp, over;
    const char *label;
    int enc = -1;

    mime_type_init(&over);
    xhr_response_mime(ctx, d, &resp);
    label = mime_type_parameter(&resp, "charset");
    if (!JS_IsNull(d->override_mime)) {
        const char *s = JS_ToCString(ctx, d->override_mime);
        const char *ov;
        CHECK(s != NULL, "XMLHttpRequest: OOM reading the override MIME type back");
        xhr_mime_stored(&over, s);
        JS_FreeCString(ctx, s);
        ov = mime_type_parameter(&over, "charset");
        if (ov) label = ov;
    }
    if (label) enc = encoding_lookup(label, strlen(label));
    mime_type_free(&resp);
    mime_type_free(&over);
    return enc;
}

/* Whether the running realm's global is a `Window` (Web IDL §3.3.8 "[Global]"), which §3.5.1 steps 1 and 9,
   §3.5.3 and §3.6.8 ask. The interface is also exposed in workers.

   Named residual. Not covered: §3.5.1 step 1 asks about this's relevant global object, and an `open` taken from
   another realm's prototype answers from the calling realm. Next diff builds: the object's own realm recorded
   on XhrData at construction and read by step 1. Absence shows as: open() on another realm's object throws, or
   does not, by the calling realm's global. */
static bool xhr_global_is_window(JSContext *ctx)
{
    return idl_global_names_are_window(realm_global_names(ctx));
}

static const XhrData *xhr_receiver(JSContext *ctx, JSValueConst this_val)
{
    const XhrData *d = xhr_of(this_val);
    if (!d) JS_ThrowTypeError(ctx, "not an XMLHttpRequest");
    return d;
}

/* As xhr_receiver, for a member that writes the record. */
static XhrData *xhr_receiver_for_write(JSContext *ctx, JSValueConst this_val)
{
    return xhr_receiver(ctx, this_val) ? xhr_of_for_write(this_val) : NULL;
}

static JSValue js_xhr_get_ready_state(JSContext *ctx, JSValueConst this_val, int magic)
{
    const XhrData *d = xhr_receiver(ctx, this_val);
    (void)magic;
    if (!d) return JS_EXCEPTION;
    return JS_NewInt32(ctx, d->state);
}

/* §3.5.1 open(). Its last step fires an event, which runs page code, so the member is a machine. */
#define OPEN_STAGES(X) \
    X(OPEN_STEPS, "XHR §3.5.1 open() steps 1-12.1 (validate the method, parse the URL, terminate the fetch " \
                  "controller, reset the object's variables, and set the state to opened)") \
    X(OPEN_FIRE,  "XHR §3.5.1 open() step 12.2 (fire an event named readystatechange at this)")
enum { IDL_STEP_STAGE_BASE(OPEN_STAGES) OPEN_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const OPEN_STEPS_LABELS[] = { OPEN_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint8_t phase;      /* the dispatch request's own phase, held across the suspension */
    /* Steps 2-4's outcome over an unknown method, once its fork has answered (`method_answered`), so a re-entry
       for step 9's later fork in the same stage replays that ask rather than this one. */
    uint8_t method_answered, method_arm;
    JSValue ev;         /* the readystatechange event (owned) */
    EventFireCb cb;      /* the dispatch's request buffer */
} JSXhrOpenState;

static void js_xhr_open_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSXhrOpenState *s = st;
    int i;
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, i) v->val(ctx, &s->cb[i]);
}

/* §3.5.1 step 11's reset, which is also what a second open() on a sent object performs. */
static void xhr_reset_request(JSContext *ctx, JSValueConst self, XhrData *d)
{
    d->send_invoked = 0;
    xhr_set(ctx, self, d, &d->author_headers, JS_NewArray(ctx));
    xhr_set(ctx, self, d, &d->request_body, JS_NULL);
    xhr_set(ctx, self, d, &d->request_body_unknown, JS_UNDEFINED);
    d->request_body_is_shape = 0;   /* the arm goes with the body it describes */
    d->request_body_class = FETCH_BODY_NONE;
    d->request_prov = -1;           /* the grade goes with the request it is about */
    d->request_pinned = -1;
    d->request_driven = -1;
    d->upload_listener = 0;
    /* "Set this's response to a network error", which is the initial value of every response field. */
    d->network_error = 1;
    d->aborted = 0;
    d->status = 0;
    xhr_set(ctx, self, d, &d->status_text, JS_NewString(ctx, ""));
    xhr_set(ctx, self, d, &d->response_url, JS_NewString(ctx, ""));
    xhr_set(ctx, self, d, &d->response_headers, JS_NewArray(ctx));
    xhr_set(ctx, self, d, &d->received, JS_NewArrayBufferCopy(ctx, (const uint8_t *)"", 0));
    xhr_set_w(ctx, self, response_object, JS_NULL);
    d->response_object_failure = 0;
}

/* Argument `i` as Web IDL §3.6 converted it, or undefined past the end. A member body reads only these:
   `step_arg` reads the machine's raw operands, which have not been converted. */
static JSValueConst xhr_idl_arg(int argc, JSValueConst *argv, int i)
{
    return i < argc ? argv[i] : JS_UNDEFINED;
}

/* §3.5.1 steps 2-4 over an unknown method. An unknown passes the ByteString conversion unconverted, so its
   token and forbidden tests are asked as one outcome fork with the three completions a page can observe: open()
   goes on, or throws a SyntaxError, or throws a SecurityError. Its display shape is never tested in its place,
   because a shape is not a token and that would drop the request. A forbidden method is a method (Fetch §2.2.1
   "Methods"), so the three are disjoint. */
enum { OPEN_M_OK = 0, OPEN_M_NOT_A_METHOD, OPEN_M_FORBIDDEN, OPEN_M_OUTCOMES };
#define OPEN_METHOD_OP "XHR §3.5.1 open() steps 2-4 over the method"
/* "this's timeout is not 0", asked by §3.5.1 open() step 9 and by §3.5.6 send()'s wait: two questions over one
   value, so two keys. */
#define OPEN_TIMEOUT_OP "XHR §3.5.1 open() step 9 (this's timeout is not 0)"
#define SEND_TIMEOUT_OP "XHR §3.5.6 send() (this's timeout is not 0)"

/* Whether §3's timeout `t` (borrowed, the record's) is not 0. A Number answers it; over the unknown §3.5.3's
   setter placed both answers are feasible, so it is an outcome fork asked as `op`, outcome 0 the timeout being
   0 (no InvalidAccessError, no timer). Returns >0 (the caller returns it, holding nothing), or 0 with *nonzero
   the answer. */
static int xhr_timeout_nonzero(JSContext *ctx, JSStepHdr *hdr, JSValueConst t, const char *op, bool *nonzero)
{
    double x = 0;
    int real = JS_OUTCOME_REAL_UNSTATED, arm = 0, r;

    if (!concolic_is(t)) {
        DCHECK(JS_IsNumber(t), "§3's timeout is neither a Number nor the unknown §3.5.3's conversion derived");
        JS_ToFloat64(ctx, &x, t);   /* a Number: runs nothing */
        *nonzero = x != 0;
        return 0;
    }
    if (idl_number_of(ctx, IDL_UNSIGNED_LONG, t, &x)) real = x != 0;
    r = step_fork_run(ctx, hdr, t, op, 2, real, &arm);
    if (r) return r;
    *nonzero = arm == 1;
    return 0;
}
#define OPEN_CREDENTIALS_OP "XHR §3.5.1 open() step 8 (set the username and password)"

/* Which of those outcomes the unknown's own example reaches, for step_fork_run's `real`;
   JS_OUTCOME_REAL_UNSTATED when it has no String example. An example of another type is not converted, which
   would run page code outside a flow. `*pnorm` is the example's normalized method for OPEN_M_OK (the caller
   js_frees it) and NULL for the other outcomes. */
static int xhr_open_method_real(JSContext *ctx, JSValueConst mv, char **pnorm)
{
    JSValue ex = concolic_example(ctx, mv);
    const char *mc;
    int real = JS_OUTCOME_REAL_UNSTATED;

    DCHECK(pnorm != NULL, "§3.5.1 steps 2-4's example arm was asked with nowhere to put the normalized "
                          "method — the example and the completion it reaches are one answer in two halves");
    *pnorm = NULL;
    if (!JS_IsString(ex)) { JS_FreeValue(ctx, ex); return real; }
    mc = JS_ToCString(ctx, ex);
    if (mc) {
        *pnorm = request_method_check(ctx, mc);
        if (*pnorm) {
            real = OPEN_M_OK;
        } else {
            JSValue exc = JS_GetException(ctx);   /* the shared operation's TypeError is not this member's */
            JS_FreeValue(ctx, exc);
            real = request_method_is_token(mc) ? OPEN_M_FORBIDDEN : OPEN_M_NOT_A_METHOD;
        }
        JS_FreeCString(ctx, mc);
    }
    JS_FreeValue(ctx, ex);
    return real;
}

/* URL §4.4 "URL parsing"'s set the username or set the password (by `member`) given `rec` and a
   credential argument that is a String or the IDL null, as XHR §3.5.1 open() step 8 asks: null sets nothing. */
static void open_credential_set(JSContext *ctx, UrlRecord *rec, int member, JSValueConst v)
{
    const char *c;
    size_t n = 0;

    if (JS_IsNull(v) || JS_IsUndefined(v)) return;
    DCHECK(JS_IsString(v), "XHR §3.5.1 step 8 was handed a credential §3.2.12 USVString did not convert");
    c = JS_ToCStringLen(ctx, &n, v);
    CHECK(c != NULL, "XMLHttpRequest: OOM reading a credential for §3.5.1 step 8");
    url_member_set(rec, member, c, n);
    JS_FreeCString(ctx, c);
}

/* A credential's bytes in its example's world, as Web IDL §3.2.20's null rule and §3.2.12 USVString convert
   the example: 1 with `*out` the IDL value (null or a String, owned), 0 when the unknown holds no example
   whose conversion runs no page code. A known value is its own example. */
static int open_credential_example(JSContext *ctx, JSValueConst v, JSValue *out)
{
    JSValue ex;

    if (!concolic_is(v)) {
        *out = JS_DupValue(ctx, v);
        return 1;
    }
    if (!concolic_example_present(v)) return 0;
    ex = concolic_example(ctx, v);
    if (JS_IsNull(ex) || JS_IsUndefined(ex)) {
        *out = JS_NULL;
        return 1;
    }
    JS_FreeValue(ctx, ex);
    ex = concolic_example_string(ctx, v);
    if (!JS_IsString(ex)) {
        JS_FreeValue(ctx, ex);
        return 0;
    }
    *out = JS_ToScalarValueString(ctx, ex);
    CHECK(!JS_IsException(*out), "XMLHttpRequest: OOM converting a credential's example to a USVString");
    return 1;
}

/* XHR §3.5.1 open() step 8 over an unknown username or password. The credentials are URL-carried authority,
   an egress signal, so the request URL becomes an unknown derived from the address argument and both
   credentials, whose example is step 8 run on their examples over `rec` (the parse step 5 made, of bytes or
   of the address's example). Where every operand has bytes, `rec` is left holding that example's URL and the
   class is EXAMPLE; otherwise there are no bytes to send and the class is UNKNOWN. Returns the derived value
   (owned). */
static JSValue open_credentials_unknown(JSContext *ctx, UrlRecord *rec, FetchAddressClass *cls,
                                        JSValueConst address, JSValueConst user, JSValueConst pass)
{
    JSValueConst operands[3] = { address, user, pass };
    JSValue uex = JS_UNDEFINED, pex = JS_UNDEFINED, example = JS_UNDEFINED, r;

    DCHECK(*cls != FETCH_ADDRESS_UNPLACED, "step 8's derivation was asked before step 5 placed the address");
    if (*cls != FETCH_ADDRESS_UNKNOWN && open_credential_example(ctx, user, &uex) &&
        open_credential_example(ctx, pass, &pex)) {
        char *ser;

        open_credential_set(ctx, rec, URL_USERNAME, uex);
        open_credential_set(ctx, rec, URL_PASSWORD, pex);
        ser = url_serialize(rec, false);
        CHECK(ser != NULL, "XMLHttpRequest: OOM serializing step 8's example URL");
        example = JS_NewString(ctx, ser);
        free(ser);
        *cls = FETCH_ADDRESS_EXAMPLE;
    } else {
        *cls = FETCH_ADDRESS_UNKNOWN;
    }
    JS_FreeValue(ctx, uex);
    JS_FreeValue(ctx, pex);
    r = concolic_new_derived(ctx, OPEN_CREDENTIALS_OP, operands, 3, example);
    DCHECK(concolic_is(r), "step 8's derivation answered that no operand was unknown — it is asked only where "
                           "concolic_is says a credential is");
    return r;
}

static int js_xhr_open_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSXhrOpenState *s = st;
    const XhrData *d;
    XhrData *w;
    int r;

    if (hdr->stage == OPEN_STEPS) {
        const char *u;
        JSValue mval;   /* step 4's normalized method, owned until step 11.2 stores it */
        UrlRecord rec;
        bool ok;
        FetchAddressClass url_address;
        JSValue url_src = JS_UNINITIALIZED;   /* step 8's derived address (owned), stored at 11.3 beside `url` */
        bool async = true;
        int i;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->ev = JS_UNDEFINED;
        s->cb[0] = s->cb[1] = s->cb[2] = s->cb[3] = JS_UNDEFINED;
        d = xhr_receiver(ctx, hdr->this_val);
        if (!d) return JS_STEP_ABRUPT;
        /* Every string position now holds a String, null, undefined or an unknown. Anything else means the body
           read the raw operands. Position 2, `async`, is a boolean. */
        for (i = 0; i < argc; i++) {
            JSValueConst a = xhr_idl_arg(argc, argv, i);
            DCHECK(i == 2 || JS_IsString(a) || JS_IsNull(a) || JS_IsUndefined(a) || concolic_is(a),
                   "a declared XMLHttpRequest.open() argument reached §3.5.1's steps unconverted — Web IDL "
                   "§3.7.7 Operations' create an operation function runs the method steps over §3.6 Overload "
                   "resolution algorithm's `values`, so a body reading the machine's raw `args` has skipped "
                   "§3.2.11 ByteString and §3.2.12 USVString for every call it ever served");
        }
        /* Step 1. A realm whose global is not a Window has no Document to ask, so the global test comes first. */
        if (xhr_global_is_window(ctx) && !document_fully_active(ctx))
            return JS_ThrowDOMException(ctx, "InvalidStateError",
                                        "open() on an XMLHttpRequest whose document is not fully active"), -1;
        {
            JSValueConst mv = xhr_idl_arg(argc, argv, 0);
            char *norm;

            if (concolic_is(mv)) {
                int arm = s->method_arm, real = xhr_open_method_real(ctx, mv, &norm);

                /* This machine holds nothing across the ask: the sibling's snapshot is taken at the fork. The
                   driver re-enters this stage with the arm. */
                if (!s->method_answered) {
                    r = step_fork_run(ctx, hdr, mv, OPEN_METHOD_OP, OPEN_M_OUTCOMES, real, &arm);
                    if (r > 0) { js_free(ctx, norm); return r; }
                    s->method_answered = 1;
                    s->method_arm = (uint8_t)arm;
                }
                DCHECK(arm >= 0 && arm < OPEN_M_OUTCOMES,
                       "XHR §3.5.1 steps 2-4's fork answered with a completion this member never declared");
                if (arm != OPEN_M_OK) {
                    js_free(ctx, norm);
                    return arm == OPEN_M_FORBIDDEN
                         ? (JS_ThrowDOMException(ctx, "SecurityError", "open() with a forbidden method"), -1)
                         : (JS_ThrowDOMException(ctx, "SyntaxError",
                                                 "open() with a method that is not a token"), -1);
                }
                /* Step 4 over an unknown derives a new unknown and asks nothing further. Its example is the
                   operation run on the operand's example, and is absent on the arms that example contradicts. */
                mval = concolic_new_derived(ctx, "normalize a method", &mv, 1,
                                            norm ? JS_NewString(ctx, norm) : JS_UNDEFINED);
                js_free(ctx, norm);
                DCHECK(!JS_IsUninitialized(mval),
                       "§3.5.1 step 4's derivation answered that no operand was unknown — this arm is reached "
                       "only where concolic_is says one is, so a refusal here means the two disagree");
            } else {
                const char *m = JS_ToCString(ctx, mv);

                if (!m) return JS_STEP_ABRUPT;
                /* Steps 2-4 through Fetch's own operation, which throws a TypeError for both refusals where
                   §3.5.1 names a SyntaxError and a SecurityError. */
                norm = request_method_check(ctx, m);
                if (!norm) {
                    JSValue exc = JS_GetException(ctx);   /* the shared operation's TypeError is not this member's */
                    JS_FreeValue(ctx, exc);
                    r = request_method_is_token(m)
                      ? (JS_ThrowDOMException(ctx, "SecurityError", "open() with a forbidden method"), -1)
                      : (JS_ThrowDOMException(ctx, "SyntaxError", "open() with a method that is not a token"), -1);
                    JS_FreeCString(ctx, m);
                    return r;
                }
                JS_FreeCString(ctx, m);
                mval = JS_NewString(ctx, norm);
                js_free(ctx, norm);
            }
        }
        /* Steps 5-6: encoding-parse the URL against the relevant settings object's API base URL. */
        u = xhr_arg_cstring(ctx, xhr_idl_arg(argc, argv, 1), NULL);
        if (!u) { JS_FreeValue(ctx, mval); return JS_STEP_ABRUPT; }
        url_record_init(&rec);
        url_address = concolic_is(xhr_idl_arg(argc, argv, 1)) ? FETCH_ADDRESS_UNKNOWN : FETCH_ADDRESS_CONCRETE;
        /* An unknown argument is parsed from its example where the example parses. Otherwise its display shape
           is parsed, only to identify the request. */
        if (url_address == FETCH_ADDRESS_UNKNOWN) {
            JSValue ex = concolic_example(ctx, xhr_idl_arg(argc, argv, 1));

            if (JS_IsString(ex)) {
                const char *eu = JS_ToCString(ctx, ex);

                CHECK(eu != NULL, "XMLHttpRequest: OOM reading an address's example for §3.5.1 step 7");
                if (html_encoding_parse_url(ctx, eu, strlen(eu), &rec)) {
                    url_address = FETCH_ADDRESS_EXAMPLE;
                } else {
                    url_record_free(&rec);
                    url_record_init(&rec);
                }
                JS_FreeCString(ctx, eu);
            }
            JS_FreeValue(ctx, ex);
        }
        ok = url_address == FETCH_ADDRESS_EXAMPLE || html_encoding_parse_url(ctx, u, strlen(u), &rec);
        JS_FreeCString(ctx, u);
        if (!ok) {
            JS_FreeValue(ctx, mval);
            url_record_free(&rec);
            return JS_ThrowDOMException(ctx, "SyntaxError", "open() with a URL that cannot be parsed"), -1;
        }
        /* Step 7: an OMITTED async argument is true; an `undefined` one is not omitted, which is the legacy
           note §3.5.1 makes explicitly — so the count decides, never the value. */
        if (argc > 2) async = JS_ToBool(ctx, xhr_idl_arg(argc, argv, 2)) != 0;
        /* Step 8. Step 7 left both credentials undefined when `async` was omitted, and null and undefined set
           nothing. An unknown credential makes the URL a derivation over the address and both credentials
           (open_credentials_unknown). */
        {
            JSValueConst user = xhr_idl_arg(argc, argv, 3), pass = xhr_idl_arg(argc, argv, 4);
            if (rec.host.kind != URL_HOST_NULL) {
                if (concolic_is(user) || concolic_is(pass)) {
                    url_src = open_credentials_unknown(ctx, &rec, &url_address, xhr_idl_arg(argc, argv, 1),
                                                       user, pass);
                } else {
                    open_credential_set(ctx, &rec, URL_USERNAME, user);
                    open_credential_set(ctx, &rec, URL_PASSWORD, pass);
                }
            }
        }
        /* Step 9: a synchronous request on a Window may carry neither a timeout nor a response type. The
           response type is asked first, so a timeout that is unknown forks only where it decides. */
        if (!async && xhr_global_is_window(ctx)) {
            bool refused = d->response_type != RT_EMPTY;

            if (!refused) {
                r = xhr_timeout_nonzero(ctx, hdr, d->timeout, OPEN_TIMEOUT_OP, &refused);
                if (r) {
                    JS_FreeValue(ctx, mval);
                    JS_FreeValue(ctx, url_src);
                    url_record_free(&rec);
                    return r;
                }
            }
            if (refused) {
                JS_FreeValue(ctx, mval);
                JS_FreeValue(ctx, url_src);
                url_record_free(&rec);
                return JS_ThrowDOMException(ctx, "InvalidAccessError",
                                            "a synchronous open() with a timeout or a responseType set"), -1;
            }
        }
        /* Step 10: "Terminate this's fetch controller. A fetch can be ongoing at this point." Its response is
           never delivered, since the rendezvous leaves the register (engine_host_withdraw). */
        w = xhr_of_for_write(hdr->this_val);
        xhr_end_fetch(ctx, w, true);
        /* Step 11. */
        xhr_reset_request(ctx, hdr->this_val, w);
        xhr_set(ctx, hdr->this_val, w, &w->method, mval);
        {
            char *ser = url_serialize(&rec, false);
            xhr_set(ctx, hdr->this_val, w, &w->url, JS_NewString(ctx, ser ? ser : ""));
            free(ser);
        }
        /* Beside the serialization, for the @H surface (`url_src`), and only where the argument says more than
           its parse. */
        if (JS_IsUninitialized(url_src))
            url_src = concolic_is(xhr_idl_arg(argc, argv, 1)) ? JS_DupValue(ctx, xhr_idl_arg(argc, argv, 1))
                                                              : JS_NULL;
        xhr_set(ctx, hdr->this_val, w, &w->url_src, url_src);
        url_record_free(&rec);
        w->synchronous = async ? 0 : 1;
        w->url_address = url_address;
        /* Step 12: only a state that is not already opened fires. */
        if (w->state == XHR_OPENED) { *presult = JS_UNDEFINED; return 0; }
        w->state = XHR_OPENED;
        s->ev = event_new(ctx, "readystatechange", /*bubbles*/ false, /*cancelable*/ false);
        if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        STEP_GOTO(hdr->stage, OPEN_FIRE, &s->phase, NULL);
    }

    DCHECK(hdr->stage == OPEN_FIRE, "the open() machine resumed at a stage §3.5.1 does not have");
    r = event_target_fire_run(ctx, &s->phase, STEP_CB(s->cb), hdr->this_val, s->ev, JS_UNDEFINED, cb_result, NULL,
                              out_cb, out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    *presult = JS_UNDEFINED;
    return 0;
}

static const IdlStepDecl XHR_OPEN_DECL = {
    js_xhr_open_step, sizeof(JSXhrOpenState), js_xhr_open_visit, NULL,
    "XHR §3.5.1 open(method, url, async, username, password)", OPEN_STEPS_LABELS
};

#define XHR_SRH_STAGES(X) \
    X(XHR_SRH_RUN, "XHR §3.5.2 setRequestHeader() steps 1-6 (step 4's header-name test over an unknown name forks)")
enum { IDL_STEP_STAGE_BASE(XHR_SRH_STAGES) XHR_SRH_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const XHR_SRH_STEPS[] = { XHR_SRH_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void xhr_srh_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

/* Step 4 over an unknown name forks HEADER_NAME_OP (core/fetch/headers.h), real on the name's example, and the arm
   that passes combines under the name's display shape. Steps 1-3 read nothing a fork changes, so its re-entry
   runs them again to the same answer.
   Named residual. Not covered: step 5 over an unknown name reads the shape's bytes, so such a header is never a
   forbidden request-header. Next diff builds: an outcome fork over header_forbidden_request, real on the example.
   Absence shows as: no flow sends an XHR without a header whose name it wrote from unknown input. */
static int js_xhr_set_request_header_step(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                                          JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    const XhrData *d;
    const char *name, *value;
    char *norm;
    size_t norm_len = 0, name_len = 0, value_len = 0;
    char *lower;
    size_t i;
    bool name_decided = false;

    (void)state; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* this machine makes no request that delivers a value */
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(XHR_SRH_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);
    STEP_ARM(XHR_SRH_RUN);
    DCHECK(argc >= 2, "setRequestHeader() reached its body with fewer than the two arguments its IDL lists");
    d = xhr_receiver(ctx, hdr->this_val);
    if (!d) return JS_STEP_ABRUPT;
    if (d->state != XHR_OPENED) {
        JS_ThrowDOMException(ctx, "InvalidStateError", "setRequestHeader() before open()");
        return JS_STEP_ABRUPT;
    }
    if (d->send_invoked) {
        JS_ThrowDOMException(ctx, "InvalidStateError", "setRequestHeader() after send()");
        return JS_STEP_ABRUPT;
    }
    if (concolic_is(argv[0])) {
        int arm = 0, r = step_fork_run(ctx, hdr, argv[0], HEADER_NAME_OP, 2, header_name_real(ctx, argv[0]), &arm);

        if (r) return r;
        DCHECKF(arm == 0 || arm == 1, "setRequestHeader()'s header-name fork answered completion %d", arm);
        if (arm == 1) {
            JS_ThrowDOMException(ctx, "SyntaxError", "setRequestHeader() with a bad header name or value");
            return JS_STEP_ABRUPT;
        }
        name_decided = true;
    }
    name = xhr_arg_cstring(ctx, argv[0], &name_len);
    value = xhr_arg_cstring(ctx, argv[1], &value_len);
    if (!name || !value) {
        if (name) JS_FreeCString(ctx, name);
        if (value) JS_FreeCString(ctx, value);
        return JS_STEP_ABRUPT;
    }
    /* Steps 3-4 as Fetch §5.1 states them, through the one implementation of that grammar: normalize the
       value, then refuse a name that is not a token or a value that is not a header value. */
    norm = header_value_normalize_valid(value, value_len, &norm_len);
    JS_FreeCString(ctx, value);
    if ((!name_decided && !header_name_valid(name, name_len)) || !norm) {
        free(norm);
        JS_FreeCString(ctx, name);
        JS_ThrowDOMException(ctx, "SyntaxError", "setRequestHeader() with a bad header name or value");
        return JS_STEP_ABRUPT;
    }
    /* Step 5: a forbidden request-header is a silent no-op, never a throw — a page that sets `Host`
       defensively must keep working. */
    lower = lexbor_malloc(name_len + 1);
    CHECK(lower != NULL, "XMLHttpRequest: OOM lowercasing a header name");
    for (i = 0; i < name_len; i++)
        lower[i] = (name[i] >= 'A' && name[i] <= 'Z') ? (char)(name[i] - 'A' + 'a') : name[i];
    lower[name_len] = 0;
    if (!header_forbidden_request(lower, norm)) {
        HeaderUnknown unk = { NULL, NULL };
        char *ex = concolic_is(argv[1]) ? header_value_example(ctx, argv[1]) : NULL;

        if (concolic_is(argv[1])) { unk.root = concolic_root_c(argv[1]); unk.example = ex; }
        hl_combine(ctx, d->author_headers, name, norm, concolic_is(argv[1]) ? &unk : NULL);   /* step 6 */
        free(ex);
    }
    free(lower);
    free(norm);
    JS_FreeCString(ctx, name);
    return JS_STEP_DONE;
}

static const IdlStepDecl XHR_SRH_DECL = {
    js_xhr_set_request_header_step, 0, xhr_srh_visit, NULL, "XHR §3.5.2 setRequestHeader(name, value)", XHR_SRH_STEPS
};

static JSValue js_xhr_get_timeout(JSContext *ctx, JSValueConst this_val, int magic)
{
    const XhrData *d = xhr_receiver(ctx, this_val);
    (void)magic;
    if (!d) return JS_EXCEPTION;
    return JS_DupValue(ctx, d->timeout);
}

static JSValue js_xhr_set_timeout(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    XhrData *d = xhr_receiver_for_write(ctx, this_val);

    (void)magic;
    if (!d) return JS_EXCEPTION;
    if (xhr_global_is_window(ctx) && d->synchronous)
        return JS_ThrowDOMException(ctx, "InvalidAccessError", "timeout set on a synchronous XMLHttpRequest");
    /* The declaration has already converted the value to an `unsigned long`, so this runs none of the page's
       code: a Number, or the unknown the conversion derived, held as itself. */
    DCHECK(JS_IsNumber(val) || concolic_is(val),
           "XHR §3.5.3's setter was handed a value its `unsigned long` declaration did not convert");
    xhr_set(ctx, this_val, d, &d->timeout, JS_DupValue(ctx, val));
    return JS_UNDEFINED;
}

static JSValue js_xhr_get_with_credentials(JSContext *ctx, JSValueConst this_val, int magic)
{
    const XhrData *d = xhr_receiver(ctx, this_val);
    (void)magic;
    if (!d) return JS_EXCEPTION;
    return JS_NewBool(ctx, d->cross_origin_credentials);
}

static JSValue js_xhr_set_with_credentials(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    XhrData *d = xhr_receiver_for_write(ctx, this_val);

    (void)magic;
    if (!d) return JS_EXCEPTION;
    if (d->state != XHR_UNSENT && d->state != XHR_OPENED)
        return JS_ThrowDOMException(ctx, "InvalidStateError",
                                    "withCredentials set on an XMLHttpRequest past opened");
    if (d->send_invoked)
        return JS_ThrowDOMException(ctx, "InvalidStateError", "withCredentials set after send()");
    d->cross_origin_credentials = JS_ToBool(ctx, val) ? 1 : 0;
    return JS_UNDEFINED;
}

static JSValue js_xhr_get_upload(JSContext *ctx, JSValueConst this_val, int magic)
{
    const XhrData *d = xhr_receiver(ctx, this_val);
    (void)magic;
    if (!d) return JS_EXCEPTION;
    return JS_DupValue(ctx, d->upload);
}

/* §3.6.1's responseURL getter. xhr_take_reply stores the serialization without its fragment, and
   xhr_reset_response the empty string. */
static JSValue js_xhr_get_response_url(JSContext *ctx, JSValueConst this_val, int magic)
{
    const XhrData *d = xhr_receiver(ctx, this_val);
    (void)magic;
    if (!d) return JS_EXCEPTION;
    return JS_DupValue(ctx, d->response_url);
}

static JSValue js_xhr_get_status(JSContext *ctx, JSValueConst this_val, int magic)
{
    const XhrData *d = xhr_receiver(ctx, this_val);
    (void)magic;
    if (!d) return JS_EXCEPTION;
    return JS_NewInt32(ctx, d->network_error ? 0 : d->status);
}

static JSValue js_xhr_get_status_text(JSContext *ctx, JSValueConst this_val, int magic)
{
    const XhrData *d = xhr_receiver(ctx, this_val);
    (void)magic;
    if (!d) return JS_EXCEPTION;
    return d->network_error ? JS_NewString(ctx, "") : JS_DupValue(ctx, d->status_text);
}

static JSValue js_xhr_get_response_header(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                          int magic)
{
    const XhrData *d = xhr_receiver(ctx, this_val);
    const char *name;
    char *got;
    JSValue out;

    (void)magic;
    if (!d) return JS_EXCEPTION;
    name = argc > 0 ? JS_ToCString(ctx, argv[0]) : NULL;
    if (!name) return JS_EXCEPTION;
    got = hl_get(ctx, d->response_headers, name);
    JS_FreeCString(ctx, name);
    out = got ? JS_NewString(ctx, got) : JS_NULL;
    free(got);
    return out;
}

/* §3.6.5's "legacy-uppercased-byte less than": compare the BYTE-UPPERCASED names. */
static int hl_legacy_cmp(const char *a, const char *b)
{
    for (; *a && *b; a++, b++) {
        unsigned char x = (unsigned char)((*a >= 'a' && *a <= 'z') ? *a - 'a' + 'A' : *a);
        unsigned char y = (unsigned char)((*b >= 'a' && *b <= 'z') ? *b - 'a' + 'A' : *b);
        if (x != y) return x < y ? -1 : 1;
    }
    return *a ? 1 : (*b ? -1 : 0);
}

static JSValue js_xhr_get_all_response_headers(JSContext *ctx, JSValueConst this_val, int argc,
                                               JSValueConst *argv, int magic)
{
    const XhrData *d = xhr_receiver(ctx, this_val);
    uint32_t n, i;
    char **names = NULL;
    int nn = 0, k;
    char *out = NULL;
    size_t len = 0;
    JSValue res;

    (void)argc; (void)argv; (void)magic;
    if (!d) return JS_EXCEPTION;
    n = hl_len(ctx, d->response_headers);
    /* "sort and combine": one entry per distinct name, values joined by ", ", then sorted by the
       legacy-uppercased comparison. The distinct names first. */
    names = lexbor_calloc(n ? n : 1, sizeof *names);
    CHECK(names != NULL, "XMLHttpRequest: OOM listing the response header names");
    for (i = 0; i < n; i++) {
        JSValue pair = JS_GetPropertyUint32(ctx, d->response_headers, i);
        JSValue nv = JS_GetPropertyUint32(ctx, pair, 0);
        const char *nm = JS_ToCString(ctx, nv);
        if (nm) {
            for (k = 0; k < nn; k++) if (header_name_match(names[k], nm)) break;
            if (k == nn) {
                names[nn] = reclaim_strdup(nm);
                CHECK(names[nn] != NULL, "XMLHttpRequest: OOM copying a response header name");
                nn++;
            }
            JS_FreeCString(ctx, nm);
        }
        JS_FreeValue(ctx, nv);
        JS_FreeValue(ctx, pair);
    }
    for (k = 1; k < nn; k++) {   /* insertion sort: a header list is short and this keeps the order stable */
        char *cur = names[k];
        int j = k - 1;
        while (j >= 0 && hl_legacy_cmp(names[j], cur) > 0) { names[j + 1] = names[j]; j--; }
        names[j + 1] = cur;
    }
    for (k = 0; k < nn; k++) {
        char *v = hl_get(ctx, d->response_headers, names[k]);
        size_t add = strlen(names[k]) + 2 + (v ? strlen(v) : 0) + 2;
        char *g = lexbor_realloc(out, len + add + 1);
        CHECK(g != NULL, "XMLHttpRequest: OOM building getAllResponseHeaders()");
        out = g;
        len += (size_t)sprintf(out + len, "%s: %s\r\n", names[k], v ? v : "");
        free(v);
        free(names[k]);
    }
    free(names);
    res = JS_NewStringLen(ctx, out ? out : "", len);
    free(out);
    return res;
}

static JSValue js_xhr_override_mime_type(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                         int magic)
{
    XhrData *d = xhr_receiver_for_write(ctx, this_val);
    const char *mime;
    MimeType m;
    char *ser;

    (void)magic;
    if (!d) return JS_EXCEPTION;
    if (d->state == XHR_LOADING || d->state == XHR_DONE)
        return JS_ThrowDOMException(ctx, "InvalidStateError", "overrideMimeType() while loading or done");
    mime = argc > 0 ? JS_ToCString(ctx, argv[0]) : NULL;
    if (!mime) return JS_EXCEPTION;
    /* Steps 2-3: the parsed argument, or application/octet-stream when it does not parse, held as its
       serialization. */
    if (!mime_type_parse(&m, mime, strlen(mime)))
        xhr_mime_literal(&m, "application/octet-stream");
    ser = mime_type_serialize(&m);
    xhr_set(ctx, this_val, d, &d->override_mime, JS_NewString(ctx, ser));
    free(ser);
    mime_type_free(&m);
    JS_FreeCString(ctx, mime);
    return JS_UNDEFINED;
}

static JSValue js_xhr_get_response_type(JSContext *ctx, JSValueConst this_val, int magic)
{
    const XhrData *d = xhr_receiver(ctx, this_val);
    (void)magic;
    if (!d) return JS_EXCEPTION;
    return JS_NewString(ctx, RT_NAME[d->response_type]);
}

static JSValue js_xhr_set_response_type(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    XhrData *d = xhr_receiver_for_write(ctx, this_val);
    const char *s;
    int k, found = -1;

    (void)magic;
    if (!d) return JS_EXCEPTION;
    /* Declared IDL_ENUM, so the conversion has already ignored a value outside the enumeration (Web IDL §3.7.6)
       and forked an unknown over its values; the body sees one of RT_NAME. */
    s = JS_ToCString(ctx, val);
    if (!s) return JS_EXCEPTION;
    for (k = 0; RT_NAME[k]; k++)
        if (!strcmp(RT_NAME[k], s)) { found = k; break; }
    JS_FreeCString(ctx, s);
    DCHECK(found >= 0, "the responseType setter's body was handed a value outside XMLHttpRequestResponseType — "
                       "the IDL_ENUM conversion ignores such a value before the body runs");
    /* Step 1: "document" is ignored outside a Window. */
    if (found == RT_DOCUMENT && !xhr_global_is_window(ctx)) return JS_UNDEFINED;
    if (d->state == XHR_LOADING || d->state == XHR_DONE)
        return JS_ThrowDOMException(ctx, "InvalidStateError", "responseType set while loading or done");
    if (xhr_global_is_window(ctx) && d->synchronous)
        return JS_ThrowDOMException(ctx, "InvalidAccessError",
                                    "responseType set on a synchronous XMLHttpRequest");
    d->response_type = (uint8_t)found;
    return JS_UNDEFINED;
}

/* §3.6.9 and §3.6.10's text, and §3.6.9's parsed JSON, are the reply's content, so the page gets an unknown
   whose example is the bytes the server sent: a field read gives the value, and a branch on it still forks. The
   arraybuffer, blob and document arms return a container the page constructs from, so they are not wrapped.
   `value` is consumed. The source is named by core/fetch/reply_source.h, as fetch()'s is. */
static JSValue xhr_reply_content(JSContext *ctx, const XhrData *d, unsigned types, JSValue value)
{
    const char *url;
    size_t ulen = 0;
    char *src, *shape;
    size_t n;
    JSValue r;

    /* Bytes a serve act wrote are the attacker-server source's delivered value already; naming them after the
       address would file the attacker's bytes as application state. */
    if (JS_IsException(value) || !concolic_is_exploring() || d->attacker_served)
        return value;
    /* §3.6.9 caches the json arm's result, so an unknown arriving here has already been wrapped. */
    DCHECK(!concolic_is(value),
           "an XMLHttpRequest response value reached the provenance question already carrying one — two doors "
           "have wrapped one read, and the value would report a derivation the run never performed");
    DCHECK(JS_IsString(d->response_url),
           "an XMLHttpRequest's response URL is not a string — §3.6.1 The responseURL getter returns a "
           "USVString and this record spells one at every write, so a non-string here is a write that did not");
    url = JS_ToCStringLen(ctx, &ulen, d->response_url);
    CHECK(url != NULL, "XMLHttpRequest: OOM reading the address a reply came from");
    src = reply_source_name(url, ulen);
    JS_FreeCString(ctx, url);
    /* Every byte this object holds came through xhr_take_reply, which writes the address with it, and neither
       reader gets here for a network error. */
    DCHECK(src != NULL,
           "an XMLHttpRequest reached §3.6.9/§3.6.10 with received bytes and no address — xhr_take_reply "
           "writes the received bytes and the response's URL together, so bytes without an address are that "
           "write having happened by halves");
    if (!src)
        return value;
    reply_source_declare(src);   /* received bytes are the server's: a precondition */
    n = strlen(src) + 3;
    shape = (char *)lexbor_malloc(n);
    CHECK(shape != NULL, "XMLHttpRequest: OOM spelling the provenance of a reply");
    snprintf(shape, n, "{%s}", src);   /* in braces, the shape of a declared source */
    /* concolic_new rather than concolic_source_wrap: the attacker did not author a server's reply, and the wrap
       counts an attacker source read. */
    r = concolic_new(ctx, shape, src, CONCOLIC_WHOSE_WORLD, types, value);   /* consumes `value` as the example */
    /* The text arms make a String and the json arm a ParseJSON value, whatever the reply sends. A pin answers
       the bytes themselves, whose reads are real. */
    if (concolic_is(r))
        concolic_mark_json_value(r);
    free(shape);
    free(src);
    return r;
}

/* §3.6.6 "get a text response" from step 2: the received bytes decoded with the final encoding, UTF-8 by
   default. A plain string and never an unknown, because xhr_take_reply compiles it as a program. */
static JSValue xhr_decode_text(JSContext *ctx, const XhrData *d)
{
    const uint8_t *bytes;
    size_t len = 0;
    int enc;
    EncDecoder *dec;
    JSValue out;

    if (d->network_error) return JS_NewString(ctx, "");
    bytes = fetch_body_bytes(ctx, d->received, &len);
    enc = xhr_final_encoding(ctx, d);
    if (enc < 0) enc = encoding_lookup("utf-8", 5);
    dec = enc_decoder_new(enc, /*fatal*/ false, /*ignore_bom*/ false);
    CHECK(dec != NULL, "XMLHttpRequest: OOM building the response decoder");
    out = enc_decoder_decode(ctx, dec, bytes, len, /*stream*/ false);
    enc_decoder_free(dec);
    return out;
}

/* "Get a text response" as the value a page reads, for §3.6.9's text arm and §3.6.10. */
static JSValue xhr_text_response(JSContext *ctx, const XhrData *d)
{
    /* Step 1: a null body is the empty string. No server sent it, so it is not wrapped. */
    if (d->network_error) return JS_NewString(ctx, "");
    /* Step 5 returns the result of decode, a String whatever bytes the server sends. */
    return xhr_reply_content(ctx, d, idl_member_types("XMLHttpRequest", "responseText"), xhr_decode_text(ctx, d));
}

/* §3.6.6 "set a document response". The document has no browsing context, which is what disables scripting in it. */
static void xhr_set_document_response(JSContext *ctx, JSValueConst self, const XhrData *d)
{
    MimeType final_mime;
    char *content_type;
    const uint8_t *bytes;
    size_t len = 0, text_n = 0;
    lxb_html_document_t *dom;
    const char *url;
    char *text;
    int charset;

    if (d->network_error) return;                        /* step 1: a null body */
    xhr_final_mime(ctx, d, &final_mime);                 /* step 2 */
    if (!mime_type_is_html(&final_mime) && !mime_type_is_xml(&final_mime)) {                     /* step 3 */
        mime_type_free(&final_mime);
        return;
    }
    if (d->response_type == RT_EMPTY && mime_type_is_html(&final_mime)) {                        /* step 4 */
        mime_type_free(&final_mime);
        return;
    }
    if (!mime_type_is_html(&final_mime)) {
        /* Step 6's XML arm. A failed parse returns null, so the report and the partial tree are discarded. */
        XmlParseReport report;
        lxb_dom_node_t *xroot;
        content_type = mime_type_essence(&final_mime);
        mime_type_free(&final_mime);
        bytes = fetch_body_bytes(ctx, d->received, &len);
        dom = dom_document_create();
        CHECK(dom != NULL, "XMLHttpRequest: OOM building the response document");
        xroot = lxb_dom_interface_node(dom);
        /* flow-private: this operation made the document */
        if (!xml_parse_document(lxb_dom_interface_document(dom), xroot, DOM_PARSE_ROOT_PRIVATE,
                                (const char *)bytes, len, &report)) {
            free(content_type);
            /* Its nodes come from the agent's heap, so dom_document_destroy and never lexbor's own destroy. */
            dom_document_destroy(dom);
            return;                                                                             /* null */
        }
        url = JS_ToCString(ctx, d->response_url);
        /* Steps 8-11. The document keeps DOM §4.5's type `xml` and implements Document: this standard never
           names XMLDocument. */
        xhr_set_w(ctx, self, response_object,
                document_new(ctx, dom, url ? url : "", DOCUMENT_IFACE_DOCUMENT,
                             document_kind(/*is_xml*/true, content_type)));
        if (url) JS_FreeCString(ctx, url);
        free(content_type);
        return;
    }
    /* Step 10. A document's content type is an essence, without parameters. */
    content_type = mime_type_essence(&final_mime);
    mime_type_free(&final_mime);
    bytes = fetch_body_bytes(ctx, d->received, &len);
    dom = dom_document_create();
    CHECK(dom != NULL, "XMLHttpRequest: OOM building the response document");
    /* Step 5.1-5.3's charset: the final encoding, then the meta prescan of the first 1024 bytes, then UTF-8. A byte
       order mark overrides it for the text and for the document's encoding both (Encoding §6.1 "Legacy hooks for
       standards" decode; Chrome 159.0.8154.112 answers characterSet "UTF-8" for a UTF-8 BOM under a windows-1252
       label). */
    charset = encoding_bom_sniff((const char *)bytes, len);
    if (charset < 0) charset = xhr_final_encoding(ctx, d);
    if (charset < 0) charset = html_prescan_byte_stream((const char *)bytes, len < 1024 ? len : 1024);
    if (charset < 0) charset = encoding_utf8();
    text = encoding_decode((const char *)bytes, len, charset, &text_n);
    CHECK(text != NULL, "XMLHttpRequest: OOM decoding the response document");
    /* flow-private: this operation made the document */
    CHECK(html_parse_document(dom, DOM_PARSE_ROOT_PRIVATE, HTML_SCRIPTING_DISABLED, (const lxb_char_t *)text, text_n) == LXB_STATUS_OK,
          "XMLHttpRequest: the response document could not be parsed");
    free(text);
    url = JS_ToCString(ctx, d->response_url);
    /* Steps 8-11. §3.6.6 flags this document as an HTML document, which its content type cannot say. */
    xhr_set_w(ctx, self, response_object,
            document_new(ctx, dom, url ? url : "", DOCUMENT_IFACE_DOCUMENT,
                         document_kind(/*is_xml*/false, content_type)));
    document_set_encoding_of(ctx, lxb_dom_interface_document(dom), charset);   /* step 8 */
    if (url) JS_FreeCString(ctx, url);
    free(content_type);
}

/* §3.6.9 the response getter, a step getter because the "document" and "json" arms parse, which is work of
   the page's size and must be able to yield. */
#define RESPONSE_STAGES(X) \
    X(RESPONSE_BUILD, "XHR §3.6.9 the response getter steps 1-6 (the text arm, or building the response " \
                      "object for arraybuffer/blob/document)") \
    X(RESPONSE_JSON,  "XHR §3.6.9 the response getter step 7 (parse JSON from bytes on this's received bytes, " \
                      "Infra §6's call of %JSON.parse%)")
enum { IDL_STEP_STAGE_BASE(RESPONSE_STAGES) RESPONSE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const RESPONSE_STEPS[] = { RESPONSE_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint8_t started;
    uint8_t phase;     /* the %JSON.parse% call's own cursor */
    JSValue text;      /* step 7's decoded bytes, the call's argument (owned) */
    JSValue cb[3];     /* the call request buffer: [this, %JSON.parse%, text] */
} JSXhrResponseState;

static void js_xhr_response_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSXhrResponseState *s = st;
    int k;

    /* The block is zeroed, and a zeroed JSValue is not JS_UNDEFINED: nothing is owned before step 7 starts. */
    if (!s->started) return;
    v->val(ctx, &s->text);
    for (k = 0; k < 3; k++) v->val(ctx, &s->cb[k]);
}

static int js_xhr_response_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSXhrResponseState *s = st;
    const XhrData *d;

    (void)argc; (void)argv;
    DCHECK(hdr->stage == RESPONSE_BUILD || hdr->stage == RESPONSE_JSON,
           "the response getter resumed at a stage §3.6.9 does not have");
    d = xhr_receiver(ctx, hdr->this_val);
    if (!d) { JS_FreeValue(ctx, cb_result); return JS_STEP_ABRUPT; }
    if (hdr->stage == RESPONSE_JSON) goto json;
    JS_FreeValue(ctx, cb_result);
    cb_result = JS_UNDEFINED;
    /* Step 1: the text arms answer while loading too. */
    if (d->response_type == RT_EMPTY || d->response_type == RT_TEXT) {
        if (d->state != XHR_LOADING && d->state != XHR_DONE) { *presult = JS_NewString(ctx, ""); return 0; }
        *presult = xhr_text_response(ctx, d);
        return JS_IsException(*presult) ? JS_STEP_ABRUPT : 0;
    }
    if (d->state != XHR_DONE) { *presult = JS_NULL; return 0; }                  /* step 2 */
    if (d->response_object_failure) { *presult = JS_NULL; return 0; }            /* step 3 */
    if (!JS_IsNull(d->response_object)) {                                        /* step 4 */
        *presult = JS_DupValue(ctx, d->response_object);
        return 0;
    }
    if (d->response_type == RT_ARRAYBUFFER) {                                    /* step 5 */
        size_t len = 0;
        const uint8_t *bytes = fetch_body_bytes(ctx, d->received, &len);
        JSValue buf;
        /* Step 5 makes a new ArrayBuffer the page may detach, so this copies. */
        buf = JS_NewArrayBufferCopy(ctx, bytes, len);
        if (JS_IsException(buf)) {
            /* "If this throws an exception, then set this's response object to failure and return null." */
            JS_FreeValue(ctx, JS_GetException(ctx));
            xhr_of_for_write(hdr->this_val)->response_object_failure = 1;
            *presult = JS_NULL;
            return 0;
        }
        xhr_set_w(ctx, hdr->this_val, response_object, buf);
    } else if (d->response_type == RT_BLOB) {
        size_t len = 0;
        const uint8_t *bytes = fetch_body_bytes(ctx, d->received, &len);
        /* Step 6: a Blob's type is the final MIME type's serialization, parameters included. */
        MimeType m;
        char *type;
        xhr_final_mime(ctx, d, &m);
        type = mime_type_serialize(&m);
        mime_type_free(&m);
        xhr_set_w(ctx, hdr->this_val, response_object, blob_new(ctx, (const char *)bytes, len, type));
        free(type);
    } else if (d->response_type == RT_DOCUMENT) {
        xhr_set_document_response(ctx, hdr->this_val, d);
    } else {
        size_t len = 0;
        const uint8_t *bytes;

        DCHECK(d->response_type == RT_JSON, "the response getter reached an arm §3.6.9 does not have");
        if (d->network_error) { *presult = JS_NULL; return 0; }
        bytes = fetch_body_bytes(ctx, d->received, &len);
        /* Step 7's "parse JSON from bytes", which is Infra §6's two steps: the UTF-8 decode, which turns a
           malformed sequence into the U+FFFD the parser sees, then %JSON.parse% over that string, called as a
           request so the parse rests at the quantum. */
        s->started = 1;
        s->phase = 0;
        for (int k = 0; k < 3; k++) s->cb[k] = JS_UNDEFINED;
        /* The decoded String is the reply's one source, the value responseText mints over the same address,
           so the parse runs over that unknown and the record it caches is derived from it. */
        s->text = xhr_reply_content(ctx, d, CONCOLIC_TYF_STRING, infra_json_bytes_string(ctx, bytes, len));
        if (JS_IsException(s->text)) { s->text = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        hdr->stage = RESPONSE_JSON;
        goto json;
    }
    *presult = JS_DupValue(ctx, d->response_object);
    return 0;

json:
    {
        JSValue fn = infra_json_parse_fn(ctx), parsed;
        int r = step_call_run(ctx, &s->phase, s->cb, 3, fn, JS_UNDEFINED, 1, (JSValueConst *)&s->text,
                              cb_result, &parsed, out_cb, out_argc);

        JS_FreeValue(ctx, fn);
        if (r > 0) return r;
        JS_FreeValue(ctx, s->text);
        s->text = JS_UNDEFINED;
        /* "If that threw an exception, then return null", with the response object left unset. */
        if (JS_IsException(parsed)) {
            JS_FreeValue(ctx, JS_GetException(ctx));
            *presult = JS_NULL;
            return 0;
        }
        /* Step 4 answers with this from now on, so `xhr.response === xhr.response`. */
        xhr_set_w(ctx, hdr->this_val, response_object, parsed);
        *presult = JS_DupValue(ctx, d->response_object);
        return 0;
    }
}

static const IdlStepDecl XHR_RESPONSE_DECL = {
    js_xhr_response_step, sizeof(JSXhrResponseState), js_xhr_response_visit, NULL,
    "XHR §3.6.9 the response getter", RESPONSE_STEPS,
    .catches_abrupt = 1   /* step 7's "If that threw an exception, then return null" */
};

/* §3.6.10 responseText. */
static JSValue js_xhr_get_response_text(JSContext *ctx, JSValueConst this_val, int magic)
{
    const XhrData *d = xhr_receiver(ctx, this_val);

    (void)magic;
    if (!d) return JS_EXCEPTION;
    if (d->response_type != RT_EMPTY && d->response_type != RT_TEXT)
        return JS_ThrowDOMException(ctx, "InvalidStateError",
                                    "responseText read with a responseType that is not '' or 'text'");
    if (d->state != XHR_LOADING && d->state != XHR_DONE)
        return JS_NewString(ctx, "");
    return xhr_text_response(ctx, d);
}

/* §3.6.11 responseXML, a step getter because it parses. */
#define RESPONSE_XML_STAGES(X) \
    X(RESPONSE_XML_BUILD, "XHR §3.6.11 the responseXML getter steps 1-6 (set a document response for this, " \
                          "then return this's response object)")
enum { IDL_STEP_STAGE_BASE(RESPONSE_XML_STAGES) RESPONSE_XML_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const RESPONSE_XML_STEPS[] = { RESPONSE_XML_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { int unused; } JSXhrResponseXmlState;
static void js_xhr_response_xml_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    (void)ctx; (void)st; (void)v;
}

static int js_xhr_response_xml_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                                    JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    const XhrData *d;

    (void)st; (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == RESPONSE_XML_BUILD, "the responseXML getter resumed at a stage §3.6.11 does not have");
    d = xhr_receiver(ctx, hdr->this_val);
    if (!d) return JS_STEP_ABRUPT;
    if (d->response_type != RT_EMPTY && d->response_type != RT_DOCUMENT)
        return JS_ThrowDOMException(ctx, "InvalidStateError",
                                    "responseXML read with a responseType that is not '' or 'document'"), -1;
    if (d->state != XHR_DONE) { *presult = JS_NULL; return 0; }
    DCHECK(!d->response_object_failure, "responseXML was read on an object whose response object is failure — "
                                        "§3.6.11 asserts that cannot happen, and only the arraybuffer arm sets "
                                        "it");
    if (JS_IsNull(d->response_object)) xhr_set_document_response(ctx, hdr->this_val, d);
    *presult = JS_DupValue(ctx, d->response_object);
    return 0;
}

static const IdlStepDecl XHR_RESPONSE_XML_DECL = {
    js_xhr_response_xml_step, sizeof(JSXhrResponseXmlState), js_xhr_response_xml_visit, NULL,
    "XHR §3.6.11 the responseXML getter", RESPONSE_XML_STEPS
};

/* The fetch and response lifecycle: placing the request, the wait, processResponse, handle response
   end-of-body, handle errors and the request error steps. One step closure over [xhr, mode, event], so the
   event order is written once.
   - XHR_MODE_FETCH: send() calls it. Synchronous, the flow blocks inside the call; asynchronous, it places the
     request and ends.
   - XHR_MODE_RESPONSE: the task that delivers an asynchronous send's answer (engine_host_request_async), Fetch
     §4.1 "Main fetch"'s processResponse on the networking task source.
   - XHR_MODE_ERROR: abort() calls it, since §3.5.7 step 2 runs §3.5.6's request error steps.
   - XHR_MODE_TIMEOUT: §3.5.6's timeout fired for an asynchronous send, which ends in the same steps with
     `timeout`. */
enum { XHR_MODE_FETCH = 0, XHR_MODE_ERROR, XHR_MODE_RESPONSE, XHR_MODE_TIMEOUT };
static JSValue xhr_run_closure(JSContext *ctx, JSValueConst xhr, int mode, int which);
enum { XHR_CD_OBJECT = 0, XHR_CD_MODE, XHR_CD_EVENT };

#define RUN_STAGES(X) \
    X(XR_FETCH,     "XHR §3.5.6 send() step 5's \"fetching req\" (place the request with the trusted zone, " \
                    "which SECURITY.md makes the only holder of network policy)") \
    X(XR_TIMEOUT,   "XHR §3.5.6 send()'s asynchronous wait, \"this's timeout is not 0\" (arm the timeout on " \
                    "HTML §8.7's timer source)") \
    X(XR_WAIT,      "XHR §3.5.6 send() step 5's \"Pause until either processedResponse is true or …\" (a " \
                    "synchronous send's flow is blocked on the host's answer; an asynchronous send's response " \
                    "arrives here already taken)") \
    X(XR_RESPONSE,  "XHR §3.5.6 send() step 5's processResponse steps 1-4 (set this's response, handle " \
                    "errors, set the state to headers received)") \
    X(XR_RSC_HEADERS, "XHR §3.5.6 send() step 5's processResponse steps 5-7 (fire an event named " \
                      "readystatechange at this, return if a listener left headers received, and return " \
                      "through handle response end-of-body when the response's body is null)") \
    X(XR_LOADING,   "XHR §3.5.6 send() step 5's processBodyChunk steps 1-3 (append the bytes to this's " \
                    "received bytes, return unless roughly 50ms have passed since these steps were last " \
                    "invoked, and set the state to loading)") \
    X(XR_RSC_LOADING, "XHR §3.5.6 send() step 5's processBodyChunk step 4 (fire an event named " \
                      "readystatechange at this)") \
    X(XR_PROGRESS,  "XHR §3.5.6 send() step 5's processBodyChunk step 5 (fire a progress event named " \
                    "progress at this)") \
    X(XR_UPLOAD_PROGRESS, "XHR §3.5.6 send() step 5's processRequestEndOfBody step 3 (fire a progress event " \
                          "named progress at this's upload object)") \
    X(XR_UPLOAD_LOAD, "XHR §3.5.6 send() step 5's processRequestEndOfBody step 4 (fire a progress event " \
                      "named load at this's upload object)") \
    X(XR_UPLOAD_LOADEND, "XHR §3.5.6 send() step 5's processRequestEndOfBody step 5 (fire a progress event " \
                         "named loadend at this's upload object)") \
    X(XR_EOB_BEGIN, "XHR §3.5.6 handle response end-of-body steps 1-5 (handle errors, return on a network " \
                    "error, and compute transmitted and length from the RESPONSE)") \
    X(XR_EOB_PROGRESS, "XHR §3.5.6 handle response end-of-body step 6 (fire a progress event named progress " \
                       "at xhr with transmitted and length — the step is conditioned on xhr's synchronous " \
                       "being false, which XR_EOB_BEGIN honours by routing a synchronous object past it)") \
    X(XR_EOB_RSC,   "XHR §3.5.6 handle response end-of-body steps 7-9 (state done, send() invoked false, " \
                    "fire an event named readystatechange at xhr)") \
    X(XR_EOB_LOAD,  "XHR §3.5.6 handle response end-of-body step 10 (fire a progress event named load at xhr)") \
    X(XR_EOB_LOADEND, "XHR §3.5.6 handle response end-of-body step 11 (fire a progress event named loadend " \
                      "at xhr)") \
    X(XR_ERR_BEGIN, "XHR §3.5.6 the request error steps steps 1-4 (state done, send() invoked false, response " \
                    "a network error, and — when synchronous — throw the exception)") \
    X(XR_ERR_RSC,   "XHR §3.5.6 the request error steps step 5 (fire an event named readystatechange at xhr)") \
    X(XR_ERR_UP_EV, "XHR §3.5.6 the request error steps step 6.2.1 (fire a progress event named event at " \
                    "xhr's upload object with 0 and 0)") \
    X(XR_ERR_UP_END, "XHR §3.5.6 the request error steps step 6.2.2 (fire a progress event named loadend at " \
                     "xhr's upload object with 0 and 0)") \
    X(XR_ERR_EV,    "XHR §3.5.6 the request error steps step 7 (fire a progress event named event at xhr with " \
                    "0 and 0)") \
    X(XR_ERR_END,   "XHR §3.5.6 the request error steps step 8 (fire a progress event named loadend at xhr " \
                    "with 0 and 0)")
enum { RUN_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const js_xhr_run_steps[] = { RUN_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;      /* first: the driver writes the def and the operand bounds through it */
    uint32_t  req;      /* the outstanding host request, or 0 */
    uint8_t   phase;    /* the dispatch request's own phase */
    JSValue   ev;       /* the event in flight (owned) */
    EventFireCb   cb;    /* the dispatch's request buffer */
    double    transmitted, length;
    /* The request error, decided once at XR_ERR_BEGIN: the request error steps clear send() invoked, which
       handle errors reads, so asking again would answer differently. */
    uint8_t   which;
} JSXhrRunState;

static void js_xhr_run_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSXhrRunState *s = st;
    int i;
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, i) v->val(ctx, &s->cb[i]);
}

/* Fire one event at `target`, minting it first. Returns >0 (the caller returns it), 0 when it has been
   dispatched, or -1. `progress` decides which interface §3.7's table names for that event. */
static int xhr_fire_run(JSContext *ctx, JSXhrRunState *s, JSValueConst target, const char *type,
                        bool progress, JSValue in, JSValue **out_cb, int *out_argc)
{
    int r;

    if (JS_IsUndefined(s->ev)) {
        s->ev = progress ? progress_event_new(ctx, type, s->transmitted, s->length)
                         : event_new(ctx, type, /*bubbles*/ false, /*cancelable*/ false);
        if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return -1; }
    }
    r = event_target_fire_run(ctx, &s->phase, STEP_CB(s->cb), target, s->ev, JS_UNDEFINED, in, NULL, out_cb, out_argc);
    if (r > 0) return r;
    /* §2.9 leaves `target` and the dispatch flag on the event, so the next fire gets its own. */
    JS_FreeValue(ctx, s->ev);
    s->ev = JS_UNDEFINED;
    return r;
}

/* Fetch §3.4 `Content-Length` header's "extract a length from a header list", which XHR §3.5.6 The send()
   method runs over "this's response's header list": `Content-Length`, or 0 when it is not an integer. */
static double xhr_response_length(JSContext *ctx, const XhrData *d)
{
    char *v = hl_get(ctx, d->response_headers, "content-length");
    double n = 0;
    char *end = NULL;

    if (!v) return 0;
    n = strtod(v, &end);
    if (end == v || (end && *end) || !(n >= 0)) n = 0;
    free(v);
    return n;
}

/* Fetch §4.1 "Main fetch"'s "request's method is `HEAD` or `CONNECT`" test for a null body, on the uppercase
   spelling §3.5.1 normalized to. open() refuses CONNECT, and an unknown method never has a response, because
   xhr_main_fetch_local answers it with a network error. */
static int xhr_method_nulls_body(JSContext *ctx, const XhrData *d)
{
    const char *m;
    int null_body;

    DCHECK(!concolic_is(d->method),
           "an XMLHttpRequest reached Fetch §4.1 \"Main fetch\"'s null-body test with a method that is "
           "UNKNOWN EXTERNAL INPUT — such a request is answered inside this agent by xhr_main_fetch_local, "
           "which returns before any reply is taken, so §3's initial network error still stands and "
           "processResponse step 3 has already left for the request error steps. An arrival here is a route "
           "that skipped that refusal, and the coercion below would run the page's toString from a C "
           "activation with no flow base under it");
    DCHECK(JS_IsString(d->method),
           "an XMLHttpRequest was asked whether its method nulls the response's body before §3.5.1 \"The "
           "open() method\" had put a normalized method on the object — every other reader of this field "
           "asserts the same pair, and a value that is neither a string nor concolic is this file's own "
           "bookkeeping broken rather than anything a page said");
    m = JS_ToCString(ctx, d->method);
    CHECK(m != NULL, "XMLHttpRequest: OOM reading the request method back for Fetch §4.1 \"Main fetch\"'s "
                     "null-body test — a method this engine cannot read is one that test has no answer for");
    null_body = !strcmp(m, "HEAD");
    JS_FreeCString(ctx, m);
    return null_body;
}

/* §3.5.6 "handle errors": which request error the response calls for, or 0 for none. */
enum { XHR_ERR_NONE = 0, XHR_ERR_TIMEOUT, XHR_ERR_ABORT, XHR_ERR_NETWORK };
static int xhr_handle_errors(const XhrData *d)
{
    if (!d->send_invoked) return XHR_ERR_NONE;
    if (d->timed_out) return XHR_ERR_TIMEOUT;
    if (d->aborted) return XHR_ERR_ABORT;
    if (d->network_error) return XHR_ERR_NETWORK;
    return XHR_ERR_NONE;
}

static const char *const XHR_ERR_EVENT[] = { NULL, "timeout", "abort", "error" };
static const char *const XHR_ERR_EXC[] = { NULL, "TimeoutError", "AbortError", "NetworkError" };

/* Asserted and never defaulted: a missing grade would read as 0, the strongest. */
static int xhr_request_prov(const XhrData *d)
{
    DCHECKF(d->request_prov >= 0,
            "an XMLHttpRequest was asked what its request is evidence of before §3.5.6 \"The send() method\" "
            "step 6 composed one — every reader of this field runs at or after that step, so a -1 here is a "
            "route that reached the network, the @H surface or a reply without passing it. request_prov=%d",
            (int)d->request_prov);
    return d->request_prov;
}

/* Asserted because a missing mark would read as 0, `unpinned`, and let the zone send the request. */
static int xhr_request_pinned(const XhrData *d)
{
    DCHECKF(d->request_pinned >= 0,
            "an XMLHttpRequest was asked whether its address may rest on a witness this engine chose before "
            "XHR §3.5.6 \"The send() method\" step 6 composed a request — the mark is taken on the same line "
            "as the grade beside it, so a -1 here is a route that reached the trusted zone without passing "
            "it. request_pinned=%d",
            (int)d->request_pinned);
    return d->request_pinned;
}

static int xhr_request_driven(const XhrData *d)
{
    DCHECKF(d->request_driven >= 0,
            "an XMLHttpRequest was asked whose act its request is before XHR §3.5.6 \"The send() method\" step 6 "
            "composed one. request_driven=%d", (int)d->request_driven);
    return d->request_driven;
}

/* Takes the host's reply onto the record. A null or absent one leaves the response a network error. */
static void xhr_take_reply(JSContext *ctx, JSValueConst self, XhrData *d, JSValueConst reply)
{
    JSValue st_v, hs_v, bd_v;
    uint32_t hn = 0, i;
    int32_t status = 0;

    if (!JS_IsObject(reply)) return;
    /* Fetch §2.2.4's body as a byte sequence. A null or absent one is the network error. */
    bd_v = JS_GetPropertyStr(ctx, reply, "body");
    if (JS_IsNull(bd_v) || JS_IsUndefined(bd_v) ||
        fetch_reply_redirect_refused(ctx, reply, /*destination*/ "", csp_request_metadata_unstated())) {
        JS_FreeValue(ctx, bd_v);
        return;
    }
    DCHECK(JS_IsArrayBuffer(bd_v),
           "an XMLHttpRequest's reply carried a body that is not a byte sequence — the host answers §3.5.6's "
           "fetch with the reply record fetch_reply_new builds, whose body is an ArrayBuffer, and a STRING "
           "here is a zone that ran a decode §3.6.6 owns");
    st_v = JS_GetPropertyStr(ctx, reply, "status");
    hs_v = JS_GetPropertyStr(ctx, reply, "headers");
    JS_ToInt32(ctx, &status, st_v);
    d->status = status;
    /* §3.6.3 statusText, through core/fetch/fetch.h's one reader of the field, which asserts that the producer
       wrote it. */
    {
        char *stx = fetch_reply_status_text(ctx, reply);
        /* The reader answers NULL only for a null reply, which returned above. Dereferenced in every build, so
           a CHECK. */
        CHECK(stx != NULL,
              "XMLHttpRequest read a NULL status message off a reply that is not a network error — "
              "core/fetch/fetch.h's fetch_reply_status_text answers NULL for the JSON `null` alone, and "
              "xhr_take_reply returns above for anything that is not an object carrying a body");
        xhr_set(ctx, self, d, &d->status_text, JS_NewString(ctx, stx));
        free(stx);
    }
    xhr_set(ctx, self, d, &d->response_headers, JS_NewArray(ctx));
    {
        JSValue len_v = JS_GetPropertyStr(ctx, hs_v, "length");
        JS_ToUint32(ctx, &hn, len_v);
        JS_FreeValue(ctx, len_v);
    }
    for (i = 0; i < hn; i++) {
        JSValue pair = JS_GetPropertyUint32(ctx, hs_v, i);
        JS_DefinePropertyValueUint32(ctx, d->response_headers, i, pair, JS_PROP_C_W_E);
    }
    xhr_set(ctx, self, d, &d->received, JS_DupValue(ctx, bd_v));
    d->attacker_served = fetch_reply_attacker_served_is(ctx, reply);
    /* The response's URL (Fetch §2.2.6 "Responses", the last of its URL list) without its fragment: what §3.6.1
       "The responseURL getter" answers, the base a program in the body resolves against, and the reply's source
       identity (core/fetch/reply_source.h). */
    {
        char *u = fetch_reply_url(ctx, reply), *ser;
        UrlRecord rec;
        bool ok;

        CHECK(u != NULL, "XMLHttpRequest: a reply that is not a network error stated no URL");
        url_record_init(&rec);
        ok = url_parse(&rec, u, strlen(u), NULL);
        DCHECKF(ok, "the last URL of a reply's URL list does not parse (%s) — the zone serializes the URL it fetched",
                u);
        free(u);
        ser = ok ? url_serialize(&rec, /*exclude_fragment*/ true) : NULL;
        url_record_free(&rec);
        xhr_set(ctx, self, d, &d->response_url, JS_NewString(ctx, ser ? ser : ""));
        free(ser);
    }
    d->network_error = 0;
    /* What the body teaches the @H surface (solver/reply_decode.h). Fetch's requests learn in engine_provide,
       keyed by method and address; an XMLHttpRequest is keyed by a request id, so it learns here, once per
       reply. The address is xhr_request_address, the one xhr_record_endpoint filed the sighting under, because
       a verdict filed under another string would retract nothing. */
    {
        const char *lm = JS_ToCString(ctx, d->method);
        const char *lu = xhr_arg_cstring(ctx, xhr_request_address(d), NULL);

        /* An unknown method has no reply, so a failure here is OOM. */
        CHECK(lm != NULL && lu != NULL,
              "XMLHttpRequest: OOM reading back the (method, url) pair a reply answered — the reply register "
              "is keyed on that pair, so a half-named one can only file what it learns under an endpoint "
              "nobody requested");
        reply_decode_learn(ctx, lm, lu, reply, xhr_request_prov(d), xhr_request_driven(d));
        JS_FreeCString(ctx, lm);
        JS_FreeCString(ctx, lu);
    }
    /* A reply whose computed type is JavaScript is queued as a program, as fetch()'s is: the page holds the text
       and can evaluate it, whichever API asked. The preload link types and images are not, because their bytes
       never reach the page's code. It is queued on the flow that sent, before the events, so its endpoints exist
       when the page reacts.

       The text is §3.6.6's decode, which is what `eval(xhr.responseText)` would compile, and the base is the
       response's URL (HTML §8.1.4.1 "Scripts"). A reply with no address is not queued, because a program needs one.

       A page whose policy allows neither `eval` nor this origin's scripts could not run these bytes. Neither this
       path nor fetch()'s consults the policy, and a check belongs in engine_queue_fetched_script, where it covers
       both. */
    {
        char *ct;
        MimeType cm;

        /* Counted for every reply examined, before its type is read, so the queued count below has its
           denominator (solver/engine.h's `net_prog_*`). */
        engine_note_net_prog_xhr_ask();
        ct = fetch_reply_computed_type(ctx, reply);

        /* The type is the trusted zone's to compute and is never sniffed here. One that does not parse is not a
           program. */
        if (mime_type_extract(&cm, ct) && mime_type_is_javascript(&cm)) {
            JSValue txt = xhr_decode_text(ctx, d);
            size_t src_n = 0;
            const char *src = JS_ToCStringLen(ctx, &src_n, txt);
            const char *base = JS_ToCString(ctx, d->response_url);

            /* Dereferenced in every build, so a CHECK. The length is carried because the text may hold U+0000. */
            CHECK(src != NULL && base != NULL,
                  "XMLHttpRequest: OOM reading a JavaScript reply's source text or its address — §8.1.4.2 "
                  "\"Fetching scripts\" needs both to make a program out of a response");
            if (*base) {
                engine_queue_fetched_script(document_doc(ctx), src, src_n, base);
                /* Counted here because the queue entry cannot tell which transport the bytes came by. */
                engine_note_net_prog_xhr_queued();
            }
            JS_FreeCString(ctx, base);
            JS_FreeCString(ctx, src);
            JS_FreeValue(ctx, txt);
        }
        mime_type_free(&cm);
        free(ct);
    }
    JS_FreeValue(ctx, st_v); JS_FreeValue(ctx, hs_v); JS_FreeValue(ctx, bd_v);
}

/* §3.5.6 step 6's credentials mode, for both of the forms this file builds the request in. */
static FetchCredentialsMode xhr_credentials_mode(const XhrData *d)
{
    return d->cross_origin_credentials ? FETCH_CREDENTIALS_INCLUDE : FETCH_CREDENTIALS_SAME_ORIGIN;
}

/* The request for the trusted zone, as one JSON record: every field the zone's policy needs, the reply being
   JSON too. Built with core/json_buf.h because every string is the engine's own, so no `toJSON` or Proxy trap
   can run. The provenance, pin and drive are the ones step 6 recorded, so the zone decides on the grade the
   reply is learned under. The caller frees it with free(). */
static char *xhr_request_op(JSContext *ctx, const XhrData *d)
{
    JsonBuf b = { 0 };
    uint32_t n = hl_len(ctx, d->author_headers), i;
    const char *m, *u;

    /* xhr_main_fetch_local answers an unknown method itself, so one never reaches here. A default in its place
       would be a request the page did not make. */
    DCHECK(!concolic_is(d->method),
           "an XMLHttpRequest whose method is UNKNOWN EXTERNAL INPUT reached the trusted zone's request op — "
           "Fetch §4.1 main fetch answers that request inside this agent precisely because there are no bytes "
           "to put in this field, so an arrival here is a route that skipped it");
    m = JS_ToCString(ctx, d->method);
    u = JS_ToCString(ctx, d->url);
    CHECK(m != NULL && u != NULL,
          "XMLHttpRequest: OOM composing §3.5.6's request op — a method or URL this engine cannot read back "
          "is a request the trusted zone would perform against an address nobody derived");

    json_buf_raw(&b, "xhr.send\t{"); json_buf_key(&b, "method");
    json_buf_str(&b, m);
    json_buf_raw(&b, ","); json_buf_key(&b, "url");
    json_buf_str(&b, u);
    json_buf_raw(&b, ","); json_buf_key(&b, "credentials");
    json_buf_str(&b, fetch_credentials_token(xhr_credentials_mode(d)));
    /* The literal `cors` of step 6's list, from which the zone runs Fetch §4.10 "CORS check". */
    json_buf_raw(&b, ","); json_buf_key(&b, "mode");
    json_buf_str(&b, fetch_mode_token(FETCH_MODE_CORS));
    /* Step 6's use-CORS-preflight flag, which is step 5's upload listener flag. */
    json_buf_raw(&b, ","); json_buf_key(&b, "useCorsPreflight");
    json_buf_raw(&b, d->upload_listener ? "true" : "false");
    /* §3.5.6's request states neither, so they are Fetch §2.2.5's initial "client" and empty string, spelled
       for the wire as the pending line spells them (core/fetch/fetch.h). */
    {
        char *referrer = fetch_referrer_for_wire(ctx, "client");
        json_buf_raw(&b, ","); json_buf_key(&b, "referrer");
        json_buf_str(&b, referrer);
        free(referrer);
    }
    json_buf_raw(&b, ","); json_buf_key(&b, "referrerPolicy");
    json_buf_str(&b, fetch_referrer_policy_for_wire(ctx, ""));
    json_buf_raw(&b, ","); json_buf_key(&b, "provenance");
    json_buf_str(&b, engine_provenance_token(xhr_request_prov(d)));
    json_buf_raw(&b, ","); json_buf_key(&b, "pinned");
    json_buf_str(&b, engine_pinned_token(xhr_request_pinned(d)));
    json_buf_raw(&b, ","); json_buf_key(&b, "driven");
    json_buf_str(&b, engine_driven_token(xhr_request_driven(d)));
    /* The address class open() placed (core/fetch/fetch.h), which the zone shows as the `address` signal. */
    json_buf_raw(&b, ","); json_buf_key(&b, "address");
    json_buf_str(&b, fetch_address_token(d->url_address));
    json_buf_raw(&b, ","); json_buf_key(&b, "headers"); json_buf_raw(&b, "[");
    /* Each header as `[name, value, class]`: the value a host would send and what those bytes are
       (core/fetch/headers.h), as a fetch()'s content read states them. */
    for (i = 0; i < n; i++) {
        JSValue pair = JS_GetPropertyUint32(ctx, d->author_headers, i);
        HeaderEntry e;

        hl_entry_borrow(ctx, pair, &e);
        if (i) json_buf_raw(&b, ",");
        json_buf_raw(&b, "[");
        json_buf_str(&b, e.name);
        json_buf_raw(&b, ",");
        json_buf_str(&b, header_entry_wire_value(&e));
        json_buf_raw(&b, ",");
        json_buf_str(&b, header_value_class_token(&e));
        json_buf_raw(&b, "]");
        hl_entry_release(ctx, &e);
        JS_FreeValue(ctx, pair);
    }
    /* The body as a fetch()'s content read states it: RFC 4648 §4 base64 of the extracted bytes, and their
       class (core/fetch/fetch.h). */
    json_buf_raw(&b, "],"); json_buf_key(&b, "body");
    DCHECKF(JS_IsNull(d->request_body) == (d->request_body_class == FETCH_BODY_NONE),
            "an XMLHttpRequest's body slot and its class disagree (%s body, class %d) — §3.5.6 step 4's store "
            "writes both", JS_IsNull(d->request_body) ? "no" : "a", (int)d->request_body_class);
    if (JS_IsNull(d->request_body)) {
        json_buf_raw(&b, "null");
    } else {
        size_t bn = 0, cap, wrote;
        const uint8_t *bp = JS_GetArrayBuffer(ctx, &bn, d->request_body);
        char *text;

        if (bp == NULL) bn = 0;   /* an empty body's buffer may hold no storage */
        cap = JS_Base64EncodedSize(bn) + 1;
        text = lexbor_malloc(cap);
        CHECK(text != NULL, "XMLHttpRequest: OOM encoding a request body for the host");
        wrote = JS_Base64Encode(text, cap, bp, bn);
        text[wrote] = 0;
        json_buf_str(&b, text);
        free(text);
    }
    json_buf_raw(&b, ","); json_buf_key(&b, "bodyClass");
    json_buf_str(&b, fetch_body_class_token((FetchBodyClass)d->request_body_class));
    json_buf_raw(&b, "}");
    JS_FreeCString(ctx, m);
    JS_FreeCString(ctx, u);
    return json_buf_take(&b);
}

/* Records the request on the @H surface at §3.5.6 step 6, before Fetch §4.1 decides who answers it: an endpoint
   is what the page composed, whether or not it is sent. The body's type is read from the author headers, where
   step 4 put it. */
static void xhr_record_endpoint(JSContext *ctx, const XhrData *d)
{
    uint32_t n = hl_len(ctx, d->author_headers), i;
    EndpointHeader *eh = NULL;
    const char **owned = NULL;   /* the 3n strings (name, value, root) borrowed for the call */
    EndpointBody eb = endpoint_body(NULL, NULL, 0, EPB_UNSTATED);
    const EndpointBody *ebp = NULL;
    const char *method;
    char *body_ct = NULL;
    const char *body = NULL;   /* borrowed from the body's ArrayBuffer */
    size_t body_len = 0;

    DCHECK(!JS_IsNull(d->url), "an XMLHttpRequest reached §3.5.6's request record with no URL — send() runs "
                               "only on an `opened` object and XHR §3.5.1 The open() method step 12.1, Set "
                               "this's state to opened, is what opens one");
    /* A method no run computed is shown as its shape, never as a default. */
    DCHECK(JS_IsString(d->method) || concolic_is(d->method),
           "an XMLHttpRequest reached §3.5.6's request record with a method that is neither bytes nor unknown "
           "external input — XHR §3.5.1 The open() method step 11.2 sets it from its own step 4 and send() "
           "runs only on an `opened` object, so a third kind here is this component storing something §3.5.1 "
           "never produced");
    method = concolic_name_cstr(ctx, d->method);
    CHECK(method != NULL, "XMLHttpRequest: OOM projecting the request method onto the @H surface — a dropped "
                          "endpoint is a hole in the frontier");
    if (n) {
        eh = js_malloc(ctx, sizeof(*eh) * (size_t)n);
        owned = js_malloc(ctx, sizeof(*owned) * (size_t)n * 3);
        CHECK(eh != NULL && owned != NULL, "XMLHttpRequest: OOM projecting the author headers onto the @H "
                                           "surface — a dropped endpoint is a hole in the frontier");
        for (i = 0; i < n; i++) {
            JSValue pair = JS_GetPropertyUint32(ctx, d->author_headers, i);
            JSValue nv = JS_GetPropertyUint32(ctx, pair, 0), vv = JS_GetPropertyUint32(ctx, pair, 1);
            JSValue rv = JS_GetPropertyUint32(ctx, pair, 2);
            owned[i * 3] = JS_ToCString(ctx, nv);
            owned[i * 3 + 1] = JS_ToCString(ctx, vv);
            owned[i * 3 + 2] = JS_IsUndefined(rv) ? NULL : JS_ToCString(ctx, rv);
            eh[i].name = owned[i * 3] ? owned[i * 3] : "";
            eh[i].value = owned[i * 3 + 1] ? owned[i * 3 + 1] : "";
            eh[i].root = owned[i * 3 + 2];
            JS_FreeValue(ctx, nv); JS_FreeValue(ctx, vv); JS_FreeValue(ctx, rv); JS_FreeValue(ctx, pair);
        }
    }
    if (!JS_IsNull(d->request_body)) {
        /* The extracted bytes; for an unknown body they spell its display shape, which the arm says. */
        body = (const char *)JS_GetArrayBuffer(ctx, &body_len, d->request_body);
        if (!body) body = "";   /* an empty body's buffer may hold no storage */
        body_ct = hl_get(ctx, d->author_headers, "content-type");
        if (body) {
            eb.mime = body_ct; eb.bytes = body; eb.len = body_len;
            /* Carried from the extraction, because a display shape and a body that spells one are the same bytes. */
            eb.kind = d->request_body_is_shape ? EPB_SHAPE : EPB_SENT;
            eb.text = d->request_body_unknown;
            /* This producer does not know which of its bytes are unknown input.

               Named residual. Not covered: core/fetch/body.c's span record, which names the byte ranges of the
               payload that came from each unknown; the store site frees the BodyState that holds it. Next diff
               builds: the store site keeps the spans beside the bytes and this line projects body_state_spans,
               as core/fetch/fetch.c does. Absence shows as: a payload sent through `fetch` is reported with
               byte ranges, and the same payload through `xhr.send` without them. */
            eb.span = NULL;
            eb.nspan = 0;
            ebp = &eb;
        }
    }
    /* An offer, which the surface's own gate may still decline (solver/endpoint.h). Raised here and not in
       send(), whose state is gone before an asynchronous request is built. */
    endpoint_xhr_edge_offered();
    endpoint_record(ctx, method, xhr_request_address(d), eh, (int)n, ebp,
                    xhr_request_prov(d), xhr_request_driven(d), EPD_XHR, xhr_credentials_mode(d));
    body = NULL;
    free(body_ct);
    if (owned) {
        for (i = 0; i < n * 3; i++) if (owned[i]) JS_FreeCString(ctx, owned[i]);
        js_free(ctx, owned);
    }
    js_free(ctx, eh);
    JS_FreeCString(ctx, method);
}

/* Fetch §4.1 "Main fetch" for the request §3.5.6 sends, as far as this agent answers it. True when it does,
   with the response already on the record: a reply taken, or the network error every response starts as. False
   when the trusted zone must answer. Steps 4, 6 and 7 run here because an XMLHttpRequest does not pass through
   pending_park_request, where every other request runs them. Fetch §4.3 "Scheme fetch" is
   core/fetch/scheme_fetch.c's. */
static bool xhr_main_fetch_local(JSContext *ctx, JSValueConst self, XhrData *d)
{
    const char *u;
    const char *m;
    UrlRecord rec;
    FetchRequest req = {0};
    JSValue reply = JS_UNDEFINED;
    bool parsed, local, refused;

    /* An unknown method has no bytes for either consumer, scheme fetch's `blob` arm and the zone's send, so the
       request ends as a network error. The endpoint is already recorded. Forking on RFC 9110 §9.2.1's safe
       methods would not help: that arm still names no one method, and safety is the egress policy's question.

       Named residual. Not covered: an unknown method whose example is known, which §3.5.1 step 4 normalized and
       which could be sent, its reply learned as forced. Next diff builds: this refusal keyed on the absence of
       an example. Absence shows as: an endpoint requested only through an uncalled function's method argument
       is reported with no learned reply. */
    if (concolic_is(d->method))
        return true;

    u = JS_ToCString(ctx, d->url);
    CHECK(u != NULL, "XMLHttpRequest: OOM reading the request URL back to switch on its scheme");
    url_record_init(&rec);
    parsed = fetch_parse_url(ctx, &rec, u, strlen(u)) && rec.scheme;
    DCHECK(parsed, "XMLHttpRequest: the URL XHR §3.5.1 The open() method stored will not parse back — its "
                   "step 5 parses the URL and its step 11.3 sets the request URL to that record, whose "
                   "serialization is what this component holds, and every item of that form is absolute");
    /* Step 4, with the metadata step 7 takes below. */
    if (parsed) fetch_main_report_csp(ctx, u, /*destination*/ "", csp_request_metadata_unstated());
    {
        /* Steps 5 and 6, whose rewrite is the request's URL from here on, `responseURL` included. */
        char *up = fetch_main_upgrade(ctx, u, /*destination*/ "", /*initiator*/ NULL);

        /* §3.5.6 sets no nonce, integrity or parser metadata, so each is the initial empty string; the mode is the
           literal `cors` of its step 6's list. */
        refused = parsed && fetch_main_blocked(ctx, up ? up : u, /*destination*/ "", csp_request_metadata_unstated(),
                                               FETCH_MODE_CORS);
        if (up && !refused) {
            JS_FreeCString(ctx, u);
            url_record_free(&rec);
            xhr_set(ctx, self, d, &d->url, JS_NewString(ctx, up));
            u = JS_ToCString(ctx, d->url);
            CHECK(u != NULL, "XMLHttpRequest: OOM upgrading the request URL");
            url_record_init(&rec);
        }
        free(up);
    }
    if (refused) {
        url_record_free(&rec);
        JS_FreeCString(ctx, u);
        return true;
    }
    url_record_free(&rec);

    /* Fetch §4.3 "Scheme fetch". No blob URL entry was captured, because §3.5.1 parses a string, so the store
       answers for the URL. */
    m = JS_ToCString(ctx, d->method);
    CHECK(m != NULL, "XMLHttpRequest: the request reached §4.1 main fetch with no method — XHR §3.5.1 The "
                     "open() method step 4 normalizes one and its step 11.2 sets it on the object before the "
                     "state is `opened`, and §4.3's `blob` arm reads it. An UNKNOWN one is answered above and "
                     "never arrives here, so this is a String or the object holds what §3.5.1 never wrote");
    memset(&req, 0, sizeof req);
    req.method = m;
    req.url = u;   /* the two fields §4.3 Scheme fetch reads */
    /* The rest of the request is stated as the zone is told it, though scheme fetch reads only the URL and the
       method. */
    req.destination = "";
    req.credentials = xhr_credentials_mode(d);
    req.mode = FETCH_MODE_CORS;
    /* §3.5.6's list states no referrer and no referrer policy, so they are Fetch §2.2.5's initial values. */
    req.referrer = "client";
    req.referrer_policy = "";
    req.address = (FetchAddressClass)d->url_address;
    switch (scheme_fetch(ctx, &req, JS_UNDEFINED, &reply)) {
    case SCHEME_FETCH_RESPONSE:
        xhr_take_reply(ctx, self, d, reply);
        JS_FreeValue(ctx, reply);
        local = true;
        break;
    case SCHEME_FETCH_NETWORK_ERROR:
        local = true;
        break;
    default: {
        /* §4.3 Scheme fetch's "HTTP(S) scheme" arm, which hands to §4.4 HTTP fetch: the request leaves here, past
           §4.1's upgrade and blocking steps, as pending_park_request's does. The trusted host answers it, or for one
           at the attacker's own site, the world's serve act. An address with no bytes leaves for nobody. */
        const char *served = NULL;

        local = false;
        if (req.address == FETCH_ADDRESS_UNKNOWN) break;
        request_observe_park(ctx, &req);
        if (request_observed(&req, NULL, REQUEST_PIECE_HOST, NULL, concolic_attacker_site()))
            served = solve_attacker_serve(req.method, req.url);
        if (!served) break;
        reply = fetch_reply_attacker_served(ctx, req.url, fetch_mode_token(req.mode), served);
        xhr_take_reply(ctx, self, d, reply);
        JS_FreeValue(ctx, reply);
        local = true;
        break;
    }
    }
    JS_FreeCString(ctx, m);
    JS_FreeCString(ctx, u);
    return local;
}

static int js_xhr_run_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSXhrRunState *s = st;
    JSValueConst self = JS_StepClosureData(&s->hdr, XHR_CD_OBJECT);
    XhrData *d = xhr_of_for_write(self);
    JSValue in = cb_result;
    int r, err;

    DCHECK(d != NULL, "the XMLHttpRequest lifecycle machine was minted over something that is not one");

    if (s->hdr.stage == XR_FETCH) {
        int mode = JS_VALUE_GET_INT(JS_StepClosureData(&s->hdr, XHR_CD_MODE));
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        s->ev = JS_UNDEFINED;
        s->cb[0] = s->cb[1] = s->cb[2] = s->cb[3] = JS_UNDEFINED;
        s->transmitted = s->length = 0;
        if (mode == XHR_MODE_ERROR) { s->hdr.stage = XR_ERR_BEGIN; goto error_steps; }
        if (mode == XHR_MODE_TIMEOUT) {
            /* The wait's timer fired. The response arriving, abort() and open() all cancel it, so the
               controller still stands. */
            DCHECK(d->timeout_armed && d->controller != 0 && !d->synchronous,
                   "an XMLHttpRequest's timeout fired for a send that is over — its arrival, abort() and "
                   "open() cancel the timer (xhr_end_fetch)");
            d->timeout_armed = 0;
            d->timed_out = 1;
            xhr_end_fetch(ctx, d, true);
            s->hdr.stage = XR_ERR_BEGIN;
            goto error_steps;
        }
        if (mode == XHR_MODE_RESPONSE) {
            if (s->hdr.argc > 0) {
                /* The zone's answer, delivered: the controller is still this object's, because abort() and
                   open() take the rendezvous off the register with it. */
                DCHECK(d->controller != 0 && !d->synchronous,
                       "an asynchronous send's response was delivered to an object with no fetch controller — "
                       "abort() and open() withdraw the rendezvous, so a delivery means the controller stands");
                xhr_take_reply(ctx, self, d, s->hdr.argv[0]);
                d->controller = 0;
                xhr_end_fetch(ctx, d, false);
            } else if (!d->send_invoked) {
                /* A local answer's task, after abort() or open() ended the send it answers: Fetch §2
                   Infrastructure's canceled fetch runs no processResponse. */
                return JS_STEP_DONE;
            }
            s->req = 0;
            s->hdr.stage = XR_WAIT;
            goto wait;
        }
        /* Step 6 creates the request, and what it is evidence of is a fact about the path running now. The
           reply lands on a later turn, so every consumer reads these from the record. */
        d->request_prov = (int8_t)engine_prov_of_running_path();
        d->request_pinned = (int8_t)engine_pinned_of_running_path();
        d->request_driven = (int8_t)engine_driven_of_running_path();
        /* step 6's request onto the @H surface, before §4.1 chooses who answers it */
        xhr_record_endpoint(ctx, d);
        if (xhr_main_fetch_local(ctx, self, d)) {
            s->req = 0;
            if (!d->synchronous) {
                /* Answered here, and still processResponse is a task queued on the networking task source
                   (Fetch §4.1 "Main fetch"), never run inside send(). No argument: the response is on the
                   record already. */
                JSValue resume = xhr_run_closure(ctx, self, XHR_MODE_RESPONSE, XHR_ERR_NONE);
                if (JS_IsException(resume)) return JS_STEP_ABRUPT;
                JS_EnqueueCallTask(ctx, resume, 0, NULL, TASK_SOURCE_NETWORKING);
                JS_FreeValue(ctx, resume);
                return JS_STEP_DONE;
            }
            s->hdr.stage = XR_WAIT;
        } else {
            char *op = xhr_request_op(ctx, d);
            if (!op) return JS_STEP_ABRUPT;
            DCHECK(d->url_address != FETCH_ADDRESS_UNPLACED,
                   "an XMLHttpRequest reached §3.5.6 send() with no address class — §3.5.1 open() states it");
            /* An address with no bytes is not fetchable: the rendezvous is refused before any host sees it. */
            if (!d->synchronous) {
                /* §3.5.6 step 11: "Fetch req" in parallel. The flow runs on; the answer is delivered to a closure
                   in XHR_MODE_RESPONSE, and this task ends. */
                JSValue resume = xhr_run_closure(ctx, self, XHR_MODE_RESPONSE, XHR_ERR_NONE);
                if (JS_IsException(resume)) { free(op); return JS_STEP_ABRUPT; }
                d->controller = d->url_address == FETCH_ADDRESS_UNKNOWN
                    ? engine_host_request_unaddressed_async(ctx, op, d->url_src, resume)
                    : engine_host_request_async(ctx, op, resume);
                engine_host_request_timing(ctx, d->controller, "xmlhttprequest",
                                           d->url_address == FETCH_ADDRESS_UNKNOWN ? d->url_src : d->url);
                JS_FreeValue(ctx, resume);
                free(op);
                s->req = 0;
                /* The wait's timeout is asked in a stage of its own, since a fork over an unknown timeout must
                   not re-run the request placed above. */
                s->hdr.stage = XR_TIMEOUT;
                goto timeout;
            }
            /* §3.5.6 step 12, synchronous: "Pause until" the answer; the flow is blocked on it. Named
               residual: its timeout is not covered (a Window refuses one at open() step 9 and at the setter,
               so this is a worker's). The next diff arms the same timer over the blocking rendezvous and
               throws TimeoutError. Its absence shows as a worker's synchronous send with a timeout never
               throwing. */
            s->req = d->url_address == FETCH_ADDRESS_UNKNOWN
                         ? engine_host_request_unaddressed(ctx, op, d->url_src)
                         : engine_host_request(ctx, op);
            xhr_set(ctx, self, d, &d->sent_at, event_loop_now(ctx));
            free(op);
            s->hdr.stage = XR_WAIT;
            return JS_STEP_YIELD;
        }
    }

timeout:
    /* §3.5.6: "Wait until either req's done flag is set or this's timeout is not 0 and this's timeout
       milliseconds have passed since now", on HTML §8.7's timer source, the clock the page's own timers keep.
       An unknown timeout is the timer's moment as itself. Named residual: §3.5.3's setter run during the
       fetch, which "will still be measured relative to the start of fetching", is not covered. The next diff
       keeps the start moment (event_loop_now) and re-arms for the remainder. Its absence shows as a timeout
       set after send() never firing. */
    if (s->hdr.stage == XR_TIMEOUT) {
        bool nonzero = false;

        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        r = xhr_timeout_nonzero(ctx, &s->hdr, d->timeout, SEND_TIMEOUT_OP, &nonzero);
        if (r) return r;
        if (nonzero) {
            JSValue fire = xhr_run_closure(ctx, self, XHR_MODE_TIMEOUT, XHR_ERR_TIMEOUT);
            if (JS_IsException(fire)) return JS_STEP_ABRUPT;
            d->timeout_timer = timer_after(ctx, d->timeout, fire);
            d->timeout_armed = 1;
            JS_FreeValue(ctx, fire);
        }
        return JS_STEP_DONE;
    }

wait:
    if (s->hdr.stage == XR_WAIT) {
        JSValueConst answer = JS_UNDEFINED;
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        if (s->req) {
            if (!engine_host_answered(s->req, &answer))
                return JS_STEP_YIELD;
            {
                /* The flow was blocked on the answer, so no deadline ran beside it and the clock is its arrival. */
                JSValue now = event_loop_now(ctx);

                resource_timing_mark(ctx, &(ResourceTimingReport){
                    d->url_address == FETCH_ADDRESS_UNKNOWN ? d->url_src : d->url, "xmlhttprequest", d->sent_at, now,
                    JS_IsObject(answer) ? answer : JS_NULL, false });
                JS_FreeValue(ctx, now);
                xhr_set(ctx, self, d, &d->sent_at, JS_UNDEFINED);
            }
            xhr_take_reply(ctx, self, d, answer);
            {
                /* §3.5.6's fetch is answered by the trusted zone out of the network, not by a peer running a
                   program, so its completion is normal or the host answered a question nobody asked. A network
                   FAILURE is a reply this component reads off the record, never a throw completion. */
                int completion = ENGINE_COMPLETION_NORMAL;
                JSValue taken = engine_host_take(ctx, s->req, &completion);
                DCHECK(completion == ENGINE_COMPLETION_NORMAL,
                       "an XMLHttpRequest's fetch was answered with a THROW completion — the host answers it "
                       "out of the network, and a network error is a reply rather than a thrown value");
                JS_FreeValue(ctx, taken);
            }
            s->req = 0;
        }
        /* The host answers whole, so the body is transmitted once and in full. */
        {
            size_t blen = 0;

            if (!JS_IsNull(d->request_body)) JS_GetArrayBuffer(ctx, &blen, d->request_body);
            s->length = (double)blen;
            s->transmitted = s->length;
        }
        if (d->synchronous) {
            /* §3.5.6's synchronous arm runs handle response end-of-body and nothing else. */
            s->hdr.stage = XR_EOB_BEGIN;
        } else {
            /* processRequestEndOfBody steps 1-2: upload complete becomes true, and an object with no upload
               listener fires none of the three. */
            bool had_listener = d->upload_listener && !d->upload_complete;
            d->upload_complete = 1;
            s->hdr.stage = had_listener ? XR_UPLOAD_PROGRESS : XR_RESPONSE;
        }
    }

    /* ---- the ASYNCHRONOUS upload's end-of-body, then processResponse ---- */
    if (s->hdr.stage == XR_UPLOAD_PROGRESS) {
        r = xhr_fire_run(ctx, s, d->upload, "progress", /*progress*/ true, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        s->hdr.stage = XR_UPLOAD_LOAD;
    }
    if (s->hdr.stage == XR_UPLOAD_LOAD) {
        r = xhr_fire_run(ctx, s, d->upload, "load", /*progress*/ true, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        s->hdr.stage = XR_UPLOAD_LOADEND;
    }
    if (s->hdr.stage == XR_UPLOAD_LOADEND) {
        r = xhr_fire_run(ctx, s, d->upload, "loadend", /*progress*/ true, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        s->hdr.stage = XR_RESPONSE;
    }

    if (s->hdr.stage == XR_RESPONSE) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        err = xhr_handle_errors(d);
        if (err != XHR_ERR_NONE) { s->hdr.stage = XR_ERR_BEGIN; goto error_steps; }
        if (!d->send_invoked) return JS_STEP_DONE;   /* aborted between the placement and the answer */
        d->state = XHR_HEADERS_RECEIVED;
        s->hdr.stage = XR_RSC_HEADERS;
    }
    if (s->hdr.stage == XR_RSC_HEADERS) {
        r = xhr_fire_run(ctx, s, self, "readystatechange", /*progress*/ false, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        /* "If this's state is not headers received, then return" — a listener may have aborted or reopened. */
        if (d->state != XHR_HEADERS_RECEIVED) return JS_STEP_DONE;
        /* processResponse step 7: a null body goes straight to end-of-body, with no LOADING state and no
           `progress`. A null body arrives as an empty one, so the test is Fetch §4.1 "Main fetch"'s own: a null
           body status, or a method that nulls it. A network error has already returned. */
        if (fetch_status_is_null_body(d->status) || xhr_method_nulls_body(ctx, d)) {
            s->hdr.stage = XR_EOB_BEGIN;
        } else {
            s->hdr.stage = XR_LOADING;
        }
    }
    if (s->hdr.stage == XR_LOADING) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        /* processBodyChunk, run once because the reply arrives whole.

           Named residual. Not covered: §3.5.6 step 13's incremental read (Fetch §2.2.4 "Bodies"), and with it
           the test that returns unless about 50ms have passed since the last chunk. Next diff builds: a reply
           record whose body grows and a park a chunk resumes without retiring (solver/pending_index.h), then
           this stage looping back to the wait. The zone's fetches already run without holding a service round
           (host/src/fetch.rs). Absence shows as: a page sees one `progress` event before end-of-body for a
           reply of any size. */
        d->state = XHR_LOADING;
        s->length = xhr_response_length(ctx, d);
        {
            size_t len = 0;
            (void)fetch_body_bytes(ctx, d->received, &len);
            s->transmitted = (double)len;
        }
        s->hdr.stage = XR_RSC_LOADING;
    }
    if (s->hdr.stage == XR_RSC_LOADING) {
        r = xhr_fire_run(ctx, s, self, "readystatechange", /*progress*/ false, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        s->hdr.stage = XR_PROGRESS;
    }
    if (s->hdr.stage == XR_PROGRESS) {
        r = xhr_fire_run(ctx, s, self, "progress", /*progress*/ true, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        s->hdr.stage = XR_EOB_BEGIN;
    }
    /* Handle response end-of-body, the one entry its three callers route to. Steps 3-5 compute the response's
       own lengths, because the two fields last held the upload's. Step 6's `progress` is for an asynchronous
       object only. */
    if (s->hdr.stage == XR_EOB_BEGIN) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        /* Steps 1-2. */
        err = xhr_handle_errors(d);
        if (err != XHR_ERR_NONE) { s->hdr.stage = XR_ERR_BEGIN; goto error_steps; }
        /* Steps 3-5. */
        {
            size_t len = 0;
            (void)fetch_body_bytes(ctx, d->received, &len);
            s->transmitted = (double)len;
        }
        s->length = xhr_response_length(ctx, d);
        /* Step 6's condition, as the route. Steps 7-8 for the arm that skips it. */
        if (d->synchronous) {
            d->state = XHR_DONE;
            d->send_invoked = 0;
            s->hdr.stage = XR_EOB_RSC;
        } else {
            s->hdr.stage = XR_EOB_PROGRESS;
        }
    }
    if (s->hdr.stage == XR_EOB_PROGRESS) {
        r = xhr_fire_run(ctx, s, self, "progress", /*progress*/ true, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        d->state = XHR_DONE;
        d->send_invoked = 0;
        s->hdr.stage = XR_EOB_RSC;
    }
    if (s->hdr.stage == XR_EOB_RSC) {
        r = xhr_fire_run(ctx, s, self, "readystatechange", /*progress*/ false, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        s->hdr.stage = XR_EOB_LOAD;
    }
    if (s->hdr.stage == XR_EOB_LOAD) {
        r = xhr_fire_run(ctx, s, self, "load", /*progress*/ true, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        s->hdr.stage = XR_EOB_LOADEND;
    }
    if (s->hdr.stage == XR_EOB_LOADEND) {
        r = xhr_fire_run(ctx, s, self, "loadend", /*progress*/ true, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        return JS_STEP_DONE;
    }

error_steps:
    if (s->hdr.stage == XR_ERR_BEGIN) {
        int which = JS_VALUE_GET_INT(JS_StepClosureData(&s->hdr, XHR_CD_EVENT));
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        if (which == XHR_ERR_NONE) which = xhr_handle_errors(d);
        DCHECK(which != XHR_ERR_NONE, "the request error steps ran with no error to report");
        s->which = (uint8_t)which;
        d->state = XHR_DONE;
        d->send_invoked = 0;
        d->network_error = 1;
        s->transmitted = s->length = 0;
        /* Step 4: a synchronous object THROWS the exception rather than firing anything. */
        if (d->synchronous)
            return JS_ThrowDOMException(ctx, XHR_ERR_EXC[which],
                                        "a synchronous XMLHttpRequest ended in a %s", XHR_ERR_EVENT[which]),
                   JS_STEP_ABRUPT;
        s->hdr.stage = XR_ERR_RSC;
    }
    if (s->hdr.stage == XR_ERR_RSC) {
        r = xhr_fire_run(ctx, s, self, "readystatechange", /*progress*/ false, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        s->hdr.stage = XR_ERR_UP_EV;
        if (d->upload_complete) s->hdr.stage = XR_ERR_EV;
        else { d->upload_complete = 1; if (!d->upload_listener) s->hdr.stage = XR_ERR_EV; }
    }
    if (s->hdr.stage == XR_ERR_UP_EV) {
        r = xhr_fire_run(ctx, s, d->upload, XHR_ERR_EVENT[s->which], /*progress*/ true, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        s->hdr.stage = XR_ERR_UP_END;
    }
    if (s->hdr.stage == XR_ERR_UP_END) {
        r = xhr_fire_run(ctx, s, d->upload, "loadend", /*progress*/ true, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        s->hdr.stage = XR_ERR_EV;
    }
    if (s->hdr.stage == XR_ERR_EV) {
        r = xhr_fire_run(ctx, s, self, XHR_ERR_EVENT[s->which], /*progress*/ true, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        s->hdr.stage = XR_ERR_END;
    }
    DCHECK(s->hdr.stage == XR_ERR_END, "the XMLHttpRequest lifecycle machine resumed at a stage §3.5.6 and "
                                       "§3.5.7 do not have between them");
    r = xhr_fire_run(ctx, s, self, "loadend", /*progress*/ true, in, out_cb, out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    return JS_STEP_DONE;
}

/* §3.2 "Garbage collection"'s second paragraph, for a synchronous send: collecting the object while its
   connection is open terminates the fetch controller. `s->req` is that controller, and XR_WAIT clears it when
   the answer is taken, so one still set belongs to a machine abandoned with its request outstanding.
   engine_host_terminate takes the request and any reply off the register; the zone keeps the request. An
   asynchronous send's controller is on the object, and its flow's release lets go of it (flow_hand_sends in
   solver/engine.c). `take_result` is unread, since the completion is undefined on every path. */
static void js_xhr_run_dropped(JSContext *ctx, void *st)
{
    JSXhrRunState *s = st;

    if (s->req) {
        engine_host_terminate(ctx, s->req);
        s->req = 0;
    }
}
static JSValue js_xhr_run_fini(JSContext *ctx, void *st, bool take_result)
{
    (void)take_result;
    js_xhr_run_dropped(ctx, st);
    return JS_UNDEFINED;
}

static const JSTrampStepDef js_xhr_run_def = {
    sizeof(JSXhrRunState), js_xhr_run_step, js_xhr_run_fini, 0, .visit = js_xhr_run_visit, .dropped = js_xhr_run_dropped,
    .algorithm = "XHR §3.5.6 send()'s fetch, processResponse, handle response end-of-body and the request "
                 "error steps",
    .steps = js_xhr_run_steps,
    .host_steps = 1   /* a queued task's callee, a timer's steps, or a request send() and abort() make */
};

/* Mint the lifecycle machine over `xhr`, in `mode`, reporting `which` error. OWNED. */
static JSValue xhr_run_closure(JSContext *ctx, JSValueConst xhr, int mode, int which)
{
    JSValueConst data[3];

    DCHECK(g_run_stepid >= 0, "the XMLHttpRequest lifecycle machine was minted before xhr_init declared it");
    data[XHR_CD_OBJECT] = xhr;
    data[XHR_CD_MODE] = JS_NewInt32(ctx, mode);
    data[XHR_CD_EVENT] = JS_NewInt32(ctx, which);
    return JS_NewStepClosure(ctx, g_run_stepid, 0, 3, data);
}

#define SEND_STAGES(X) \
    X(SEND_CHECKS, "XHR §3.5.6 send() steps 1-3 (the state and send() invoked checks, and dropping the body " \
                   "for a GET or a HEAD)") \
    X(SEND_BODY_STR, "XHR §3.5.6 send() step 4's \"safely extracting body\" (the union's USVString arm is " \
                     "ToString on the page's value)") \
    X(SEND_BODY, "XHR §3.5.6 send() step 4 (extract the request body and set the author Content-Type)") \
    X(SEND_FLAGS, "XHR §3.5.6 send() steps 5-11 (the upload listener, the request, upload complete, timed " \
                  "out, and send() invoked)") \
    X(SEND_LOADSTART, "XHR §3.5.6 send() step 12.1 (fire a progress event named loadstart at this with 0 " \
                      "and 0)") \
    X(SEND_UPLOAD_LOADSTART, "XHR §3.5.6 send() step 12.5 (fire a progress event named loadstart at this's " \
                             "upload object with requestBodyTransmitted and requestBodyLength)") \
    X(SEND_RUN, "XHR §3.5.6 send() step 12 or step 13 (the fetch: enqueued as a task when asynchronous, and " \
                "PERFORMED HERE when synchronous, which is where the flow pauses)")
enum { IDL_STEP_STAGE_BASE(SEND_STAGES) SEND_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SEND_STEPS[] = { SEND_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint8_t phase;      /* the dispatch/call request's own phase */
    JSValue ev;         /* the event in flight (owned) */
    EventFireCb cb;
    JSValue body;       /* the converted body, held across the extraction (owned) */
    JSValue fn;         /* the lifecycle machine a SYNCHRONOUS send calls (owned) */
    double  body_len;
    /* For the @H edge census (js_xhr_send_release): whether this state entered §3.5.6, and whether it placed
       its request. Flags, because a parked stage re-enters at its first line. js_xhr_send_visit declares
       neither: a fork copies plain bytes to both arms. */
    uint8_t began;
    uint8_t placed;
    /* JSStepHdr::stage, mirrored at the same width because `release` is not given the header. */
    uint16_t stage_at;
} JSXhrSendState;

static void js_xhr_send_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSXhrSendState *s = st;
    int i;
    v->val(ctx, &s->ev);
    v->val(ctx, &s->body);
    v->val(ctx, &s->fn);
    STEP_CB_FOREACH(s->cb, i) v->val(ctx, &s->cb[i]);
}

/* Whether `v` takes an interface arm of `(Blob or BufferSource or FormData or URLSearchParams or USVString)`
   (Web IDL §3.2.25). Everything else, a plain object included, takes the USVString arm. Each brand test is its
   component's own. */
static bool xhr_body_is_interface_arm(JSValueConst v)
{
    if (!JS_IsObject(v)) return false;
    if (blob_is(v)) return true;                                       /* Blob (and File, which is one) */
    if (JS_IsArrayBuffer(v) || JS_GetTypedArrayType(v) >= 0 || JS_IsDataView(v)) return true;  /* BufferSource */
    if (form_data_is(v)) return true;
    if (usp_list_of(v) != NULL) return true;
    return false;
}

/* §3.5.6 step 3, "If this's request method is `GET` or `HEAD`, then set body to null", over an unknown method:
   a fork, because §3.5.1's narrowing does not decide it. Outcome 0 keeps the body, since the other arm loses
   the payload. */
enum { SEND_M_BODY_RIDES = 0, SEND_M_BODYLESS, SEND_M_OUTCOMES };
#define SEND_METHOD_OP "XHR §3.5.6 send() step 3 over the request method"

/* Which arm the unknown's String example reaches, as xhr_open_method_real answers for §3.5.1. */
static int xhr_send_method_real(JSContext *ctx, JSValueConst mv)
{
    JSValue ex = concolic_example(ctx, mv);
    const char *mc;
    int real = JS_OUTCOME_REAL_UNSTATED;

    if (!JS_IsString(ex)) { JS_FreeValue(ctx, ex); return real; }
    mc = JS_ToCString(ctx, ex);
    if (mc) {
        real = (!strcmp(mc, "GET") || !strcmp(mc, "HEAD")) ? SEND_M_BODYLESS : SEND_M_BODY_RIDES;
        JS_FreeCString(ctx, mc);
    }
    JS_FreeValue(ctx, ex);
    return real;
}

static int js_xhr_send_step_1(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                              JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSXhrSendState *s = st;
    XhrData *d = xhr_of_for_write(hdr->this_val);
    JSValue in = cb_result;
    int r;

    if (hdr->stage == SEND_CHECKS) {
        JSValueConst body = xhr_idl_arg(argc, argv, 0);
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        s->ev = s->body = s->fn = JS_UNDEFINED;
        s->cb[0] = s->cb[1] = s->cb[2] = s->cb[3] = JS_UNDEFINED;
        /* Counts the call once, before the throws below, for the @H edge census: a call that threw was still a
           request site the page reached (solver/endpoint.h). */
        if (!s->began) {
            s->began = 1;
            endpoint_xhr_edge_began();
        }
        if (!d) return JS_ThrowTypeError(ctx, "not an XMLHttpRequest"), -1;
        if (d->state != XHR_OPENED)
            return JS_ThrowDOMException(ctx, "InvalidStateError", "send() before open()"), -1;
        if (d->send_invoked)
            return JS_ThrowDOMException(ctx, "InvalidStateError", "send() while a request is in flight"), -1;
        if (concolic_is(d->method)) {
            /* Nothing of this machine's is held at the ask, and the re-entry repeats only reads. */
            int arm = 0;

            r = step_fork_run(ctx, hdr, d->method, SEND_METHOD_OP, SEND_M_OUTCOMES,
                              xhr_send_method_real(ctx, d->method), &arm);
            if (r > 0) return r;
            DCHECK(arm == SEND_M_BODY_RIDES || arm == SEND_M_BODYLESS,
                   "XHR §3.5.6 step 3's fork answered with a completion this member never declared");
            if (arm == SEND_M_BODYLESS) body = JS_NULL;   /* step 3 */
        } else {
            const char *m = JS_ToCString(ctx, d->method);

            CHECK(m != NULL, "XMLHttpRequest: OOM reading the request method back for §3.5.6 step 3 — a "
                             "method this engine cannot read is one step 3's predicate has no answer for");
            if (!strcmp(m, "GET") || !strcmp(m, "HEAD")) body = JS_NULL;   /* step 3 */
            JS_FreeCString(ctx, m);
        }
        s->body = JS_DupValue(ctx, body);
        STEP_GOTO(hdr->stage, SEND_BODY_STR, &s->phase, &hdr->get_phase, NULL);
    }
    if (hdr->stage == SEND_BODY_STR) {
        /* The USVString arm runs ToString, which may be the page's code. An unknown crosses as itself, for
           body_extract to hold. */
        if (!JS_IsNull(s->body) && !JS_IsUndefined(s->body) && !concolic_is(s->body) &&
            !xhr_body_is_interface_arm(s->body)) {
            JSValue str;
            r = step_tostring_run(ctx, hdr, s->body, in, &str, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return -1;
            JS_FreeValue(ctx, s->body);
            s->body = str;
        } else {
            JS_FreeValue(ctx, in);
        }
        in = JS_UNDEFINED;
        STEP_GOTO(hdr->stage, SEND_BODY, &s->phase, &hdr->get_phase, NULL);
    }
    if (hdr->stage == SEND_BODY) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        xhr_set(ctx, hdr->this_val, d, &d->request_body, JS_NULL);
        xhr_set(ctx, hdr->this_val, d, &d->request_body_unknown, JS_UNDEFINED);
        d->request_body_is_shape = 0;   /* the arm goes with the body it describes */
        d->request_body_class = FETCH_BODY_NONE;
        s->body_len = 0;
        if (!JS_IsNull(s->body) && !JS_IsUndefined(s->body)) {
            BodyState b = { 0 };
            char *mime = NULL;
            /* Named residual. Not covered: step 4's Document body, which takes the USVString arm above. Next
               diff builds: a Document arm in the union, sending its serialization. Absence shows as:
               `xhr.send(document)` sends "[object HTMLDocument]". */
            const char *bbytes = NULL;
            size_t blen = 0;
            if (body_extract(ctx, &b, s->body, /*keepalive*/ false, &mime) < 0) { free(mime); return -1; }
            /* body_extract says what the bytes are. An unknown body's are its display shape, so the class is
               kept beside them and the zone never sends a shape.

               Named residual. Not covered: an unknown body's length is its display shape's, so `loadstart` and
               `progress` report that length. Next diff builds: a slot that states an unknown length, which the
               upload events carry. Absence shows as: the progress events of `xhr.send(unknown)` carry the byte
               count of a display shape. */
            d->request_body_is_shape = (body_state_content(&b, &bbytes, &blen) == BODY_SHAPE);
            d->request_body_class = (uint8_t)fetch_body_class_of(&b, false);
            xhr_set(ctx, hdr->this_val, d, &d->request_body,
                    JS_NewArrayBufferCopy(ctx, (const uint8_t *)(bbytes ? bbytes : ""), blen));
            CHECK(!JS_IsException(d->request_body), "XMLHttpRequest: OOM holding a request body's bytes");
            xhr_set(ctx, hdr->this_val, d, &d->request_body_unknown, JS_DupValue(ctx, b.unknown));
            s->body_len = (double)blen;
            body_state_free(JS_GetRuntime(ctx), &b);
            /* Step 4's Content-Type: the author's own wins, and only an absent one takes the extracted type. */
            if (mime) {
                char *have = hl_get(ctx, d->author_headers, "content-type");
                if (!have) hl_set(ctx, d->author_headers, "Content-Type", mime);
                free(have);
                free(mime);
            }
        }
        STEP_GOTO(hdr->stage, SEND_FLAGS, &s->phase, &hdr->get_phase, NULL);
    }
    if (hdr->stage == SEND_FLAGS) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        /* Step 5: a listener on the upload object is what makes the request preflighted, and what makes the
           upload's own progress events fire. */
        d->upload_listener = event_target_has_any_listener(ctx, d->upload) ? 1 : 0;
        d->upload_complete = 0;                                  /* step 7 */
        d->timed_out = 0;                                        /* step 8 */
        d->aborted = 0;
        if (JS_IsNull(d->request_body)) d->upload_complete = 1;  /* step 9 */
        d->send_invoked = 1;                                     /* step 10 */
        s->body_len = JS_IsNull(d->request_body) ? 0 : s->body_len;
        STEP_GOTO(hdr->stage, d->synchronous ? SEND_RUN : SEND_LOADSTART, &s->phase, &hdr->get_phase, NULL);
    }
    if (hdr->stage == SEND_LOADSTART) {
        if (JS_IsUndefined(s->ev)) {
            s->ev = progress_event_new(ctx, "loadstart", 0, 0);
            if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return -1; }
        }
        r = event_target_fire_run(ctx, &s->phase, STEP_CB(s->cb), hdr->this_val, s->ev, JS_UNDEFINED, in, NULL,
                                  out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        if (r < 0) return -1;
        JS_FreeValue(ctx, s->ev);
        s->ev = JS_UNDEFINED;
        STEP_GOTO(hdr->stage, SEND_UPLOAD_LOADSTART, &s->phase, &hdr->get_phase, NULL);
        /* Step 12.6: a listener that aborted or reopened stops the send here. */
        if (d->state != XHR_OPENED || !d->send_invoked) { *presult = JS_UNDEFINED; return 0; }
    }
    if (hdr->stage == SEND_UPLOAD_LOADSTART) {
        if (!d->upload_complete && d->upload_listener) {
            if (JS_IsUndefined(s->ev)) {
                s->ev = progress_event_new(ctx, "loadstart", 0, s->body_len);
                if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return -1; }
            }
            r = event_target_fire_run(ctx, &s->phase, STEP_CB(s->cb), d->upload, s->ev, JS_UNDEFINED, in, NULL,
                                      out_cb, out_argc);
            in = JS_UNDEFINED;
            if (r > 0) return r;
            if (r < 0) return -1;
            JS_FreeValue(ctx, s->ev);
            s->ev = JS_UNDEFINED;
        } else {
            JS_FreeValue(ctx, in);
            in = JS_UNDEFINED;
        }
        if (d->state != XHR_OPENED || !d->send_invoked) { *presult = JS_UNDEFINED; return 0; }
        STEP_GOTO(hdr->stage, SEND_RUN, &s->phase, &hdr->get_phase, NULL);
    }

    DCHECK(hdr->stage == SEND_RUN, "the send() machine resumed at a stage §3.5.6 does not have");
    /* Both arms call the lifecycle machine here. Asynchronous, it places the request and returns. Synchronous,
       this flow parks on the call and the machine on the host, and a request error inside it is thrown as
       send()'s own exception. */
    if (JS_IsUndefined(s->fn)) {
        s->fn = xhr_run_closure(ctx, hdr->this_val, XHR_MODE_FETCH, XHR_ERR_NONE);
        if (JS_IsException(s->fn)) { s->fn = JS_UNDEFINED; JS_FreeValue(ctx, in); return -1; }
        /* Counted where the closure is made, which runs once; a synchronous call parks and re-enters this stage
           below. */
        DCHECK(!s->placed,
               "an XMLHttpRequest send state placed §3.5.6's fetch twice — the edge census would count one "
               "construction as two completions");
        s->placed = 1;
        endpoint_xhr_edge_placed();
    }
    {
        JSValue out;
        r = step_call_run(ctx, &s->phase, STEP_CB(s->cb), s->fn, JS_UNDEFINED, 0, NULL, in, &out,
                          out_cb, out_argc);
        if (r > 0) return r;
        if (JS_IsException(out)) return -1;
        JS_FreeValue(ctx, out);
    }
    *presult = JS_UNDEFINED;
    return 0;
}

/* Mirrors the stage onto the state for js_xhr_send_release. Taken on the way out because the stages fall
   through: at a park the header holds the stage it resumes at, and at a throw the stage that threw. */
static int js_xhr_send_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    int r = js_xhr_send_step_1(ctx, hdr, st, argc, argv, cb_result, presult, out_cb, out_argc);

    ((JSXhrSendState *)st)->stage_at = hdr->stage;
    return r;
}

/* The outcome half of the @H edge census, run for every send state however it ends, fork copies included. It
   releases nothing, since js_xhr_send_visit declares every slot. A state that never entered §3.5.6 died
   converting its argument and is not counted. */
static void js_xhr_send_release(JSContext *ctx, void *st)
{
    JSXhrSendState *s = st;

    (void)ctx;
    if (s->began) endpoint_xhr_edge_freed(s->stage_at, s->placed);
}

static const IdlStepDecl XHR_SEND_DECL = {
    js_xhr_send_step, sizeof(JSXhrSendState), js_xhr_send_visit, js_xhr_send_release,
    "XHR §3.5.6 send(body)", SEND_STEPS, .dropped = js_xhr_send_release
};

#define ABORT_STAGES(X) \
    X(ABORT_BEGIN, "XHR §3.5.7 abort() steps 1-2 (abort the fetch controller, then decide whether the " \
                   "request error steps run)") \
    X(ABORT_ERROR, "XHR §3.5.7 abort() step 2 (run the request error steps for this and abort)") \
    X(ABORT_RESET, "XHR §3.5.7 abort() step 3 (a done object returns to unsent with a network error, and " \
                   "no readystatechange is dispatched)")
enum { IDL_STEP_STAGE_BASE(ABORT_STAGES) ABORT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const ABORT_STEPS[] = { ABORT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    uint8_t phase;
    JSValue fn;      /* the lifecycle machine, in error mode (owned) */
    EventFireCb cb;
} JSXhrAbortState;

static void js_xhr_abort_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSXhrAbortState *s = st;
    int i;
    v->val(ctx, &s->fn);
    STEP_CB_FOREACH(s->cb, i) v->val(ctx, &s->cb[i]);
}

static int js_xhr_abort_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSXhrAbortState *s = st;
    XhrData *d = xhr_of_for_write(hdr->this_val);
    JSValue in = cb_result;
    int r;

    (void)argc; (void)argv;
    if (hdr->stage == ABORT_BEGIN) {
        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;
        s->fn = JS_UNDEFINED;
        s->cb[0] = s->cb[1] = s->cb[2] = s->cb[3] = JS_UNDEFINED;
        if (!d) return JS_ThrowTypeError(ctx, "not an XMLHttpRequest"), -1;
        /* Step 1: "Abort this's fetch controller." Its response is never delivered (engine_host_withdraw);
           step 2's request error steps are this object's answer. */
        xhr_end_fetch(ctx, d, true);
        d->aborted = 1;
        /* Step 2's condition is §3.2's (xhr_gc_window). */
        if (xhr_gc_window(d)) {
            DCHECK(!d->synchronous,
                   "abort() reached the request error steps on a SYNCHRONOUS XMLHttpRequest — §3.5.6's step 4 "
                   "would throw an exception abort() was never given, and the flow that called send() is "
                   "parked inside it, so nothing in this agent can be the caller");
            s->fn = xhr_run_closure(ctx, hdr->this_val, XHR_MODE_ERROR, XHR_ERR_ABORT);
            if (JS_IsException(s->fn)) { s->fn = JS_UNDEFINED; return -1; }
            STEP_GOTO(hdr->stage, ABORT_ERROR, &s->phase, NULL);
        } else {
            STEP_GOTO(hdr->stage, ABORT_RESET, &s->phase, NULL);
        }
    }
    if (hdr->stage == ABORT_ERROR) {
        JSValue out;
        r = step_call_run(ctx, &s->phase, STEP_CB(s->cb), s->fn, JS_UNDEFINED, 0, NULL, in, &out,
                          out_cb, out_argc);
        if (r > 0) return r;
        if (JS_IsException(out)) return -1;
        JS_FreeValue(ctx, out);
        STEP_GOTO(hdr->stage, ABORT_RESET, &s->phase, NULL);
        in = JS_UNDEFINED;
    }
    DCHECK(hdr->stage == ABORT_RESET, "the abort() machine resumed at a stage §3.5.7 does not have");
    JS_FreeValue(ctx, in);
    if (d->state == XHR_DONE) {
        d->state = XHR_UNSENT;
        d->network_error = 1;
    }
    *presult = JS_UNDEFINED;
    return 0;
}

static const IdlStepDecl XHR_ABORT_DECL = {
    js_xhr_abort_step, sizeof(JSXhrAbortState), js_xhr_abort_visit, NULL,
    "XHR §3.5.7 abort()", ABORT_STEPS
};

#define XHR_CTOR_STAGES(X) \
    X(XHR_CTOR_BUILD, "XHR §3.1 new XMLHttpRequest() step 1 (set this's upload object to a new " \
                      "XMLHttpRequestUpload object)")
enum { IDL_STEP_STAGE_BASE(XHR_CTOR_STAGES) XHR_CTOR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const XHR_CTOR_STEPS[] = { XHR_CTOR_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { int unused; } JSXhrCtorState;
static void js_xhr_ctor_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSXhrCtorState *s = st;
    (void)ctx; (void)s; (void)v;
}

static int js_xhr_ctor_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    JSValue obj, proto, upload;
    XhrData *d;

    (void)st; (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == XHR_CTOR_BUILD, "the XMLHttpRequest constructor resumed at a stage §3.1 does not have");
    proto = JS_GetClassProto(ctx, g_xhr_class);
    DCHECK(!JS_IsNull(proto), "an XMLHttpRequest was constructed in a realm that never ran its install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_xhr_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) return -1;
    proto = JS_GetClassProto(ctx, g_upload_class);
    DCHECK(!JS_IsNull(proto), "an XMLHttpRequestUpload was built in a realm that never ran its install");
    upload = JS_NewObjectProtoClass(ctx, proto, g_upload_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(upload)) { JS_FreeValue(ctx, obj); return -1; }
    d = c_alloc_record(sizeof *d);   /* a record the capture opens to a flow's writes (solver/c_alloc.h) */
    /* Initialization, not writes: the record is unreachable until JS_SetOpaque and its slots hold nothing to
       release, so these are assigned directly and not through xhr_set. */
    d->upload = upload;
    d->method = d->url = d->url_src = d->request_body = d->override_mime =
        d->response_object = JS_NULL;
    d->request_body_unknown = JS_UNDEFINED;
    d->author_headers = JS_NewArray(ctx);
    d->response_headers = JS_NewArray(ctx);
    d->status_text = JS_NewString(ctx, "");
    d->sent_at = JS_UNDEFINED;
    d->response_url = JS_NewString(ctx, "");
    d->received = JS_NewArrayBufferCopy(ctx, (const uint8_t *)"", 0);
    d->timeout = JS_NewInt32(ctx, 0);   /* §3: "timeout — an unsigned integer, initially 0" */
    d->state = XHR_UNSENT;
    d->network_error = 1;   /* §3: "response — a response, initially a network error" */
    d->request_prov = -1;   /* no request has been composed — see the field */
    d->request_pinned = -1; /* …nor a witness mark for one */
    d->request_driven = -1; /* …nor a drive mark */
    JS_SetOpaque(obj, d);
    *presult = obj;
    return 0;
}

static const IdlStepDecl XHR_CTOR_DECL = {
    js_xhr_ctor_step, sizeof(JSXhrCtorState), js_xhr_ctor_visit, NULL,
    "XHR §3.1 new XMLHttpRequest()", XHR_CTOR_STEPS
};

/* §3's longer `open` overload. §3.5.1 step 7 decides an omitted `async` by the argument count, so an explicit
   `undefined` is false; the body tests `argc`. */
static const IdlArgType OPEN_ARGS[5] = {
    IDL_BYTESTRING, IDL_USVSTRING, IDL_BOOLEAN, IDL_USVSTRING_NULLABLE, IDL_USVSTRING_NULLABLE
};
static const IdlArgType SET_HEADER_ARGS[2] = { IDL_BYTESTRING, IDL_BYTESTRING };
static const IdlArgType GET_HEADER_ARGS[1] = { IDL_BYTESTRING };
static const IdlArgType OVERRIDE_ARGS[1] = { IDL_DOMSTRING };
static const IdlArgType SEND_ARGS[1] = { IDL_ANY };

void xhr_init(JSContext *ctx)
{
    JSClassDef xd = { "XMLHttpRequest", .finalizer = xhr_finalizer, .gc_mark = xhr_gc_mark };
    JSClassDef ud = { "XMLHttpRequestUpload" };
    JSClassDef ed = { "XMLHttpRequestEventTarget" };
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(g_xhr_rt == NULL || g_xhr_rt == rt, "XMLHttpRequest was declared into a second runtime");
    /* Declared once per agent, by core/platform.c's row. */
    DCHECK(!g_ready, "xhr_init ran twice — one instance is one document is one agent");
    g_xhr_rt = rt;
    JS_NewClassID(rt, &g_xhr_class);
    JS_NewClass(rt, g_xhr_class, &xd);
    JS_NewClassID(rt, &g_upload_class);
    JS_NewClass(rt, g_upload_class, &ud);
    JS_NewClassID(rt, &g_xhr_et_class);
    JS_NewClass(rt, g_xhr_et_class, &ed);

    g_ctor_stepid = idl_method_id_step(ctx, NULL, 0, NULL, 0, &XHR_CTOR_DECL, 0);
    g_open_stepid = idl_method_id_step(ctx, OPEN_ARGS, 5, NULL, 0, &XHR_OPEN_DECL, 0);
    idl_optional_from(2);
    g_send_stepid = idl_method_id_step(ctx, SEND_ARGS, 1, NULL, 0, &XHR_SEND_DECL, 0);
    idl_optional_from(0);
    g_abort_stepid = idl_method_id_step(ctx, NULL, 0, NULL, 0, &XHR_ABORT_DECL, 0);
    g_id_set_request_header = idl_method_id_step(ctx, SET_HEADER_ARGS, 2, NULL, 0, &XHR_SRH_DECL, 0);
    g_id_get_response_header = idl_method_id(ctx, GET_HEADER_ARGS, 1, js_xhr_get_response_header, 0);
    g_id_get_all = idl_method_id(ctx, NULL, 0, js_xhr_get_all_response_headers, 0);
    g_id_override_mime = idl_method_id(ctx, OVERRIDE_ARGS, 1, js_xhr_override_mime_type, 0);
    g_set_timeout_id = idl_setter_id(ctx, IDL_UNSIGNED_LONG, false, js_xhr_set_timeout, 0);
    g_set_with_credentials_id = idl_setter_id(ctx, IDL_BOOLEAN, false, js_xhr_set_with_credentials, 0);
    g_set_response_type_id = idl_setter_id(ctx, IDL_ENUM, false, js_xhr_set_response_type, 0);
    idl_arg_enum(0, RT_NAME);
    g_response_getter_id = idl_getter_id_step(ctx, &XHR_RESPONSE_DECL, 0);
    g_response_xml_getter_id = idl_getter_id_step(ctx, &XHR_RESPONSE_XML_DECL, 0);
    g_run_stepid = JS_RegisterStepDef(rt, &js_xhr_run_def);
    /* The @H edge census counts by this machine's stages, because send() is where a request is built and can
       throw or park before it is recorded. A program reaches it only by the constructor's name. */
    endpoint_xhr_edge_declare("XMLHttpRequest", SEND_STEPS, IDL_STEP_FIRST);
    /* §5's ProgressEvent belongs to this standard, so it is declared from here. */
    progress_event_init(ctx);
    g_ready = 1;
    agent_state_flag("xml_http_request", &g_ready, "the declaration latch");
    agent_state_ptr("xml_http_request", &g_xhr_rt, "the runtime this interface's machines were registered in");
    agent_state_class("xml_http_request", &g_xhr_class, "§3's XMLHttpRequest class");
    agent_state_class("xml_http_request", &g_upload_class, "§3.4's XMLHttpRequestUpload class");
    agent_state_class("xml_http_request", &g_xhr_et_class, "§3.3's XMLHttpRequestEventTarget class");
    agent_state_id("xml_http_request", &g_ctor_stepid, "§3.1's constructor machine");
    agent_state_id("xml_http_request", &g_open_stepid, "§3.5.1's open machine");
    agent_state_id("xml_http_request", &g_send_stepid, "§3.5.6's send machine");
    agent_state_id("xml_http_request", &g_abort_stepid, "§3.5.7's abort machine");
    agent_state_id("xml_http_request", &g_run_stepid, "the request-running machine");
    agent_state_id("xml_http_request", &g_id_set_request_header, "§3.5.2's setRequestHeader()");
    agent_state_id("xml_http_request", &g_id_get_response_header, "§3.6.4's getResponseHeader()");
    agent_state_id("xml_http_request", &g_id_get_all, "§3.6.5's getAllResponseHeaders()");
    agent_state_id("xml_http_request", &g_id_override_mime, "§3.6.7's overrideMimeType()");
    agent_state_id("xml_http_request", &g_set_timeout_id, "§3.5.3's timeout setter");
    agent_state_id("xml_http_request", &g_set_with_credentials_id, "§3.5.4's withCredentials setter");
    agent_state_id("xml_http_request", &g_set_response_type_id, "§3.6.8's responseType setter");
    agent_state_id("xml_http_request", &g_response_getter_id, "§3.6.9's response getter");
    agent_state_id("xml_http_request", &g_response_xml_getter_id, "§3.6.11's responseXML getter");
    realm_declare_intrinsic(xhr_install_realm);
}

/* §3's states, as `const unsigned short` on both the interface object and its prototype — which is what Web IDL
   §3.7.5 says a constant is, and what `client.DONE` in §3.6.4's own example reads. */
static const JSCFunctionListEntry XHR_CONSTANTS[] = {
    JS_PROP_INT32_DEF("UNSENT", XHR_UNSENT, JS_PROP_ENUMERABLE),
    JS_PROP_INT32_DEF("OPENED", XHR_OPENED, JS_PROP_ENUMERABLE),
    JS_PROP_INT32_DEF("HEADERS_RECEIVED", XHR_HEADERS_RECEIVED, JS_PROP_ENUMERABLE),
    JS_PROP_INT32_DEF("LOADING", XHR_LOADING, JS_PROP_ENUMERABLE),
    JS_PROP_INT32_DEF("DONE", XHR_DONE, JS_PROP_ENUMERABLE),
};

/* `setPrivateToken` comes from the Private State Token API's partial. Its steps only store a token for that
   API's send() change, which needs the issuing and redemption protocols and the `Sec-Private-State-Token`
   header. None is built, so installing it would answer a page's feature test with a capability that does
   nothing. core/fetch/request.c leaves `privateToken` off RequestInit for the same reason. */
static const char *const XHR_ABSENT[] = { "setPrivateToken" };

/* §3's three interface prototype objects and interface objects, for one realm. They are a realm's and not a
   Document's because the interfaces are exposed in workers too. Nothing here reads a Document: the members read
   the running realm when called. */
void xhr_install_realm(JSContext *ctx)
{
    JSValue et_p, up_p, xhr_p, prev;

    DCHECK(g_ready, "a realm asked for XMLHttpRequest.prototype before xhr_init declared it");
    prev = JS_GetClassProto(ctx, g_xhr_class);
    DCHECK(JS_IsNull(prev), "xhr_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);

    /* `interface XMLHttpRequestEventTarget : EventTarget` has only the seven event handler attributes. */
    et_p = event_target_derived_proto(ctx);
    idl_interface_tag(ctx, et_p, "XMLHttpRequestEventTarget");
    event_target_install_handlers(ctx, et_p, EH_XHR);

    /* `interface XMLHttpRequestUpload : XMLHttpRequestEventTarget` — no members of its own. */
    up_p = JS_NewObjectProto(ctx, et_p);
    CHECK(!JS_IsException(up_p), "XMLHttpRequestUpload.prototype could not be allocated");
    idl_interface_tag(ctx, up_p, "XMLHttpRequestUpload");

    xhr_p = JS_NewObjectProto(ctx, et_p);
    CHECK(!JS_IsException(xhr_p), "XMLHttpRequest.prototype could not be allocated");
    idl_interface_tag(ctx, xhr_p, "XMLHttpRequest");
    event_target_install_handlers(ctx, xhr_p, EH_XHR_READYSTATE);
    idl_install_members(ctx, xhr_p, XHR_CONSTANTS);
    idl_install_accessor(ctx, xhr_p, "readyState", js_xhr_get_ready_state, 0, -1);
    idl_install_method(ctx, xhr_p, "open", g_open_stepid);
    idl_install_method(ctx, xhr_p, "setRequestHeader", g_id_set_request_header);
    idl_install_accessor(ctx, xhr_p, "timeout", js_xhr_get_timeout, 0, g_set_timeout_id);
    idl_install_accessor(ctx, xhr_p, "withCredentials", js_xhr_get_with_credentials, 0,
                         g_set_with_credentials_id);
    idl_install_accessor(ctx, xhr_p, "upload", js_xhr_get_upload, 0, -1);
    idl_install_method(ctx, xhr_p, "send", g_send_stepid);
    idl_install_method(ctx, xhr_p, "abort", g_abort_stepid);
    idl_install_accessor(ctx, xhr_p, "responseURL", js_xhr_get_response_url, 0, -1);
    idl_install_accessor(ctx, xhr_p, "status", js_xhr_get_status, 0, -1);
    idl_install_accessor(ctx, xhr_p, "statusText", js_xhr_get_status_text, 0, -1);
    idl_install_method(ctx, xhr_p, "getResponseHeader", g_id_get_response_header);
    idl_install_method(ctx, xhr_p, "getAllResponseHeaders", g_id_get_all);
    idl_install_method(ctx, xhr_p, "overrideMimeType", g_id_override_mime);
    idl_install_accessor(ctx, xhr_p, "responseType", js_xhr_get_response_type, 0, g_set_response_type_id);
    idl_install_accessor_step(ctx, xhr_p, "response", g_response_getter_id, -1);
    idl_install_accessor(ctx, xhr_p, "responseText", js_xhr_get_response_text, 0, -1);
    idl_install_accessor_step(ctx, xhr_p, "responseXML", g_response_xml_getter_id, -1);
    idl_members_excluded(ctx, xhr_p, "XMLHttpRequest", XHR_ABSENT,
                         (int)(sizeof(XHR_ABSENT) / sizeof(XHR_ABSENT[0])),
                         "PRIVATE STATE TOKEN API §8.1 Attach PrivateToken's three steps end in \"Set this's "
                         "private state token to privateToken\", and the only reader of that store is PRIVATE "
                         "STATE TOKEN API §8.2 send() monkeypatch, feeding a header field and an issuing and "
                         "redemption protocol this user agent does not ship — so an installed member would "
                         "answer a page's typeof detection yes and then attach no token");

    /* Neither XMLHttpRequestEventTarget nor XMLHttpRequestUpload declares a constructor. The states are on the
       interface object and on the prototype (Web IDL §3.7.5 "Constants"). */
    {
        JSValue global = JS_GetGlobalObject(ctx);
        JSValue ctor;

        idl_define_global_property_reference(ctx, global, "XMLHttpRequestEventTarget",
                                            idl_interface_object(ctx, "XMLHttpRequestEventTarget", et_p));
        idl_define_global_property_reference(ctx, global, "XMLHttpRequestUpload",
                                            idl_interface_object(ctx, "XMLHttpRequestUpload", up_p));

        DCHECK(g_ctor_stepid >= 0, "XMLHttpRequest was installed before xhr_init declared its constructor");
        ctor = idl_step_constructor(ctx, "XMLHttpRequest", g_ctor_stepid);
        CHECK(!JS_IsException(ctor), "the XMLHttpRequest interface object could not be allocated");
        idl_install_members(ctx, ctor, XHR_CONSTANTS);
        JS_SetConstructor(ctx, ctor, xhr_p);
        idl_define_global_property_reference(ctx, global, "XMLHttpRequest", ctor);
        JS_FreeValue(ctx, global);
    }
    /* The realm owns the three from here. */
    JS_SetClassProto(ctx, g_xhr_et_class, et_p);
    JS_SetClassProto(ctx, g_upload_class, up_p);
    JS_SetClassProto(ctx, g_xhr_class, xhr_p);
    /* XHR §5's ProgressEvent installs itself with a realm intrinsic of its own (progress_event_init). */
}

void xhr_free(JSRuntime *rt)
{
    DCHECK(g_ready, "XMLHttpRequest was released in an agent that never declared it");
    DCHECK(rt == g_xhr_rt, "XMLHttpRequest was released against a runtime that is not the one it declared in");
    progress_event_free(rt);
    g_ready = 0;
    g_xhr_rt = NULL;
    g_ctor_stepid = g_open_stepid = g_send_stepid = g_abort_stepid = -1;
    g_run_stepid = -1;
    /* xhr_finalizer and xhr_gc_mark run after this, which is why they do not read the class id. */
    g_xhr_class = g_upload_class = g_xhr_et_class = 0;
    g_id_set_request_header = g_id_get_response_header = g_id_get_all = g_id_override_mime = -1;
    g_set_timeout_id = g_set_with_credentials_id = g_set_response_type_id = -1;
    g_response_getter_id = g_response_xml_getter_id = -1;
}
