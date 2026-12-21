/* HTML §8.4.1 "Opening the input stream" + §8.4.2 "Closing the input stream" steps 3-6 — see document_open.h
   for why the stream's lifetime is its own component and what it still owes core/frame/navigable.c. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/timing/thread_work.h"
#include "core/events/event_target.h"
#include "core/frame/window_proxy.h"
#include "core/html/document_open.h"
#include "core/html/html_parser_snapshot.h"   /* a fork arm's parser state, put back before it writes */
#include "core/html/html_parse.h"
#include "core/loader/document_load_timing.h"
#include "core/scripting.h"   /* step 16's parser takes its scripting flag from the Document */
#include "solver/static_guard.h"
#include "solver/cow.h"
#include "solver/dom_cow.h"
#include "solver/world.h"

/* The Document's active parser record (document_open.h), an own slot of its wrapper under a Symbol nothing
   publishes, so the COW delta captures it and each flow holds its own. `g_ready` and not a test of the key: a
   static JSValue is zero-initialised and zero is not JS_UNDEFINED. */
static JSValue g_key;
static bool    g_ready;

void document_open_init(JSContext *ctx)
{
    DCHECK(!g_ready, "document_open_init ran twice — the key is the agent's and is minted once in it");
    g_key = JS_NewPrivateSymbol(ctx, "activeParser");
    CHECK(!JS_IsException(g_key), "the Document's active parser record key could not be allocated");
    g_ready = true;
}

void document_open_free(JSRuntime *rt)
{
    DCHECK(g_ready, "document_open_free ran in an agent that never minted the key");
    JS_FreeValueRT(rt, g_key);
    g_key = JS_UNDEFINED;
    g_ready = false;
}

/* The record's fields, each spelled once. */
#define REC_EPOCH   "epoch"     /* html_parser_snapshot.h's arm record: the parser's write count at this flow's */
#define REC_SNAP    "snap"      /* last write, and the state that write left */
#define REC_LOAD    "load"      /* true: the load's parser, published while its parse task executes a script */
#define REC_NESTING "nesting"   /* the parser's script nesting level */
#define REC_KEPT    "kept"      /* input stream bytes the tokenizer has not reached (ArrayBuffer), or undefined */
#define REC_IP      "ip"        /* the insertion point, as its distance in bytes from the end of the kept bytes */
#define REC_PENDING "pending"   /* {el, url, slot, text}: a pending parsing-blocking script; `text` (ArrayBuffer)
                                   for an inline one, whose `url` is undefined */
#define REC_PAUSED  "paused"    /* a script-created parser waits in its own task (script_created_parser.h) */
#define REC_EOF     "eof"       /* §8.4.2 step 4's explicit EOF character stands at the end of the kept input */

/* An own-slot read, never a property lookup: a miss on a page-reachable object is the solver's absent-state seam
   (event_target.c's listener map states it). Owned: the record, or undefined while this flow holds none. */
static JSValue rec_get(JSContext *ctx, JSValueConst doc_obj)
{
    JSAtom k;
    JSValue v;

    DCHECK(g_ready && JS_IsObject(doc_obj),
           "the Document's parser record was asked for before its key existed, or of a Document with no wrapper");
    k = JS_ValueToAtom(ctx, g_key);
    if (JS_GetOwnSlot(ctx, &v, doc_obj, k) <= 0) v = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    return v;
}

/* `rec` is consumed; undefined drops the record. */
static void rec_set(JSContext *ctx, JSValueConst doc_obj, JSValue rec)
{
    JSAtom k = JS_ValueToAtom(ctx, g_key);

    JS_SetProperty(ctx, (JSValue)doc_obj, k, rec);
    JS_FreeAtom(ctx, k);
}

/* The record this flow holds, asserted present. Owned. */
static JSValue rec_held(JSContext *ctx, JSValueConst doc_obj, const char *why)
{
    JSValue rec = rec_get(ctx, doc_obj);

    DCHECK(JS_IsObject(rec), why);
    return rec;
}

static int64_t rec_int(JSContext *ctx, JSValueConst rec, const char *field)
{
    JSValue v = JS_GetPropertyStr(ctx, rec, field);
    int64_t n = 0;

    DCHECK(JS_IsNumber(v), "a parser record field that holds a count holds no number");
    JS_ToInt64(ctx, &n, v);
    return n;
}

static void rec_put(JSContext *ctx, JSValueConst rec, const char *field, JSValue v)
{
    CHECK(JS_SetPropertyStr(ctx, rec, field, v) >= 0, "OOM writing the Document's parser record");
}

/* A record holding `snap` and `epoch` (both moved in) and `kept` (moved in; undefined for none), with the
   insertion point just before the next input character. */
static JSValue rec_new(JSContext *ctx, JSValue snap, uint64_t epoch, bool load, int64_t nesting, JSValue kept)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);
    size_t n = 0;

    CHECK(!JS_IsException(rec), "OOM creating the Document's parser record");
    if (!JS_IsUndefined(kept)) JS_GetArrayBuffer(ctx, &n, kept);
    rec_put(ctx, rec, REC_EPOCH, JS_NewInt64(ctx, (int64_t)epoch));
    rec_put(ctx, rec, REC_SNAP, snap);
    rec_put(ctx, rec, REC_LOAD, JS_NewBool(ctx, load));
    rec_put(ctx, rec, REC_NESTING, JS_NewInt64(ctx, nesting));
    rec_put(ctx, rec, REC_KEPT, kept);
    rec_put(ctx, rec, REC_IP, JS_NewInt64(ctx, (int64_t)n));
    rec_put(ctx, rec, REC_PENDING, JS_UNDEFINED);
    rec_put(ctx, rec, REC_PAUSED, JS_FALSE);
    rec_put(ctx, rec, REC_EOF, JS_FALSE);
    return rec;
}

