/* The `script` element's parse state, HTML §4.12.1.1's preparation and HTML §4.12.1's `async` member — see html_script.h for
   why two booleans nobody else can store are a component. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>
#include <lexbor/ns/ns.h>

#include "check.h"
#include "quickjs.h"
#include "solver/dom_cow.h"
#include "solver/endpoint.h"
#include "solver/engine.h"
#include "core/dom/node.h"
#include "core/dom/text_content.h"   /* §4.12.1.1's "el's child text content" is DOM §4.11's, over DOM's own Text test */
#include "core/dom/element.h"    /* §4.12.1.1's children changed steps are RECORDED for the ONE drain that can run them */
#include "core/dom/document.h"   /* which DOCUMENT this program belongs to: the realm it is compiled in */
#include "core/dom/document_current_script.h"   /* "execute the script element" step 6's classic arm, steps 1-2 and 4 */
#include "core/dom/render_blocking.h"   /* step 35's "Block rendering on el" and "execute the script element" step 3 */
#include "core/frame/policy_container.h"   /* §4.12.1.1 step 21's inline check, asked of the NODE DOCUMENT's policy */
#include "core/events/report_exception.h"       /* §8.1.4.4 "Calling scripts" step 8's third bullet */
#include "core/events/event.h"           /* §4.12.1.1's error arm dispatches an Event, so it MINTS one */
#include "core/events/event_target.h"    /* …through DOM §2.9's one dispatch, which runs the PAGE's listeners */
#include "core/idl_args.h"       /* the `async` attribute's setter, declared like every other IDL member's */
#include "core/infra_json.h"   /* an import map's parse is Infra §6's call of %JSON.parse% */
#include "core/loader/import_map.h"   /* HTML §8.1.5.3, "execute the script element"'s `importmap` arm */
#include "core/loader/script_fetch.h"   /* §8.1.4.2 "fetch a classic script"'s ok-status test on a reply */
#include "core/fetch/fetch.h"   /* the reply record a parsing-blocking script's park answers with */
#include "solver/dyn_body.h"   /* the decoded source a parsing-blocking script is compiled from */
#include "core/html/document_open.h"   /* the parser's script nesting level */
#include "core/html/script_blocking_style_sheet.h"   /* HTML §4.2.7 */
#include "core/url/url.h"        /* HTML §4.12.1.1's "encoding-parsing a URL given src, relative to el's node document" */
#include "core/loader/data_block.h"
#include "core/html/html_base_element.h"
#include "core/html/parse_url.h"
#include "core/html/document_open.h"
#include "core/loader/document_scripts.h"   /* HTML §4.12.1.1's type-string steps, asked ONCE for both halves */
#include "core/html/nonce_attribute.h"
#include "core/html/html_script.h"
#include "core/html/html_parse.h"   /* §13.2.6.4.8: the parse pauses at a script it must execute */
#include "core/html/trusted_type.h"
#include "core/html/trusted_types.h"   /* the `text` setter's TrustedScript compliant string */
#include "core/scripting.h"   /* step 18's "if scripting is disabled for el" */
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* HTML §4.12.1.1's `already started`, on the element's wrapper under a Symbol this file minted and never published —
   the store DOM §4.9's custom element state uses, for the two reasons html_script.h gives. */
static JSValue g_started_key = JS_UNDEFINED;
static JSAtom  g_atom_started = JS_ATOM_NULL;
/* …and HTML §4.12.1.1's `force async`, in the same store under its own key. Two keys and not one record: each is a
   bare boolean the standard writes independently, and a record would be a third thing to keep consistent. */
static JSValue g_force_async_key = JS_UNDEFINED;
static JSAtom  g_atom_force_async = JS_ATOM_NULL;
/* …and HTML §4.12.1.1's `parser document`, as the boolean §4.12.1.1 reads off it ("script elements with non-null parser
   documents are known as parser-inserted"). A third key rather than a member of a record beside the two above,
   for the reason they are two: each is written independently by a different step. */
static JSValue g_parser_doc_key = JS_UNDEFINED;
static JSAtom  g_atom_parser_doc = JS_ATOM_NULL;
static int     g_id_set_async = -1;   /* the `async` setter's pool id — declared per AGENT, installed per REALM */
static int     g_id_text_get = -1, g_id_text_set = -1;   /* §4.12.1's `text` */
static int     g_id_text_content_get = -1, g_id_text_content_set = -1;
/* §4.12.1.1's error arm, as a machine — registered per RUNTIME, like every other host step def. */
static int     g_err_stepid = -1;
static int     g_error_frame_stepid = -1;   /* script_error_frame_def's id in this agent's runtime */
static int     g_load_stepid = -1;   /* script_load_def's id in this agent's runtime */

/* CONFIGURABLE AND WRITABLE for the reason custom_elements.c's slots are: the flag is written more than once
   over one element's life — the parse marks it, and §4.12.1.1 "Processing model"'s cloning steps write the
   copy's from the original's — and a slot defined with no flags makes the second write a silent no-op. */
#define SCRIPT_SLOT_FLAGS (JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE)

/* §4.12.1's `async` SETTER STEPS, declared here because the declaration is the agent's and the init below is
   where an agent's one-per-runtime state is minted; the steps themselves are beside the getter. */
static JSValue js_script_set_async(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic);
static const IdlStepDecl SCRIPT_TEXT_SET_STEP;
enum { SCRIPT_SET_TEXT = 0, SCRIPT_SET_TEXT_CONTENT };   /* its members, by magic */
static bool script_owes_compliance(JSContext *ctx, const lxb_dom_node_t *n);

static void script_children_changed(JSContext *ctx, lxb_dom_node_t *parent);

/* ---- HTML §4.12.1.1 "Processing model"'s ERROR ARM ---------------------------------------------------------
 *
 * THE STANDARD SPELLS IT THE SAME WAY THREE TIMES INSIDE ONE BRANCH — "queue an element task on the DOM
 * manipulation task source given el to fire an event named error at el, and return" — for a `src` the element
 * may not fetch from (`importmap`/`speculationrules`), a `src` that is the empty string, and a `url` that is
 * failure. It is ONE component and not an `if` at each of them for the reason every other repeated step in
 * this file is: three copies of a sentence the standard states once is three places for it to drift.
 *
 * IT WAS A COMMENT, WHICH IS THE ONE THING IT MAY NOT BE. Both of the arms this file already stood at returned
 * SILENTLY, with a paragraph above them recording that the event was "still owed" — so `<script src="">` and
 * `<script src="http://[">` left the algorithm the way a browser leaves it and fired NOTHING, and a page's
 * `s.onerror = () => loadFrom(FALLBACK_CDN)` never ran. That handler is not an edge case in this project's
 * terms: §What-the-tool-produces is about reaching what the bundle CAN do but didn't, and a script element's
 * error handler is exactly where a bundle keeps its fallback host and its degraded-mode configuration.
 *
 * IT IS A TASK, WHICH IS WHAT §4.12.1.1 SAYS IT IS. A synchronous fire inside `prepare` is two things wrong at
 * once: it is the wrong position in HTML §8.1.7's event loop (a page's `s.src = ""` would see its own
 * `onerror` run before the next statement), and it is unparkable — the listener list is the PAGE's, so the
 * dispatch runs the page's code and must have a flow base under it. core/html/html_image.c's §4.8.4.3.5 task
 * is the same sentence for `img` and this is built to match it.
 *
 * IT FIRES `error` AND NOTHING ELSE, AND THE NAME IS THEREFORE NOT A PARAMETER. §4.12.1.1's other event — "if
 * el's from an external file is true, then fire an event named load at el" — is a BARE SYNCHRONOUS STEP of
 * "execute the script element", so core/events/event_target.h assigns it to event_target_fire_run from the
 * machine that is executing, never to a queued task. A task here that could fire `load` would be a task able
 * to report that a script ran. */
#define SCRIPT_ERR_STAGES(X) \
    X(SERR_FIRE, "HTML §4.12.1.1 Processing model — the fire of `error` at the element")
enum { SCRIPT_ERR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const script_err_steps[] = { SCRIPT_ERR_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr   hdr;       /* FIRST — the driver writes the def and the operand bounds through it */
    uint8_t     fphase;    /* the dispatch's own phase, held across a suspension */
    uint8_t     started;
    JSValue     ev;        /* the Event being dispatched (owned) */
    EventFireCb cb;        /* §2.9's dispatch request buffer, whose width travels with its type */
} ScriptErrTask;

static void script_err_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    ScriptErrTask *s = stp;
    int k;

    /* NOTHING IS OWNED UNTIL THE FIRST STEP RUNS. The state's block is ZEROED (quickjs-step.h) and a zeroed
       JSValue is not JS_UNDEFINED, so a visit reaching a machine the driver has allocated and not yet entered
       would hand the collector a value nobody wrote. */
    if (!s->started) return;
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static int script_err_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    ScriptErrTask *s = stp;
    JSValueConst element = step_arg(&s->hdr, 0);
    int r;

    STEP_DISPATCH(SCRIPT_ERR_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(SERR_FIRE);
        if (!s->started) {
            int k;

            /* EVERY OWNED FIELD IS PLACED BEFORE THE FIRST THING THAT CAN FAIL — `event_new` allocates, which
               is a moment the collector can walk this machine through script_err_visit. */
            s->started = 1;
            s->fphase = 0;
            s->ev = JS_UNDEFINED;
            STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
            /* NEITHER FLAG IS SET: the standard names the fire as "fire an event named error at el" and gives
               no initialiser, so DOM §2.2 "Interface Event"'s defaults stand — it does not bubble and it is
               not cancelable. An `error` that bubbled would reach the Window's `onerror`, which is a
               DIFFERENT report (§8.1.4.4 "Calling scripts"' report an exception) about a different failure. */
            s->ev = event_new(ctx, "error", /*bubbles*/ false, /*cancelable*/ false);
            if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        }
        r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), element, s->ev, JS_UNDEFINED, cb_result,
                                  NULL, out_cb, out_argc);
        if (r > 0) return r;   /* parked INSIDE the dispatch: a listener is the page's code */
        JS_FreeValue(ctx, s->ev);
        s->ev = JS_UNDEFINED;
        if (r < 0) return JS_STEP_ABRUPT;
        return JS_STEP_DONE;
}

static const JSTrampStepDef script_err_def = {
    sizeof(ScriptErrTask), script_err_step, NULL, 0,
    .visit = script_err_visit,
    .algorithm = "HTML §4.12.1.1 Processing model — a queued element task on the DOM manipulation task source",
    .steps = script_err_steps,
    .host_steps = 1   /* minted only as a queued task's callee */
};

/* The same fire as "execute the script element" step 4, "If el's result is null, then fire an event named error
   at el, and return": a step of the algorithm, so a sequence row's frame rather than a task. */
static const JSTrampStepDef script_error_frame_def = {
    sizeof(ScriptErrTask), script_err_step, NULL, 0,
    .visit = script_err_visit,
    .algorithm = "HTML §4.12.1.1 Processing model, execute the script element step 4",
    .steps = script_err_steps,
    .host_steps = 1   /* minted only as a sequence row's frame (html_script_error_flow) */
};

void html_script_queue_error(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValueConst argv[1];
    JSValue fn, elv;

    DCHECK(el != NULL, "§4.12.1.1's error arm was queued for no element — every one of its three sites reaches "
                       "it from inside `prepare the script element`, whose whole subject is EL, and the fire "
                       "is `at el`");
    DCHECK(g_err_stepid >= 0, "a §4.12.1.1 error task was queued before html_script_init registered its "
                              "machine — the id is per RUNTIME and the register is that function's last act");
    /* THE CALLEE IS MINTED IN THE ENQUEUING REALM. A C function runs in the realm that DEFINED it
       (js_call_c_function reads `p->u.cfunc.realm`), and this one fires an event at an element of THIS
       document — so a runtime-lifetime function object held in a static would answer every document's
       §4.12.1.1 out of whichever realm happened to reach the arm first. */
    fn = JS_NewCFunction2(ctx, NULL, "scriptElementTask", 1, JS_CFUNC_step, g_err_stepid);
    CHECK(!JS_IsException(fn), "§4.12.1.1: the queued error task's callee could not be allocated");
    elv = node_wrap(ctx, lxb_dom_interface_node(el));
    CHECK(!JS_IsException(elv), "§4.12.1.1: OOM wrapping the element its error event is fired at");
    argv[0] = elv;
    JS_EnqueueCallTask(ctx, fn, 1, argv, TASK_SOURCE_DOM_MANIPULATION);   /* §4.12.1.1 */
    JS_FreeValue(ctx, elv);
    JS_FreeValue(ctx, fn);
}

/* ---- HTML §4.12.1.1 "execute the script element" step 8, for a script the flow's sequence ran ---------------
 *
 * "If el's from an external file is true, then fire an event named load at el." The program before it ended
 * with §8.1.4.4's clean up after running script, whose step 3 performs a microtask checkpoint when the execution
 * context stack is empty; a sequence row's program frame ends without one, so this frame performs it first. */
#define SCRIPT_LOAD_STAGES(X) \
    X(SLOAD_CHECKPOINT, "HTML §8.1.4.4 Calling scripts' clean up after running script step 3, after the program") \
    X(SLOAD_FIRE, "HTML §4.12.1.1 Processing model, execute the script element step 8's fire of `load`")
enum { SCRIPT_LOAD_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const script_load_steps[] = { SCRIPT_LOAD_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int script_load_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    ScriptErrTask *s = stp;
    JSValueConst element = step_arg(&s->hdr, 0);
    int r;

    STEP_DISPATCH(SCRIPT_LOAD_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(SLOAD_CHECKPOINT);
    DCHECK(JS_IsUndefined(cb_result), "a script's load frame was entered at its checkpoint carrying a value");
    r = step_checkpoint_run(ctx, &s->hdr);
    if (r) return r;
    {
        int k;

        s->started = 1;
        s->fphase = 0;
        s->ev = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        /* DOM §2.2's defaults stand: it neither bubbles nor is cancelable. */
        s->ev = event_new(ctx, "load", /*bubbles*/ false, /*cancelable*/ false);
        if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return JS_STEP_ABRUPT; }
    }
    STEP_GOTO(s->hdr.stage, SLOAD_FIRE, NULL);
    STEP_JUMP(SLOAD_FIRE);

    STEP_ARM(SLOAD_FIRE);
    r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), element, s->ev, JS_UNDEFINED, cb_result, NULL,
                              out_cb, out_argc);
    if (r > 0) return r;   /* parked inside the dispatch: a listener is the page's code */
    JS_FreeValue(ctx, s->ev);
    s->ev = JS_UNDEFINED;
    if (r < 0) return JS_STEP_ABRUPT;
    return JS_STEP_DONE;
}

static const JSTrampStepDef script_load_def = {
    sizeof(ScriptErrTask), script_load_step, NULL, 0,
    .visit = script_err_visit,
    .algorithm = "HTML §4.12.1.1 Processing model, execute the script element step 8",
    .steps = script_load_steps,
    .host_steps = 1   /* minted only as a sequence row's frame (html_script_load_flow) */
};

JSValue *html_script_error_flow(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue fn, elv;
    JSValue *base;

    DCHECK(el != NULL && g_error_frame_stepid >= 0,
           "a script's error frame was asked for no element, or before html_script_init registered its machine");
    /* Minted in the element's realm, for html_script_queue_error's reason. */
    fn = JS_NewCFunction2(ctx, NULL, "scriptElementError", 1, JS_CFUNC_step, g_error_frame_stepid);
    CHECK(!JS_IsException(fn), "HTML §4.12.1.1: a script's error frame callee could not be allocated");
    elv = node_wrap(ctx, lxb_dom_interface_node(el));
    CHECK(!JS_IsException(elv), "HTML §4.12.1.1: OOM wrapping the element its error event is fired at");
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, 1, (JSValueConst *)&elv, false);
    JS_FreeValue(ctx, elv);
    JS_FreeValue(ctx, fn);   /* JS_FlowNewCall dup'd the callee and the argument into the frame */
    CHECK(base != NULL, "HTML §4.12.1.1: a script's error frame could not be allocated");
    return base;
}

