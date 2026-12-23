/* The images a document's style names by url. See style_image.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/core/base.h>
#include <lexbor/css/selectors/pseudo_const.h>
#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/animation/css_animations.h"   /* css_computed_list */
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_cursor.h"
#include "core/css/css_image.h"
#include "core/css/css_image_set.h"
#include "core/css/css_style_declaration.h"
#include "core/css/style_image.h"
#include "core/dom/document.h"
#include "core/fetch/fetch.h"
#include "core/frame/policy_container.h"
#include "core/frame/viewport.h"
#include "core/image/bitmap_image.h"
#include "core/image/image_decoder.h"
#include "core/layout/generated_content.h"
#include "core/realm.h"
#include "core/rendering/visual_update.h"
#include "quickjs-step.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/reclaim.h"

/* A resource's place in its document's record: `true` while it loads, `false` once it failed, its image data once it has
   some. The record is a JS object, so a fork inherits its parent's requests and a write stays in its flow. */
static JSClassID  g_slot = JS_INVALID_CLASS_ID;
static JSRuntime *g_rt;                    /* the runtime this was declared in */
static int        g_deliver_stepid = -1;   /* the reply's step machine */

static JSValue si_record(JSContext *ctx)
{
    JSValue rec;

    DCHECK(g_rt != NULL, "a document's style images were reached before style_image_init declared them");
    rec = realm_value_get(ctx, g_slot);
    DCHECK(JS_IsObject(rec), "a realm has no style image record; style_image_install is on realm.h's one list");
    return rec;
}

static JSValue si_get(JSContext *ctx, const char *url)
{
    JSValue rec = si_record(ctx), v = JS_GetPropertyStr(ctx, rec, url);

    CHECK(!JS_IsException(v), "css-images: OOM reading a style image's record");
    JS_FreeValue(ctx, rec);
    return v;
}

static void si_set(JSContext *ctx, const char *url, JSValue v)
{
    JSValue rec = si_record(ctx);

    CHECK(JS_SetPropertyStr(ctx, rec, url, v) >= 0, "css-images: OOM recording a style image");
    JS_FreeValue(ctx, rec);
}

JSValue style_image_bitmap(JSContext *ctx, const char *url)
{
    JSValue v = si_get(ctx, url);

    if (JS_IsObject(v)) return v;
    JS_FreeValue(ctx, v);
    return JS_UNDEFINED;
}

/* ---- the reply ------------------------------------------------------------------------------------------------ */

#define SI_DELIVER_STAGES(X) \
    X(SID_REPLY, "css-values-4 §4.5.4 fetch a style resource — the fetch's processResponse") \
    X(SID_HEADER, "css-images-3 §4.1 Object-Sizing Terminology — the natural size read from the image's header at one " \
                  "rest unit per activation")
enum { SI_DELIVER_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const si_deliver_steps[] = { SI_DELIVER_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr     hdr;       /* first: the driver writes the def and the operand bounds through it */
    bool          started;   /* the fields below are written */
    JSValue       body;      /* the reply's body (owned), whose bytes the header decode borrows */
    size_t        revealed;  /* the header decode's coordinate */
    ImageDecoder *decoder;   /* the decode at `revealed`, a re-derivable cache (image_decoder_at) */
} SiDeliver;

static void si_decoder_destroy(JSContext *ctx, void *p)
{
    (void)ctx;
    image_decoder_free(p);
}

static void si_deliver_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    SiDeliver *s = stp;

    if (!s->started) return;
    v->val(ctx, &s->body);
    v->cache(ctx, (void **)&s->decoder, si_decoder_destroy);
}

/* Captured: the resource's url and the load event delay its fetch raised, or null. An image is drawn whatever the reply's
   status, as an `img`'s is; a body no decoder reads is a failed load. */