/* The kept bytes: a borrowed pointer valid while `*hold` (owned, free it) lives, and their count. */
static const lxb_char_t *rec_kept(JSContext *ctx, JSValueConst rec, JSValue *hold, size_t *n)
{
    *hold = JS_GetPropertyStr(ctx, rec, REC_KEPT);
    *n = 0;
    if (JS_IsUndefined(*hold)) return NULL;
    DCHECK(JS_IsArrayBuffer(*hold), "a parser record's kept input is neither bytes nor undefined");
    return JS_GetArrayBuffer(ctx, n, *hold);
}

/* The kept bytes become a ++ b ++ c. */
static void rec_put_kept(JSContext *ctx, JSValueConst rec, const lxb_char_t *a, size_t na, const lxb_char_t *b,
                         size_t nb, const lxb_char_t *c, size_t nc)
{
    size_t n = na + nb + nc;
    uint8_t *buf;
    JSValue v;

    if (n == 0) {
        rec_put(ctx, rec, REC_KEPT, JS_UNDEFINED);
        return;
    }
    buf = malloc(n);
    CHECK(buf != NULL, "OOM keeping a document.write's untokenized input");
    if (na) memcpy(buf, a, na);
    if (nb) memcpy(buf + na, b, nb);
    if (nc) memcpy(buf + na + nb, c, nc);
    v = JS_NewArrayBufferCopy(ctx, buf, n);
    free(buf);
    CHECK(!JS_IsException(v), "OOM keeping a document.write's untokenized input");
    rec_put(ctx, rec, REC_KEPT, v);
}

/* The Document carries one lxb_html_parser_t, outside every delta, and the record's epoch and snapshot are this
   flow's turn at it: enter puts this flow's state back when a sibling arm has written since, and leave counts
   this flow's write and records the state it left. */
static void rec_enter(JSContext *ctx, JSValueConst rec, lxb_dom_document_t *dom)
{
    JSValue snap = JS_GetPropertyStr(ctx, rec, REC_SNAP);

    html_parser_arm_enter(ctx, lxb_html_interface_document(dom), snap, (uint64_t)rec_int(ctx, rec, REC_EPOCH));
    JS_FreeValue(ctx, snap);
}

static void rec_leave(JSContext *ctx, JSValueConst rec, lxb_dom_document_t *dom)
{
    JSValue snap = JS_GetPropertyStr(ctx, rec, REC_SNAP);
    uint64_t epoch = 0;

    html_parser_arm_leave(ctx, lxb_html_interface_document(dom), &snap, &epoch);
    rec_put(ctx, rec, REC_SNAP, snap);
    rec_put(ctx, rec, REC_EPOCH, JS_NewInt64(ctx, (int64_t)epoch));
}

bool document_insertion_point_defined(JSContext *ctx, JSValueConst doc_obj)
{
    JSValue rec = rec_get(ctx, doc_obj);
    bool held = JS_IsObject(rec);

    JS_FreeValue(ctx, rec);
    return held;
}

/* The record a script-created parser holds: one this flow opened, not the load's. */
static bool rec_is_script_created(JSContext *ctx, JSValueConst rec)
{
    JSValue v;
    bool load;

    if (!JS_IsObject(rec)) return false;
    v = JS_GetPropertyStr(ctx, rec, REC_LOAD);
    load = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return !load;
}

int64_t document_parser_nesting(JSContext *ctx, JSValueConst doc_obj)
{
    JSValue rec = rec_held(ctx, doc_obj, "a script nesting level was asked of a Document whose insertion point "
                                         "is undefined in this flow");
    int64_t n = rec_int(ctx, rec, REC_NESTING);

    JS_FreeValue(ctx, rec);
    return n;
}

int64_t document_parser_script_nesting(JSContext *realm)
{
    JSValueConst doc_obj = document_object(realm);

    return 1 + (document_insertion_point_defined(realm, doc_obj) ? document_parser_nesting(realm, doc_obj) : 0);
}

JSValue document_parser_record(JSContext *ctx, JSValueConst doc_obj) { return rec_get(ctx, doc_obj); }

static bool rec_flag(JSContext *ctx, JSValueConst doc_obj, const char *field)
{
    JSValue rec = rec_held(ctx, doc_obj, "a parser state was asked of a Document with no parser record in this flow");
    JSValue v = JS_GetPropertyStr(ctx, rec, field);
    bool on;

    DCHECK(JS_IsBool(v), "a parser record's flag is not a boolean");
    on = JS_ToBool(ctx, v) != 0;
    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, rec);
    return on;
}

bool document_parser_paused(JSContext *ctx, JSValueConst doc_obj) { return rec_flag(ctx, doc_obj, REC_PAUSED); }

bool document_parser_eof_due(JSContext *ctx, JSValueConst doc_obj) { return rec_flag(ctx, doc_obj, REC_EOF); }

void document_parser_set_paused(JSContext *ctx, JSValueConst doc_obj, bool paused)
{
    JSValue rec = rec_held(ctx, doc_obj, "a parser was paused or continued on a Document with no parser record");

    DCHECK(rec_is_script_created(ctx, rec), "the load's parser was paused in a script-created parser's task");
    rec_put(ctx, rec, REC_PAUSED, JS_NewBool(ctx, paused));
    JS_FreeValue(ctx, rec);
}