JSValue *html_script_load_flow(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue fn, elv;
    JSValue *base;

    DCHECK(el != NULL && g_load_stepid >= 0,
           "a script's load frame was asked for no element, or before html_script_init registered its machine");
    /* Minted in the element's realm, for html_script_queue_error's reason. */
    fn = JS_NewCFunction2(ctx, NULL, "scriptElementLoad", 1, JS_CFUNC_step, g_load_stepid);
    CHECK(!JS_IsException(fn), "HTML §4.12.1.1: a script's load frame callee could not be allocated");
    elv = node_wrap(ctx, lxb_dom_interface_node(el));
    CHECK(!JS_IsException(elv), "HTML §4.12.1.1: OOM wrapping the element its load event is fired at");
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, 1, (JSValueConst *)&elv, false);
    JS_FreeValue(ctx, elv);
    JS_FreeValue(ctx, fn);   /* JS_FlowNewCall dup'd the callee and the argument into the frame */
    CHECK(base != NULL, "HTML §4.12.1.1: a script's load frame could not be allocated");
    return base;
}

void html_script_init(JSContext *ctx)
{
    DCHECK(g_atom_started == JS_ATOM_NULL, "html_script_init ran twice in one runtime — the slot key is a "
                                           "Symbol, and a second one would leave every element already marked "
                                           "under the first key answering false under the second");
    g_started_key = JS_NewPrivateSymbol(ctx, "scriptAlreadyStarted");
    CHECK(!JS_IsException(g_started_key), "the script already-started slot key allocation failed");
    g_atom_started = JS_ValueToAtom(ctx, g_started_key);
    CHECK(g_atom_started != JS_ATOM_NULL, "the script already-started slot key could not be interned");
    g_force_async_key = JS_NewPrivateSymbol(ctx, "scriptForceAsync");
    CHECK(!JS_IsException(g_force_async_key), "the script force-async slot key allocation failed");
    g_atom_force_async = JS_ValueToAtom(ctx, g_force_async_key);
    CHECK(g_atom_force_async != JS_ATOM_NULL, "the script force-async slot key could not be interned");
    g_parser_doc_key = JS_NewPrivateSymbol(ctx, "scriptParserDocument");
    CHECK(!JS_IsException(g_parser_doc_key), "the script parser-document slot key allocation failed");
    g_atom_parser_doc = JS_ValueToAtom(ctx, g_parser_doc_key);
    CHECK(g_atom_parser_doc != JS_ATOM_NULL, "the script parser-document slot key could not be interned");
    g_id_set_async = idl_setter_id(ctx, IDL_BOOLEAN, false, js_script_set_async, 0);
    /* `attribute (TrustedScript or DOMString) text`. */
    g_id_text_get = node_child_text_getter_id(ctx);
    idl_this_iface(html_script_value_is, "HTMLScriptElement");
    g_id_text_set = idl_setter_id_step(ctx, IDL_STRING_UNLESS_IFACE, false, &SCRIPT_TEXT_SET_STEP, SCRIPT_SET_TEXT);
    idl_iface_brand(trusted_type_class(TRUSTED_TYPE_SCRIPT));
    idl_this_iface(html_script_value_is, "HTMLScriptElement");
    /* `attribute (TrustedScript or DOMString)? textContent`, which shadows Node's. */
    g_id_text_content_get = node_text_content_getter_id(ctx);
    idl_this_iface(html_script_value_is, "HTMLScriptElement");
    g_id_text_content_set = idl_setter_id_step(ctx, IDL_STRING_UNLESS_IFACE_NULLABLE, false, &SCRIPT_TEXT_SET_STEP,
                                               SCRIPT_SET_TEXT_CONTENT);
    idl_iface_brand(trusted_type_class(TRUSTED_TYPE_SCRIPT));
    idl_this_iface(html_script_value_is, "HTMLScriptElement");
    /* HTML §4.12.1.1 "Processing model"'s children changed steps FOR `script` ELEMENTS — the family is DOM
       §4.2.3 "Mutation algorithms"'s and this standard states this element's — the third of the three doors
       into `prepare`. See
       script_children_changed for why only having the second one silently lost every text-injected chunk. */
    node_add_children_changed_hook(script_children_changed);
    /* §4.12.1.1's ERROR ARM, whose machine is per RUNTIME because a step def is. `ctx` is this agent's first
       realm and the runtime is the agent's, which is the same scope the atoms above are freed at. */
    DCHECK(g_err_stepid < 0, "§4.12.1.1's error machine is already registered for this agent — a second id "
                             "would leave the first one's def reachable by an element task nobody re-queued");
    g_err_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &script_err_def);
    DCHECK(g_error_frame_stepid < 0, "§4.12.1.1's step 4 machine is already registered for this agent");
    g_error_frame_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &script_error_frame_def);
    DCHECK(g_load_stepid < 0, "§4.12.1.1's load machine is already registered for this agent");
    g_load_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &script_load_def);
}

void html_script_free(JSRuntime *rt)
{
    JS_FreeAtomRT(rt, g_atom_started);
    g_atom_started = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_started_key);
    g_started_key = JS_UNDEFINED;
    JS_FreeAtomRT(rt, g_atom_force_async);
    g_atom_force_async = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_force_async_key);
    g_force_async_key = JS_UNDEFINED;
    JS_FreeAtomRT(rt, g_atom_parser_doc);
    g_atom_parser_doc = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_parser_doc_key);
    g_parser_doc_key = JS_UNDEFINED;
    g_id_set_async = -1;
    g_id_text_get = g_id_text_set = g_id_text_content_get = g_id_text_content_set = -1;
    /* GIVEN BACK WITH THE RUNTIME THAT ISSUED IT. The id is only meaningful against that runtime's table, and
       a corpus host takes one down and brings another up per file — a stale id would have the next agent's
       first `<script src="">` queue a task against a def the previous runtime owned. */
    g_err_stepid = -1;
    g_error_frame_stepid = -1;
    g_load_stepid = -1;
}

/* IS THIS NODE A `script` ELEMENT? The INTERNED TAG ID and the pair of namespaces a `script` can be in, which
   is the same composite test §8.6.4 set and filter HTML step 3 makes a few hundred lines away in element.c — HTML's `script` and
   SVG's are both script elements, and lexbor's own `lxb_html_tree_node_is` answers only for the first because
   it hardcodes the HTML namespace. It replaces a memcmp over the QUALIFIED name, which is the same set by
   accident (a prefixed `foo:script` does not match six bytes) and says nothing about why. */
bool html_script_is(const lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
           n->local_name == LXB_TAG_SCRIPT && (n->ns == LXB_NS_HTML || n->ns == LXB_NS_SVG);
}

/* HTML §4.12.1.1's `already started` for an element. ABSENT IS FALSE — the standard's own initial value — so this
   reads through node_wrap_peek and never mints a wrapper: an element nothing has marked is an element nothing
   has written, and allocating one to learn a default would put a wrapper on every `<script>` a page inserts. */
static bool script_already_started(JSContext *ctx, const lxb_dom_node_t *n)
{
    JSValueConst wrap;
    JSValue v;
    int r;

    DCHECK(g_atom_started != JS_ATOM_NULL,
           "a script's `already started` was asked for before html_script_init minted its slot key");
    wrap = node_wrap_peek(n);
    if (!JS_IsObject(wrap)) return false;
    r = JS_GetOwnSlot(ctx, &v, wrap, g_atom_started);
    if (r <= 0) return false;
    DCHECK(JS_IsBool(v), "a script's `already started` slot holds something that is not a boolean — the slot is "
                         "written by html_script.c and by nothing else");
    r = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return r != 0;
}

/* Write it. This one DOES mint the wrapper, because there is nowhere else for the fact to live — and it is
   reached only for an element some parse or clone actually marked, so the allocation is one per inert script
   rather than one per script. */
static void script_set_already_started(JSContext *ctx, lxb_dom_node_t *n)
{
    JSValue wrap;

    DCHECK(g_atom_started != JS_ATOM_NULL,
           "a script's `already started` was written before html_script_init minted its slot key");
    DCHECK(html_script_is(n), "`already started` was written onto a node that is not an HTML `script` element");
    wrap = node_wrap(ctx, n);
    CHECK(JS_IsObject(wrap), "a script element could not be wrapped to carry its `already started` — an "
                             "unmarked script is one §4.12.1.1 step 1 lets run, so failing quietly here would "
                             "execute markup the fragment parse is required to keep inert");
    JS_DefinePropertyValue(ctx, wrap, g_atom_started, JS_TRUE, SCRIPT_SLOT_FLAGS);
    JS_FreeValue(ctx, wrap);
}

/* HTML §4.12.1.1's `force async` for an element. ABSENT IS TRUE — "a script element has a force async boolean,
   INITIALLY TRUE" — which is the opposite of `already started` above and is why the two cannot share a reader:
   an element nothing has written is one whose flag still holds its initial value, and here that value is the
   one that decides the ASAP SET. So a `createElement('script')` needs no wrapper to answer true, exactly as an
   unmarked one needs none to answer `already started` false. */
static bool script_force_async(JSContext *ctx, const lxb_dom_node_t *n)
{
    JSValueConst wrap;
    JSValue v;
    int r;

    DCHECK(g_atom_force_async != JS_ATOM_NULL,
           "a script's `force async` was asked for before html_script_init minted its slot key");
    wrap = node_wrap_peek(n);
    if (!JS_IsObject(wrap)) return true;
    r = JS_GetOwnSlot(ctx, &v, wrap, g_atom_force_async);
    if (r <= 0) return true;
    DCHECK(JS_IsBool(v), "a script's `force async` slot holds something that is not a boolean — the slot is "
                         "written by html_script.c and by nothing else");
    r = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return r != 0;
}

/* Write it. Unlike `already started` this writes BOTH values: false is the interesting one (§4.12.1.1's three
   writers all clear it) and true has to be expressible because §4.12.1.1 sets it back on an element whose
   preparation returned early, so a writer that could only clear would make that step unstatable. */
/* Whether anything has written the element's `force async`: the parser's stamp at the door, or §4.12.1.1. */
static bool script_force_async_stated(JSContext *ctx, const lxb_dom_node_t *n)
{
    JSValueConst wrap = node_wrap_peek(n);
    JSValue v;
    int r;

    if (!JS_IsObject(wrap)) return false;
    r = JS_GetOwnSlot(ctx, &v, wrap, g_atom_force_async);
    if (r > 0) JS_FreeValue(ctx, v);
    return r > 0;
}

static void script_set_force_async(JSContext *ctx, lxb_dom_node_t *n, bool on)
{
    JSValue wrap;

    DCHECK(g_atom_force_async != JS_ATOM_NULL,
           "a script's `force async` was written before html_script_init minted its slot key");
    DCHECK(html_script_is(n), "`force async` was written onto a node that is not an HTML `script` element");
    wrap = node_wrap(ctx, n);
    CHECK(JS_IsObject(wrap), "a script element could not be wrapped to carry its `force async` — the flag "
                             "decides whether §4.12.1.1 puts the element in the ASAP SET or in the ordered list, "
                             "so losing a write would silently unorder the page's own lazy chunks");
    JS_DefinePropertyValue(ctx, wrap, g_atom_force_async, JS_NewBool(ctx, on), SCRIPT_SLOT_FLAGS);
    JS_FreeValue(ctx, wrap);
}

/* HTML §4.12.1.1's `parser document`, recorded as the boolean the standard reads off it — "script elements with
   non-null parser documents are known as parser-inserted". WRITTEN ON EVERY PREPARATION AND IN BOTH
   DIRECTIONS, which is what makes its ABSENCE mean that §4.12.1.1 has not run over this element at all,
   rather than that it ran and found no parser document: those are two different facts and html_script.h
   says why the reader must keep them apart. */
static void script_set_parser_document(JSContext *ctx, lxb_dom_node_t *n, bool parser_inserted)
{
    JSValue wrap;

    DCHECK(g_atom_parser_doc != JS_ATOM_NULL,
           "a script's `parser document` was written before html_script_init minted its slot key");
    DCHECK(html_script_is(n), "`parser document` was written onto a node that is not an HTML `script` element");
    wrap = node_wrap(ctx, n);
    CHECK(JS_IsObject(wrap), "a script element could not be wrapped to carry its `parser document` — HTML "
                             "§4.12.1.1 computes Fetch §2.2.5's parser metadata from this flag and CSP "
                             "§6.7.1.1 step 1.3 decides a 'strict-dynamic' request by that metadata alone, so "
                             "losing the write would answer a policy about an element nobody can describe");
    JS_DefinePropertyValue(ctx, wrap, g_atom_parser_doc, JS_NewBool(ctx, parser_inserted), SCRIPT_SLOT_FLAGS);
    JS_FreeValue(ctx, wrap);
}

HtmlScriptParserMetadata html_script_parser_metadata(const lxb_dom_element_t *el)
{
    const lxb_dom_node_t *n;
    JSValueConst wrap;
    JSContext *ctx;
    JSValue v;
    int r;

    /* A PROGRAM NO `<script>` PRODUCED — see the header. It is a stated answer and not a hole. */
    if (!el) return HTML_SCRIPT_PARSER_METADATA_UNSTATED;
    n = lxb_dom_interface_node((lxb_dom_element_t *)el);
    if (!html_script_is(n)) return HTML_SCRIPT_PARSER_METADATA_UNSTATED;
    DCHECK(g_atom_parser_doc != JS_ATOM_NULL,
           "a script's `parser document` was read before html_script_init minted its slot key");
    /* THE REALM IS THE ELEMENT'S NODE DOCUMENT'S, exactly as html_script_parser_inserted derives its own: the
       slot is an own property of the node's wrapper, so any realm that can reach the node reads the same
       property, and a document no realm has ever reached has no wrapper for a slot to be in. */
    ctx = document_realm_of((lxb_dom_node_t *)n);
    if (!ctx) return HTML_SCRIPT_PARSER_METADATA_UNSTATED;
    wrap = node_wrap_peek(n);
    if (!JS_IsObject(wrap)) return HTML_SCRIPT_PARSER_METADATA_UNSTATED;
    r = JS_GetOwnSlot(ctx, &v, wrap, g_atom_parser_doc);
    if (r <= 0) return HTML_SCRIPT_PARSER_METADATA_UNSTATED;
    DCHECK(JS_IsBool(v), "a script's `parser document` slot holds something that is not a boolean — the slot "
                         "is written by html_script.c and by nothing else");
    r = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return r ? HTML_SCRIPT_PARSER_METADATA_PARSER_INSERTED
             : HTML_SCRIPT_PARSER_METADATA_NOT_PARSER_INSERTED;
}

/* THE RECEIVER, for the two members below. Web IDL §3.7.6's brand check: `async` reached on something that is
   not a `script` element is a TypeError, which a page distinguishes from `undefined`. */
static lxb_dom_node_t *script_receiver(JSContext *ctx, JSValueConst this_val, const char *member)
{
    lxb_dom_node_t *n = node_of(this_val);

    if (html_script_is(n)) return n;
    JS_ThrowTypeError(ctx, "HTMLScriptElement.%s was reached on something that is not a <script> element",
                      member);
    return NULL;
}