static int si_deliver_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    SiDeliver *s = stp;
    JSValueConst reply = step_arg(&s->hdr, 0), delay = JS_StepClosureData(&s->hdr, 1);
    ImageHeaderAnswer answer;
    const unsigned char *bytes;
    const char *url;
    ImageHeader hdr;
    size_t n = 0;

    (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(SI_DELIVER_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(SID_REPLY);
    s->started = true;
    s->revealed = 0;
    s->decoder = NULL;
    s->body = JS_UNDEFINED;
    DCHECK(s->hdr.argc >= 1 && (JS_IsObject(reply) || JS_IsNull(reply)),
           "a style image's reply is neither the host's reply record nor null for a network error");
    s->body = fetch_reply_body(ctx, reply);
    STEP_GOTO(s->hdr.stage, SID_HEADER, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(SID_HEADER);
    bytes = fetch_body_bytes(ctx, s->body, &n);
    answer = image_decoder_header_step(&s->decoder, bytes, n, &s->revealed, &hdr);
    if (answer == IMAGE_HEADER_RESTS) return JS_STEP_YIELD;
    url = JS_ToCString(ctx, JS_StepClosureData(&s->hdr, 0));
    CHECK(url != NULL, "css-images: OOM reading the address a style image's reply answered");
    si_set(ctx, url, answer == IMAGE_HEADER_SIZED
                         ? bitmap_image_new(ctx, bytes, n, &hdr, fetch_reply_type(ctx, reply) != FETCH_REPLY_OPAQUE)
                         : JS_FALSE);
    JS_FreeCString(ctx, url);
    /* A failed one changes the page too: a list item's marker is its `list-style-type` then (core/layout/list_marker.h). */
    visual_update_document_changed(document_associated(ctx));
    if (!JS_IsNull(delay)) document_load_event_delay_lower(ctx, JS_DupValue(ctx, delay));
    return JS_STEP_DONE;
}

static const JSTrampStepDef si_deliver_def = {
    sizeof(SiDeliver), si_deliver_step, NULL, 0,
    .visit = si_deliver_visit,
    .algorithm = "css-values-4 §4.5.4 fetch a style resource — the fetch's processResponse",
    .steps = si_deliver_steps,
    .plain_rest = 1,
    .host_steps = 1   /* minted only as a resource reply's delivery */
};

/* ---- the fetch ------------------------------------------------------------------------------------------------- */

/* css-values-4 §4.5.4's request for the absolute `url` (taken), recorded at `key`, with a mask's CORS (`cors`), a style resource of the sheet at `sheet`, or of an embedded
   one or a style attribute where it is NULL. Chrome 159's Referer is the linked sheet's address, else the document's. */
static void si_fetch(JSContext *ctx, char *url, const char *key, const char *sheet, bool cors)
{
    CspRequestMetadata meta = csp_request_metadata_unstated();
    char *name = reclaim_strdup(key), *up;
    FetchRequest req = { 0 };
    JSValueConst data[2];
    JSValue namev, delay, deliver;

    CHECK(name != NULL, "css-images: OOM copying a style image's address");
    DCHECK(flow_running() != NULL, "a style image was asked for outside a running flow");
    fetch_main_report_csp(ctx, url, "image", meta);
    up = fetch_main_upgrade(ctx, url, "image", NULL);
    if (up != NULL) { free(url); url = up; }
    if (fetch_main_blocked(ctx, url, "image", meta, cors ? FETCH_MODE_CORS : FETCH_MODE_NO_CORS)) {
        si_set(ctx, name, JS_FALSE);
        free(name);
        free(url);
        return;
    }
    si_set(ctx, name, JS_TRUE);
    namev = JS_NewString(ctx, name);
    delay = document_load_event_delay_raise(ctx, lxb_dom_interface_node(document_associated(ctx)));
    data[0] = namev;
    data[1] = delay;
    DCHECK(g_deliver_stepid >= 0, "a style image was asked for before its delivery was registered");
    deliver = JS_NewStepClosure(ctx, g_deliver_stepid, 1, 2, data);
    CHECK(!JS_IsException(namev) && !JS_IsException(deliver), "css-images: OOM allocating a style image's delivery");
    JS_FreeValue(ctx, namev);
    JS_FreeValue(ctx, delay);
    req.method = "GET";
    req.url = url;
    req.destination = "image";
    req.initiator_type = "css";
    req.metadata = meta;
    req.credentials = cors ? FETCH_CREDENTIALS_SAME_ORIGIN : FETCH_CREDENTIALS_INCLUDE;
    req.mode = cors ? FETCH_MODE_CORS : FETCH_MODE_NO_CORS;
    req.referrer = sheet != NULL ? sheet : "client";
    req.referrer_policy = "";
    req.address = FETCH_ADDRESS_CONCRETE;
    engine_pending_resource_url(ctx, deliver, &req);
    JS_FreeValue(ctx, deliver);
    free(name);
    free(url);
}

char *style_image_used(JSContext *ctx, const char *item, double *dppx)
{
    const CssImageSetOption *o;
    CssImageSet set;
    char *out = NULL;

    *dppx = 1.0;
    switch (strcmp(item, "none") ? css_image_kind(item, strlen(item)) : CSS_IMAGE_NOT_AN_IMAGE) {
    case CSS_IMAGE_NOT_AN_IMAGE:
        return NULL;
    case CSS_IMAGE_SET:
        if (!css_image_set_parse(item, strlen(item), &set)) return NULL;
        o = css_image_set_select(&set, viewport_device_pixel_ratio(ctx));
        /* An image of no resolution has no finite size, and Chrome 159 draws none of it. */
        if (o != NULL && o->dppx > 0.0) {
            out = reclaim_strdup(o->image);
            *dppx = o->dppx;
        }
        css_image_set_free(&set);
        return out;
    case CSS_IMAGE_URL:
    case CSS_IMAGE_GRADIENT:
        return reclaim_strdup(item);
    }
    return NULL;
}

/* The address of the image `item`, a computed <image> or `none`, draws in `ctx`'s document, and its image pixels a CSS pixel.
   OWNED; NULL where it draws none of an address. An empty one and one that names a fragment of the document are no request. */
char *style_image_url(JSContext *ctx, const char *item, double *dppx)
{
    char *used = style_image_used(ctx, item, dppx), *url;

    url = used != NULL && css_image_kind(used, strlen(used)) == CSS_IMAGE_URL ? css_image_url(used, strlen(used)) : NULL;
    free(used);
    if (url != NULL && (url[0] == '\0' || url[0] == '#')) {
        free(url);
        return NULL;
    }
    return url;
}

char *style_image_mask_key(const char *url)
{
    static const char CORS[] = "cors ";
    size_t n = strlen(url);
    char *key = lexbor_malloc(sizeof CORS + n);

    CHECK(key != NULL, "css-images: OOM naming a mask's image");
    memcpy(key, CORS, sizeof CORS - 1);
    memcpy(key + sizeof CORS - 1, url, n + 1);
    return key;
}

/* Asks for the image `item` of `el`'s `property` where the document has not. */
static void si_load_item(JSContext *ctx, lxb_dom_element_t *el, const char *property, const char *item, bool mask)
{
    double dppx;
    char *url = style_image_url(ctx, item, &dppx), *key;
    JSValue held;

    if (url == NULL) return;
    key = mask ? style_image_mask_key(url) : reclaim_strdup(url);
    CHECK(key != NULL, "css-images: OOM copying a style image's address");
    held = si_get(ctx, key);
    if (JS_IsUndefined(held)) si_fetch(ctx, url, key, cssom_cascaded_sheet(el, property), mask);
    else free(url);
    free(key);
    JS_FreeValue(ctx, held);
}

/* The urls of one subject's background-image and mask-image layers, the first layer first. */
static void si_load_layers(JSContext *ctx, lxb_dom_element_t *el)
{
    static const char *const PROPERTY[] = { "background-image", "mask-image" };

    for (size_t k = 0; k < sizeof PROPERTY / sizeof PROPERTY[0]; k++) {
        CssComputedList layers;

        css_computed_list(el, PROPERTY[k], &layers);
        for (int i = 0; i < layers.n; i++) si_load_item(ctx, el, PROPERTY[k], layers.v[i], k == 1);
        css_computed_list_free(&layers);
    }
}

static void si_load_cursors(JSContext *ctx, lxb_dom_element_t *el)
{
    char *v = css_computed_value(el, "cursor");
    const char *at = v;
    CssCursorImage image;

    CHECK(v != NULL, "css-images: OOM reading `cursor`");
    while (css_cursor_next_image(&at, &image)) {
        si_load_item(ctx, el, "cursor", image.item);
        free(image.item);
    }
    free(v);
}

StyleImageState style_image_state(JSContext *ctx, const char *url)
{
    JSValue v = si_get(ctx, url);
    StyleImageState s = JS_IsObject(v) ? STYLE_IMAGE_LOADED : JS_IsBool(v) && !JS_VALUE_GET_BOOL(v) ? STYLE_IMAGE_FAILED
                                                                                                  : STYLE_IMAGE_LOADING;

    JS_FreeValue(ctx, v);
    return s;
}

bool style_image_load_pending(lxb_dom_element_t *el)
{
    static const lxb_css_selector_pseudo_element_id_t PSEUDO[] = { LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE,
                                                                   LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER };
    JSContext *ctx = document_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document));
    char *marker;

    DCHECK(ctx != NULL, "an element whose style names images has no document realm");
    for (lxb_dom_element_t *e = el; e != NULL; e = css_parent_element(e))
        if (css_computed_display_is(e, CSS_KEYWORD_NONE)) return true;
    for (size_t i = 0; i < sizeof PSEUDO / sizeof PSEUDO[0]; i++)
        if (!generated_content_box_ask(el, PSEUDO[i])) return false;
    si_load_layers(ctx, el);
    marker = css_computed_value(el, "list-style-image");
    si_load_item(ctx, el, "list-style-image", marker, false);
    free(marker);
    si_load_cursors(ctx, el);
    for (size_t i = 0; i < sizeof PSEUDO / sizeof PSEUDO[0]; i++) {
        lxb_dom_element_t *pe;
        char *content;

        if (!generated_content_styled(el, PSEUDO[i])) continue;
        /* Chrome 159 resolves the style of a pseudo-element whose `content` is declared, `none` too, and of no other. */
        pe = css_cascade_pass_pseudo_element(el, PSEUDO[i]);
        content = cssom_cascaded_value(pe, "content");
        if (content != NULL && strcasecmp(content, "normal") && !css_computed_display_is(pe, CSS_KEYWORD_NONE))
            si_load_layers(ctx, pe);
        free(content);
    }
    return true;
}