void document_parser_insert(JSContext *ctx, JSValueConst doc_obj, const lxb_char_t *text, size_t size)
{
    JSValue rec = rec_held(ctx, doc_obj, "HTML §8.4.3 step 10 inserted into a Document whose insertion point is "
                                         "undefined in this flow — step 9 opens a stream first");
    JSValue hold;
    size_t n;
    const lxb_char_t *p = rec_kept(ctx, rec, &hold, &n);
    int64_t d = rec_int(ctx, rec, REC_IP);

    DCHECK(d >= 0 && (size_t)d <= n, "the insertion point stands outside the kept input it is relative to");
    /* The insertion point is relative to the character after it, so it keeps its distance from the end. */
    rec_put_kept(ctx, rec, p, n - (size_t)d, text, size, p ? p + (n - (size_t)d) : NULL, (size_t)d);
    JS_FreeValue(ctx, hold);
    JS_FreeValue(ctx, rec);
}

bool document_parser_pending(JSContext *ctx, JSValueConst doc_obj)
{
    JSValue rec = rec_held(ctx, doc_obj, "a pending parsing-blocking script was asked of a Document with no "
                                         "parser record in this flow");
    JSValue v = JS_GetPropertyStr(ctx, rec, REC_PENDING);
    bool pending = JS_IsObject(v);

    JS_FreeValue(ctx, v);
    JS_FreeValue(ctx, rec);
    return pending;
}

STATIC_ACTIVATION static bool g_writing;

bool document_parser_writing(void) { return g_writing; }

void document_parser_process(JSContext *ctx, JSValueConst doc_obj, lxb_dom_document_t *dom,
                             ScriptImmediate *script)
{
    JSValue rec = rec_held(ctx, doc_obj, "HTML §8.4.3 step 11 ran with no parser record in this flow");
    JSValue hold;
    size_t n, upto, used;
    const lxb_char_t *p = rec_kept(ctx, rec, &hold, &n);
    int64_t d = rec_int(ctx, rec, REC_IP);

    DCHECK(!document_parser_pending(ctx, doc_obj),
           "HTML §8.4.3 step 11 processed input while the Document's pending parsing-blocking script is not null");
    DCHECK(d >= 0 && (size_t)d <= n, "the insertion point stands outside the kept input it is relative to");
    upto = n - (size_t)d;
    if (upto > 0) {
        /* "Stopping when the tokenizer reaches the insertion point": it is reached when nothing before it is
           left. The state is recorded at a pause too, since the paused script may fork. */
        rec_enter(ctx, rec, dom);
        g_writing = true;
        used = html_parse_document_write_to_script(lxb_html_interface_document(dom), p, upto, script);
        g_writing = false;
        rec_leave(ctx, rec, dom);
        rec_put_kept(ctx, rec, p + used, n - used, NULL, 0, NULL, 0);
    }
    JS_FreeValue(ctx, hold);
    JS_FreeValue(ctx, rec);
}

void document_parser_hold_pending(JSContext *ctx, JSValueConst doc_obj, ScriptImmediate *script)
{
    JSValue rec = rec_held(ctx, doc_obj, "a pending parsing-blocking script was handed to a Document with no "
                                         "parser record in this flow");
    JSValue p = JS_NewObjectProto(ctx, JS_NULL);

    DCHECK(html_script_immediate_blocks(script) && script->el != NULL && (script->url != NULL) == (script->slot > 0) &&
           (script->url != NULL) != (script->text != NULL),
           "a report that is no pending parsing-blocking script was handed to the Document as one");
    DCHECK(!document_parser_pending(ctx, doc_obj),
           "a second pending parsing-blocking script was made while one is pending — step 11 tokenizes nothing then");
    CHECK(!JS_IsException(p), "OOM holding a pending parsing-blocking script");
    rec_put(ctx, p, "el", node_wrap(ctx, lxb_dom_interface_node(script->el)));
    rec_put(ctx, p, "url", script->url ? JS_NewString(ctx, script->url) : JS_UNDEFINED);
    rec_put(ctx, p, "text", script->text ? JS_NewArrayBufferCopy(ctx, (const uint8_t *)script->text, script->text_n)
                                         : JS_UNDEFINED);
    rec_put(ctx, p, "slot", JS_NewInt64(ctx, script->slot));
    rec_put(ctx, rec, REC_PENDING, p);
    html_script_immediate_free(script);
    JS_FreeValue(ctx, rec);
}

void document_parser_take_pending(JSContext *ctx, JSValueConst rec, ScriptImmediate *script)
{
    JSValue p = JS_GetPropertyStr(ctx, rec, REC_PENDING), el, url, text;

    DCHECK(!html_script_immediate_owed(script), "a pending script was taken into a report that is already full");
    if (JS_IsObject(p)) {
        el = JS_GetPropertyStr(ctx, p, "el");
        url = JS_GetPropertyStr(ctx, p, "url");
        text = JS_GetPropertyStr(ctx, p, "text");
        script->el = lxb_dom_interface_element(node_of(el));
        script->type = SCRIPT_TYPE_CLASSIC;
        script->slot = rec_int(ctx, p, "slot");
        DCHECK(script->el != NULL, "a pending parsing-blocking script's element wrapper names no element");
        if (JS_IsUndefined(url)) {
            const uint8_t *b = JS_GetArrayBuffer(ctx, &script->text_n, text);

            DCHECK(b != NULL && script->text_n > 0, "a pending inline script holds no source text");
            script->text = malloc(script->text_n + 1);
            CHECK(script->text != NULL, "OOM reading a pending inline script's source text");
            memcpy(script->text, b, script->text_n);
            script->text[script->text_n] = '\0';
            script->waits = true;
        } else {
            const char *u = JS_ToCString(ctx, url);

            CHECK(u != NULL && (script->url = strdup(u)) != NULL,
                  "OOM reading a pending parsing-blocking script's address");
            JS_FreeCString(ctx, u);
        }
        JS_FreeValue(ctx, text);
        JS_FreeValue(ctx, url);
        JS_FreeValue(ctx, el);
        rec_put(ctx, rec, REC_PENDING, JS_UNDEFINED);
    }
    JS_FreeValue(ctx, p);
}