/* §4.12.1: "The async getter steps are: 1. If this's force async is true, then return true. 2. If this's async
   content attribute is present, then return true. 3. Return false."
   STEP 2 IS THE ATTRIBUTE'S PRESENCE and is asked of the attribute LIST, as document_scripts.c asks it for
   `async` and `defer`, so the two halves of §4.12.1 ask this one question the same way. */
static JSValue js_script_async(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = script_receiver(ctx, this_val, "async");

    (void)magic;
    if (!n) return JS_EXCEPTION;
    if (script_force_async(ctx, n)) return JS_TRUE;                                        /* step 1 */
    return JS_NewBool(ctx, lxb_dom_element_has_attribute(lxb_dom_interface_element(n),
                                                         (const lxb_char_t *)"async", 5)); /* steps 2-3 */
}

/* §4.12.1: "The async setter steps are: 1. Set this's force async to false. 2. If the given value is true, then
   set this's async content attribute to the empty string. 3. Otherwise, remove this's async content attribute."
   STEP 1 IS UNCONDITIONAL and is the whole reason this member is not a boolean reflection: `s.async = false` is
   how a page asks for the `list of scripts that will execute in order as soon as possible`, and it does that by
   CLEARING a flag rather than by writing an attribute — the attribute it touches is already absent. */
static JSValue js_script_set_async(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_node_t *n = script_receiver(ctx, this_val, "async");

    (void)magic;
    if (!n) return JS_EXCEPTION;
    script_set_force_async(ctx, n, false);                                       /* step 1 */
    /* THE ATTRIBUTE GOES THROUGH THE COW CHOKEPOINT, like every other attribute write, so the change is
       captured into the running flow's DOM delta and one flow's ordered chunk is not another's. Adding it runs
       §4.9's attribute change steps, which reach html_script_attr_changed and clear the flag a second time —
       the same answer, which is what makes the two writers consistent rather than a pair to keep in step. */
    if (JS_ToBool(ctx, val)) dom_cow_set_attribute(lxb_dom_interface_element(n), "async", "", 0, JS_UNDEFINED);
    else                     dom_cow_remove_attribute(lxb_dom_interface_element(n), "async");
    return JS_UNDEFINED;
}

/* Trusted Types §4.1.2.1's script text: the text last given through a compliant sink or by the parser, which prepare the
   script text compares with the child text content. Absent is the empty string. A clone's is absent, as in Chrome
   159.0.8154.112. */
#define SCRIPT_TEXT_SLOT "scriptText"

void html_script_update_trustedness(JSContext *ctx, lxb_dom_node_t *n, JSValueConst value)
{
    DCHECK(html_script_is(n) && (JS_IsString(value) || concolic_is(value)),
           "Trusted Types §4.1.2.2 was run for no script element, or with no string");
    node_internal_slot_set(ctx, n, SCRIPT_TEXT_SLOT, value);
}

/* HTML §4.12.1's text and textContent setter steps: get trusted type compliant string for this member's sink, update
   script trustedness, then string replace all, whose removal steps rest per node and run no script. A null textContent
   is the empty string. */
#define SCRIPT_TEXT_SET_STAGES(X) \
    X(STS_START, "HTML §4.12.1 text setter steps 1-3 (the Trusted Types compliant string, whose default policy's " \
                 "callback runs here; DOM §4.4 string replace all steps 1-2)") \
    NODE_REPLACE_ALL_ALGO_STAGES(X, STS_RA, "HTML §4.12.1 text setter step 3 → DOM §4.4 string replace all step 3") \
    X(STS_DONE,  "HTML §4.12.1 text setter (replace all is done)")
enum { IDL_STEP_STAGE_BASE(SCRIPT_TEXT_SET_STAGES) SCRIPT_TEXT_SET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const SCRIPT_TEXT_SET_STEPS[] = { SCRIPT_TEXT_SET_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    TrustedTypesCompliantRun tt;   /* step 1's request, until the replace all begins */
    NodeReplaceAllState ra;        /* step 3's replace all */
    uint8_t replacing;
} ScriptTextSetState;

static void script_text_set_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    ScriptTextSetState *s = st;

    trusted_types_compliant_run_visit(ctx, &s->tt, v);
    if (s->replacing) node_replace_all_visit(ctx, &s->ra, v);
}

static const char *script_text_set_script_forbidden(int stage, const void *st)
{
    (void)st;
    return node_replace_all_script_forbidden(stage, STS_RA_RM_RANGES);
}

static int js_script_set_text(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                              JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    ScriptTextSetState *s = st;

    *presult = JS_UNDEFINED;
    if (hdr->stage != STS_START) {   /* the one stage that makes a request */
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
    }
    STEP_DISPATCH(SCRIPT_TEXT_SET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(STS_START);
    {
        lxb_dom_node_t *n = node_of(hdr->this_val);
        JSValue compliant, value;
        int r;

        DCHECK(argc == 1 && html_script_is(n),
               "HTMLScriptElement.text= reached its body without its converted value or its brand check");
        value = JS_IsNull(argv[0]) ? JS_NewString(ctx, "") : JS_DupValue(ctx, argv[0]);
        r = trusted_types_compliant_string_run(ctx, hdr, &s->tt, TRUSTED_TYPE_SCRIPT, value,
                                               idl_step_magic(hdr) == SCRIPT_SET_TEXT ? "HTMLScriptElement text"
                                                                                      : "HTMLScriptElement textContent",
                                               cb_result, &compliant, out_cb, out_argc);
        JS_FreeValue(ctx, value);
        if (r) return r < 0 ? JS_STEP_ABRUPT : r;
        html_script_update_trustedness(ctx, n, compliant);
        s->replacing = 1;
        r = node_string_replace_all_start(ctx, hdr, &s->ra, compliant, n, STS_RA_RM_RANGES, STS_DONE);   /* STEP 3 */
        JS_FreeValue(ctx, compliant);
        if (r < 0) return JS_STEP_ABRUPT;
        return JS_STEP_YIELD;
    }

    NODE_REPLACE_ALL_ALGO_STAGES(JS_STEP_STAGE_ARM, STS_RA, "")
    return node_replace_all_run(ctx, hdr, &s->ra, STS_RA_RM_RANGES);

    STEP_ARM(STS_DONE);
    return JS_STEP_DONE;
}

static const IdlStepDecl SCRIPT_TEXT_SET_STEP = {
    js_script_set_text, sizeof(ScriptTextSetState), script_text_set_visit, NULL,
    "HTML §4.12.1 HTMLScriptElement text and textContent setters (over DOM §4.4 string replace all)", SCRIPT_TEXT_SET_STEPS,
    .script_forbidden = script_text_set_script_forbidden
};

bool html_script_value_is(JSValueConst v)
{
    return html_script_is(node_of(v));
}

void html_script_install(JSContext *ctx, JSValueConst proto)
{
    DCHECK(g_id_set_async >= 0 && g_id_text_get >= 0 && g_id_text_set >= 0 && g_id_text_content_set >= 0,
           "§4.12.1's members were installed before html_script_init declared them");
    idl_install_accessor(ctx, proto, "async", js_script_async, 0, g_id_set_async);
    /* "The text getter steps are to return this's child text content." */
    idl_install_accessor_step(ctx, proto, "text", g_id_text_get, g_id_text_set);
    idl_install_accessor_step(ctx, proto, "textContent", g_id_text_content_get, g_id_text_content_set);
}

/* HTML §4.12.1.1 "Processing model": "The script HTML element POST-CONNECTION STEPS, given insertedNode, are:
 * 1. If insertedNode is parser-inserted, then return. 2. Prepare the script element given insertedNode."
 *
 * IT IS THE ENTRY POINT, AND THIS FILE HAD ONE CALLER FOR THREE OF THEM. The comment below already said `a page
 * loads code conditionally in three ways and this is the second`, and only the second was wired: `prepare` was
 * reached from DOM §4.2.3's insertion steps and from nowhere else. The spec reaches these same steps from the
 * CHILDREN CHANGED STEPS and from the ATTRIBUTE CHANGE STEPS as well, and both of those are ordinary
 * lazy-loader idioms that this engine silently dropped:
 *
 *     s = document.createElement("script"); document.body.appendChild(s); s.src = "/chunk.js";
 *     s = document.createElement("script"); document.body.appendChild(s); s.textContent = code;
 *
 * In both, the append prepares an element with no source and queues nothing, and the line that actually names
 * the code arrives afterwards — so the chunk was never fetched, never run and never reported, which is the
 * exact defect the paragraph below records for the insertion half and the exact surface this tool exists to
 * reach. Parser-inserted is step 1's own question and the answer here is structurally NO: a parser-inserted
 * script is prepared by html_script_parsed on the document scan, and an element reaching either of the two
 * callers below was mutated by script after the parse. */
/* `imm` IS THE CALLER'S, for the reason html_script.h gives: step 36's nested run belongs to whoever is
   standing on a step machine, and this file's remaining caller of it — §4.12.1.1's attribute change steps —
   stands nowhere near one. The children changed steps below no longer come through here at all: they record. */
static void script_post_connection(JSContext *ctx, lxb_dom_element_t *el, ScriptImmediate *imm)
{
    *imm = (ScriptImmediate)SCRIPT_IMMEDIATE_EMPTY;
    /* "The HTML element post-connection steps only run when the inserted element is still CONNECTED" — a
       script mutated while detached prepares when it is inserted, through the insertion half, and preparing it
       here as well would run one element's code twice. */
    if (!node_is_connected(lxb_dom_interface_node(el))) return;
    /* THE ELEMENT'S OWN DOCUMENT'S REALM, never the realm that performed the write. §4.12.1.1 step 32 is "let
       settings object be el's NODE DOCUMENT's relevant settings object" and step 34's base URL is that
       document's, and two same-origin documents are ONE agent — so `frame.contentDocument.body.appendChild(s)`
       reaches these steps from the parent's realm about a child's element. core/dom/element.c's own walk made
       exactly this correction for insert step 12; the attribute change steps had not. */
    ctx = document_realm_of(lxb_dom_interface_node(el));
    DCHECK(ctx != NULL,
           "§4.12.1.1's post-connection steps reached a connected `script` element in a document no realm was "
           "installed for — a document that can hold a connected node is a document a flow can run steps in, "
           "so build its realm rather than borrowing whichever one performed the write");
    /* NOT PARSER-INSERTED, and step 1 of these very steps is why: "If insertedNode is parser-inserted, then
       return" — so an element that reaches the post-connection steps at all has a null parser document. */
    html_script_prepare(ctx, el, /*parser_inserted*/false, imm);
}

/* §4.12.1.1: "The script CHILDREN CHANGED STEPS given changedNode are: 1. If the script element is not
 * connected, then return. 2. Run the script HTML element post-connection steps, given changedNode."
 * The hook is handed the PARENT whose child list changed, which for this family IS changedNode — the script
 * element whose text was written.
 *
 * IT RECORDS AND DOES NOT RUN, WHICH IS WHAT MAKES THIS DOOR CONVERGE. Step 2's post-connection steps end at
 * §4.12.1.1 step 36's "immediately execute the script element", and this hook is called from inside the DOM
 * mutation chokepoint (core/dom/node.c's node_children_changed, on DOM §4.2.3's `insert`, its `remove` and
 * §4.10's `replace data`) — a C body with no flow base under it, where a nested program would be the
 * drive-to-completion this engine aborts on. So `s.textContent = code` hands the element to the SAME record
 * insert step 12 is drained from, and the one machine that can hold the request runs both doors' elements.
 * THE ORDER THAT MOVES IS BETWEEN §4.2.3's STEP 9 AND ITS STEP 12, AND NOTHING ELSE. `insert` runs the children
 * changed steps at step 9 and the post-connection steps at step 12, with only step 10's declaration and step
 * 11's collection in between — none of which runs the page's code — so an element recorded here and run there
 * runs at the same point in the page's own timeline. What CANNOT happen is the two families interleaving,
 * because the walk drains one list in one order.
 * THE REALM IS NOT TAKEN HERE: node.h states that `ctx` is the MUTATING realm, and the drain resolves the
 * node's own document's realm per entry. This hook took the mutating one and handed it to `prepare` as if it
 * were §4.12.1.1 step 32's settings object. */
static void script_children_changed(JSContext *ctx, lxb_dom_node_t *parent)
{
    (void)ctx;
    if (!html_script_is(parent)) return;
    /* STEP 1 — "if the script element is not connected, then return". Asked HERE because it is the children
       changed steps' own step and it is asked at their own moment; insert step 12's connectedness is a
       SEPARATE and later read, which the drain performs per entry (an earlier entry's program may have removed
       this one). */
    if (!node_is_connected(parent)) return;
    element_post_connection_record(parent);
}

void html_script_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                              const char *val)
{
    const bool svg = lxb_dom_interface_node(el)->ns == LXB_NS_SVG;

    if (!html_script_is(lxb_dom_interface_node(el)) || !local) return;
    /* "If namespace is not null, then return." SVG 2 §16.1.6 "Deprecated XLink URL reference attributes" reads
       `xlink:href` for `href`. */
    if (ns != NULL && !(svg && !strcmp(ns, "http://www.w3.org/1999/xlink") && !strcmp(local, "href"))) return;
    /* HTML §4.12.1.1 "Processing model"'s attribute change steps FOR `script` ELEMENTS — the family is DOM
       §4.9 "Interface Element"'s and this standard states this element's: "If localName is `src`, value is not
       null, and element is connected, then run the script HTML element post-connection steps, given
       element." REMOVING `src` is not one of
       them — the step asks for a non-null value — so a page that clears the attribute loads nothing, which is
       what it does in a browser. */
    if (!strcmp(local, svg ? "href" : "src")) {
        if (val) {
            lxb_dom_node_t *n = lxb_dom_interface_node(el);
            JSContext *realm = document_realm_of(n);
            ScriptImmediate imm;

            /* A default policy's callback cannot run here, so the member that wrote the attribute drives it. */
            if (realm != NULL && node_is_connected(n) && script_owes_compliance(realm, n)) {
                element_post_connection_record(n);
                return;
            }
            script_post_connection(ctx, el, &imm);
            /* AND IT CANNOT OWE A NESTED RUN, WHICH IS WHY THIS DOOR NEEDS NO MACHINE UNDER IT. §4.12.1.1
               reaches step 36 only for what falls PAST step 35's "if el's type is `classic` and el has a src
               attribute, or el's type is `module`", and this door is entered only when the `src` attribute
               change steps saw a non-null value — which is the attribute already written, since §4.9's
               attribute change steps run after the write. So an element standing at step 36 here would be one
               that arrived without the attribute it was told about. */
            DCHECK(!html_script_immediate_owed(&imm),
                   "§4.12.1.1's `src` attribute change steps prepared a script that owes step 36's immediate "
                   "execution — step 36 is reached only past step 35's \"el has a src attribute\", and this "
                   "door is entered only when that attribute was just set, so the element and the attribute "
                   "change that named it disagree");
            html_script_immediate_free(&imm);
        }
        return;
    }
    if (strcmp(local, "async")) return;   /* the `async` CONTENT attribute, null namespace */
    if (!val) return;   /* "when an async attribute is ADDED" — removing one does not set the flag back */
    script_set_force_async(ctx, lxb_dom_interface_node(el), false);
}

/* A `<template>`'s CONTENT FRAGMENT, or NULL — a tree reached other than through child links, and the reason
   this walk is not the three-line one beside it. */
static lxb_dom_node_t *template_content(lxb_dom_node_t *n)
{
    lxb_html_template_element_t *t;

    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || !lxb_html_tree_node_is(n, LXB_TAG_TEMPLATE)) return NULL;
    t = lxb_html_interface_template(n);
    return t->content ? &t->content->node : NULL;
}