void style_image_init(JSContext *ctx)
{
    DCHECK(g_rt == NULL, "style_image_init ran twice; one declaration per agent");
    g_rt = JS_GetRuntime(ctx);
    g_slot = realm_value_declare(ctx, "css-values-4 §4.5.4 a document's style images");
    g_deliver_stepid = JS_RegisterStepDef(g_rt, &si_deliver_def);
    CHECK(g_deliver_stepid >= 0, "a style image's delivery could not be registered with this runtime");
    agent_state_ptr("style_image", &g_rt, "the runtime the style image realm-value slot was declared in");
    agent_state_realm_slot("style_image", &g_slot, "the per-realm slot a document's style images live in");
    agent_state_id("style_image", &g_deliver_stepid, "css-values-4 §4.5.4's processResponse for a style image");
    realm_declare_intrinsic(style_image_install);
}

void style_image_install(JSContext *ctx)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);

    DCHECK(g_rt != NULL, "a realm asked for its style image record before the component was declared");
    CHECK(!JS_IsException(rec), "a document's style image record could not be allocated");
    realm_value_set(ctx, g_slot, rec);
}

void style_image_free(JSRuntime *rt)
{
    DCHECK(g_rt == rt, "the style images were released against a runtime other than the one they were declared in");
    g_slot = JS_INVALID_CLASS_ID;
    g_deliver_stepid = -1;
    g_rt = NULL;
}