int64_t document_parser_script_enter(JSContext *ctx, JSValueConst doc_obj)
{
    JSValue rec = rec_held(ctx, doc_obj, "a parser executed a script on a Document with no parser record in "
                                         "this flow");
    JSValue hold;
    size_t n;
    int64_t old = rec_int(ctx, rec, REC_IP);

    rec_kept(ctx, rec, &hold, &n);
    JS_FreeValue(ctx, hold);
    rec_put(ctx, rec, REC_IP, JS_NewInt64(ctx, (int64_t)n));   /* just before the next input character */
    rec_put(ctx, rec, REC_NESTING, JS_NewInt64(ctx, rec_int(ctx, rec, REC_NESTING) + 1));
    JS_FreeValue(ctx, rec);
    return old;
}

void document_parser_script_leave(JSContext *ctx, JSValueConst doc_obj, int64_t old_ip)
{
    JSValue rec = rec_get(ctx, doc_obj), hold;
    int64_t nesting;
    size_t n;

    /* A script-created parser the script closed has no record left to restore. */
    if (!JS_IsObject(rec)) return;
    nesting = rec_int(ctx, rec, REC_NESTING);
    rec_kept(ctx, rec, &hold, &n);
    JS_FreeValue(ctx, hold);
    DCHECK(nesting > 0 && old_ip >= 0 && (size_t)old_ip <= n,
           "a parser-executed script ended with the script nesting level at zero, or its old insertion point "
           "past the kept input it is relative to");
    rec_put(ctx, rec, REC_NESTING, JS_NewInt64(ctx, nesting - 1));
    rec_put(ctx, rec, REC_IP, JS_NewInt64(ctx, old_ip));
    JS_FreeValue(ctx, rec);
}

void document_parser_load_publish(JSContext *ctx, JSValueConst doc_obj, JSValue *snap, uint64_t *epoch,
                                  JSValue *kept)
{
    JSValue rec = rec_get(ctx, doc_obj);

    DCHECK(!JS_IsObject(rec) && JS_IsObject(*snap) && *epoch != 0,
           "the load published its parser record over a record this flow already holds, or holds none to publish "
           "— HTML §8.4.1 step 5 keeps a script-created parser out while the load's script runs");
    JS_FreeValue(ctx, rec);
    rec_set(ctx, doc_obj, rec_new(ctx, *snap, *epoch, true, 1, *kept));
    *snap = JS_UNDEFINED;
    *epoch = 0;
    *kept = JS_UNDEFINED;
}

void document_parser_load_take(JSContext *ctx, JSValueConst doc_obj, JSValue *snap, uint64_t *epoch, JSValue *kept,
                               ScriptImmediate *pending)
{
    JSValue rec = rec_held(ctx, doc_obj, "the load took back a parser record it never published");

    DCHECK(!rec_is_script_created(ctx, rec) && rec_int(ctx, rec, REC_NESTING) == 1 && JS_IsUndefined(*snap),
           "the load took back a record that is not its own, or one whose script nesting level a nested run left "
           "raised");
    *snap = JS_GetPropertyStr(ctx, rec, REC_SNAP);
    *epoch = (uint64_t)rec_int(ctx, rec, REC_EPOCH);
    *kept = JS_GetPropertyStr(ctx, rec, REC_KEPT);
    document_parser_take_pending(ctx, rec, pending);
    JS_FreeValue(ctx, rec);
    rec_set(ctx, doc_obj, JS_UNDEFINED);
}

/* §8.4.1 step 9's "erase all event listeners and handlers", over one node, and ONLY where there is something
   to erase. §2.7's listener list and §8.1.7.2's handler map are both stored on the node's WRAPPER (core/events/
   event_target.c), and a wrapper is minted by the first reach that needs one — so a node without one has never
   been reached by the page and holds neither. That is a positive statement about where the state lives, not an
   optimisation: minting a wrapper here to erase nothing would also make one per node of the tree being thrown
   away, in the realm of whichever flow happened to call `open()`. */
static void erase_listeners_of(JSContext *ctx, lxb_dom_node_t *n)
{
    JSValueConst w = node_wrap_peek(n);

    if (JS_IsObject(w)) event_target_erase_all(ctx, w);
}

/* HTML §8.4.1 "Opening the input stream" STEP 13 — "Set document's is initial about:blank to false" — over the
   storage core/frame/window_proxy.h keeps §3.1.1 "The Document object"'s flag in: a byte on the NAVIGABLE
   holding the flag's negation, because a navigable's initial Document has no realm to hold one until something
   reaches through it.
   IT IS AN UNCONDITIONAL SET AND THAT IS THE WHOLE OF THE STEP. A DCHECK stood here asserting the flag was
   ALREADY false, which asserted the negation of the case the step is written for: §7.4 creates every navigable
   holding an initial `about:blank`, so a `document.write` into a fresh frame — the commonest arrival at these
   steps on the real web — reaches step 13 with the flag SET, by construction rather than by accident.
   A DOCUMENT WITH NO NAVIGABLE NEEDS NO WRITE, and that is §3.1.1's own initial value rather than a skipped
   step: the flag is "a boolean, initially false", only §7.4's create-a-new-navigable ever makes one true, and a
   Document that has no navigable was never handed one. A realm-less Document is the same statement one level
   further out — this engine keeps a Document's Window, and therefore its navigable, in the realm. */