void html_script_parsed(JSContext *ctx, lxb_dom_node_t *root, bool inert, JSValueConst markup)
{
    lxb_dom_node_t *n = root, *content;
    int scripts = 0;

    if (!root) return;
    /* AN ITERATIVE DESCENT: this is a parse product, so its depth is the markup's, and a recursive walk would put the page's nesting on the C
       stack — which §C-stack is the whole reason nothing in this engine does.
       IT ENTERS `<template>` CONTENTS, which the walk beside it does not have to. The parser puts a template's
       markup in its CONTENT FRAGMENT, and a `<script>` in there was created by THIS parse under the same Inert
       mode, so it is already started too — and it is reachable: `t.content.cloneNode(true)` copies it out, and
       §4.12.1.1 "Processing model"'s cloning steps carry the flag with it, so an unmarked one would run from
       the clone. lexbor
       leaves the fragment's `parent` NULL and points its `host` back at the element, which is what the ascent
       climbs; a template can hold BOTH lists (only the parser and `t.content` reach the fragment, while
       `t.appendChild(x)` reaches the element), so coming back visits the ordinary children next. */
    for (;;) {
        if (html_script_is(n)) {
            /* §4.12.1.1: `force async` "is set to false by the HTML parser and the XML parser on script
               elements they insert" — EVERY parse, not only the inert one, which is why this walk is no longer
               the Inert marking alone. Without it a parsed `<script>` kept the boolean's initial TRUE and its
               `async` getter answered true for markup that has no `async` attribute; the ordered-list branch of
               §4.12.1.1 would be unreachable for it too. An element the door already stamped is left alone:
               §4.12.1.1 has run over it since and may have set the flag back to true. */
            if (!script_force_async_stated(ctx, n)) script_set_force_async(ctx, n, false);
            /* …and §13.2.4.5's INERT mode's own stamp, which is the FRAGMENT parse's alone. */
            if (inert) script_set_already_started(ctx, n);
            data_block_parsed(ctx, n, markup, scripts++);
        }
        content = template_content(n);
        if (content && content->first_child) { n = content->first_child; continue; }
    children:
        if (n->first_child) { n = n->first_child; continue; }
        for (;;) {
            if (n == root) return;
            if (n->next) { n = n->next; break; }
            if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT_FRAGMENT &&
                lxb_dom_interface_document_fragment(n)->host != NULL) {
                n = lxb_dom_interface_node(lxb_dom_interface_document_fragment(n)->host);
                goto children;
            }
            n = n->parent;
            DCHECK(n != NULL,
                   "the parser's script marking walked off the top of the tree it was given — every node it "
                   "reaches is either under `root` or in a `<template>` content fragment whose host is, so a "
                   "null parent means the parse handed back a node that is in neither");
        }
    }
}

void html_script_cloned(JSContext *ctx, lxb_dom_node_t *src, lxb_dom_node_t *copy)
{
    if (!html_script_is(src)) return;
    DCHECK(html_script_is(copy),
           "DOM §4.4 clone a node produced a copy of a `script` element that is not one — the cloning steps "
           "HTML defines for `script` are stated over a copy of the same element, and a pair that disagrees "
           "means step 2's `clone a single node` built the wrong interface");
    /* "Set copy's already started to node's already started." FALSE is the copy's initial value and there is
       no slot to clear — a fresh element has never been written — so only the true case has anything to do. */
    if (script_already_started(ctx, src)) script_set_already_started(ctx, copy);
}

/* The unknown that a script setter wrote as `n`'s text, or JS_UNDEFINED where its text is known. Owned. */
static JSValue script_unknown_text(JSContext *ctx, const lxb_dom_node_t *n)
{
    JSValue v = node_internal_slot(n, "textContent");

    if (concolic_is(v)) return v;
    JS_FreeValue(ctx, v);
    return JS_UNDEFINED;
}

/* Trusted Types §3.8's test: whether `n`'s child text content is what its script text holds. */
static bool script_text_is_trusted(JSContext *ctx, const lxb_dom_node_t *n)
{
    JSValue slot = node_internal_slot(n, SCRIPT_TEXT_SLOT);
    size_t text_n = 0, slot_n = 0;
    char *text = dom_child_text_content(n, &text_n);
    bool same;

    if (JS_IsUninitialized(slot)) {
        same = text_n == 0;
    } else if (concolic_is(slot)) {   /* its Text node holds its shape */
        const char *shape = concolic_shape_c(slot);

        same = shape != NULL && strlen(shape) == text_n && memcmp(shape, text, text_n) == 0;
    } else {
        const char *bytes = JS_ToCStringLen(ctx, &slot_n, slot);

        CHECK(bytes != NULL, "Trusted Types §3.8: OOM reading a script's text");
        same = slot_n == text_n && memcmp(bytes, text, text_n) == 0;
        JS_FreeCString(ctx, bytes);
    }
    JS_FreeValue(ctx, slot);
    free(text);
    return same;
}

/* Whether Trusted Types §3.8 has a question to ask before `n` can be prepared. The policies are asked first, since few
   documents have one that requires a TrustedScript. */
static bool script_owes_compliance(JSContext *ctx, const lxb_dom_node_t *n)
{
    return !script_already_started(ctx, n) &&
           trusted_types_required(ctx, TRUSTED_TYPE_SCRIPT, /*include_report_only*/ true) &&
           !script_text_is_trusted(ctx, n);
}

/* §4.12.1.1's source text: the compliant text `given` of `given_n` bytes, or where that is NULL the child text content,
   which is then the script text. Owned (`free`), terminated. */
static char *script_source_text(const lxb_dom_node_t *n, const char *given, size_t given_n, size_t *len)
{
    char *copy;

    if (given == NULL) return dom_child_text_content(n, len);
    copy = lexbor_malloc(given_n + 1);
    CHECK(copy != NULL, "HTML §4.12.1.1: OOM holding a script's source text");
    memcpy(copy, given, given_n);
    copy[given_n] = '\0';
    *len = given_n;
    return copy;
}

static void script_prepare(JSContext *ctx, lxb_dom_element_t *el, bool parser_inserted, const char *given, size_t given_n,
                           ScriptImmediate *imm);

/* As Chrome 159.0.8154.112 does, Trusted Types §3.8 is asked before the type and whether or not there is a `src`, and its
   answer is not kept as the script text.
   Named residual. Not covered: a parser's script whose text the page changed before its end tag. Next diff builds: the
   text the parser itself inserted, compared at the end tag. Absence shows as: a script opened by one document.write,
   appended to and closed by another, which runs under `require-trusted-types-for 'script'`. */
void html_script_prepare(JSContext *ctx, lxb_dom_element_t *el, bool parser_inserted, ScriptImmediate *imm)
{
    DCHECK(imm != NULL, "a script was prepared with nowhere to report the run it may owe");
    *imm = (ScriptImmediate)SCRIPT_IMMEDIATE_EMPTY;
    if (!html_script_is(lxb_dom_interface_node(el))) return;
    if (!parser_inserted && script_owes_compliance(ctx, lxb_dom_interface_node(el))) {
        imm->el = el;
        imm->compliance = true;
        return;
    }
    script_prepare(ctx, el, parser_inserted, NULL, 0, imm);
}

/* HTML §4.12.1.1 "Processing model"'s "prepare the script element" — the one body, reached by both of the two
 * ways a `script` element becomes a program in this engine.
 *
 * THE INSERTION HALF is DOM §4.2.3's insertion steps and the §4.12.1.1 post-connection/children-changed steps
 * beside them: `s = createElement("script"); s.src = u; body.appendChild(s)`. Before this existed the injection
 * was a SILENT no-op — the element went into the tree and the code it named was never fetched, never run, never
 * even reported, so every endpoint and sink behind an A/B flag or a feature gate was missing with nothing to say
 * so. The loaded code is more PROGRAM OF THE INJECTING FLOW: it joins that flow's script sequence, so it runs
 * under the delta, the pins and the position in the BFS of the world that injected it, and a sibling that never
 * took the branch never sees it.
 *
 * THE PARSER HALF is HTML §13.2.6.4.8 'The "text" insertion mode' — "An end tag whose tag name is 'script' …
 * prepare the script element script" — which is `html_script_parser_inserted` below, and which is why
 * `parser_inserted` is a PARAMETER. §4.12.1.1 step 2 reads it off the element's `parser document`, a field this
 * engine does not keep (html_script.h says why it was a stub); the CALLER is the party that holds it, because
 * the caller is either §13.2.6 tree construction, which is the thing that sets it, or page code, which cannot.
 * It was a hardcoded `false` with a paragraph arguing that everything reaching here was page-inserted, and that
 * paragraph is gone with the second caller it did not anticipate. */
