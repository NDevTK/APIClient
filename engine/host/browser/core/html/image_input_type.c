/* HTML §4.10.5.1.19 "Image Button state (type=image)": the image an Image Button fetches. See
   image_input_type.h. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "solver/dom_cow.h"     /* the taint of a `src` a script composed out of unknown input */
#include "solver/endpoint.h"
#include "solver/engine.h"
#include "core/idl_slots.h"
#include "core/url/url.h"
#include "core/dom/document.h"
#include "core/css/css_computed_value.h"   /* the element's image-orientation */
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/fetch/fetch.h"
#include "core/frame/policy_container.h"
#include "core/html/html_form.h"
#include "core/html/image_input_type.h"
#include "core/image/bitmap_image.h"
#include "core/image/image_decoder.h"

/* The private key the record hangs off. The record is an ordinary property of the element's wrapper, so every
   write below is captured by the running flow's COW delta. */
static JSValue g_key = JS_UNDEFINED;
static JSAtom g_atom = JS_ATOM_NULL;
static int g_ready;
static int g_deliver_stepid = -1;   /* processResponseEndOfBody, which decodes the reply's header */

static bool ii_in_state(const lxb_dom_node_t *n)
{
    return html_form_input_state(n) == INPUT_STATE_IMAGE;
}

/* The record, or JS_UNDEFINED when no trigger has reached the element. Owned. */
static JSValue ii_record_get(JSContext *ctx, JSValueConst wrap)
{
    JSValue st;

    DCHECK(g_ready, "an Image Button's record was read before image_input_declare ran");
    if (JS_GetOwnSlot(ctx, &st, wrap, g_atom) > 0) return st;
    return JS_UNDEFINED;
}

/* The record, created where a trigger first reaches the element. `inState` is whether the type attribute was
   in the Image Button state at the last trigger seen, and `srcSeen` the src value (JS_NULL for absent) the
   last time it was: the second trigger event compares against it. `gen` names the latest fetch. Owned. */