static void open_clear_initial_about_blank(JSContext *realm)
{
    JSValueConst proxy;

    if (realm == NULL) return;
    proxy = document_window_proxy(realm);
    if (!window_proxy_is(proxy)) return;
    window_proxy_clear_initial_about_blank(proxy);
}

void document_open_start(JSContext *ctx, JSStepHdr *hdr, DocumentOpenState *s, JSValueConst doc_obj,
                         lxb_dom_document_t *dom, int base, int after)
{
    lxb_dom_node_t *dnode = lxb_dom_interface_node(dom);
    JSContext *realm = document_active_realm_of(dnode);

    DCHECK(s->dom == NULL, "a second run of HTML §8.4.1's document open steps was started on one state");
    memset(s, 0, sizeof *s);
    s->dom = dom;
    s->after = after;
    s->ev = JS_UNDEFINED;
    {
        int k;

        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
    }

    /* STEPS 1 AND 2 — the XML throw and the throw-on-dynamic-markup-insertion counter — ARE THE CALLER'S here,
       and they are asserted rather than restated. Every entry into these steps in this engine is §8.4.3 step
       9.2 or the `open()` member, and both perform §8.4.3/§8.4.1's identical first two steps before they get
       here; a second copy would be two statements of one throw with a window between them for them to drift.
       The counter is DECIDED and not read, for the reason core/html/document_write.c states at its own step 7:
       §13.2.6.1 "Creating and inserting nodes" is the only algorithm that raises it, around a custom element
       constructor the PARSER runs, and this engine's tree construction runs none. */
    DCHECK(strcmp(document_content_type_of(dom), "text/html") == 0,
           "§8.4.1 step 1 — the document open steps were reached with an XML document. Both entries throw "
           "\"InvalidStateError\" for one before they call this, so an XML document arriving here is an entry "
           "that skipped its own step 1");

    /* STEPS 3 AND 4 — entryDocument, and the SecurityError for an entry document of another origin.
       THE ENTRY DOCUMENT IS NOT REACHABLE IN THIS ENGINE and this is the same substitution core/frame/
       location.c and core/timing/timer.c make with their own §7.2.4 and §8.7 entry settings objects: a C
       member runs in the realm that DEFINED it (`js_call_c_function` takes `p->u.cfunc.realm`), so what is
       reachable is the RELEVANT settings object. The answer to STEP 4 is a CONSTANT because of what an
       instance IS — an origin-keyed agent cluster (§Security), so every realm the entry could be is same
       origin with every Document this agent hosts — and the premise is what is checked here rather than the
       comparison. It is a real check: a Document a PEER instance holds fails it.
       WHERE THE SUBSTITUTION IS NOT FREE IS STEP 12, and it is stated there. */
    DCHECK(realm == NULL || world_doc_hosted(document_doc(realm)),
           "§8.4.1 step 4's same-origin check ran against a Document a PEER INSTANCE holds — an instance is an "
           "origin-keyed agent cluster, so a Document this agent hosts is same origin with every realm the "
           "entry global object could be, and that premise is the ONLY reason this check can be a constant. A "
           "Document that lives elsewhere needs the real comparison, and a \"SecurityError\" DOMException for "
           "the entry documents that fail it");

    /* STEP 5 — "If document has an active parser whose script nesting level is greater than 0, then return
       document": a script the load's parser or a script-created parser is executing. The record is this flow's,
       on the target document, so a caller in another realm asks about `document`'s parser. */
    {
        JSValue rec = rec_get(ctx, doc_obj);
        bool nested = JS_IsObject(rec) && rec_int(ctx, rec, REC_NESTING) > 0;

        JS_FreeValue(ctx, rec);
        if (nested) {
            hdr->stage = after;
            return;
        }
    }

    /* STEP 6 — "if document's unload counter is greater than 0, then return document", which its note explains
       as ignoring `open()` from a beforeunload, pagehide or unload handler. §7.5.9 "Unloading documents" is the
       only algorithm that raises that counter and this engine HAS those steps (core/frame/document_lifecycle.c
       runs them as a machine), so this is an absence with a producer rather than a decided constant: a
       `document.write` from an unload handler is performed here where a browser ignores it. The counter has to
       be raised and lowered by the unload machine's own stages — a C bracket around a work item reads the
       wrong flow's state, which is the defect core/dom/document_current_script.h records — and it is that
       machine's to add, not this algorithm's to guess. It is not written as `if (0)`: a condition over a
       constant reads as a check and is not one. */
    /* STEP 7 — "If document's active parser was aborted is true, then return document." */
    if (realm != NULL && document_active_parser_was_aborted(realm)) {
        hdr->stage = after;
        return;
    }

    /* STEP 8 — "If document's node navigable is non-null and document's node navigable's ongoing navigation is
       a navigation ID, then stop loading document's node navigable." THIS ENGINE HAS NO ENTRY FOR IT AND NO
       WAY TO ASK THE QUESTION: core/frame/navigable.c neither exposes an ongoing navigation nor a stop, so a
       `document.open()` that races a navigation of the same navigable leaves that navigation running and its
       document arrives on top of the one these steps just built. It is named here rather than approximated
       because the approximations available (treating a parked host request as the navigation, or asking
       whether this flow is the one navigating) are both about the FLOW and the question is about the
       NAVIGABLE. */
    /* The load's parser still takes the document's bytes, and this flow holds no record of one: a task outside the
       load's scripts. Release takes step 5's return, so §8.4.3 step 10 sees no insertion point. It is not step 8's
       case: a document's own load leaves no ongoing navigation (the apply the history step nulls it when the
       document becomes active), so it is step 16's new parser replacing the load's. Chrome 153.0.8010.12 detaches
       the load's parser there without aborting it: from a timer during the load, open, write and close run, the
       load's pending parsing-blocking script and the markup after it never run, no `readystatechange` fires before
       step 9 erases the listeners, and the write after open is not refused. */
    if (!document_insertion_point_defined(ctx, doc_obj) && realm != NULL && document_load_parser_standing(realm)) {
        DFAIL("HTML §8.4.1 step 16: the document open steps ran while the document's load parser stands, from a task "
              "outside its scripts. Build the load parser's detach as step 16 replaces it: its parse task ends with "
              "its pending parsing-blocking script dropped and its remaining input discarded, with no readiness "
              "change and active parser was aborted left false, as Chrome does");
        hdr->stage = after;
        return;
    }

    /* Steps 9-11 are document_open_run's: step 9's walk is the document's size and step 11 is DOM §4.2.3
       replace all, so each rests per node. */
    s->cursor = dnode;
    hdr->stage = base + DOCUMENT_OPEN_PHASE_ERASE;
}