static void script_prepare(JSContext *ctx, lxb_dom_element_t *el, bool parser_inserted, const char *given, size_t given_n,
                           ScriptImmediate *imm)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    size_t n_len = 0;
    const lxb_char_t *src;
    ScriptSchedule sched;
    const char *src_name;   /* `src`, or an SVG script's `href` */
    bool has_src;
    /* THE ELEMENT'S TYPE OUTLIVES THE STEPS THAT COMPUTE IT, because §4.12.1.1 asks it TWICE: once to decide
       whether anything runs at all, and again at "execute the script element", whose whole body is a switch on
       it. It was scoped to the first question while only the first question existed. */
    ScriptType st;
    JSValue t;

    /* THE REPORT IS EMPTIED FIRST AND ON EVERY PATH, which is what lets a caller read it as a POSITIVE
       statement rather than as a field it must remember whether anything wrote. `prepare` has fifteen returns
       and every one of them means "no nested run is owed"; only the arm at the very bottom fills it. */
    DCHECK(imm != NULL, "§4.12.1.1 was prepared with nowhere to report step 36 — the record is mandatory because "
                        "the one destination it names is a nested run, and a caller with nowhere to put it is "
                        "a caller that would silently drop the page's own code");
    *imm = (ScriptImmediate)SCRIPT_IMMEDIATE_EMPTY;
    if (!html_script_is(n)) return;
    /* HTML §4.12.1.1's `parser document`, RECORDED BEFORE STEP 1 AND THEREFORE ON EVERY PATH THROUGH THESE STEPS.
       The caller states it and this is the only place it is written. It goes ahead of step 1 rather than
       beside the later step that reads it into script fetch options, because it is not an OUTPUT of this
       algorithm at all: §13.2.6.4.4 'The "in head" insertion mode' set the parser document when the element
       was created, so the fact is equally true at every one of this algorithm's returns, and an element
       that leaves at step 1 has it for exactly the same reason as one that reaches the bottom. */
    script_set_parser_document(ctx, n, parser_inserted);
    /* STEP 1: "If el's already started is true, then return." This is the whole of what makes §13.4's fragment
       parse inert — the parsed script is in the tree, is queryable, serialises back out, and does not run. */
    if (script_already_started(ctx, n)) return;
    /* STEPS 5 AND 6 — "Let source text be el's child text content" and "If el has no src attribute, and source
       text is the empty string, then return". THEY ARE HERE, AHEAD OF STEP 15, BECAUSE STEP 15 IS NOW
       PERFORMED, and the pair is what keeps it from being performed on an element the standard leaves alone.
       `s = createElement("script"); body.appendChild(s); s.textContent = code` is the idiom: the append
       prepares an element with no source, which must return at step 6 with `already started` STILL FALSE so
       that the assignment can prepare it again — the second of the two lazy-loader shapes the post-connection
       steps exist for. Setting the flag before this test would make that element permanently inert and the
       chunk would never run, which is the exact defect those steps were built to end.
       THE LENGTH IS THE DOM's AND NOT A `strlen` — see the report at the bottom for why this element's text is the
       one inline source that can hold a U+0000.
       AND IT IS THE **CHILD** TEXT CONTENT, WHICH IS THE STANDARD'S OWN WORD AND NOT THIS ENGINE'S SHORTHAND.
       DOM §4.11 "Interface Text" defines two concatenations and §4.12.1.1 names the CHILD one; the difference
       is invisible in an HTML document, where §13.2.5.4 "Script data state" makes a `script`'s content one
       Text node and nothing else, and REAL in an XML one, where a `script` element's content is XML §3.1's
       [43] `content` and may hold elements. It is also where DOM's "Text node" stops meaning "nodeType is
       TEXT": §4.12 "Interface CDATASection" is `interface CDATASection : Text { };`, so the CDATA section an
       XHTML document writes its program in IS part of this concatenation. core/dom/text_content.h answers both
       halves once; a nodeType-keyed walk answered "" here and took step 6's return for a page that had a
       program. */
    src_name = script_src_attribute(el);
    has_src = src_name != NULL;
    {
        char *probe = has_src ? NULL : script_source_text(n, given, given_n, &n_len);

        if (!has_src) {
            bool empty = n_len == 0;

            free(probe);
            if (empty) return;
        }
    }
    /* THE TYPE-STRING STEPS, WHICH THIS HALF NEVER ASKED — so an injected `<script type="application/json">`
       was handed to the compiler and RAN, as did an import map, while the document-scan half had recognised
       both since it was written. One element, one question: `script_block_type` is that question, and the two
       halves of §4.12.1.1 must not disagree about what a `type` attribute means. */
    {
        st = script_block_type(el);
        /* HTML's null and speculation rules: "No script is executed." An import map goes on, to be registered
           at "execute the script element". */
        if (!script_type_is_sequenced(st)) {
            /* ONLY *NULL* LEAVES THE ALGORITHM AT THIS STEP; `speculationrules` is step 12, which sets el's type
               and falls through to step 15's `already started`, step 18's scripting-disabled test and step 33's
               src branch, whose first sub-step fires `error` at an external one. Returning here leaves the
               element unmarked and the `error` unfired, so the external case crashes rather than being
               half-done; speculation rules are not built, which keeps the inline case honestly absent. */
            DCHECK(!has_src || st != SCRIPT_TYPE_SPECULATIONRULES,
                   "a `<script type=speculationrules>` carries a `src` — HTML §4.12.1.1 \"Processing model\" "
                   "does NOT return for it at its type step (only a null type does), so this element owes step "
                   "15's `already started` mark, step 18's scripting-disabled test and then the src branch's "
                   "`queue an element task on the DOM manipulation task source given el to fire an event named "
                   "error at el`. Let it fall through to those steps as `importmap` does");
            return;
        }
        /* A MODULE TRAVELS THIS ROUTE NOW, and the row is what carries it: the flow's dynamic sequence has a
           ScriptType per entry (solver/flow.h's `dyn_type`), so flow_step evaluates an injected
           `<script type=module>` with §8.1.4.4 "Calling scripts"'s run-a-module-script rather than handing the
           page's own `import` to the classic entry and taking a SyntaxError back from a parser that is fine. */
        /* STEP 14 — "If parser document is non-null, then set el's parser document back to parser document and
           SET EL'S FORCE ASYNC TO FALSE." It is the SECOND half of a round trip and the net of the pair is what
           is written here: step 4 sets force async TRUE for a parser-inserted element with no `async`
           attribute, and this step sets it false again whether or not step 4 fired, so a parser-inserted
           element leaves these steps with force async FALSE unconditionally. That is the same value §4.12.1.1's
           parser stamp gives a PARSED element (`html_script_parsed`), and it has to be written here as well
           because a script the parser prepares at its own end tag reaches this line BEFORE that stamp runs —
           the stamp is applied to the finished tree and the end tag is inside the parse. */
        if (parser_inserted) script_set_force_async(ctx, n, false);
        /* HTML §4.12.1.1's LAST STEPS, asked of the same element by the same function the document scan asks — one
           element, one classification. */
        /* An import map leaves at step 33 or step 35 below, before any destination is read. */
        sched = st == SCRIPT_TYPE_IMPORTMAP ? SCRIPT_SCHED_IMMEDIATE
                                            : script_block_schedule(el, st, parser_inserted, script_force_async(ctx, n));
    }
    /* STEP 15 — "Set el's already started to true." IT WAS MISSING, and the two shapes it costs are both
       ordinary: `s.textContent = code; s.src = "/chunk.js"` prepared the element TWICE (the children-changed
       steps, then the attribute change steps) and ran the same program twice, and a `<script>` the §13.2.6.4.8
       route below prepares would be prepared again by any later reach at all. The flag is what makes
       "prepare" idempotent, which is the whole of step 1's job, and step 1 had nothing to read.
       IT IS AFTER THE TYPE STEPS AND AHEAD OF EVERY REMAINING RETURN, which is where §4.12.1.1 puts it: an
       element whose type runs nothing is left unmarked (step 13 returns before this), and an element whose
       `src` does not parse is marked and then abandoned (step 33's own arms return after it), so a page that
       fixes the URL afterwards does NOT get a second run. */
    script_set_already_started(ctx, n);
    /* STEP 18 — "If scripting is disabled for el, then return", AT STEP 18 AND NOT AT A DOOR.
     *
     * IT IS THE ORDER THAT IS THE SPEC HERE. §4.12.1.1 "Processing model" puts this test FOURTEEN STEPS after
     * step 1 and THREE after step 15, so every script the parser prepares in a document with no browsing
     * context leaves these steps with `already started` TRUE and runs nothing — which is the whole of why a
     * `<script>` cannot be laundered through a scripting-disabled document and re-inserted into a live one.
     * The step's own note names that population: "scripts in XMLHttpRequest's responseXML documents, scripts
     * in DOMParser-created documents, scripts in documents created by XSLTProcessor's transformToDocument
     * feature, and scripts that are first inserted by a script into a Document that was created using the
     * createDocument() API".
     *
     * IT WAS ASKED AT ONE CALLER AND NOT AT THE OTHER, WHICH IS ONE MISSING STEP WEARING TWO SHAPES.
     * `html_script_parser_inserted` asked it at its DOOR — before step 1 — so a parsed script skipped steps 1
     * through 17 and kept `already started` FALSE; `script_post_connection` did not ask it at all, so a
     * `<script>` a program appended into a DOMParser document was COMPILED AND RUN in that document's realm.
     * Both are the same step being somewhere other than step 18, and both are closed by it being here: one
     * question, one site, N callers, which is what stops the next door from having to remember it.
     *
     * §8.1.3.4 "Enabling and disabling scripting" defines it over the element, through its NODE DOCUMENT, so that
     * is what is asked — never `ctx`, which is only the realm the flag above was written through and which any
     * realm that can reach the node can be. Both of its clauses apply here: a Document with no browsing context
     * (the population step 18's note lists) and a Document whose active sandboxing flag set has the sandboxed
     * scripts browsing context flag (`<iframe sandbox>` without allow-scripts, a CSP `sandbox` response), whose
     * scripts are neither fetched nor run. */
    {
        JSContext *bc;

        if (scripting_disabled_for_node(lxb_dom_interface_node(n))) return;
        bc = document_active_realm_of(lxb_dom_interface_node(n->owner_document));
        /* …AND IT IS THE SAME REALM EVERY STEP BELOW USES, WHICH IS STEP 32 ASSERTED RATHER THAN ASSUMED.
           §4.12.1.1 step 32 is "let settings object be el's node document's relevant settings object" and step
           34's base URL is that document's, so every destination below — `document_doc(ctx)` for both queues,
           `script_src_absolute`'s base, `endpoint_record` — must stand in EL'S NODE DOCUMENT's realm and not
           in whichever realm performed the write. All three callers derive `ctx` that way (`document_realm_of`
           of the node), and this line is what turns a fourth one that does not into an abort instead of a
           child's program compiled in its parent's Window: two same-origin documents are ONE agent, so
           `frame.contentDocument.body.appendChild(s)` reaches these steps from the PARENT's realm about a
           CHILD's element, which makes the mutating realm a plausible wrong answer rather than an obvious
           one. This file's own history has it — the children-changed hook took the mutating realm and handed
           it to `prepare` as if it were step 32's settings object. */
        DCHECK(bc == ctx,
               "§4.12.1.1 was prepared with a realm that is not el's node document's — step 32's settings "
               "object and step 34's base URL are the NODE DOCUMENT's, so a caller passing the realm that "
               "PERFORMED THE WRITE compiles this element's program in another document's Window and resolves "
               "its `src` against another document's base URL. Derive it at the call site with "
               "document_realm_of(el), never from the member's own ctx");
    }
    /* HTML §4.12.1.1 "Processing model", the step after the scripting-disabled test: "If el has a nomodule
       content attribute and its type is "classic", then return." The element stays already started, so it is
       inert and its src is never fetched; a module script ignores the attribute. */
    if (st == SCRIPT_TYPE_CLASSIC && lxb_dom_element_has_attribute(el, (const lxb_char_t *)"nomodule", 8)) return;
    /* STEPS 20 AND 21 — THE PAGE'S OWN CONTENT SECURITY POLICY, ASKED BEFORE ANYTHING COMPILES. Step 20 is
       "Let cspType be \"script speculationrules\" if el's type is \"speculationrules\"; otherwise,
       \"script\"" and step 21 is "If el does not have a src content attribute, and the Should element's
       inline behavior be blocked by Content Security Policy? algorithm returns \"Blocked\" when given el,
       cspType, and source text, then return" — which is CSP §4.2.3 "Should element's inline type behavior be
       blocked by Content Security Policy?" with type "script", the type CSP §6.8.2 "Get the effective
       directive for inline checks" maps to `script-src-elem` and §6.8.3 falls back through `script-src` to
       `default-src`. So `script-src 'self'` kills every inline `<script>` on the page while leaving its
       `<script src>` alone, which is the state §@S(a) requires a PoC to be judged against rather than assumed
       away — and the engine was wrong in the opposite direction: this algorithm compiled and RAN inline
       programs under a policy that forbids them, so every flow behind one explored a world the page cannot be
       in and every endpoint it learned is one a browser never reaches. The @S verdict already reported such a
       sink as CSP-blocked (solver/solve.c asks this same container), so the two halves of one run disagreed
       about one policy.
       CSPTYPE IS ALWAYS "script" HERE AND THAT IS THIS ALGORITHM'S OWN ORDER RATHER THAN AN APPROXIMATION.
       §4.12.1.1 reaches step 20 for every executing type, and an element whose type is `speculationrules`
       leaves these steps at the type switch above — a divergence this file already names in that switch's own
       crash — so "script speculationrules" is unreachable at this line. It is also a string CSP does not
       define: §4.2.3's own note is "The valid values for type are \"script\", \"script attribute\",
       \"style\", and \"style attribute\"", so §6.8.2 returns null for HTML's fifth spelling and a policy
       would govern nothing. That mismatch belongs to the two standards and not to this engine, and
       CspInlineType is the four CSP names for exactly that reason.
       THE POLICY IS THE ELEMENT'S NODE DOCUMENT'S, which is §4.2.3's own quantifier — "for each policy of
       element's document's global object's csp list's policies" — and not the running realm's. Two
       same-origin documents are ONE agent, so `frame.contentDocument.body.appendChild(s)` reaches these steps
       from the PARENT's realm about a CHILD's element, and asking the mutating realm would enforce the wrong
       page's policy. The step 18 block above has already asserted that `ctx` IS that document's realm, so the
       two agree here; asking the document is what keeps them agreeing when a fourth caller does not.
       THE SOURCE TEXT IS READ AGAIN RATHER THAN HELD FROM STEP 6, for the reason step 6's own note gives —
       the first read is discarded on the path that keeps going, and holding it would mean owning it across
       every return between. These are the bytes §6.7.3.3 step 5.1 hashes, so they are the element's CHILD
       text content and the same concatenation step 5 named: a hash-source policy matches an inline script
       only if the digest is taken over exactly what the standard says it is taken over.
       RETURNING IS THE WHOLE OF THE BLOCKED BEHAVIOUR AND THE PAGE SEES NO THROW. Step 21 says "then
       return", and `already started` is TRUE by now (step 15), so a blocked element is inert for ever rather
       than retryable — which is why a page that re-appends the same element under the same policy runs
       nothing the second time either. A MALFORMED OR BLOCKING POLICY IS A REFUSAL AND NEVER AN ABORT: these
       bytes were sent by whichever server served the document, so nothing about them is an invariant this
       engine computed and there is nothing here for a DCHECK to stand on. §4.2.3's other half is the
       violation report, which this engine emits for no caller of this check; that is a gap the check itself
       owns rather than this site. Every document whose markup runs scripts has its realm before its parse, so
       its parser-inserted inline `<script>` elements reach this line as a page-inserted one does. */
    if (!has_src) {
        size_t csp_n = 0;
        char *csp_text = script_source_text(n, given, given_n, &csp_n);
        JSValue nonce_slot = nonce_attribute_metadata(ctx, el);
        const char *nonce = JS_ToCString(ctx, nonce_slot);
        bool allowed;

        CHECK(nonce != NULL, "HTML §4.12.1.1: OOM reading an inline script's nonce");
        allowed = policy_allows_inline(csp_reporter(ctx), document_policy_of(n->owner_document), CSP_INLINE_SCRIPT, el,
                                       nonce, csp_text, csp_n);
        JS_FreeCString(ctx, nonce);
        JS_FreeValue(ctx, nonce_slot);
        free(csp_text);
        if (!allowed) return;
    }
    /* THE `importmap` TYPE'S TWO EXITS. Step 33's first sub-step: "If el's type is \"importmap\" or
       \"speculationrules\", then queue an element task on the DOM manipulation task source given el to fire an
       event named error at el, and return." Otherwise step 35's `importmap` arm creates the parse result and
       marks el ready, and the last step immediately executes el, whose `importmap` arm registers it — reported
       through `imm`, because a parse error is reported (§8.1.4.6) and that runs the page's `error` listeners. */
    if (st == SCRIPT_TYPE_IMPORTMAP) {
        char *txt;

        if (has_src) { html_script_queue_error(ctx, el); return; }
        txt = script_source_text(n, given, given_n, &n_len);
        DCHECK(txt != NULL && n_len != 0,
               "§4.12.1.1's step 15 marked an `importmap` script already started and then found it has no text — "
               "step 6 returns for an element with no `src` whose source text is empty");
        imm->text = txt;
        imm->text_n = n_len;
        imm->el = el;
        imm->type = SCRIPT_TYPE_IMPORTMAP;
        return;
    }
    /* An UNKNOWN src is a URL this engine cannot fetch, but it is still a request the page makes — recorded so
       it reaches the @H surface as the shape it is, rather than disappearing. */
    t = has_src ? dom_cow_attr_taint(el, src_name) : JS_UNDEFINED;
    if (!JS_IsUndefined(t)) {
        /* AND IT IS A REQUEST RUNNING CODE BUILT, WHICH IS ASSERTED RATHER THAN ASSUMED. `observed` — the one
           grade `engine_prov_of_running_path` cannot answer — is "a real load of this document makes exactly
           this request", and its first conjunct is §4.12.1.1's `parser document`, which IS in hand here as a
           parameter. It is structurally never the answer on this arm: `src` holds a concolic value only where
           a script assigned it one (core/dom/attr.h), and a parser-inserted element's attributes come out of
           the tokenizer, never through that write. So the
           two facts cannot both hold, and a day they do is a day this element's provenance is being composed
           from the wrong one of them rather than a day the grade is merely coarse. */
        DCHECK(!parser_inserted,
               "a PARSER-INSERTED `<script>` reached §4.12.1.1 with a TAINTED `src` — an attribute's concolic value is "
               "written only by a script assigning the attribute, so either the parser has started routing "
               "attribute values through that write (and this request's provenance is `observed`, which the "
               "running path cannot say) or another element's attribute is being read");
        endpoint_record(ctx, "GET", t, NULL, 0, NULL, engine_prov_of_running_path(), engine_driven_of_running_path(), EPD_SCRIPT_ELEMENT, FETCH_CREDENTIALS_UNPLACED);
        solve_attacker_program_unknown(ctx, t, document_base_url(ctx), solve_write_site_here(ctx));
        return;
    }
    /* HTML §4.12.1.1's `src` BRANCH IS ENTERED ON THE ATTRIBUTE's presence, as the document scan's is:
       `<script src="">` takes this branch and runs no child text. */
    /* …AND THE CONCRETE ARM BELOW RECORDS NOTHING HERE, WHICH IS A ROUTE AND NOT AN OMISSION — the asymmetry
       with the arm above is the whole of why it is written down. A TAINTED `src` has no address to fetch, so
       nothing parks and this is the only place that sighting can be made; a concrete one PARKS, and every
       park whose reply becomes a program is recorded at solver/engine.c's one park door, where the two
       destinations below and the dynamic `import()` all arrive and where the grade this element's schedule
       already composed is on the record. A second `endpoint_record` here would be a second door for one
       address, graded by a different computation.
       RETIREMENT: this note goes when the park door's recording is what a reader of this branch meets first —
       an assert here, or the two destinations named at their own declarations as recording entries. */
    if (has_src) {
        char *u;

        src = lxb_dom_element_get_attribute(el, (const lxb_char_t *)src_name, strlen(src_name), &n_len);
        /* "IF SRC IS THE EMPTY STRING, THEN QUEUE AN ELEMENT TASK ON THE DOM MANIPULATION TASK SOURCE GIVEN EL
           TO FIRE AN EVENT NAMED ERROR AT EL, AND RETURN." `has_src` was answered by `has_attribute`, so `src` is
           the attribute's value and never NULL. */
        DCHECK(src != NULL, "a `src` the attribute list holds read back as absent through get_attribute");
        if (!n_len) { html_script_queue_error(ctx, el); return; }
        /* "ENCODING-PARSING A URL GIVEN src, RELATIVE TO EL'S NODE DOCUMENT" — §4.12.1.1's own step, and the
           realm this chokepoint was entered with IS that document (core/dom/element.c hands the inserted node's
           document, not the mutating one). It was missing: the raw ATTRIBUTE went to the host, so an injected
           `<script src="./chunk.js">` named an address only the host's own base could resolve — and the host
           that has one is a different origin from the page. NULL is the standard's branch for a `src` that does
           not parse: "if url is failure, then queue an element task on the DOM manipulation task source given
           el to fire an event named error at el, and return" — so the element runs no script AND the page is
           told, which is the half that used to be a paragraph instead of a task. */
        u = script_src_absolute(ctx, (const char *)src, n_len);
        if (!u) { html_script_queue_error(ctx, el); return; }
        /* The request is this door's, made at the page's write standing here, so a sink candidate's request
           class reads its context probe off `src` as written, as at every other door; the park records the
           sighting. */
        {
            JSValue sv = JS_NewStringLen(ctx, (const char *)src, n_len);

            CHECK(!JS_IsException(sv), "§4.12.1.1: OOM naming a script's src for the request class");
            endpoint_candidate_request(ctx, sv, EPD_SCRIPT_ELEMENT, solve_write_site_here(ctx));
            /* A relative one is the attacker's to answer where the base element's address is. The page's own request for the
               example's address goes on. */
            {
                const char *base = document_fallback_base_url_of(document_associated(ctx));
                JSValue by_base = html_base_element_decides(ctx, sv);

                if (concolic_is(by_base) && url_unknown_host_open(ctx, by_base, base)) {
                    endpoint_record(ctx, "GET", sv, NULL, 0, NULL, engine_prov_of_running_path(),
                                    engine_driven_of_running_path(), EPD_SCRIPT_ELEMENT, FETCH_CREDENTIALS_UNPLACED);
                    solve_attacker_program_unknown(ctx, by_base, base, solve_write_site_here(ctx));
                }
                JS_FreeValue(ctx, by_base);
            }
            JS_FreeValue(ctx, sv);
        }
        /* FETCH §4.3 SCHEME FETCH IS ASKED BY WHICHEVER PARK THIS URL REACHES, AND NEITHER DESTINATION BELOW
           NEEDS A LINE HERE. §8.1.4.2 "Fetching scripts"' fetch is the same algorithm `fetch()` runs, so §4.3's
           switch decides who answers `<script src="data:text/javascript,…">` — a 200 built out of bytes already
           in this address space — and both destinations below hand the URL to the flow's pending register,
           where solver/engine.c's pending_park_request runs §4.3 and places its response on the record. The
           delivery then reads that response exactly as it reads the trusted zone's, so an element loaded from
           a local scheme takes the same position, the same decode and the same `currentScript` bracket as one
           the host fetched. */
        /* WHICH OF THE TWO ASAP DESTINATIONS, and the difference is a POSITION. The `set of scripts that will
           execute as soon as possible` has none — §13.2.7 waits for that set only before the load event — so it
           parks and its reply becomes a program whenever it drains. The `list of scripts that will execute in
           order as soon as possible` is what `s.async = false` puts an element in, and §4.12.1.1's own steps for
           it are "if scripts[0] is not el, then abort" — the element holds its place against the others, so it
           takes a slot in the flow's sequence and the flow stops there until the reply fills it. */
        /* AND §4.12.1.1's `parser document` TRAVELS WITH EITHER DESTINATION, because the request each one
           parks on is graded on it (solver/pending.h's `pending_prov_compose`) and this frame is the last one
           that holds it: `parser_inserted` is this function's own parameter, stated by whichever caller
           inserted the element, and the park runs in a later scheduler step. It is NOT the destination's to
           infer — an element reaches the ASAP set with an `async` attribute whether a parser inserted it or
           not, and reaches the ordered list below when the `async` IDL setter cleared `force async` on an
           element no parser touched. */
        if (sched == SCRIPT_SCHED_ASAP) engine_pending_script_url(ctx, u, st, el, parser_inserted);
        else if (sched == SCRIPT_SCHED_PARSER_BLOCKING) {
            /* Step 35's last arm, "Set el's parser document's pending parsing-blocking script to el. Block
               rendering on el.": the parser that prepared it executes it once its result is ready (HTML §13.2.7's
               "execute the pending parsing-blocking scripts"), before its next input character, so it is reported
               to that parser as the inline run is and its fetch (step 33) is parked for it here. The parser's own
               act stands at el (HTML §3.1.6 Render-blocking mechanism's allows adding render-blocking elements). */
            DCHECK(parser_inserted && st == SCRIPT_TYPE_CLASSIC,
                   "a script that is not a parser-inserted classic script was scheduled as its parser document's "
                   "pending parsing-blocking script — step 35 reaches that arm only past `defer`, `module` and "
                   "\"not parser-inserted\"");
            render_blocking_block(el, lxb_dom_interface_node(el));
            imm->slot = engine_park_parser_script(ctx, u, el);
            imm->url = u;
            imm->el = el;
            imm->type = SCRIPT_TYPE_CLASSIC;
            return;
        } else {
            /* The list of scripts that will execute in order as soon as possible and the list of scripts that
               will execute when the document has finished parsing hold their elements in order and run after
               the code standing in this flow: a row of the flow's sequence holds that position, and the flow
               stops at it until the reply fills it (solver/engine.h's engine_queue_docscript_url). */
            DCHECK(sched == SCRIPT_SCHED_IN_ORDER_ASAP || sched == SCRIPT_SCHED_WHEN_PARSED,
                   "an external script was scheduled somewhere other than the four destinations §4.12.1.1 has "
                   "for one — the fifth is `immediately execute the script element`, which the standard "
                   "reaches only for what falls past \"if el's type is `classic` and el has a src attribute\", "
                   "so an element with one cannot be standing there");
            engine_queue_docscript_url(document_doc(ctx), u, st, el, parser_inserted);
        }
        free(u);
        return;
    }
    /* No src: the element's own text IS the program. WHERE it runs is the schedule's answer and the two
       answers are different spec steps — §4.12.1.1 reaches `immediately execute the script element` only for
       what falls past "If el's type is `classic` and el has a src attribute, or el's type is `module`", so an
       inline CLASSIC script runs INSIDE the operation that reached these steps and an inline MODULE joins one
       of the two `as soon as possible` destinations and takes a POSITION in the sequence. A module has a graph
       to LOAD before its result exists, which is exactly why the standard does not run it in place. */
    DCHECK(sched == SCRIPT_SCHED_IMMEDIATE || st == SCRIPT_TYPE_MODULE,
           "an inline injected CLASSIC script is scheduled somewhere other than its own insertion point — "
           "§4.12.1.1 owes no fetch for a classic script whose source it already has, so its tail ends at "
           "`immediately execute the script element` and only a module leaves by another door");
    {
        char *txt = script_source_text(n, given, given_n, &n_len);
        /* STEP 5's SOURCE TEXT AGAIN, AND IT IS NOT EMPTY — step 6 above returned for an element with no src
           whose child text content is the empty string, and no page code has run since (the steps between are
           this engine's own reads). A second read rather than a saved buffer because the first is discarded on
           the path that keeps going, and holding it would mean owning it across the type steps' returns. */
        DCHECK(txt != NULL && n_len != 0,
               "§4.12.1.1's step 15 marked a `script` element already started and then found it has no program — "
               "step 6 returns for an element with no `src` whose source text is empty, and nothing between "
               "that step and this one can change the element's children, so an empty one here means the two "
               "reads of the child text content disagree");
        if (txt) {
            /* IN THE DOCUMENT WHOSE TREE IT WAS INSERTED INTO — "prepare the script" runs it with the
               element's node document's settings object, which is the realm this chokepoint was entered
               with. A program is a program OF a document (solver/flow.h), so it names one. */
            /* …AND AT THE SLOT THE ASSERT ABOVE ALREADY NAMED, WHICH IS AHEAD OF EVERYTHING THE SEQUENCE HOLDS
               AND STILL BEHIND THE PROGRAM THAT CAUSED IT. §4.12.1.1's last step is "immediately execute the
               script element el, even if other scripts are already executing"; the slot after the cursor is
               ahead of every program the flow has left, which is what the APPEND entries — the TAIL, the
               position of the `as soon as possible` destinations this element is explicitly not in — got
               wrong. It is not what "immediately" means, and the DFAIL below is where that is stated. */
            /* AN INLINE MODULE TAKES A POSITION INSTEAD — see the schedule note above. Both `as soon as
               possible` destinations an injected module reaches hold their elements in order, or in the SET's
               case have no position at all (§13.2.7 waits for the set only before the load event), so the tail
               of this flow's sequence is a correct place for both. */
            if (n_len) {
                /* AND THE ELEMENT GOES WITH THE PROGRAM, at both destinations: §4.12.1.1's "execute the
                   script element" is a switch on EL and its classic arm sets this document's §3.1.7
                   `currentScript` to it for the run — which is what a page reads back to find its own
                   `<script>` and, through it, the prefix its lazy chunks are served from. */
                /* AND `n_len` GOES WITH IT, WHICH IS THE LENGTH THIS CALL ALREADY HELD AND WAS DROPPING. The
                   queue took a C string, so an injected program was read to its first NUL — and THIS element's
                   text is the one inline source that can hold one: it was ASSIGNED by page code
                   (`s.textContent = …`, `s.text = …`), so it never went through HTML §13.2.5.4 "Script data
                   state", whose U+0000 NULL row ("Emit a U+FFFD REPLACEMENT CHARACTER character token") is
                   what makes a PARSED inline script NUL-free. ECMAScript §11.1 "Source Text" permits every
                   code point from U+0000 up, so an assignment of `x="<U+0000>";W` is a program a browser
                   runs whole and this engine ran the three bytes in front of that code point of. */
                if (st == SCRIPT_TYPE_MODULE) {
                    engine_queue_element_script(document_doc(ctx), (const char *)txt, n_len, st, el);
                } else {
                    /* STEP 36'S LAST SUB-STEP — "Otherwise, immediately execute the script element el, even if
                       other scripts are already executing" — REPORTED. Every OTHER destination §4.12.1.1 has is a
                       POSITION IN A SEQUENCE (a list, a set, a pending slot) and a row in the flow's program
                       sequence expresses each of them exactly; this one is a NESTED RUN inside the operation
                       that reached these steps, which no position can say. The queue's nearest expression of it
                       — the slot after the running program — put the REST OF THE CAUSING PROGRAM in front of
                       it, so `body.appendChild(s); f()` ran `f()` before `s`'s code where a browser runs it
                       after. See html_script.h for why the report leaves this algorithm rather than being
                       performed in it: this body is reached from inside a DOM mutation, from inside an
                       attribute change and from inside a parse, and running the page's code needs a flow base
                       under it that none of those three has.
                       THE COPY IS THE LIFETIME AND NO LONGER THE NUL. It used to be the NUL: the tree layer
                       allocated `length + 1` for an element's text content and its concatenating walk never
                       wrote the last byte, so a program compiled off that buffer ended in whatever the
                       document arena last held there. core/dom/text_content.h terminates its own answer, so
                       that argument has been retired — what remains is that `txt` is released at the bottom of
                       this block while `imm->text` is read by the flow that performs step 36 afterwards, which
                       is a lifetime and not a byte. */
                    imm->text = lexbor_malloc(n_len + 1);
                    CHECK(imm->text != NULL,
                          "§4.12.1.1 step 36's source text could not be copied — dropping it means an injected "
                          "inline script silently never runs, which is the whole surface this engine exists to "
                          "reach");
                    memcpy(imm->text, txt, n_len);
                    imm->text[n_len] = '\0';
                    imm->text_n = n_len;
                    imm->el = el;
                    imm->type = SCRIPT_TYPE_CLASSIC;
                    /* The step before the last: "el is parser-inserted; el's parser document has a style sheet
                       that is blocking scripts; and either the parser that created el is an XML parser, or it's an
                       HTML parser whose script nesting level is not greater than one" makes it the pending
                       parsing-blocking script, its ready to be parser-executed already true. */
                    imm->waits = parser_inserted && document_parser_script_nesting(ctx) <= 1 &&
                                 script_blocking_document_has(ctx);
                }
            }
            free(txt);
        }
    }
}