static JSValue ii_record(JSContext *ctx, JSValueConst wrap)
{
    JSValue st = ii_record_get(ctx, wrap);

    if (!JS_IsUndefined(st)) return st;
    st = idl_slots_new(ctx);
    CHECK(!JS_IsException(st), "§4.10.5.1.19: OOM building an Image Button's record");
    JS_SetPropertyStr(ctx, st, "inState", JS_FALSE);
    JS_SetPropertyStr(ctx, st, "srcSeen", JS_NULL);
    JS_SetPropertyStr(ctx, st, "image", JS_NewInt32(ctx, IMAGE_INPUT_NO_IMAGE));
    JS_SetPropertyStr(ctx, st, "gen", JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, st, "naturalWidth", JS_NewFloat64(ctx, 0.0));
    JS_SetPropertyStr(ctx, st, "naturalHeight", JS_NewFloat64(ctx, 0.0));
    JS_SetPropertyStr(ctx, st, "bitmap", JS_UNDEFINED);
    JS_DefinePropertyValue(ctx, (JSValue)wrap, g_atom, JS_DupValue(ctx, st),
                           JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    return st;
}

static int32_t ii_int(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    int32_t n = 0;

    DCHECK(JS_IsNumber(v), "an Image Button's record holds a non-number where this file writes only numbers");
    JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

static double ii_num(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    double d = 0.0;

    DCHECK(JS_IsNumber(v), "an Image Button's record holds a non-number where this file writes only numbers");
    JS_ToFloat64(ctx, &d, v);
    JS_FreeValue(ctx, v);
    return d;
}

/* Sets the image and drops the data of any earlier one. */
static void ii_set_image(JSContext *ctx, JSValueConst st, ImageInputImage image)
{
    JS_SetPropertyStr(ctx, st, "image", JS_NewInt32(ctx, image));
    JS_SetPropertyStr(ctx, st, "naturalWidth", JS_NewFloat64(ctx, 0.0));
    JS_SetPropertyStr(ctx, st, "naturalHeight", JS_NewFloat64(ctx, 0.0));
    JS_SetPropertyStr(ctx, st, "bitmap", JS_UNDEFINED);
}

/* The src attribute's value as a JS string, or JS_NULL when absent. Owned. */
static JSValue ii_src(JSContext *ctx, lxb_dom_element_t *el)
{
    size_t n = 0;
    const lxb_char_t *v;
    JSValue s;

    if (!lxb_dom_element_has_attribute(el, (const lxb_char_t *)"src", 3)) return JS_NULL;
    v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"src", 3, &n);
    s = JS_NewStringLen(ctx, v ? (const char *)v : "", v ? n : 0);
    CHECK(!JS_IsException(s), "§4.10.5.1.19: OOM reading an Image Button's src");
    return s;
}

/* HTML §2.4.2 "Parsing URLs"' encoding-parse a URL relative to `doc`, serialized; NULL is failure. Owned. */
static char *ii_url(const lxb_dom_document_t *doc, const char *src, size_t n)
{
    UrlRecord base, rec;
    const char *base_url = document_base_url_of(doc);
    bool have_base;
    char *abs = NULL;

    url_record_init(&base);
    have_base = base_url && url_parse(&base, base_url, strlen(base_url), NULL);
    url_record_init(&rec);
    if (url_parse(&rec, src, n, have_base ? &base : NULL)) abs = url_serialize(&rec, false);
    url_record_free(&rec);
    url_record_free(&base);
    return abs;
}

/* processResponseEndOfBody's two arms, for the fetch `gen` names, once the reply's header has decoded to `hdr`
   (NULL when it did not): "If the download was successful and the image is
   available, queue an element task on the user interaction task source given the input element to fire an
   event named load"; otherwise the same with `error`. Every fetch's steps run, so a fetch a later trigger
   superseded still fires; only the latest one writes the element's image. */
static void ii_settle(JSContext *ctx, JSValueConst wrap, int32_t gen, const uint8_t *bytes, size_t blen,
                      const ImageHeader *hdr, bool cors_same_origin)
{
    JSValue st = ii_record_get(ctx, wrap);
    bool have_dims = hdr != NULL;
    uint32_t nat_w, nat_h;

    DCHECK(JS_IsObject(st), "an Image Button's fetch settled on an element with no record — the trigger that "
                            "issued it created one");
    if (ii_int(ctx, st, "gen") == gen) {
        ii_set_image(ctx, st, have_dims ? IMAGE_INPUT_AVAILABLE : IMAGE_INPUT_UNAVAILABLE);
        if (have_dims) {
            /* The density-corrected size in the encoded orientation; image_input_image draws it in the
               element's, as Blink's LayoutImage sizes the image (ImageResourceContent::IntrinsicSize). */
            image_header_size_with_config(hdr, true, false, &nat_w, &nat_h);
            JS_SetPropertyStr(ctx, st, "naturalWidth", JS_NewFloat64(ctx, nat_w));
            JS_SetPropertyStr(ctx, st, "naturalHeight", JS_NewFloat64(ctx, nat_h));
            JS_SetPropertyStr(ctx, st, "bitmap", bitmap_image_new(ctx, bytes, blen, hdr, cors_same_origin));
        }
    }
    JS_FreeValue(ctx, st);
    event_target_fire(ctx, wrap, event_new(ctx, have_dims ? "load" : "error", false, false), JS_UNDEFINED,
                      TASK_SOURCE_USER_INTERACTION);
}

/* processResponseEndOfBody, a step machine because the header decode walks bytes the server chose: it rests at
   each decode unit (image_decoder_header_step) inside the one networking task. A network error is the JSON
   `null`, whose body is the empty byte sequence, so it takes the error arm with every reply no header reader
   measures. Captured: [wrapper, gen, the fetch's load-event delay token]; argv = [the reply record or null]. */
#define II_DELIVER_STAGES(X) \
    X(IID_HEADER, "HTML §4.10.5.1.19 Image Button state — processResponseEndOfBody, the image's width and " \
                  "height decoded from its header at one rest unit per activation")
enum { II_DELIVER_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const ii_deliver_steps[] = { II_DELIVER_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr     hdr;       /* FIRST — the driver writes the def and the operand bounds through it */
    bool          started;   /* the fields below are written; the state block is zeroed, and a zero is no value */
    JSValue       body;      /* the reply's body (owned), whose bytes the header decode borrows */
    size_t        revealed;  /* the header decode's coordinate */
    ImageDecoder *decoder;   /* the decode at `revealed`, a re-derivable cache (image_decoder_at) */
} IiDeliver;

static void ii_deliver_decoder_destroy(JSContext *ctx, void *p)
{
    (void)ctx;
    image_decoder_free(p);
}

static void ii_deliver_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    IiDeliver *s = stp;

    if (!s->started) return;
    v->val(ctx, &s->body);
    v->cache(ctx, (void **)&s->decoder, ii_deliver_decoder_destroy);
}

static int ii_deliver_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    IiDeliver *s = stp;
    JSValueConst reply = step_arg(&s->hdr, 0);
    const uint8_t *bytes;
    size_t blen = 0;
    int32_t gen = 0;
    ImageHeader hdr;
    ImageHeaderAnswer answer;

    (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(II_DELIVER_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(IID_HEADER);
    if (!s->started) {
        DCHECK(s->hdr.argc >= 1 && (JS_IsObject(reply) || JS_IsNull(reply)),
               "an Image Button's reply arrived as something other than the host's reply record or null");
        s->started = true;
        s->revealed = 0;
        s->decoder = NULL;
        s->body = fetch_reply_body(ctx, reply);
    }
    bytes = fetch_body_bytes(ctx, s->body, &blen);
    answer = image_decoder_header_step(&s->decoder, bytes, blen, &s->revealed, &hdr);
    if (answer == IMAGE_HEADER_RESTS) return JS_STEP_YIELD;
    JS_ToInt32(ctx, &gen, JS_StepClosureData(&s->hdr, 1));
    ii_settle(ctx, JS_StepClosureData(&s->hdr, 0), gen, bytes, blen, answer == IMAGE_HEADER_SIZED ? &hdr : NULL,
              answer == IMAGE_HEADER_SIZED && fetch_reply_type(ctx, reply) != FETCH_REPLY_OPAQUE);
    if (!JS_IsNull(JS_StepClosureData(&s->hdr, 2)))   /* the fetch's load-event delay, raised at ii_fetch */
        document_load_event_delay_lower(ctx, JS_DupValue(ctx, JS_StepClosureData(&s->hdr, 2)));
    return JS_STEP_DONE;
}

static const JSTrampStepDef ii_deliver_def = {
    sizeof(IiDeliver), ii_deliver_step, NULL, 0,
    .visit = ii_deliver_visit,
    .algorithm = "HTML §4.10.5.1.19 Image Button state — the fetch's processResponseEndOfBody",
    .steps = ii_deliver_steps,
    .plain_rest = 1,
    .host_steps = 1   /* minted only as a resource reply's delivery */
};

/* "Fetch request", run as a microtask the trigger queued. The request parks on the running flow's register,
   and a parsed document's own Image Buttons are triggered at the pre-boot baseline, which has no flow; every
   trigger takes this one route. The URL and the generation are fixed at the trigger, so only the moment the
   request leaves moves, and Fetch §4.1 "Main fetch" runs its network half in parallel anyway.
   The request: destination "image", credentials mode "include", and Fetch §2.2.5's defaults for the rest
   (mode "no-cors", referrer "client", an empty referrer policy main fetch fills from the policy container).
   Its initiator type "input" and use-URL-credentials flag have no reader in this engine.
   func_data = [wrapper, urlString, gen]. */
static JSValue ii_fetch(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic,
                        JSValueConst *func_data)
{
    CspRequestMetadata meta = csp_request_metadata_unstated();
    const char *u;
    char *abs, *up;

    (void)this_val; (void)argc; (void)argv; (void)magic;
    /* Recorded before the policy checks: a request a policy refuses is still one the page makes. */
    endpoint_record(ctx, "GET", func_data[1], NULL, 0, NULL, engine_prov_of_running_path(),
                    engine_driven_of_running_path(), EPD_IMAGE_INPUT, FETCH_CREDENTIALS_UNPLACED);
    u = JS_ToCString(ctx, func_data[1]);
    CHECK(u != NULL, "§4.10.5.1.19: OOM reading an Image Button's request URL");
    abs = strdup(u);
    JS_FreeCString(ctx, u);
    CHECK(abs != NULL, "§4.10.5.1.19: OOM copying an Image Button's request URL");
    /* Main fetch steps 4, 6 and 7 in the standard's order, step 7 judging the address step 6 left. */
    fetch_main_report_csp(ctx, abs, "image", meta);
    up = fetch_main_upgrade(ctx, abs, "image", NULL);
    if (up) { free(abs); abs = up; }
    if (fetch_main_blocked(ctx, abs, "image", meta, FETCH_MODE_NO_CORS)) {
        int32_t gen = 0;

        JS_ToInt32(ctx, &gen, func_data[2]);
        ii_settle(ctx, func_data[0], gen, NULL, 0, NULL, false);   /* a network error: "fails without a response" */
    } else {
        /* "Fetching the image must delay the load event of the element's node document until the task that is
           queued by the networking task source once the resource has been fetched … has been run": the
           delivery below is that task, and it lowers the delay this fetch raises. */
        JSValue delay = document_load_event_delay_raise(ctx, node_of(func_data[0]));
        JSValueConst data[3] = { func_data[0], func_data[2], delay };
        JSValue deliver;
        FetchRequest req = {0};

        DCHECK(g_deliver_stepid >= 0, "an Image Button fetched before image_input_declare registered its delivery");
        deliver = JS_NewStepClosure(ctx, g_deliver_stepid, 1, 3, data);
        JS_FreeValue(ctx, delay);

        CHECK(!JS_IsException(deliver), "§4.10.5.1.19: OOM allocating an Image Button's completion steps");
        req.method = "GET";
        req.url = abs;
        req.destination = "image";
        req.initiator_type = "input";
        req.credentials = FETCH_CREDENTIALS_INCLUDE;
        req.mode = FETCH_MODE_NO_CORS;
        req.referrer = "client";
        req.referrer_policy = "";
        req.address = FETCH_ADDRESS_CONCRETE;
        req.metadata = meta;
        engine_pending_resource_url(ctx, deliver, &req);
        JS_FreeValue(ctx, deliver);
    }
    free(abs);
    return JS_UNDEFINED;
}

/* Whether a request is made for an Image Button of `doc`. §4.10.5.1.19 states no document condition; Chrome
   153 makes none for one in a `DOMParser` document or a template's contents, and those are the documents that
   are not this realm's fully active one (the condition §4.8.4.3.5 "Updating the image data" states for img). */
static bool ii_document_fetches(JSContext *ctx, const lxb_dom_document_t *doc)
{
    return doc != NULL && document_associated(ctx) == doc && document_fully_active(ctx);
}

/* The steps §4.10.5.1.19 runs at each trigger event, "unless … the src attribute's value is the empty string":
   encoding-parse the URL ("If url is failure, then return"), then fetch. An src that names no URL names no
   image, so the element's image is cleared first; a fetch makes it FETCHING. */
static void ii_run(JSContext *ctx, JSValueConst wrap, lxb_dom_element_t *el, const lxb_dom_document_t *doc,
                   JSValueConst st)
{
    int32_t gen = ii_int(ctx, st, "gen") + 1;
    JSValue taint;
    const lxb_char_t *v;
    size_t n = 0;
    char *url;

    JS_SetPropertyStr(ctx, st, "gen", JS_NewInt32(ctx, gen));
    ii_set_image(ctx, st, IMAGE_INPUT_NO_IMAGE);
    if (!ii_document_fetches(ctx, doc)) return;
    /* An src composed out of unknown input: neither its emptiness nor its URL is decidable, so its shape is
       the endpoint and nothing is fetched. Only a script writes a taint, so a flow is running here. */
    taint = dom_cow_attr_taint(el, "src");
    if (!JS_IsUndefined(taint)) {
        endpoint_record(ctx, "GET", taint, NULL, 0, NULL, engine_prov_of_running_path(),
                        engine_driven_of_running_path(), EPD_IMAGE_INPUT, FETCH_CREDENTIALS_UNPLACED);
        return;
    }
    v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"src", 3, &n);
    if (v == NULL || n == 0) return;
    url = ii_url(doc, (const char *)v, n);
    if (url == NULL) return;
    ii_set_image(ctx, st, IMAGE_INPUT_FETCHING);
    {
        JSValueConst data[3];
        JSValue uv = JS_NewString(ctx, url), gv = JS_NewInt32(ctx, gen), fn;

        CHECK(!JS_IsException(uv), "§4.10.5.1.19: OOM keeping an Image Button's request URL");
        data[0] = wrap;
        data[1] = uv;
        data[2] = gv;
        fn = JS_NewCFunctionData(ctx, ii_fetch, 0, 0, 3, data);
        CHECK(!JS_IsException(fn), "§4.10.5.1.19: OOM allocating an Image Button's fetch");
        JS_EnqueueCallJob(ctx, fn, 0, NULL);
        JS_FreeValue(ctx, fn);
        JS_FreeValue(ctx, uv);
    }
    free(url);
}

void image_input_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    bool is_type;
    JSValue wrap, st, src;

    if (ns && *ns) return;
    DCHECK(local != NULL, "§4.10.5.1.19 was asked about an attribute change with no attribute name");
    is_type = strcmp(local, "type") == 0;
    if (!is_type && strcmp(local, "src") != 0) return;
    if (html_form_input_state(n) == INPUT_STATE_NONE) return;
    wrap = node_wrap(ctx, n);
    if (!ii_in_state(n)) {
        /* Leaving the state: the second trigger event asks about the src "since the last time the type
           attribute was in the Image Button state", so the record keeps the value it saw. */
        st = ii_record_get(ctx, wrap);
        if (is_type && JS_IsObject(st)) JS_SetPropertyStr(ctx, st, "inState", JS_FALSE);
        JS_FreeValue(ctx, st);
        JS_FreeValue(ctx, wrap);
        return;
    }
    st = ii_record_get(ctx, wrap);
    src = ii_src(ctx, el);
    if (is_type) {
        /* "the input element's type attribute is first set to the Image Button state …, and the src attribute
           is present", and "changed back to the Image Button state, and the src attribute is present, and its
           value has changed since the last time the type attribute was in the Image Button state". A type
           write that keeps the state is neither. */
        bool first = !JS_IsObject(st), run;

        if (!first && JS_ToBool(ctx, JS_GetPropertyStr(ctx, st, "inState"))) {
            JS_FreeValue(ctx, src);
            JS_FreeValue(ctx, st);
            JS_FreeValue(ctx, wrap);
            return;
        }
        if (first) st = ii_record(ctx, wrap);
        run = !JS_IsNull(src);
        if (!first && run) {
            JSValue seen = JS_GetPropertyStr(ctx, st, "srcSeen");

            run = !JS_IsStrictEqual(ctx, seen, src);
            JS_FreeValue(ctx, seen);
        }
        JS_SetPropertyStr(ctx, st, "inState", JS_TRUE);
        JS_SetPropertyStr(ctx, st, "srcSeen", JS_DupValue(ctx, src));
        if (run) ii_run(ctx, wrap, el, n->owner_document, st);
    } else {
        /* "the input element's type attribute is in the Image Button state, and the src attribute is set or
           changed". A removal is neither. An element in the state with no record is one whose entry no
           trigger saw, a clone's. */
        if (!JS_IsObject(st)) {
            st = ii_record(ctx, wrap);
            JS_SetPropertyStr(ctx, st, "inState", JS_TRUE);
        }
        JS_SetPropertyStr(ctx, st, "srcSeen", JS_DupValue(ctx, src));
        if (!JS_IsNull(src)) ii_run(ctx, wrap, el, n->owner_document, st);
    }
    JS_FreeValue(ctx, src);
    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrap);
}