/* HTML §8.4.1 document open steps 12-17, with what step 11 leaves this engine to put right: the selection and
   the parser's head element pointer both name nodes that have just left the tree. */
static void document_open_finish(JSContext *ctx, JSValueConst doc_obj, lxb_dom_document_t *dom)
{
    JSContext *realm = document_active_realm_of(lxb_dom_interface_node(dom));
    lxb_status_t st;

    /* …AND SELECTION API §2's SINGLETON, REPLACED WITH THE TREE IT POINTED INTO. §2's note states the one
       writer besides the install — "it gets replaced with a new object when Document.open() is called" — and
       HERE is where the object it describes stops being about anything: every node the old selection could
       have been anchored in has just left the tree. Placed after the removal rather than before it so the
       fresh object is never momentarily the selection of the OLD tree, which is the ordering the note's own
       sentence implies and the only one under which a reader of `getSelection()` between the two lines could
       not observe a mixture.
       THE RECORD OWNS THE SLOT AND PERFORMS THE SWAP — core/dom/document.c's `document_replace_selection`,
       which leaves a document with no browsing context without one rather than minting it a selection §4.1
       must answer null for. Until this line existed, core/dom/selection.c asserted at `getSelection()` that
       no producer for this replacement had been built; that assertion is retired by this call and deleted at
       its site, because a crash that outlives the absence it names is the failure mode this project rates
       worst. */
    document_replace_selection(ctx, doc_obj);
    /* …AND THE PARSER'S HEAD ELEMENT POINTER (HTML §13.2.4.4 "The element pointers"), which names a node that
       has just left the tree and which the new parser starts without: §13.2.4.1 "The insertion mode"'s
       "reset the insertion mode appropriately" reads it. It is the one tree-builder pointer lexbor keeps on
       the document; the doctype, the document element, `head` and `body` are read from the tree. Through the POD latch for the reason
       step 15 is: it is a field of the shared Lexbor document. */
    {
        lxb_html_document_t *html_doc = lxb_html_interface_document(dom);

        cow_capture_host_state(ctx, doc_obj, &html_doc->parser_head_pointer,
                               sizeof html_doc->parser_head_pointer);
        html_doc->parser_head_pointer = NULL;
    }

    /* STEP 12 — "If document is fully active: let newURL be a copy of entryDocument's URL; if entryDocument is
       not document, then set newURL's fragment to null; run the URL and history update steps with document and
       newURL."
       IT IS A NO-OP HERE AND THE REASON IS THE SUBSTITUTION AT STEPS 3-4, not an omission: with the RELEVANT
       document standing in for the ENTRY document, entryDocument IS document, so newURL is a copy of the
       document's own URL and §7.4.4 "Non-fragment synchronous \"navigations\""'s update writes the address it
       already has. WHAT THE SUBSTITUTION COSTS IS
       EXACTLY THIS STEP — a same-origin `otherFrame.contentDocument.open()` must move the OTHER document's
       address to the CALLER's, and this engine leaves it where it was. Closing it needs the entry global
       object, which is a fact about the running SCRIPT and not about any realm a C member can reach; the
       engine's own flow machinery is what knows which document's program is executing. */

    /* STEP 13 — "Set document's is initial about:blank to false."
       WHAT THE FLAG DECIDES ONCE IT IS FALSE is why this step is not bookkeeping: §7.4.4 "Non-fragment
       synchronous \"navigations\""'s URL and history update steps read it at their step 4 ("if document's is
       initial about:blank is true, then set historyHandling to \"replace\""), so a page that opens a window,
       writes into it and then navigates it gets the history entry the navigation should push instead of a
       replace for ever after; and §7.5.8 "Finishing the loading process" distinguishes at its step 3 the
       initial `about:blank` Document of a frame — whose container is still null there — from a Document a load
       produced, which is a `load` event fired or not fired. */
    open_clear_initial_about_blank(realm);

    /* STEP 14 — "If document's iframe load in progress flag is set, then set document's mute iframe load
       flag." Both flags are §4.8.5 "The iframe element"'s, raised around the iframe load event steps, and this
       engine keeps neither: core/html/html_iframe.c fires the container's `load` from §7.5.8 without the
       re-entrancy bracket the two flags form. The absence is that component's and shows up there first — a
       `document.open()` from inside an iframe's own `load` handler fires a second load — so it is named and
       not guessed at from here. */

    /* STEP 15 — "Set document to no-quirks mode." Through the POD latch, because `compat_mode` is a field on
       the shared Lexbor document and a flow that opened the document must not change what its siblings parse
       against: DOM §4.5's mode decides §13.2.6's quirks behaviour and CSSOM's comparisons. */
    cow_capture_host_state(ctx, doc_obj, &dom->compat_mode, sizeof dom->compat_mode);
    dom->compat_mode = LXB_DOM_DOCUMENT_CMODE_NO_QUIRKS;

    /* STEPS 16 AND 17 — create an HTML parser and associate it with document, and set the insertion point to
       just before the end of the (empty) input stream. ONE CALL, because in Lexbor the input stream is the
       tokenizer's own cursor rather than a buffer this engine holds (core/html/html_parse.h states it at the
       entry), so a parse opened over zero bytes IS a parser standing at the end of an empty stream.
       DOM_PARSE_ROOT_SHARED because the tree being built is the ACTIVE document's, which every flow reads —
       the declaration §13.2.6's writes are captured under. §13.2.4.5 fixes the scripting flag at the parser's
       creation from the Document it is associated with (scripting_parser_mode): a same-origin parent can open a
       sandboxed document, whose parser then has scripting disabled.
       THE DOCUMENT HAS NO `documentElement` UNTIL SOMETHING IS WRITTEN, and that is a browser's answer too:
       §8.4.1 empties the tree at step 11 and §13.2.6 builds `html`/`head`/`body` out of the first token. */
    /* AND THE ONE PRECONDITION THE OPEN HAS, WHICH IS A DESTRUCTOR IN DISGUISE. Lexbor's
       `lxb_html_document_parse_chunk_begin` CLEANS the document first unless its `ready_state` is UNDEF or
       LOADING, and `lxb_html_document_clean` runs `lexbor_mraw_clean` over `mraw` and `text` — which
       core/dom/node_heap.h has made the AGENT'S, shared by every document in this instance. Opening a parse on
       a document whose load finished (lexbor's `lxb_html_tree_stop_parsing` leaves it COMPLETE) would hand
       back every chunk of every OTHER document while their trees still pointed into them.
       THE FIELD IS THE PARSER'S READY STATE AND NOT §3.1.5's READINESS, which is why setting it here is not a
       second statement of step 18: lexbor's has three values (UNDEF, LOADING, COMPLETE) and gates that clean,
       while §3.1.5's has "interactive" and is what `readyState` answers — core/dom/document.c holds that one in
       the realm's own record. What they agree on is the fact §8.4.1 is establishing at this moment: this
       document is being parsed again. Through the POD latch, like the other Lexbor fields this algorithm
       moves. */
    {
        lxb_html_document_t *html_doc = lxb_html_interface_document(dom);

        cow_capture_host_state(ctx, doc_obj, &html_doc->ready_state, sizeof html_doc->ready_state);
        html_doc->ready_state = LXB_HTML_DOCUMENT_READY_STATE_LOADING;
    }
    /* A sibling arm's script-created parser is open on this document and this flow holds none. */
    if (html_parse_stream_open(dom)) html_parser_arm_set_aside(ctx, lxb_html_interface_document(dom));
    st = html_parse_document_open(lxb_html_interface_document(dom), DOM_PARSE_ROOT_SHARED,
                                  scripting_parser_mode(lxb_dom_interface_node(dom)),
                                  document_allow_declarative_shadow_roots_of(dom),
                                  (const lxb_char_t *)"", 0);
    CHECK(st == LXB_STATUS_OK,
          "§8.4.1 step 16's parser could not be created — the document has already been emptied by step 11, so "
          "there is no state to return to and a page whose `document.write` silently did nothing would be "
          "reported on as a blank document it never built");
    if (realm != NULL) document_load_timing_parser_associated(realm);   /* step 16's association, read by §3.1.5 */
    /* The open is this flow's first write: a script-created parser at nesting level 0, its insertion point at
       the end of the empty stream. */
    {
        JSValue snap = JS_UNDEFINED;
        uint64_t epoch = 0;

        html_parser_arm_leave(ctx, lxb_html_interface_document(dom), &snap, &epoch);
        rec_set(ctx, doc_obj, rec_new(ctx, snap, epoch, false, 0, JS_UNDEFINED));
    }
}