/* THE REALM THE TWO PARSER ENTRIES BELOW RUN IN — §13.2.6's for both, and §14.2's for the second of them; see
   html_script.h for why it is derived and not passed.
   TWO QUESTIONS, AND ONLY ONE OF THEM IS A DOOR'S TO ASK.
   `document_realm_of` is the realm the DOM's own steps run in, and is what the `already started` slot is
   WRITTEN through: the slot is an own property of the element's wrapper, so it needs A realm and any realm
   that can reach the node will do. That is the question a door asks, because a document no realm has ever
   reached has nowhere to put the flag. `document_active_realm_of` is §8.1.3.4 "Enabling and disabling
   scripting"'s browsing context — a strictly narrower answer, which a DOMParser document does not have — and
   it is §4.12.1.1's STEP 18, so it is asked at step 18, inside `html_script_prepare`, once for every caller.
   IT USED TO BE ASKED HERE, AT THE DOOR, AND THAT IS AN ORDER BUG RATHER THAN A PLACEMENT PREFERENCE: step 18
   sits fourteen steps after step 1 and three after step 15, so hoisting it skipped the marking that makes a
   scripting-disabled document's `<script>` inert once it is moved into a live one. A door that answers a
   later step's question decides the earlier ones by omission. */

void html_script_end_of_file(lxb_dom_node_t *script)
{
    JSContext *ctx = document_realm_of(script);

    DCHECK(script != NULL, "§13.2.6.4.8's end-of-file step was reached with no current node");
    DCHECK(html_script_is(script),
           "§13.2.6.4.8's end-of-file step was handed a node that is not a `script` element — the step is "
           "\"if the current node is a script element\", so the test belongs to the caller and a node that "
           "failed it should never have arrived");
    /* A DOCUMENT NO REALM HAS EVER REACHED HAS NO WRAPPER TO WRITE THE FLAG ON, and it needs none: nothing can
       read the flag either, because reading it is `already started` and the only readers are §4.12.1.1's step 1
       and its cloning steps, both of which run in a realm. A solver scratch parse (solve_html.c's witness
       documents) is the population, and its `<script>` elements are never prepared by anything. */
    if (!ctx) return;
    script_set_already_started(ctx, script);
}

void html_script_parser_prepare(lxb_dom_node_t *script, ScriptImmediate *imm)
{
    JSContext *ctx;

    DCHECK(script != NULL, "a parser reached a `script` element's end tag with no element — HTML §13.2.6.4.8 "
                           "'The \"text\" insertion mode' takes the CURRENT NODE and HTML §14.2 \"Parsing XML "
                           "documents\" takes the element whose end tag was just parsed, and neither of those "
                           "can be absent at the moment the step runs");
    DCHECK(html_script_is(script),
           "a parser's `script` end-tag step was handed a node that is not a `script` element — §13.2.6.4.8 "
           "says \"let script be the current node (which will be a script element)\", so an HTML caller that "
           "misses means it took the current node at a moment other than before the pop; an XML caller that "
           "misses asked §14.2's question about the wrong end tag, since core/xml/xml_tree.h reports EVERY "
           "element's close and the `script` test is the caller's filter");
    /* THE REALM THE FLAG IS WRITTEN THROUGH, WHICH IS NOT THE ONE STEP 18 ASKS ABOUT — see the two-questions
       note above. §13.2.6.4.8 'The "text" insertion mode' says "prepare the script element script" with no
       condition on the document's scripting mode at all, so this door performs §4.12.1.1's steps IN ORDER and
       lets step 18 be reached at step 18. It used to ask step 18 HERE, ahead of step 1, and the cost was step
       15: a script the parser prepared in a document with no browsing context kept `already started` FALSE,
       so moving it into a live document ran it — the launder a browser's step ordering forbids.
       A DOCUMENT NO REALM HAS EVER REACHED still returns, for html_script_end_of_file's reason and not for
       step 18's: there is no wrapper to write the flag on, and nothing can read it either. */
    DCHECK(imm != NULL && !html_script_immediate_owed(imm),
           "a parser's script preparation was handed a report that is full");
    ctx = document_realm_of(script);
    if (!ctx) return;
    /* §13.2.6.4.4 'The "in head" insertion mode' sets the element's force async to false at its creation (HTML
       §14.2 states the same of the XML parser). Stamped here, the first moment the element's realm is in hand:
       between its start tag and this end tag the tokenizer is in script data and no script can read it. */
    script_set_force_async(ctx, script, false);
    if (document_active_realm_of(lxb_dom_interface_node(script->owner_document)) == ctx && !document_parser_writing())
        data_block_served(ctx, script);
    /* "PREPARE THE SCRIPT ELEMENT SCRIPT", and it is PARSER-INSERTED — §13.2.6.4.4 'The "in head" insertion
       mode' set this element's parser document when it created it, which is the fact steps 4 and 14 turn on and
       which decides whether a `<script src>` with no `async` attribute is a parser-blocking script or a member
       of the in-order ASAP list. HTML §14.2 "Parsing XML documents" states the same of ITS parser in the same
       breath as the end tag — "it must have its parser document set and its force async set to false" — so the
       XML caller passes true here for the standard's own reason and not by analogy with this one. */
    html_script_prepare(ctx, lxb_dom_interface_element(script), /*parser_inserted*/true, imm);
    /* Trusted Types §4.1.2.3: the parser's text is the script text, which only a later preparation reads. */
    if (!script_already_started(ctx, script)) {
        size_t n = 0;
        char *text = dom_child_text_content(script, &n);
        JSValue v = JS_NewStringLen(ctx, text, n);

        CHECK(!JS_IsException(v), "Trusted Types §4.1.2.3: OOM keeping a parsed script's text");
        if (n) html_script_update_trustedness(ctx, script, v);
        JS_FreeValue(ctx, v);
        free(text);
    }
}