void image_input_parsed(JSContext *ctx, lxb_dom_node_t *root, lxb_dom_node_t *target)
{
    const lxb_dom_document_t *doc;
    lxb_dom_node_t *n;

    DCHECK(root != NULL && target != NULL, "§4.10.5.1.19's parsed-tree walk was given no tree or no target");
    DCHECK(g_ready, "a parsed tree reached §4.10.5.1.19 before image_input_declare ran");
    doc = target->type == LXB_DOM_NODE_TYPE_DOCUMENT ? lxb_dom_interface_document(target) : target->owner_document;
    for (n = root; n; n = shadow_root_next_in_shadow_including(ctx, n, root)) {
        lxb_dom_element_t *el;
        JSValue wrap, st, src;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || !ii_in_state(n)) continue;
        el = lxb_dom_interface_element(n);
        wrap = node_wrap(ctx, n);
        st = ii_record(ctx, wrap);
        src = ii_src(ctx, el);
        JS_SetPropertyStr(ctx, st, "inState", JS_TRUE);
        JS_SetPropertyStr(ctx, st, "srcSeen", JS_DupValue(ctx, src));
        if (!JS_IsNull(src)) ii_run(ctx, wrap, el, doc, st);
        JS_FreeValue(ctx, src);
        JS_FreeValue(ctx, st);
        JS_FreeValue(ctx, wrap);
    }
}