int document_open_run(JSContext *ctx, JSStepHdr *hdr, DocumentOpenState *s, JSValueConst doc_obj, int base,
                      JSValue in, JSValue **out_cb, int *out_argc)
{
    lxb_dom_node_t *dnode = lxb_dom_interface_node(s->dom);
    int phase = hdr->stage - base;

    DCHECK(s->dom != NULL, "HTML §8.4.1's document open steps were resumed before they were started");
    DCHECK(phase == DOCUMENT_OPEN_PHASE_READINESS || JS_IsUndefined(in),
           "HTML §8.4.1's document open steps were handed an answer at a stage that asked for none");
    if (phase >= DOCUMENT_OPEN_PHASE_RA_RM_RANGES &&
        phase < DOCUMENT_OPEN_PHASE_RA_RM_RANGES + NODE_REPLACE_ALL_PHASE_N)
        return node_replace_all_run(ctx, hdr, &s->ra, base + DOCUMENT_OPEN_PHASE_RA_RM_RANGES);
    switch (phase) {
    case DOCUMENT_OPEN_PHASE_ERASE:                                            /* STEP 9 */
        if (s->cursor) {
            erase_listeners_of(ctx, s->cursor);
            thread_work_charge(THREAD_WORK_DOM_WALK, 1);
            s->cursor = shadow_root_next_in_shadow_including(ctx, s->cursor, dnode);
            return JS_STEP_YIELD;
        }
        hdr->stage = base + DOCUMENT_OPEN_PHASE_WINDOW;
        return JS_STEP_YIELD;

    case DOCUMENT_OPEN_PHASE_WINDOW:                                           /* STEP 10 */
        /* The Window is no descendant, and a `load` handler left on it would run again when the written
           document's parse ends. */
        if (document_active_realm_of(dnode) != NULL) {
            JSValueConst win = document_window_of(dnode);

            DCHECK(JS_IsObject(win),
                   "HTML §8.4.1 step 10: a Document with an active realm has no Window to erase the handlers of");
            event_target_erase_all(ctx, win);
        }
        /* Step 11: replace all with null within document, per flow through the remove machine. */
        node_replace_all_start(hdr, &s->ra, NULL, dnode, base + DOCUMENT_OPEN_PHASE_RA_RM_RANGES,
                               base + DOCUMENT_OPEN_PHASE_PARSER);
        return JS_STEP_YIELD;

    case DOCUMENT_OPEN_PHASE_PARSER:                                           /* STEPS 12-17 */
        document_open_finish(ctx, doc_obj, s->dom);
        STEP_GOTO(hdr->stage, base + DOCUMENT_OPEN_PHASE_READINESS, &s->fphase, NULL);
        return JS_STEP_YIELD;

    case DOCUMENT_OPEN_PHASE_READINESS: {                                      /* STEP 18 */
        /* "Update the current document readiness of document to 'loading'": its `readystatechange` "is actually
           unobservable to author code, because of the previous step which erased all event listeners and
           handlers that could observe it". A Document with no realm has nowhere to hold §3.1.5's readiness here
           (core/dom/document.c keeps it in the realm's own baseline record) and answers "complete" from
           document_readiness_of, which is the storage's gap rather than this step's. */
        JSContext *realm = document_active_realm_of(dnode);

        if (realm != NULL) {
            int r = document_readiness_loading_run(realm, &s->fphase, STEP_CB(s->cb), &s->ev, in, out_cb,
                                                   out_argc);

            if (r != 0) return r;
        } else {
            JS_FreeValue(ctx, in);
        }
        STEP_GOTO(hdr->stage, s->after, &s->fphase, NULL);
        return JS_STEP_YIELD;
    }

    default:
        DFAILF("HTML §8.4.1's document open steps were resumed at phase %d, outside the block their caller "
               "declared for them", phase);
        return JS_STEP_ABRUPT;
    }
}