void html_script_parser_inserted(lxb_dom_node_t *script)
{
    ScriptImmediate imm = SCRIPT_IMMEDIATE_EMPTY;

    html_script_parser_prepare(script, &imm);
    /* …and its last step, "immediately execute the script element el, even if other scripts are already
       executing", which for a parser-inserted inline classic script happens inside §13.2.6.4.8 'The "text"
       insertion mode' with the insertion point just before the next input character. The tokenizer is a C loop
       with no flow base, so the parse pauses after this end tag and its caller runs the report before writing
       the rest (html_parse_document_write_to_script); the run is the request element.c's tree-steps machine
       makes for an inserted script. */
    if (html_script_immediate_owed(&imm)) html_parse_pause_at_script(script, &imm);
}

/* ---- HTML §4.12.1.1's STEP 36, AND THE "execute the script element" IT REACHES ------------------------------
 *
 * See html_script.h for why `prepare` reports this rather than performing it, and for what each field of the
 * report means. */
void html_script_immediate_free(ScriptImmediate *imm)
{
    DCHECK(imm != NULL, "a §4.12.1.1 step 36 report was released through a null record");
    free(imm->text);
    free(imm->url);
    *imm = (ScriptImmediate)SCRIPT_IMMEDIATE_EMPTY;
}

/* WHICH STEP OF "execute the script element" THE STATE IS AT. Declared rather than numbered ad hoc, because a
   cross-session resume reads this byte and a private numbering says nothing about the algorithm. */
enum {
    SX_IDLE = 0,   /* nothing owed — the state a driving machine's buffer is built in and returns to */
    SX_COMPLIANCE, /* Trusted Types §3.8 is asked before el can be prepared */
    SX_FETCH,      /* a pending parsing-blocking script's result is not ready: its park has not landed */
    SX_SHEETS,     /* it is ready, and its parser's Document may have a style sheet that is blocking scripts */
    SX_ERROR,      /* step 4: its result is null, and `error` is being fired at el */
    SX_DECODE,     /* its reply is in: HTML §8.1.4.2 "Fetching scripts"' classic decode, across rests */
    SX_RUN,        /* step 6's classic arm: the program is compiled, the bracket is open, the run is in flight */
    SX_IMPORTMAP,  /* step 6's importmap arm: the map's text is being parsed by a call of %JSON.parse% */
    SX_REPORT,     /* §8.1.4.4 "Calling scripts" step 8's third bullet, INSIDE the bracket step 4 will close */
    SX_CLEANUP,    /* §8.1.4.4's clean up after running script, step 3's checkpoint, inside the same bracket */
    SX_LOAD        /* step 8: el is from an external file, and `load` is being fired at el */
};

void html_script_exec_init(ScriptExec *x)
{
    x->text = NULL;
    x->text_n = 0;
    x->el = NULL;
    x->type = SCRIPT_TYPE_NONE;
    x->url = JS_UNDEFINED;
    x->slot = 0;
    x->body = NULL;
    x->reply = JS_UNDEFINED;
    x->doc = JS_UNDEFINED;
    x->spun = false;
    x->stage = SX_IDLE;
    x->phase = 0;
    for (int k = 0; k < SCRIPT_EXEC_CB_SLOTS; k++) x->cb[k] = JS_UNDEFINED;
    x->old = JS_UNDEFINED;
    x->exc = JS_UNDEFINED;
    report_exception_work_start(&x->rx);
    x->ev = JS_UNDEFINED;
    x->fphase = 0;
    for (int k = 0; k < EVENT_FIRE_CB_SLOTS; k++) x->fcb[k] = JS_UNDEFINED;
    trusted_types_compliant_run_init(&x->tt);
    x->source = JS_UNDEFINED;
}


bool html_script_exec_owed(const ScriptExec *x) { return x->stage != SX_IDLE; }

bool html_script_exec_spun(const ScriptExec *x) { return x->spun; }

/* §4.12.1.1 step 34's base URL for a script with no `src`, "el's node document's document base URL", which names
   the stored source its compile takes. */
static struct DynBody *inline_script_body(JSContext *ctx, const char *text, size_t n)
{
    const char *base = document_base_url(ctx);
    struct DynBody *body;

    DCHECK(base != NULL, "HTML §4.12.1.1 step 34 read a base URL off a Document that has none — HTML §2.4.3's "
                         "fallback base URL ends at the document's URL, which every Document has");
    body = engine_classic_script_body(ctx, text, n, base, JS_EVAL_FLAG_INLINE_SCRIPT);
    CHECK(body != NULL, "HTML §4.12.1.1: OOM storing an inline script's source");
    return body;
}

void html_script_exec_begin(ScriptExec *x, ScriptImmediate *imm)
{
    DCHECK(x->stage == SX_IDLE,
           "a second §4.12.1.1 step 36 run was begun on a state that is still executing one — a machine holds "
           "one nested program at a time, and adopting another would drop whichever of the two the state stops "
           "naming, with §3.1.7's currentScript left holding its element");
    if (imm->compliance) {
        DCHECK(imm->el != NULL && imm->text == NULL && imm->url == NULL,
               "a preparation that stopped at Trusted Types §3.8 reported a run too");
        x->el = imm->el;
        x->type = SCRIPT_TYPE_NONE;
        x->spun = false;
        x->stage = SX_COMPLIANCE;
        *imm = (ScriptImmediate)SCRIPT_IMMEDIATE_EMPTY;
        return;
    }
    DCHECK(html_script_immediate_owed(imm) && (imm->text != NULL) != (imm->url != NULL),
           "§4.12.1.1 step 36's run was begun on an EMPTY report, or on one holding both inline text and a "
           "pending parsing-blocking script's address — an empty record is the positive statement that this "
           "preparation owed no nested run, so beginning one means the caller did not look");
    DCHECK(imm->type == SCRIPT_TYPE_CLASSIC || imm->type == SCRIPT_TYPE_IMPORTMAP,
           "§4.12.1.1 step 36's report names a type \"execute the script element\" has no nested arm for — "
           "a module takes a position in the sequence instead");
    DCHECK(imm->url == NULL || (imm->type == SCRIPT_TYPE_CLASSIC && imm->slot > 0),
           "a pending parsing-blocking script was reported with no park or as an import map");
    x->text = imm->text;
    x->text_n = imm->text_n;
    x->el = imm->el;
    x->type = imm->type;
    x->spun = false;
    if (html_script_immediate_blocks(imm)) {
        JSContext *ctx = document_realm_of(lxb_dom_interface_node(imm->el));

        DCHECK(ctx != NULL && imm->type == SCRIPT_TYPE_CLASSIC,
               "a pending parsing-blocking script is not a classic script of a Document with a realm");
        x->doc = JS_DupValue(ctx, document_object(ctx));
        if (imm->url) {
            x->url = JS_NewString(ctx, imm->url);
            CHECK(!JS_IsException(x->url), "HTML §13.2.7: OOM holding a parsing-blocking script's address");
            x->slot = imm->slot;
            free(imm->url);
        } else {
            /* Its result was created at its preparation, and the text may not cross the wait (the visit). */
            x->body = inline_script_body(ctx, x->text, x->text_n);
            free(x->text);
            x->text = NULL;
            x->text_n = 0;
        }
    }
    x->stage = x->slot != 0 ? SX_FETCH : x->body != NULL ? SX_SHEETS : SX_RUN;
    *imm = (ScriptImmediate)SCRIPT_IMMEDIATE_EMPTY;
}

void html_script_exec_visit(JSContext *ctx, ScriptExec *x, JSStepVisit *v)
{
    /* THE SOURCE TEXT IS NOT ON THIS LIST AND MUST NOT BE. It is a plain C allocation, and every visit
       operation this engine has copies through the JS allocator — so a fork would leave one buffer named by two
       arms and the second free would be a double free. It never has to be on the list, because the FIRST leg of
       the run below compiles it and releases it without returning: there is no rest point at which this state
       holds one. */
    DCHECK(x->text == NULL,
           "a §4.12.1.1 step 36 state was visited still holding its source text — the compile releases it in "
           "the same leg it reads it, so a buffer alive here has crossed a rest point that would hand one "
           "allocation to two forked arms");
    for (int k = 0; k < SCRIPT_EXEC_CB_SLOTS; k++) v->val(ctx, &x->cb[k]);
    v->val(ctx, &x->url);
    if (x->body) v->tree(ctx, (void **)&x->body, NULL, 0, &engine_dyn_body_step_ops);
    v->val(ctx, &x->reply);
    v->val(ctx, &x->doc);
    v->val(ctx, &x->old);
    v->val(ctx, &x->exc);
    report_exception_work_visit(ctx, &x->rx, v);
    v->val(ctx, &x->ev);
    for (int k = 0; k < EVENT_FIRE_CB_SLOTS; k++) v->val(ctx, &x->fcb[k]);
    trusted_types_compliant_run_visit(ctx, &x->tt, v);
    v->val(ctx, &x->source);
}

void html_script_exec_release(JSContext *ctx, ScriptExec *x)
{
    (void)ctx;
    DCHECK(x->text == NULL,
           "a §4.12.1.1 step 36 state was released still holding its source text — see the visit");
}

/* §4.12.1.1's "execute the script element" step 6's CLASSIC ARM STEP 4 — "set document's currentScript
   attribute to oldCurrentScript" — and the end of the algorithm. Reached from the normal completion and from
   the report of an abrupt one alike, because §8.1.4.4 "Calling scripts" step 8's third bullet is INSIDE "run
   the classic script", which is step 6's third sub-step: the report happens while the bracket is still open. */
static void script_exec_idle(JSContext *ctx, ScriptExec *x)
{
    DCHECK(JS_IsUndefined(x->old) && x->body == NULL,
           "\"execute the script element\" went idle holding an open bracket or a decoded body");
    DCHECK(JS_IsUndefined(x->reply), "\"execute the script element\" went idle holding a reply it did not read");
    JS_FreeValue(ctx, x->url);
    x->url = JS_UNDEFINED;
    JS_FreeValue(ctx, x->doc);
    x->doc = JS_UNDEFINED;
    x->slot = 0;
    x->el = NULL;
    x->type = SCRIPT_TYPE_NONE;
    x->stage = SX_IDLE;
}

static void script_exec_finish(JSContext *ctx, ScriptExec *x)
{
    /* Only the classic arm opened the bracket. */
    if (x->type == SCRIPT_TYPE_CLASSIC) document_current_script_restore(ctx, x->el, x->old);
    x->old = JS_UNDEFINED;
    script_exec_idle(ctx, x);
}

/* A pending parsing-blocking script that is not executed: "If parser's aborted is true: … Return.", or "execute the
   script element" step 2, for an element moved to another Document. */
static void script_exec_drop(JSContext *ctx, ScriptExec *x)
{
    render_blocking_unblock(x->el);
    JS_FreeValue(ctx, x->reply);
    x->reply = JS_UNDEFINED;
    if (x->body) dyn_body_unref(x->body);
    x->body = NULL;
    script_exec_idle(ctx, x);
}

int html_script_exec_wait(JSContext *ctx, ScriptExec *x, JSStepHdr *hdr)
{
    JSContext *realm;

    DCHECK(x->stage != SX_IDLE, "a parser waited for a script it does not hold");
    if (x->stage != SX_FETCH && x->stage != SX_SHEETS) return 0;
    realm = document_realm_of(node_of(x->doc));
    DCHECK(realm != NULL, "a pending parsing-blocking script's Document has no realm");
    /* Each half of "spin the event loop until …" is a spin of its own, keyed by the park and by the Document: the
       task that ends the first finds the second half's goal met or spins again, and runs no page code between. */
    if (x->stage == SX_FETCH) {
        int taken = engine_parser_script_take(ctx, x->slot, &x->reply);

        if (taken == ENGINE_PARSER_SCRIPT_OWED) return JS_STEP_YIELD;
        if (taken == 0) {
            x->spun = true;
            return step_spin_run(ctx, hdr, x->slot);
        }
        /* HTML §7.5.11 "Aborting a document load" step 2 cancelled the fetch with the parser. */
        if (taken < 0) {
            script_exec_drop(ctx, x);
            return 0;
        }
        x->stage = SX_SHEETS;
    }
    if (document_active_parser_was_aborted(realm)) {
        script_exec_drop(ctx, x);
        return 0;
    }
    if (script_blocking_document_has(realm)) {
        x->spun = true;
        return script_blocking_spin(ctx, realm, hdr);
    }
    if (document_realm_of(lxb_dom_interface_node(x->el)) != realm) {
        script_exec_drop(ctx, x);
        return 0;
    }
    /* "Execute the script element" step 3. */
    render_blocking_unblock(x->el);
    if (x->slot == 0) {
        x->stage = SX_RUN;
        return 0;
    }
    /* §8.1.4.2 "fetch a classic script" step 5.2's null result, and "execute the script element" step 4: "If el's
       result is null, then fire an event named error at el, and return." The fire is synchronous, so the listeners
       run before the parser reads on; DOM §2.2 Interface Event's defaults stand (it neither bubbles nor is
       cancelable). */
    if (JS_IsNull(x->reply) || !script_fetch_status_ok(fetch_reply_status(ctx, x->reply))) {
        x->ev = event_new(realm, "error", /*bubbles*/ false, /*cancelable*/ false);
        CHECK(!JS_IsException(x->ev), "HTML §4.12.1.1: OOM minting a failed script's error event");
        x->fphase = 0;
        x->stage = SX_ERROR;
    } else {
        x->body = engine_classic_script_source(ctx, x->reply, realm);
        CHECK(x->body != NULL, "HTML §8.1.4.2: OOM holding a parsing-blocking script's source");
        x->stage = SX_DECODE;
    }
    JS_FreeValue(ctx, x->reply);
    x->reply = JS_UNDEFINED;
    return 0;
}

/* Trusted Types §3.8 for `x`'s element, then the rest of its preparation: the source text is the policy's answer, and what
   the callback did to the element (its type, its `src`, its place in the tree) is read after it. Returns a step code, or
   0 with the run the preparation owes begun in `x`, which is idle where it owes none. */