ImageInputImage image_input_image(JSContext *ctx, lxb_dom_element_t *el, double *w, double *h)
{
    JSValue wrap, st;
    ImageInputImage image = IMAGE_INPUT_NO_IMAGE;

    DCHECK(el != NULL && w != NULL && h != NULL, "an Image Button's image was asked with no element or no "
                                                 "place for its natural dimensions");
    DCHECK(ii_in_state(lxb_dom_interface_node(el)),
           "an Image Button's image was asked of an element whose type is not in the Image Button state");
    wrap = element_wrap(ctx, el);
    DCHECK(!JS_IsNull(wrap), "an Image Button has no wrapper to hold its record");
    st = ii_record_get(ctx, wrap);
    if (JS_IsObject(st)) {
        image = (ImageInputImage)ii_int(ctx, st, "image");
        DCHECK(image >= IMAGE_INPUT_NO_IMAGE && image <= IMAGE_INPUT_UNAVAILABLE,
               "an Image Button's record holds an image state outside ImageInputImage");
        if (image == IMAGE_INPUT_AVAILABLE) {
            JSValue img = JS_GetPropertyStr(ctx, st, "bitmap");
            bool respect = !css_computed_keyword_is(el, "image-orientation", CSS_KEYWORD_NONE);
            bool swap = image_orientation_uses_width_as_height(bitmap_image_drawn_orientation(ctx, img, respect));

            *w = ii_num(ctx, st, swap ? "naturalHeight" : "naturalWidth");
            *h = ii_num(ctx, st, swap ? "naturalWidth" : "naturalHeight");
            JS_FreeValue(ctx, img);
        }
    }
    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrap);
    return image;
}