void document_open_visit(JSContext *ctx, DocumentOpenState *s, JSStepVisit *v)
{
    int k;

    node_replace_all_visit(ctx, &s->ra, v);
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

/* Step 18's dispatch is a request, and it comes after the stream is open, so its stage is outside the span. */
const char *document_open_script_forbidden(int stage, int base)
{
    if (stage < base || stage >= base + DOCUMENT_OPEN_PHASE_READINESS) return NULL;
    return "HTML §8.4.1's document open steps run no script between step 9 and step 17: a listener that ran "
           "there would observe a document with half its listeners erased or no parser";
}

void document_close_input_stream(JSContext *ctx, JSValueConst doc_obj, lxb_dom_document_t *dom)
{
    JSValue rec = rec_get(ctx, doc_obj), hold;
    lxb_status_t st;
    size_t kept;

    /* STEP 3 — "If there is no script-created parser associated with this, then return." The load's parser,
       whose record a script it executes sees, is not one. */
    if (!rec_is_script_created(ctx, rec)) {
        JS_FreeValue(ctx, rec);
        return;
    }
    rec_kept(ctx, rec, &hold, &kept);
    JS_FreeValue(ctx, hold);
    /* STEP 4's explicit EOF character. STEP 5, "If this's pending parsing-blocking script is not null, then return",
       and a parser held by a style sheet: its own task reaches the character. After a close() from a script the
       parser executes, input that follows the script comes first, and the write that made it reaches the character. */
    if (document_parser_paused(ctx, doc_obj) || kept > 0 || document_parser_pending(ctx, doc_obj)) {
        rec_put(ctx, rec, REC_EOF, JS_TRUE);
        JS_FreeValue(ctx, rec);
        return;
    }
    /* STEP 6, the tokenizer run to that character, is lexbor's `chunk_end`, which is also §13.2.7 "The end". */
    rec_enter(ctx, rec, dom);
    st = html_parse_document_close(lxb_html_interface_document(dom));
    CHECK(st == LXB_STATUS_OK,
          "§8.4.2 step 6's tokenizer run did not complete — the document is left with an input stream that is "
          "neither open nor closed, and every later `document.write` would insert into a parser that will "
          "never emit its EOF");
    /* A write too: a sibling arm still holding the stream open sees the parser moved and restores. */
    html_parser_arm_closed(lxb_html_interface_document(dom));
    JS_FreeValue(ctx, rec);
    rec_set(ctx, doc_obj, JS_UNDEFINED);
}

bool document_open_stream_standing(JSContext *ctx, JSValueConst doc_obj)
{
    JSValue rec = rec_get(ctx, doc_obj);
    bool standing = rec_is_script_created(ctx, rec);

    JS_FreeValue(ctx, rec);
    return standing;
}

void document_open_stream_abort(JSContext *ctx, JSValueConst doc_obj, lxb_dom_document_t *dom)
{
    JSValue rec = rec_held(ctx, doc_obj, "a script-created parser this flow did not open was aborted");

    DCHECK(rec_is_script_created(ctx, rec), "the load's parser was aborted as a script-created one");
    rec_enter(ctx, rec, dom);
    html_parse_document_abort(lxb_html_interface_document(dom));
    html_parser_arm_closed(lxb_html_interface_document(dom));   /* a write, as the close is */
    JS_FreeValue(ctx, rec);
    rec_set(ctx, doc_obj, JS_UNDEFINED);
}