static int script_exec_compliance(JSContext *ctx, ScriptExec *x, JSStepHdr *hdr, JSValue in, JSValue **out_cb,
                                  int *out_argc)
{
    lxb_dom_element_t *el = x->el;
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSValue compliant;
    int r;

    if (JS_IsUndefined(x->source)) {
        x->source = script_unknown_text(ctx, n);
        if (JS_IsUndefined(x->source)) {
            size_t len = 0;
            char *text = dom_child_text_content(n, &len);

            x->source = JS_NewStringLen(ctx, text, len);
            CHECK(!JS_IsException(x->source), "Trusted Types §3.8: OOM reading a script's text");
            free(text);
        }
        trusted_types_compliant_run_init(&x->tt);
    }
    r = trusted_types_compliant_string_run(ctx, hdr, &x->tt, TRUSTED_TYPE_SCRIPT, x->source,
                                           n->ns == LXB_NS_SVG ? "SVGScriptElement text" : "HTMLScriptElement text", in,
                                           &compliant, out_cb, out_argc);
    if (r > 0) return r;
    JS_FreeValue(ctx, x->source);
    x->source = JS_UNDEFINED;
    trusted_types_compliant_run_init(&x->tt);
    script_exec_idle(ctx, x);
    if (r < 0) {   /* as in Chrome 159.0.8154.112, refused text is empty text: nothing is reported and a `src` loads */
        JS_FreeValue(ctx, JS_GetException(ctx));
        compliant = JS_NewString(ctx, "");
    }
    if (node_is_connected(n)) {
        bool unknown = concolic_is(compliant);
        size_t len = 0;
        const char *text = unknown ? concolic_shape_c(compliant) : JS_ToCStringLen(ctx, &len, compliant);
        ScriptImmediate imm = SCRIPT_IMMEDIATE_EMPTY;

        CHECK(text != NULL, "Trusted Types §3.8: OOM reading a default policy's script");
        script_prepare(document_realm_of(n), el, /*parser_inserted*/ false, text, unknown ? strlen(text) : len, &imm);
        if (!unknown) JS_FreeCString(ctx, text);
        if (html_script_immediate_owed(&imm)) html_script_exec_begin(x, &imm);
    }
    JS_FreeValue(ctx, compliant);
    return 0;
}

int html_script_exec_run(JSContext *ctx, ScriptExec *x, JSStepHdr *hdr, JSValue in, JSValue **out_cb,
                         int *out_argc)
{
    int r;

    DCHECK(x->stage != SX_IDLE,
           "\"execute the script element\" was stepped with nothing to execute — html_script_exec_owed is the "
           "question, and a machine that steps this without asking it delivers a completion to an algorithm "
           "that made no request");
    DCHECK(x->el != NULL,
           "\"execute the script element\" is a switch on EL and this state has none — step 6's classic arm "
           "sets this document's §3.1.7 currentScript to it, so a run without one could not open its bracket");

    if (x->stage == SX_COMPLIANCE) {
        r = script_exec_compliance(ctx, x, hdr, in, out_cb, out_argc);
        if (r || x->stage == SX_IDLE) return r;
        DCHECK(x->stage == SX_RUN, "a script a page inserted was prepared as its parser's pending one");
        in = JS_UNDEFINED;
    }
    if (x->stage == SX_CLEANUP) {
        DCHECK(JS_IsUndefined(in), "\"execute the script element\" resumed from its checkpoint carrying a value");
        goto cleanup;
    }
    if (x->stage == SX_LOAD) goto load;
    DCHECK(x->stage != SX_FETCH && x->stage != SX_SHEETS,
           "a pending parsing-blocking script was run before its wait (html_script_exec_wait) had ended");
    if (x->stage == SX_ERROR) {
        JSValue elv = node_wrap(ctx, lxb_dom_interface_node(x->el));

        CHECK(!JS_IsException(elv), "HTML §4.12.1.1: OOM wrapping the element its error event is fired at");
        r = event_target_fire_run(ctx, &x->fphase, STEP_CB(x->fcb), elv, x->ev, JS_UNDEFINED, in, NULL, out_cb,
                                  out_argc);
        JS_FreeValue(ctx, elv);
        if (r) return r;   /* parked inside the dispatch: a listener is the page's code */
        JS_FreeValue(ctx, x->ev);
        x->ev = JS_UNDEFINED;
        script_exec_idle(ctx, x);
        return 0;
    }
    if (x->stage == SX_DECODE) {
        const char *base;
        struct DynBody *body;

        if (!engine_classic_script_decode(x->body))
            return JS_STEP_YIELD;
        /* §8.1.4.2's created script is named by the response's URL, which a relative `import()` inside it
           resolves against. The decoded text is this delivery's own buffer, so the compile takes the stored body
           over its bytes, which every world's delivery of them shares. */
        base = JS_ToCString(ctx, x->url);
        CHECK(base != NULL, "HTML §8.1.4.2: OOM reading a parsing-blocking script's address");
        body = engine_classic_script_body(ctx, dyn_body_text(x->body), dyn_body_len(x->body), base, 0);
        CHECK(body != NULL, "HTML §8.1.4.2: OOM storing a parsing-blocking script's source");
        JS_FreeCString(ctx, base);
        dyn_body_unref(x->body);
        x->body = body;
        x->stage = SX_RUN;
        x->phase = 0;
    }
    if (x->stage == SX_RUN) {
        JSValue out = JS_UNDEFINED;

        if (x->phase == 0) {
            JSValue prog = JS_UNDEFINED, global;

            DCHECK(JS_IsUndefined(in),
                   "\"execute the script element\" was entered carrying a completion before it had asked for "
                   "anything — the compile below is its first act, so a value here is another algorithm's "
                   "answer routed into this one");
            JS_FreeValue(ctx, in);
            if (x->text == NULL)
                goto compile;   /* the body is stored: re-entered after the parse handed the thread back, or decoded */
            /* Step 6's `importmap` arm: "Register an import map given el's relevant global object and el's
               result", the result created over the source text and step 34's base URL. An error to rethrow is
               reported by the stage below, which runs no bracket for this arm. */
            if (x->type == SCRIPT_TYPE_IMPORTMAP) {
                /* The parse is HTML §8.1.4.8's "parse a JSON string to an Infra value", Infra §6's call of
                   %JSON.parse%, made as a request so a long map rests; SX_IMPORTMAP takes its answer. */
                JSValue input = JS_NewStringLen(ctx, x->text, x->text_n), fn = infra_json_parse_fn(ctx);

                free(x->text);
                x->text = NULL;
                x->text_n = 0;
                CHECK(!JS_IsException(input), "HTML §8.1.4.8: OOM holding an import map's text");
                x->stage = SX_IMPORTMAP;
                r = step_call_run(ctx, &x->phase, x->cb, SCRIPT_EXEC_CB_SLOTS, fn, JS_UNDEFINED, 1,
                                  (JSValueConst *)&input, JS_UNDEFINED, &out, out_cb, out_argc);
                JS_FreeValue(ctx, input);
                JS_FreeValue(ctx, fn);
                DCHECK(r == JS_STEP_CALL,
                       "an import map's parse answered without parking — it is a call request of %JSON.parse%, "
                       "which has no arm that completes in place");
                return r;
            }
            /* §4.12.1.1 STEP 34's CLASSIC ARM — "let script be the result of creating a classic script using
               source text, settings object, base URL, and options" — performed HERE rather than where the step
               is numbered, which is unobservable and is what lets the report cross from `prepare` as BYTES:
               nothing between step 34 and step 36 runs the page's code, and step 35's four arms are the ones
               this element did not take.
               JS_EVAL_FLAG_TRAMP_CLOSURE hands the program back AS A CLOSURE so its body runs on the calling
               flow's own trampoline chain — preemptible per opcode, parkable at any loop back-edge or `await`,
               forkable at a concolic branch inside it. Without it the body would run in its own activation off
               the chain, which is the drive-to-completion this engine aborts on, and a loop inside an injected
               script could not park for the scheduler at all. It is NOT a claim that this is an eval —
               quickjs.h says so at the flag, and the @S string-to-code seam keys on the eval TYPE (DIRECT /
               INDIRECT), which a `<script>`'s JS_EVAL_TYPE_GLOBAL program is neither of.
               THE NAME IS THE DOCUMENT'S ADDRESS, which is step 34's "let base URL be el's node document's
               document base URL" for a script with no `src` — the base a relative `import('./chunk.js')` inside
               it resolves against.
               JS_EVAL_FLAG_INLINE_SCRIPT for the reason solver/engine.c stamps it on an address-less
               page-script row: this program's source text arrived in the document rather than in a subresource
               bundle served identically to everybody. */
            DCHECK(x->body == NULL, "an inline script's run began holding a body");
            x->body = inline_script_body(ctx, x->text, x->text_n);
            free(x->text);
            x->text = NULL;
            x->text_n = 0;
        compile:
            /* The compile is the body's (solver/engine.h), so every world that prepares these bytes under this key
               pays one record; the parse rests where the scheduler asks, and this stage is re-entered to continue
               it. The flow keeps its own reference on the finished body. */
            DCHECK(x->body != NULL, "a classic script's compile was stepped with no body");
            r = engine_classic_script_compile(ctx, x->body, &prog);
            if (r == 0)
                return JS_STEP_YIELD;
            dyn_body_unref(x->body);
            x->body = NULL;
            if (r < 0)
                prog = JS_EXCEPTION;
            /* STEP 6's CLASSIC ARM, STEPS 1-2 — "let oldCurrentScript be the value to which document's
               currentScript object was most recently set" and "if el's root is not a shadow root, then set
               document's currentScript attribute to el; otherwise, set it to null". OPENED BEFORE THE COMPILE'S
               ANSWER IS READ, because a parse error does not skip the arm: §4.12.1.1 step 4 returns only when
               el's RESULT IS NULL, and "creating a classic script" over source text that does not parse returns
               a script whose `error to rethrow` is set rather than null. So the throw is reported from INSIDE
               this bracket, exactly as an evaluation's would be.
               oldCurrentScript IS CARRIED AND NOT ASSERTED NULL, and step 36 is the case that made that
               necessary: the program that inserted this element is still live, with its own element in the
               slot. */
            x->old = document_current_script_set(ctx, x->el);
            if (!JS_IsException(prog)) {
                /* "Run the classic script given by el's result". The receiver is the realm's
                   [[GlobalThisValue]] (the WindowProxy), which is ECMAScript §9.1.1.4.9 GetThisBinding ( ) of
                   the global environment the program runs in, whatever its strictness. */
                global = JS_GetGlobalThisValue(ctx);
                r = step_call_run(ctx, &x->phase, x->cb, SCRIPT_EXEC_CB_SLOTS, prog, global, 0, NULL,
                                  JS_UNDEFINED, &out, out_cb, out_argc);
                JS_FreeValue(ctx, global);
                JS_FreeValue(ctx, prog);
                DCHECK(r == JS_STEP_CALL,
                       "§4.12.1.1 step 36's nested program answered without parking — the request is a CALL of "
                       "the page's own code and there is no arm of it that completes in place");
                return r;
            }
            /* §8.1.4.4 step 6 — "if script's error to rethrow is not null, then set evaluationStatus to
               ThrowCompletion(script's error to rethrow)" — and then step 8's third bullet below. */
            x->exc = JS_GetException(ctx);
            x->stage = SX_REPORT;
            in = JS_UNDEFINED;
        } else {
            r = step_call_run(ctx, &x->phase, x->cb, SCRIPT_EXEC_CB_SLOTS, JS_UNDEFINED, JS_UNDEFINED, 0, NULL,
                              in, &out, out_cb, out_argc);
            DCHECK(r == 0,
                   "§4.12.1.1 step 36's nested program re-parked on the same request — a call request has two "
                   "legs and the second one collects");
            in = JS_UNDEFINED;   /* step_call_run moved it into `out` */
            if (!JS_IsException(out)) {
                /* A `<script>`'s completion value is not observable to the page — only an eval API surfaces
                   one — so it is taken and released here rather than discarded by the engine. */
                JS_FreeValue(ctx, out);
                x->stage = SX_CLEANUP;
                goto cleanup;
            }
            x->exc = JS_GetException(ctx);
            x->stage = SX_REPORT;
        }
    }

    /* Step 6's `importmap` arm, once its parse answered: "Register an import map given el's relevant global
       object and el's result", where a parse that threw is the result's error to rethrow, reported below. */
    if (x->stage == SX_IMPORTMAP) {
        JSValue out = JS_UNDEFINED;

        r = step_call_run(ctx, &x->phase, x->cb, SCRIPT_EXEC_CB_SLOTS, JS_UNDEFINED, JS_UNDEFINED, 0, NULL,
                          in, &out, out_cb, out_argc);
        DCHECK(r == 0, "an import map's parse re-parked on the same request — a call request has two legs and "
                       "the second one collects");
        in = JS_UNDEFINED;   /* step_call_run moved it into `out` */
        if (!JS_IsException(out)) {
            int rr = import_map_register_parsed(ctx, out, document_base_url(ctx));

            JS_FreeValue(ctx, out);
            if (rr == 0) { script_exec_finish(ctx, x); return 0; }
        }
        x->exc = JS_GetException(ctx);
        x->stage = SX_REPORT;
    }

    /* HTML §8.1.4.4 "Calling scripts" STEP 8's THIRD BULLET — "otherwise, rethrow errors is false. Perform the
       following steps: report an exception given by evaluationStatus.[[Value]] for script's settings object's
       global object; clean up after running script with settings; return evaluationStatus."
       IT IS `rethrow errors` FALSE HERE, AND THAT IS §4.12.1.1'S CHOICE RATHER THAN A DEFAULT: "execute the
       script element" invokes "run the classic script given by el's result" with no rethrow argument. A page's
       injected script that throws must therefore NOT complete the mutation that inserted it — `appendChild`
       does not throw what the injected program threw — and the `error` listeners this report fires are the
       page's own code, which is why it is a request and not a call. */
report:
    DCHECK(x->stage == SX_REPORT, "\"execute the script element\" is standing in a stage it has no steps for");
    r = report_exception_run(ctx, &x->rx, x->exc, in, out_cb, out_argc);
    if (r) return r;
    JS_FreeValue(ctx, x->exc);
    x->exc = JS_UNDEFINED;
    x->stage = SX_CLEANUP;
cleanup:
    /* HTML §8.1.4.4 run a classic script's clean up after running script (its step 9, or step 8's third bullet
       after the report), whose step 3 performs a microtask checkpoint when the execution context stack is now
       empty: inside §4.12.1.1 execute the script element's classic arm, so before it sets currentScript back. */
    r = step_checkpoint_run(ctx, hdr);
    if (r) return r;
    /* Step 6's classic arm, step 4, then step 8: "If el's from an external file is true, then fire an event named
       load at el." Only a pending parsing-blocking script holds an address here, and an import map is never one.
       The fire is synchronous; DOM §2.2's defaults stand (it neither bubbles nor is cancelable). */
    if (!JS_IsString(x->url)) {
        script_exec_finish(ctx, x);
        return 0;
    }
    document_current_script_restore(ctx, x->el, x->old);
    x->old = JS_UNDEFINED;
    x->ev = event_new(ctx, "load", /*bubbles*/ false, /*cancelable*/ false);
    CHECK(!JS_IsException(x->ev), "HTML §4.12.1.1: OOM minting a script's load event");
    x->fphase = 0;
    x->stage = SX_LOAD;
    in = JS_UNDEFINED;
load:
    {
        JSValue elv = node_wrap(ctx, lxb_dom_interface_node(x->el));

        CHECK(!JS_IsException(elv), "HTML §4.12.1.1: OOM wrapping the element its load event is fired at");
        r = event_target_fire_run(ctx, &x->fphase, STEP_CB(x->fcb), elv, x->ev, JS_UNDEFINED, in, NULL, out_cb,
                                  out_argc);
        JS_FreeValue(ctx, elv);
        if (r) return r;   /* parked inside the dispatch: a listener is the page's code */
    }
    JS_FreeValue(ctx, x->ev);
    x->ev = JS_UNDEFINED;
    script_exec_idle(ctx, x);
    return 0;
}

/* HTML §4.12.1.1 Processing model — see html_script.h, which is where this step is now stated once for every
   caller. It used to be three identical private copies, one per way a `<script src>` reaches a loader. */
char *script_src_absolute(JSContext *ctx, const char *src, size_t src_len)
{
    return html_encoding_parse_and_serialize_url(ctx, src, src_len);
}