JSValue image_input_bitmap(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValue wrap, st, img = JS_UNDEFINED;

    wrap = element_wrap(ctx, el);
    st = ii_record_get(ctx, wrap);
    if (JS_IsObject(st) && ii_int(ctx, st, "image") == IMAGE_INPUT_AVAILABLE) {
        img = JS_GetPropertyStr(ctx, st, "bitmap");
        DCHECK(JS_IsObject(img), "an Image Button's available image holds no image data; ii_settle writes both");
    }
    JS_FreeValue(ctx, st);
    JS_FreeValue(ctx, wrap);
    return img;
}

void image_input_declare(JSContext *ctx)
{
    DCHECK(!g_ready, "image_input_declare ran twice; the record key is declared once per agent");
    g_key = JS_NewPrivateSymbol(ctx, "imageInput");
    CHECK(!JS_IsException(g_key), "§4.10.5.1.19: the record key allocation failed");
    g_atom = JS_ValueToAtom(ctx, g_key);
    CHECK(g_atom != JS_ATOM_NULL, "§4.10.5.1.19: the record key could not be interned");
    g_deliver_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &ii_deliver_def);
    g_ready = 1;
}

void image_input_free(JSRuntime *rt)
{
    if (!g_ready) return;
    g_ready = 0;
    JS_FreeAtomRT(rt, g_atom);
    g_atom = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_key);
    g_key = JS_UNDEFINED;
    g_deliver_stepid = -1;
}
