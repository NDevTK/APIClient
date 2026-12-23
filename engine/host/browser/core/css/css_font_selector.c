/* css-fonts-4 §5.2 "Matching font styles" over a document's `@font-face` rules. See css_font_selector.h. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <harfbuzz/hb-ot.h>
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include <lexbor/encoding/encoding.h>   /* a text's characters */

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/realm.h"
#include "core/css/css_author_sheets.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_font_face_descriptors.h"
#include "core/css/css_font_family.h"
#include "core/css/css_font_selector.h"
#include "core/css/css_font_settings.h"
#include "core/css/css_font_src.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_unicode_range.h"
#include "core/crypto/secure_hash.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/fetch/fetch.h"
#include "core/dom/element_language.h"
#include "core/fonts/font_container.h"
#include "core/fonts/font_data.h"
#include "core/fonts/font_matching.h"
#include "core/fonts/font_platform.h"
#include "core/layout/button_label.h"
#include "core/layout/control_text.h"
#include "core/layout/generated_content.h"
#include "core/layout/list_marker.h"
#include "core/layout/layout_cost.h"
#include "core/layout/layout_job.h"
#include "core/frame/policy_container.h"
#include "core/loader/script_fetch.h"   /* Fetch §2.2.3 "Statuses"' ok status */
#include "core/timing/thread_work.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/reclaim.h"
#include "solver/rest_unit.h"

/* A font resource's state in its document's record: the word beside it, or for a loaded one an object of its `key`, the SHA-256
   of its OpenType bytes, which names its face (core/fonts/font_data.h), and of the reply's `body`, which the face is made
   of. SEL_NONE is an absent key: a resource never asked for. */
typedef enum { SEL_NONE = 0, SEL_LOADING, SEL_ERROR, SEL_LOADED } SelState;
static const char *const SEL_WORD[SEL_LOADED] = { NULL, "loading", "error" };

static JSClassID  g_slot = JS_INVALID_CLASS_ID;   /* the per-realm record: css_font_src_resource -> state */
static JSRuntime *g_rt;                           /* the runtime this was declared in */

/* One `@font-face` rule a walk's family matched. The strings are copies and the src a reference, so the walk
   borrows nothing from the layout job's sheet set. */
typedef struct {
    CssFontSrc *src;            /* css-fonts-4 §4.3's descriptor, one reference */
    char *location;             /* the rule's sheet's location, or NULL for an embedded sheet. Owned. */
    CssUnicodeRangeSet range;   /* css-fonts-4 §4.5's set; unread where `all` */
    bool all;                   /* the rule declares no unicode-range: the initial U+0-10FFFF */
    CssFontRange weight, width; /* css-fonts-4 §4.4's ranges the face supports */
    CssFontFaceStyle style;
    bool auto_weight, auto_width, auto_style;   /* the descriptor is `auto`: the range is the file's */
    bool matched;               /* in §5.2's matching set for the walk's element, after its narrowing */
    bool rests;                 /* this walk has found the face loading, loaded or local */
    FontId id;                  /* …and the loaded or local one's face, else FONT_ID_NONE */
    bool absent;                /* …or every src item failed, which no later read of the record undoes */
} SelFace;

/* One family of the element's list that names something: an `@font-face` family's faces in rule order, or
   the installed face a generic family or installed name resolves to. */
typedef struct {
    bool web;
    FontId installed;
    size_t first, n;            /* `faces[first .. first + n)` where `web` */
} SelFamily;

struct CssFontSelectorWalk {
    JSContext *ctx;             /* the document's realm */
    SelFamily *families;
    size_t nfamilies;
    SelFace *faces;
    size_t nfaces;
};

/* ---- the document's font resources ------------------------------------------------------------------------- */

static JSValue sel_record(JSContext *ctx)
{
    JSValue rec;

    DCHECK(g_rt != NULL, "a document's font resources were reached before css_font_selector_init declared them");
    rec = realm_value_get(ctx, g_slot);
    DCHECK(JS_IsObject(rec), "a realm has no font-resource record; css_font_selector_install is on realm.h's one "
                             "list, so this realm skipped it");
    return rec;
}

/* The key of an OpenType file: its SHA-256 in hexadecimal. */
static void sel_key(const uint8_t *v, size_t len, char key[65])
{
    uint8_t digest[32];
    SecureHash h;
    size_t i;

    secure_hash_init(&h, SECURE_HASH_SHA256);
    secure_hash_update(&h, v, len);
    secure_hash_finish(&h, digest, sizeof digest);
    for (i = 0; i < sizeof digest; i++) snprintf(key + 2 * i, 3, "%02x", digest[i]);
}

/* One step of `file`'s decode, of one rest unit's work, charged at an image's rate: the bytes come out of a deflate or Brotli
   stream as a PNG's do. */
static FontContainerStatus sel_decode_step(FontContainer *file)
{
    size_t unit = rest_unit_items(REST_UNIT_IMAGE_DECODE_BYTES);
    FontContainerStatus st = font_container_step(file, unit);

    thread_work_charge(THREAD_WORK_IMAGE_DECODE, unit);
    return st;
}

/* The face of the decoded `file` with its `key`, FONT_ID_NONE where the file holds none. */
static FontId sel_make_face(FontContainer *file, char key[65])
{
    LayoutJobCommit commit;
    size_t len;
    uint8_t *sfnt = font_container_take(file, &len);
    FontId f;

    sel_key(sfnt, len, key);
    thread_work_charge(THREAD_WORK_DECODE, len);
    layout_job_commit_begin(&commit, NULL, NULL);
    f = font_data_web_add(key, sfnt, len);
    layout_job_commit_end(&commit);
    return f;
}

/* The face of `key`, whose file the reply body `body` holds. The table of faces is the process's and the record the path's, so a
   process that resumed the path makes the face at its first need, from the bytes the path was answered with: work the path
   has paid for at the reply, which rests at the host's turn its charges offer. */
static FontId sel_face(JSContext *ctx, const char *key, JSValueConst body)
{
    FontId f = font_data_web(key);
    FontContainerStatus st;
    FontContainer *file;
    char made[65] = "";
    size_t n;

    if (f != FONT_ID_NONE) return f;
    file = font_container_new(fetch_body_bytes(ctx, body, &n), n);
    thread_work_residency_begin();
    do st = sel_decode_step(file); while (st == FONT_CONTAINER_DECODING);
    if (st == FONT_CONTAINER_DECODED) f = sel_make_face(file, made);
    thread_work_residency_end();
    font_container_free(file);
    DCHECKF(f != FONT_ID_NONE && strcmp(made, key) == 0, "the file of the loaded font %s decodes to the font `%s`; a decode is a "
            "function of its bytes, which the record holds", key, made);
    return f;
}

/* The state in `ctx`'s document of the resource css_font_src_resource names `name`, and a loaded one's face. */
static SelState sel_state(JSContext *ctx, const char *name, FontId *face)
{
    JSValue rec = sel_record(ctx), v = JS_GetPropertyStr(ctx, rec, name), word = JS_UNDEFINED;
    SelState state = SEL_NONE;
    const char *s;
    int i;

    JS_FreeValue(ctx, rec);
    *face = FONT_ID_NONE;
    if (JS_IsUndefined(v)) return SEL_NONE;
    if (JS_IsObject(v)) {
        JSValue body = JS_GetPropertyStr(ctx, v, "body");

        word = JS_GetPropertyStr(ctx, v, "key");
        s = JS_ToCString(ctx, word);
        CHECK(s != NULL, "css-fonts: OOM reading a loaded font's key");
        state = SEL_LOADED;
        *face = sel_face(ctx, s, body);
        JS_FreeValue(ctx, body);
    } else {
        s = JS_ToCString(ctx, v);
        CHECK(s != NULL, "css-fonts: OOM reading a font resource's state");
        for (i = SEL_LOADING; i < SEL_LOADED; i++)
            if (strcmp(s, SEL_WORD[i]) == 0) state = (SelState)i;
    }
    DCHECKF(state != SEL_NONE, "a font resource's state is `%s`, which is none of the three this file writes", s);
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, word);
    JS_FreeValue(ctx, v);
    return state;
}

static void sel_set_state(JSContext *ctx, const char *name, SelState state)
{
    JSValue rec = sel_record(ctx);

    DCHECK(state > SEL_NONE && state < SEL_LOADED, "a font resource was given a state that is neither loading nor an error");
    JS_SetPropertyStr(ctx, rec, name, JS_NewString(ctx, SEL_WORD[state]));
    JS_FreeValue(ctx, rec);
}

/* Loaded, with the face of `key` and the reply `body` its file came in, which a residue names by its content. */
static void sel_set_loaded(JSContext *ctx, const char *name, const char *key, JSValueConst body)
{
    JSValue rec = sel_record(ctx), of = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(of), "css-fonts: OOM recording a loaded font");
    JS_SetPropertyStr(ctx, of, "key", JS_NewString(ctx, key));
    JS_SetPropertyStr(ctx, of, "body", JS_DupValue(ctx, body));
    JS_SetPropertyStr(ctx, rec, name, of);
    JS_FreeValue(ctx, rec);
}

/* ---- the reply ------------------------------------------------------------------------------------------------- */

/* css-fonts-4 §4.8.2's processResponse: a network error (the host's null) or a status that is not an ok status is a
   failed load, and css-fonts-4 §5.2 then treats the face "as not present in the family", as Chrome 153 marks a face whose
   font answered 404 `error` and moves to the next src item. An ok reply's file is decoded, and one that is no font fails
   too. A step machine, since the decode is of bytes the server chose. */
#define FONT_REPLY_STAGES(X) \
    X(FONT_REPLY_RESPONSE, "css-fonts-4 §4.8.2 Font fetching requirements' processResponse (the response read)") \
    X(FONT_REPLY_DECODE,   "css-fonts-4 §4.8.2 Font fetching requirements' processResponse (the font file decoded)")
enum { FONT_REPLY_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const FONT_REPLY_STEPS[] = { FONT_REPLY_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr      hdr;       /* first: the driver writes through it */
    bool           started;
    JSValue        body;      /* the reply's body, whose bytes the decode borrows (owned) */
    double         steps;     /* the decode's coordinate: its steps so far, each of one rest unit's work */
    FontContainer *file;      /* the decode at `steps`, a re-derivable cache */
} WebFontReply;

static int g_reply_stepid = -1;

static void font_reply_file_destroy(JSContext *ctx, void *p)
{
    (void)ctx;
    font_container_free(p);
}

static void font_reply_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    WebFontReply *s = stp;

    /* A new state is zeroed, and a zeroed JSValue is not JS_UNDEFINED. */
    if (!s->started) return;
    v->val(ctx, &s->body);
    v->cache(ctx, (void **)&s->file, font_reply_file_destroy);
}

/* The load of the resource `name` ended: with the face of `key` made of the reply's `body`, or for a NULL key with none. */
static void sel_loaded(JSContext *ctx, JSStepHdr *hdr, const char *key, JSValueConst body)
{
    JSValueConst delay = JS_StepClosureData(hdr, 1);
    const char *name = JS_ToCString(ctx, JS_StepClosureData(hdr, 0));
    FontId unused;

    CHECK(name != NULL, "css-fonts: OOM reading the address a font reply answered");
    DCHECKF(sel_state(ctx, name, &unused) == SEL_LOADING,
            "a font reply for %s arrived for a resource that is not loading; the fetch is issued once per "
            "document and writes `loading` before it parks", name);
    if (key != NULL) sel_set_loaded(ctx, name, key, body);
    else sel_set_state(ctx, name, SEL_ERROR);
    JS_FreeCString(ctx, name);
    /* The text laid out in the fallback is laid out again, and a failed face's element walks on to its next one. */
    css_cascade_element_state_written(node_of(document_object(ctx)));
    if (!JS_IsNull(delay)) document_load_event_delay_lower(ctx, JS_DupValue(ctx, delay));   /* sel_fetch raised it */
}

static int font_reply_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    WebFontReply *s = stp;
    JSValueConst reply = step_arg(&s->hdr, 0);
    size_t n = 0;
    FontContainerStatus st;
    char key[65];

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    STEP_DISPATCH(FONT_REPLY_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(FONT_REPLY_RESPONSE);
    {
        DCHECK(s->hdr.argc >= 1 && (JS_IsObject(reply) || JS_IsNull(reply)),
               "a font reply was delivered as something other than the host's reply record or null for a network "
               "error");
        if (!JS_IsObject(reply) || !script_fetch_status_ok(fetch_reply_status(ctx, reply))) {
            sel_loaded(ctx, &s->hdr, NULL, JS_UNDEFINED);
            return JS_STEP_DONE;
        }
        s->started = true;
        s->body = fetch_reply_body(ctx, reply);
        s->hdr.stage = FONT_REPLY_DECODE;
        return JS_STEP_YIELD;
    }

    STEP_ARM(FONT_REPLY_DECODE);
    {
        if (s->file == NULL) {
            double k;

            s->file = font_container_new(fetch_body_bytes(ctx, s->body, &n), n);
            thread_work_residency_begin();
            for (k = 0; k < s->steps; k++) {
                st = sel_decode_step(s->file);
                DCHECK(st == FONT_CONTAINER_DECODING, "a font file's decode replayed to the step its path stood at ended "
                                                      "before it; a decode is a function of its bytes");
                (void)st;
            }
            thread_work_residency_end();
        }
        rest_unit_begin(REST_UNIT_IMAGE_DECODE_BYTES);
        st = sel_decode_step(s->file);
        rest_unit_end();
        s->steps++;
        if (st == FONT_CONTAINER_DECODING) return JS_STEP_YIELD;
        if (st == FONT_CONTAINER_DECODED && sel_make_face(s->file, key) == FONT_ID_NONE) st = FONT_CONTAINER_INVALID;
        font_container_free(s->file);
        s->file = NULL;
        sel_loaded(ctx, &s->hdr, st == FONT_CONTAINER_DECODED ? key : NULL, s->body);
        return JS_STEP_DONE;
    }
}

static const JSTrampStepDef font_reply_def = {
    sizeof(WebFontReply), font_reply_step, NULL, 0, .visit = font_reply_visit,
    .algorithm = "css-fonts-4 §4.8.2 Font fetching requirements' processResponse", .steps = FONT_REPLY_STEPS
};

/* css-fonts-4 §4.8.2 "Font fetching requirements" for the resolved `url`, the resource `name`: css-values-4 §4.5.4's request
   (destination "font", mode "cors", credentials mode "same-origin", referrer `referrer`), through Fetch
   §4.1 "Main fetch"'s steps 4, 6 and 7 in the engine and then parked on the running flow. False when step 7
   blocks it, which is a network error. */
static bool sel_fetch(JSContext *ctx, const char *url, const char *name, const char *referrer)
{
    CspRequestMetadata meta = csp_request_metadata_unstated();
    FetchRequest req = { 0 };
    JSValueConst data[2];
    JSValue urlv, deliver, delay;
    char *abs = reclaim_strdup(url), *up;

    CHECK(abs != NULL, "css-fonts: OOM copying a font request's address");
    DCHECK(flow_running() != NULL,
           "a font load was started outside a running flow. Layout that lays out text runs inside a flow's "
           "member call or its update-the-rendering task; a layout job the host drives needs its font loads "
           "issued by a task of the document's own event loop");
    fetch_main_report_csp(ctx, abs, "font", meta);
    up = fetch_main_upgrade(ctx, abs, "font", NULL);
    if (up != NULL) { free(abs); abs = up; }
    if (fetch_main_blocked(ctx, abs, "font", meta, FETCH_MODE_CORS)) {
        sel_set_state(ctx, name, SEL_ERROR);
        free(abs);
        return false;
    }
    urlv = JS_NewString(ctx, name);
    CHECK(!JS_IsException(urlv), "css-fonts: OOM keeping a font request's resource name for its reply");
    /* Chrome 155 holds the window's `load` for a font a page's text uses (a font answered 2 s late: `load` at 2058
       ms, headless); css-fonts-4 states no load-event delay, so the delay follows Chrome. It is the document's,
       lowered by the delivery. */
    delay = document_load_event_delay_raise(ctx, lxb_dom_interface_node(document_associated(ctx)));
    data[0] = urlv;
    data[1] = delay;
    deliver = JS_NewStepClosure(ctx, g_reply_stepid, 1, 2, data);
    CHECK(!JS_IsException(deliver), "css-fonts: OOM allocating a font reply's processResponse steps");
    JS_FreeValue(ctx, urlv);
    JS_FreeValue(ctx, delay);
    sel_set_state(ctx, name, SEL_LOADING);
    req.method = "GET";
    req.url = abs;
    req.destination = "font";
    req.initiator_type = "css";
    req.metadata = meta;
    req.credentials = FETCH_CREDENTIALS_SAME_ORIGIN;
    req.mode = FETCH_MODE_CORS;
    req.referrer = referrer;
    req.referrer_policy = "";
    req.address = FETCH_ADDRESS_CONCRETE;
    engine_pending_resource_url(ctx, deliver, &req);
    JS_FreeValue(ctx, deliver);
    free(abs);
    return true;
}

/* ---- css-fonts-4 §4.3.3 "Selecting items in the src" --------------------------------------------------------- */

static bool sel_word_in(const char *word, const char *const *set, size_t n)
{
    size_t i;

    for (i = 0; i < n; i++) {
        const char *a = word, *b = set[i];

        while (*a && *b && ((*a >= 'A' && *a <= 'Z') ? *a - 'A' + 'a' : *a) == *b) { a++; b++; }
        if (*a == '\0' && *b == '\0') return true;
    }
    return false;
}

/* The formats and technologies Chrome 159.0.8154.112 answers true for through `CSS.supports("font-format(...)")` and
   `font-tech(...)` on Linux, since which resource is requested is what a server observes. */
bool css_font_selector_format_supported(const char *format)
{
    static const char *const FORMATS[] = { "collection", "opentype", "truetype", "woff", "woff2" };

    return sel_word_in(format, FORMATS, sizeof FORMATS / sizeof FORMATS[0]);
}

bool css_font_selector_tech_supported(const char *tech)
{
    static const char *const TECHS[] = { "features-opentype", "features-aat", "color-colrv0", "color-colrv1",
                                         "color-sbix", "color-cbdt", "variations", "palettes" };

    return sel_word_in(tech, TECHS, sizeof TECHS / sizeof TECHS[0]);
}

/* §4.3.3: "Conformant user agents must skip downloading a font resource if the format hint indicates an
   unsupported or unknown font format, or if any of the font technologies are unsupported by the user agent.
   If no format hint is supplied, the user agent should download the font resource." */
static bool sel_item_supported(const CssFontSrcItem *it)
{
    const char *format = it->format_kw != NULL ? it->format_kw : it->format_str;
    size_t i;

    if (format != NULL && !css_font_selector_format_supported(format)) return false;
    for (i = 0; i < it->ntech; i++)
        if (!css_font_selector_tech_supported(it->tech[i])) return false;
    return true;
}

/* Whether a `local()` item names an installed face (css-fonts-4 §4.3.3.1 "Local font fallback"), which goes to `*id`. */
static bool sel_item_local(const CssFontSrcItem *it, FontId *id)
{
    CssFontFamilyList names = { 0 };
    FontId face = FONT_ID_NONE;
    bool found;

    found = css_font_family_list(it->local, &names) && names.n == 1 && names.v[0].name != NULL &&
            font_platform_unique(names.v[0].name, &face);
    css_font_family_list_free(&names);
    if (found) *id = face;
    return found;
}

/* §5.2's "load the font" for one face: its src items in order, each skipped when unsupported, a failed
   resource moving to the next. True when the face rests on an item: a local face, or a resource that is
   loading or loaded, which css-fonts-4 §3.2 lays out with a fallback without loading a fallback's font; `f->id` is the
   local or loaded one's face. False when every item failed, where §5.2 treats the face as not present and moves to the
   next family, and, where `load` is false, when the item it would load is not asked for yet. */
static bool sel_face_load(CssFontSelectorWalk *w, SelFace *f, bool load)
{
    const CssFontSrcList *items = css_font_src_list(f->src);
    /* css-values-4 §4.5.4's style resource base URL: the sheet's location, else the document's base URL. */
    const char *base = f->location != NULL ? f->location : document_base_url(w->ctx);
    /* §4.5.4: "If req's mode is "cors", and sheet is not null, then set req's referrer to the style resource
       base URL". Chrome 153 follows it for a linked sheet (Referer is the sheet's URL) and not for an
       embedded one under a `base` element, where its Referer is the document's URL, which is Fetch's
       "client"; the engine sends what Chrome sends. */
    const char *referrer = f->location != NULL ? f->location : "client";
    bool rests = false;
    size_t i;

    DCHECK(base != NULL, "a document has no base URL for an `@font-face` rule's src to resolve against");
    /* The first text measured in a face resolves its address and starts its load, whichever text that is, and a name is resolved
       once in the process: neither is a part of what measuring the text costs. */
    layout_cost_open_none();
    for (i = 0; i < items->n && !rests; i++) {
        const CssFontSrcItem *it = &items->v[i];
        const char *name;
        SelState state;

        if (it->local != NULL) { rests = sel_item_local(it, &f->id); continue; }
        if (!sel_item_supported(it)) continue;
        name = css_font_src_resource(f->src, i, base);
        if (name == NULL) continue;   /* §4.5.4's fetch a style resource: "If that failed, return." */
        state = sel_state(w->ctx, name, &f->id);
        if (state == SEL_NONE && !load) break;
        if (state == SEL_NONE) {
            char *abs = css_font_src_resolve(f->src, i, base);

            DCHECK(abs != NULL, "a named font resource's url does not resolve against the base that named it");
            rests = sel_fetch(w->ctx, abs, name, referrer);
            free(abs);
        } else {
            rests = state != SEL_ERROR;
        }
    }
    layout_cost_close_none();
    return rests;
}

/* ---- the walk ------------------------------------------------------------------------------------------------ */

/* css-fonts-4 §5.1 "Localized name matching" between an element's family name and a rule's. */
/* NAMED RESIDUAL. Not covered: default caseless matching of letters outside ASCII; those compare by code
   point. Next diff builds: Unicode full case folding shared with core/fonts/font_matching.c's table. Absence
   shows as a family whose name differs from its rule's only by the case of a non-ASCII letter not loading. */
static bool sel_names_match(const char *a, const char *b)
{
    for (; *a && *b; a++, b++) {
        char x = (*a >= 'A' && *a <= 'Z') ? (char)(*a - 'A' + 'a') : *a;
        char y = (*b >= 'A' && *b <= 'Z') ? (char)(*b - 'A' + 'a') : *b;

        if (x != y) return false;
    }
    return *a == '\0' && *b == '\0';
}

static void sel_push_family(CssFontSelectorWalk *w, SelFamily fam)
{
    SelFamily *grown = lexbor_realloc(w->families, (w->nfamilies + 1) * sizeof *grown);

    CHECK(grown != NULL, "css-fonts: OOM recording a family of css-fonts-4 §5.2's walk");
    w->families = grown;
    w->families[w->nfamilies++] = fam;
}

static void sel_push_face(CssFontSelectorWalk *w, const CssRuleFontFace *rule)
{
    SelFace *grown = lexbor_realloc(w->faces, (w->nfaces + 1) * sizeof *grown), *f;

    CHECK(grown != NULL, "css-fonts: OOM recording a face of css-fonts-4 §5.2's walk");
    w->faces = grown;
    f = &w->faces[w->nfaces++];
    memset(f, 0, sizeof *f);
    f->id = FONT_ID_NONE;
    f->src = css_font_src_ref(rule->src);
    f->location = rule->location != NULL ? reclaim_strdup(rule->location) : NULL;
    CHECK(rule->location == NULL || f->location != NULL,
          "css-fonts: OOM copying an `@font-face` rule's descriptors");
    /* An absent descriptor is the initial `auto`; a stored one passed the descriptor's grammar at the parse. */
    {
        bool weight = css_font_face_weight(rule->weight != NULL ? rule->weight : "auto", &f->weight);
        bool width = css_font_face_width(rule->width != NULL ? rule->width : "auto", &f->width);
        bool style = css_font_face_style(rule->style != NULL ? rule->style : "auto", &f->style);

        DCHECK(weight && width && style,
               "an `@font-face` rule's stored font-weight, font-width or font-style descriptor is outside "
               "css-fonts-4 §4.4's grammar, which the descriptor's own parse admitted when the block was stored");
        (void)weight; (void)width; (void)style;
        f->auto_weight = rule->weight == NULL || strcmp(rule->weight, "auto") == 0;
        f->auto_width = rule->width == NULL || strcmp(rule->width, "auto") == 0;
        f->auto_style = rule->style == NULL || strcmp(rule->style, "auto") == 0;
    }
    f->all = rule->unicode_range == NULL;
    if (!f->all) {
        bool parsed = css_unicode_range_parse(rule->unicode_range, &f->range);

        DCHECKF(parsed, "an `@font-face` rule's stored unicode-range `%s` is outside css-fonts-4 §4.5's "
                "grammar, which the descriptor's own parse admitted when the block was stored",
                rule->unicode_range);
        (void)parsed;
    }
}

/* ---- css-fonts-4 §5.2's narrowing of a family's faces ------------------------------------------------------ */

static bool sel_in(CssFontRange r, double v) { return v >= r.lo && v <= r.hi; }

/* The value §5.2 determines for one axis when no face's range includes `want`: the nearest supported value
   on the preferred side, else the nearest on the other. `r(f)` is face `f`'s range on the axis. */
typedef CssFontRange (*SelAxis)(const SelFace *f);
static CssFontRange sel_axis_width(const SelFace *f) { return f->width; }
static CssFontRange sel_axis_weight(const SelFace *f) { return f->weight; }

/* The nearest supported value below `want` (the greatest `hi` under it) or above it (the least `lo` over it),
   within `[floor, ceil]`, over the matched faces. False when no face has one. */
static bool sel_nearest(const SelFace *f, size_t n, SelAxis r, double want, bool below, double floor,
                        double ceil, double *out)
{
    bool found = false;
    size_t i;

    for (i = 0; i < n; i++) {
        CssFontRange x = r(&f[i]);
        double v = below ? x.hi : x.lo;

        if (!f[i].matched || (below ? v >= want : v <= want) || v < floor || v > ceil) continue;
        if (!found || (below ? v > *out : v < *out)) { *out = v; found = true; }
    }
    return found;
}

/* Removes from the matching set the faces whose range on axis `r` does not include `v`. */
static void sel_keep(SelFace *f, size_t n, SelAxis r, double v)
{
    size_t i;

    for (i = 0; i < n; i++)
        if (f[i].matched && !sel_in(r(&f[i]), v)) f[i].matched = false;
}

/* §5.2: "font-width is tried first." A desired width at or under 100% checks narrower values first, a wider
   one checks wider values first. */
static void sel_narrow_width(SelFace *f, size_t n, double want)
{
    double v = want;
    size_t i;

    for (i = 0; i < n; i++)
        if (f[i].matched && sel_in(f[i].width, want)) { sel_keep(f, n, sel_axis_width, want); return; }
    if (sel_nearest(f, n, sel_axis_width, want, want <= 100.0, -1e9, 1e9, &v) ||
        sel_nearest(f, n, sel_axis_width, want, want > 100.0, -1e9, 1e9, &v))
        sel_keep(f, n, sel_axis_width, v);
}

/* §5.2: "font-weight is matched next." A desired weight in [400, 500] checks up to 500, then below, then
   above 500; one under 400 checks below then above; one over 500 checks above then below. */
static void sel_narrow_weight(SelFace *f, size_t n, double want)
{
    double v = want;
    bool found;
    size_t i;

    for (i = 0; i < n; i++)
        if (f[i].matched && sel_in(f[i].weight, want)) { sel_keep(f, n, sel_axis_weight, want); return; }
    if (want >= 400.0 && want <= 500.0)
        found = sel_nearest(f, n, sel_axis_weight, want, false, -1e9, 500.0, &v) ||
                sel_nearest(f, n, sel_axis_weight, want, true, -1e9, 1e9, &v) ||
                sel_nearest(f, n, sel_axis_weight, want, false, -1e9, 1e9, &v);
    else if (want < 400.0)
        found = sel_nearest(f, n, sel_axis_weight, want, true, -1e9, 1e9, &v) ||
                sel_nearest(f, n, sel_axis_weight, want, false, -1e9, 1e9, &v);
    else
        found = sel_nearest(f, n, sel_axis_weight, want, false, -1e9, 1e9, &v) ||
                sel_nearest(f, n, sel_axis_weight, want, true, -1e9, 1e9, &v);
    if (found) sel_keep(f, n, sel_axis_weight, v);
}

/* How far face style `have` is from the desired `want` in §5.2's search order for font-style; the least is
   the match and 0 is a face that has the desired style. The bands are the order the spec checks kinds in
   (for italic: italic, oblique from 11deg up, oblique under 11deg down, normal, then negative angles), and
   the offset inside a band is the order within it. */
static double sel_style_distance(CssFontFaceStyle want, CssFontFaceStyle have)
{
    /* A face's oblique range as the positive angle nearest the desired one, mirrored for a negative ask. */
    double sign = (want.slant == CSS_FONT_FACE_OBLIQUE && want.angle.lo < 0.0) ? -1.0 : 1.0;
    double a = sign * want.angle.lo, lo = sign > 0 ? have.angle.lo : -have.angle.hi,
           hi = sign > 0 ? have.angle.hi : -have.angle.lo;
    bool spans_zero = have.slant == CSS_FONT_FACE_OBLIQUE && lo <= 0.0 && hi >= 0.0;
    bool have_normal = have.slant == CSS_FONT_FACE_NORMAL || spans_zero;
    bool have_oblique = have.slant == CSS_FONT_FACE_OBLIQUE && hi > 0.0;

    if (want.slant == CSS_FONT_FACE_NORMAL) {
        if (have_normal) return 0.0;
        if (have.slant == CSS_FONT_FACE_OBLIQUE && lo > 0.0) return 1000.0 + lo;
        if (have.slant == CSS_FONT_FACE_ITALIC) return 2000.0;
        return 3000.0 - hi;
    }
    if (want.slant == CSS_FONT_FACE_ITALIC) {
        if (have.slant == CSS_FONT_FACE_ITALIC) return 0.0;
        if (have_oblique && hi >= 11.0) return 1000.0 + (lo > 11.0 ? lo - 11.0 : 0.0);
        if (have_oblique) return 2000.0 + (11.0 - hi);
        if (have_normal) return 3000.0;
        return 4000.0 - hi;
    }
    if (have.slant == CSS_FONT_FACE_OBLIQUE && a >= lo && a <= hi) return 0.0;
    if (have.slant == CSS_FONT_FACE_OBLIQUE && hi > 0.0) {
        /* An angle of 11deg or more checks larger angles first; a smaller one checks smaller angles first. */
        if (lo > a) return (a >= 11.0 ? 1000.0 : 2000.0) + (lo - a);
        return (a >= 11.0 ? 2000.0 : 1000.0) + (a - hi);
    }
    if (have.slant == CSS_FONT_FACE_ITALIC) return 3000.0;
    if (have_normal) return 4000.0;
    return 5000.0 - hi;
}

/* §5.2: "font-style is tried next." The faces at the least distance stay in the matching set. */
static void sel_narrow_style(SelFace *f, size_t n, CssFontFaceStyle want)
{
    double best = 0.0;
    bool any = false;
    size_t i;

    for (i = 0; i < n; i++) {
        double d;

        if (!f[i].matched) continue;
        d = sel_style_distance(want, f[i].style);
        if (!any || d < best) { best = d; any = true; }
    }
    for (i = 0; i < n; i++)
        if (f[i].matched && sel_style_distance(want, f[i].style) != best) f[i].matched = false;
}

/* The font properties a family's faces are narrowed by, as computed values, and the content language. */
typedef struct {
    const char *family, *weight, *style, *width;
    const char *settings;   /* css-fonts-4 §8.2's */
    double size;            /* `font-size` in CSS pixels, the optical size under `font-optical-sizing: auto` */
    bool optical;
    const char *lang;     /* NULL when unknown */
    size_t lang_len;
} SelFont;

/* §5.2's narrowing of one family's faces "to a single face using other font properties", against the computed
   font-width, font-style and font-weight of `font`. What stays matched is one composite face: rules "with
   identical font descriptor values but differing unicode-range values". */
static void sel_narrow(const SelFont *font, SelFace *f, size_t n)
{
    CssFontRange w, s;
    CssFontFaceStyle st;
    bool read;
    size_t i;

    /* A computed value of each property is a value its descriptor's grammar reads too: the property's values
       are the descriptor's single-value forms. */
    read = css_font_face_weight(font->weight, &w) && css_font_face_style(font->style, &st) &&
           css_font_face_width(font->width, &s);
    if (!read)
        DFAILF("a computed font-weight `%s`, font-style `%s` or font-stretch `%s` is not a "
               "number, a keyword or an angle; build the missing form (a math function, `left`/`right`) in "
               "core/css/css_font_face_descriptors.c's property-side reads", font->weight, font->style, font->width);
    for (i = 0; i < n; i++) f[i].matched = true;
    if (!read) return;
    sel_narrow_width(f, n, s.lo);
    sel_narrow_style(f, n, st);
    sel_narrow_weight(f, n, w.lo);
}

/* The computed `font-style` `st` as the angle a face is asked for. */
static double sel_slope(const CssFontFaceStyle *st)
{
    return st->slant == CSS_FONT_FACE_ITALIC ? FONT_ITALIC_SLOPE : st->slant == CSS_FONT_FACE_OBLIQUE ? st->angle.lo : 0.0;
}

double css_font_stretch_percent(const char *value)
{
    CssFontRange r;

    if (css_font_face_width(value, &r)) return r.lo;
    DFAILF("a computed font-stretch `%s` is no keyword and no percentage; build the missing form (a math function) in "
           "core/css/css_font_face_descriptors.c's property-side read", value);
    return 100.0;
}

double css_font_style_slope(const char *value)
{
    CssFontFaceStyle st;

    if (css_font_face_style(value, &st)) return sel_slope(&st);
    DFAILF("a computed font-style `%s` is no keyword and no angle; build the missing form (a math function) in "
           "core/css/css_font_face_descriptors.c's property-side read", value);
    return 0.0;
}

static CssFontSelectorWalk *sel_walk_open(lxb_dom_node_t *doc, const SelFont *font, double weight)
{
    const CssRuleFontFace *rules;
    CssFontFamilyList list = { 0 };
    CssFontSelectorWalk *w;
    uint32_t nrules = 0, r;
    bool parsed, any_web = false;
    size_t i;

    rules = css_author_sheets_font_faces(cssom_author_sheets(doc), &nrules);
    if (nrules == 0) return NULL;

    w = lexbor_calloc(1, sizeof *w);
    CHECK(w != NULL, "css-fonts: OOM building css-fonts-4 §5.2's walk");
    w->ctx = document_realm_of(doc);
    DCHECK(w->ctx != NULL, "an element being laid out is in a document with no realm record");
    parsed = css_font_family_list(font->family, &list);
    DCHECKF(parsed, "a computed `font-family` `%s` is outside css-fonts-4 §2.1's grammar", font->family);
    for (i = 0; i < list.n; i++) {
        const FontRequest want = { weight, css_font_stretch_percent(font->width), css_font_style_slope(font->style) };
        SelFamily fam = { false, FONT_ID_NONE, w->nfaces, 0 };
        FontFallbackFace installed;

        /* §5.2: a name is looked up "among fonts defined via @font-face rules and then among available
           installed fonts"; a generic family is never an `@font-face` family. */
        if (list.v[i].name != NULL)
            for (r = 0; r < nrules; r++)
                if (sel_names_match(list.v[i].name, rules[r].family)) sel_push_face(w, &rules[r]);
        fam.n = w->nfaces - fam.first;
        if (fam.n > 0) {
            sel_narrow(font, &w->faces[fam.first], fam.n);
            fam.web = true;
            any_web = true;
            sel_push_family(w, fam);
        } else if (font_matching_installed_family(list.v[i].generic, list.v[i].name, font->lang, font->lang_len, want, &installed)) {
            fam.installed = installed.id;
            sel_push_family(w, fam);
        }
    }
    css_font_family_list_free(&list);
    if (!any_web) {
        css_font_selector_walk_free(w);
        return NULL;
    }
    return w;
}

/* Blink's kBoldThreshold: a face that supports no weight as high is emboldened for a desired one that is
   (CSSSegmentedFontFace::GetFontData). */
#define SEL_BOLD_THRESHOLD 600.0

#define SEL_TAG_WGHT HB_TAG('w', 'g', 'h', 't')
#define SEL_TAG_WDTH HB_TAG('w', 'd', 't', 'h')
#define SEL_TAG_SLNT HB_TAG('s', 'l', 'n', 't')
#define SEL_TAG_ITAL HB_TAG('i', 't', 'a', 'l')
#define SEL_TAG_OPSZ HB_TAG('o', 'p', 's', 'z')

/* The design positions a variable face is asked for. */
typedef struct { hb_variation_t *v; unsigned n, cap; } SelPosition;

static void sel_position_add(SelPosition *p, hb_tag_t tag, double value)
{
    if (p->n == p->cap) {
        hb_variation_t *grown = lexbor_realloc(p->v, (p->cap = p->cap ? 2 * p->cap : 8) * sizeof *grown);

        CHECK(grown != NULL, "out of memory placing a variable font");
        p->v = grown;
    }
    p->v[p->n++] = (hb_variation_t){ tag, (float)value };
}

static double sel_clamp(double v, CssFontRange r) { return fmin(fmax(v, r.lo), r.hi); }

/* The instance of `f`'s face for `font` at weight `want`, as Blink's FontCustomPlatformData::GetFontPlatformData makes it:
   css-fonts-4 §4.4's ranges, or under an `auto` descriptor the file's, hold the desired weight, width and slant; then §8.2's
   settings; then §8.1's optical size, which a setting of `opsz` stands for. `synthesis` loses what the file has.
   Named residual. Not covered: the `font-variation-settings` descriptor (css-fonts-4 §4.6). Next diff builds: it on the rule,
   between the two. Absence shows as: a face whose rule sets an axis drawn at that axis's default. */
static FontId sel_instance(const SelFont *font, const SelFace *f, double want, FontSynthesis *synthesis)
{
    hb_face_t *hb = hb_font_get_face(font_data_harfbuzz(f->id));
    hb_ot_var_axis_info_t axis;
    CssFontRange width = { 100.0, 100.0 }, r;
    CssFontFaceStyle style = { CSS_FONT_FACE_NORMAL, { 0.0, 0.0 } };
    SelPosition p = { NULL, 0, 0 };
    double slope, value;
    bool ital, opsz = false;
    uint32_t tag;
    size_t at = 0;
    FontId id;

    if (hb_ot_var_get_axis_count(hb) == 0) return f->id;
    (void)css_font_face_width(font->width, &width);
    (void)css_font_face_style(font->style, &style);
    slope = sel_slope(&style);
    ital = style.slant == CSS_FONT_FACE_ITALIC && hb_ot_var_find_axis_info(hb, SEL_TAG_ITAL, &axis) && axis.min_value <= 1.0f &&
           axis.max_value >= 1.0f;
    sel_position_add(&p, SEL_TAG_ITAL, ital ? 1.0 : 0.0);
    r = f->weight;
    if (f->auto_weight && hb_ot_var_find_axis_info(hb, SEL_TAG_WGHT, &axis)) {
        r = (CssFontRange){ axis.min_value, axis.max_value };
        if (axis.max_value > 400.0f) synthesis->bold = false;
    }
    sel_position_add(&p, SEL_TAG_WGHT, sel_clamp(want, r));
    r = f->width;
    if (f->auto_width && hb_ot_var_find_axis_info(hb, SEL_TAG_WDTH, &axis))
        r = (CssFontRange){ axis.min_value, axis.max_value };
    sel_position_add(&p, SEL_TAG_WDTH, sel_clamp(width.lo, r));
    /* "Positive values turn counter-clockwise" in OpenType and clockwise in CSS. */
    r = f->style.slant == CSS_FONT_FACE_ITALIC ? (CssFontRange){ FONT_ITALIC_SLOPE, FONT_ITALIC_SLOPE } : f->style.angle;
    if (ital) synthesis->italic = false;
    if (hb_ot_var_find_axis_info(hb, SEL_TAG_SLNT, &axis) && (ital || f->auto_style)) {
        if (axis.min_value < 0.0f) synthesis->italic = false;
        value = ital ? axis.default_value : sel_clamp(-slope, (CssFontRange){ axis.min_value, axis.max_value });
    } else {
        value = -sel_clamp(slope, r);
    }
    sel_position_add(&p, SEL_TAG_SLNT, value);
    while (css_font_settings_next(font->settings, &at, &tag, &value)) {
        opsz |= tag == SEL_TAG_OPSZ;
        sel_position_add(&p, tag, value);
    }
    if (!opsz && font->optical) sel_position_add(&p, SEL_TAG_OPSZ, font->size);
    id = font_data_instance(f->id, p.v, p.n);
    lexbor_free(p.v);
    return id;
}

static void sel_add_loaded_faces(CssFontSelectorWalk *w, const SelFont *font, FontFallbackList *out)
{
    unsigned before = 0;
    size_t i, k;
    const OpenTypeMetrics *file;
    FontSynthesis synthesis;
    FontId id;

    for (i = 0; i < w->nfamilies; i++) {
        const SelFamily *fam = &w->families[i];

        if (!fam->web) {
            /* The list holds each installed face once, in the order the families name them. */
            if (before < out->n && out->face[before].id == fam->installed) before++;
            continue;
        }
        for (k = fam->first + fam->n; k-- > fam->first;) {
            SelFace *f = &w->faces[k];

            if (!f->matched || !sel_face_load(w, f, false) || f->id == FONT_ID_NONE) continue;
            synthesis.bold = f->weight.hi < SEL_BOLD_THRESHOLD && out->want.weight >= SEL_BOLD_THRESHOLD;
            synthesis.italic = f->style.slant != CSS_FONT_FACE_ITALIC && f->style.angle.hi < FONT_ITALIC_SLOPE &&
                               out->want.slope >= FONT_ITALIC_SLOPE;
            id = sel_instance(font, f, out->want.weight, &synthesis);
            /* A file that says it is bold or italic is drawn as it is, whatever its rule says. */
            file = font_data_metrics(f->id);
            if (file->has_os2) {
                synthesis.bold &= file->os2_weight_class < SEL_BOLD_THRESHOLD;
                synthesis.italic &= (file->os2_fs_selection & 1) == 0;
            }
            font_matching_add_web_face(out, id, before, synthesis, f->all ? NULL : &f->range);
        }
    }
}

/* css_font_selector_walk_open, and where `out` is given css_font_selector_add_loaded_faces. */
static CssFontSelectorWalk *sel_open_element(lxb_dom_element_t *style, FontFallbackList *out)
{
    CssFontSelectorWalk *w;
    lxb_dom_node_t *doc;
    uint32_t nrules = 0;
    char *family, *weight, *slant, *width;
    SelFont font = { 0 };

    DCHECK(style != NULL && style->node.owner_document != NULL,
           "css-fonts-4 §5.2's walk was asked for no element or one with no node document");
    doc = lxb_dom_interface_node(style->node.owner_document);
    /* Most documents have no rule, and none of the values below is read for them. */
    (void)css_author_sheets_font_faces(cssom_author_sheets(doc), &nrules);
    if (nrules == 0) return NULL;
    family = css_computed_value(style, "font-family");
    weight = css_computed_value(style, "font-weight");
    slant = css_computed_value(style, "font-style");
    width = css_computed_value(style, "font-stretch");
    font = (SelFont){ .family = family, .weight = weight, .style = slant, .width = width };
    font.lang = element_style_locale(style, &font.lang_len);
    w = sel_walk_open(doc, &font, css_computed_font_weight(style));
    if (w != NULL && out != NULL) {
        char *settings = css_computed_value(style, "font-variation-settings");
        char *optical = css_computed_value(style, "font-optical-sizing");

        font.settings = settings;
        font.optical = strcmp(optical, "none") != 0;
        font.size = css_font_size_px(style).px;
        sel_add_loaded_faces(w, &font, out);
        free(settings);
        free(optical);
    }
    free(family);
    free(weight);
    free(slant);
    free(width);
    return w;
}

CssFontSelectorWalk *css_font_selector_walk_open(lxb_dom_element_t *style) { return sel_open_element(style, NULL); }

void css_font_selector_add_loaded_faces(lxb_dom_element_t *style, FontFallbackList *out)
{
    CssFontSelectorWalk *w = sel_open_element(style, out);

    out->allowed = (FontSynthesis){ !css_computed_keyword_is(style, "font-synthesis-weight", CSS_KEYWORD_NONE),
                                    !css_computed_keyword_is(style, "font-synthesis-style", CSS_KEYWORD_NONE) };
    if (w != NULL) css_font_selector_walk_free(w);
}

void css_font_selector_context_faces(JSContext *ctx, const char *family, const char *weight, const char *style,
                                     const char *width, double size, const uint32_t *cps, size_t n, FontFallbackList *out)
{
    /* A context's font has no variation settings (HTML §4.12.5.1.8 lists none) and the initial optical sizing. */
    const SelFont font = { .family = family, .weight = weight, .style = style, .width = width, .settings = "normal",
                           .size = size, .optical = true };
    lxb_dom_node_t *doc = node_of(document_object(ctx));
    LayoutJob *job = layout_job_take();
    CssFontSelectorWalk *w;
    size_t i;

    layout_job_enter(job);   /* the document's sheet set is read under a cascade record */
    w = sel_walk_open(doc, &font, out->want.weight);
    if (w != NULL) {
        for (i = 0; i < n; i++) css_font_selector_walk_character(w, cps[i]);
        sel_add_loaded_faces(w, &font, out);
        css_font_selector_walk_free(w);
    }
    layout_job_leave(job);
    layout_job_release(job);
}

void css_font_selector_walk_free(CssFontSelectorWalk *w)
{
    size_t i;

    DCHECK(w != NULL, "css-fonts-4 §5.2's walk was freed through nothing");
    for (i = 0; i < w->nfaces; i++) {
        css_font_src_unref(w->faces[i].src);
        free(w->faces[i].location);
        css_unicode_range_free(&w->faces[i].range);
    }
    free(w->faces);
    free(w->families);
    free(w);
}

void css_font_selector_walk_character(CssFontSelectorWalk *w, uint32_t cp)
{
    size_t i, k;

    DCHECK(w != NULL, "css-fonts-4 §5.2 was asked for a character through no walk");
    DCHECK(cp <= 0x10FFFF && !(cp >= 0xD800 && cp <= 0xDFFF),
           "css-fonts-4 §5.2 was asked for a face for something that is not a Unicode scalar value");
    /* A load is the page's own act: it parks on the flow whose layout needs the face. A layout the host
       drives between steps is the tool's read of the tree and starts none; the page's next layout does. */
    if (flow_running() == NULL) return;
    for (i = 0; i < w->nfamilies; i++) {
        const SelFamily *fam = &w->families[i];

        if (!fam->web) {
            /* An installed family earlier in the list that has the character ends the walk: Chrome 153
               requests nothing for `font-family: 'Liberation Sans', W`. */
            if (open_type_metrics_covers(font_data_metrics(fam->installed), cp)) return;
            continue;
        }
        /* §5.2: the composite face's faces are taken "in reverse order of @font-face rule definition", and
           css-fonts-4 §4.5 forbids a download "for codepoints outside this set". Chrome 153 requests only the
           later of two same-style rules whose ranges both hold the character. A face whose every src item
           failed is "treated as not present" and the walk moves on. */
        for (k = fam->first + fam->n; k-- > fam->first;) {
            SelFace *face = &w->faces[k];

            if (!face->matched || !(face->all || css_unicode_range_includes(&face->range, cp))) continue;
            if (face->absent) continue;
            if (!face->rests) {
                face->rests = sel_face_load(w, face, true);
                face->absent = !face->rests;
            }
            /* A loaded face without the character leaves it to the next, which may have to load. */
            if (face->rests && (face->id == FONT_ID_NONE || open_type_metrics_covers(font_data_metrics(face->id), cp)))
                return;
        }
    }
}

/* ---- a frame's text --------------------------------------------------------------------------------------- */

/* The loads of the characters of `data[*at, len)`, white space excepted, which Chrome 153 requests no font for. False where
   the drive's allowance ends first, `*at` the byte to go on from. */
static bool sel_load_characters(CssFontSelectorWalk *w, const lxb_char_t *data, size_t len, size_t *at)
{
    const lxb_char_t *p = data + *at, *end = data + len;
    size_t n = 0;

    while (p < end) {
        uint32_t cp = (uint32_t)lxb_encoding_decode_valid_utf_8_single(&p, end);

        if (cp >= 0xD800 && cp <= 0xDFFF) cp = 0xFFFD;   /* Infra's scalar value string, as text_run.c reads it */
        if (cp != ' ' && cp != '\t' && cp != '\n' && cp != '\f' && cp != '\r') css_font_selector_walk_character(w, cp);
        if (++n % 256 != 0) continue;
        *at = (size_t)(p - data);
        layout_job_line_items_charge(256);
        if (layout_job_allowance_spent()) return false;
    }
    layout_job_line_items_charge(n % 256);
    *at = len;
    return true;
}

/* The loads of the whole of a text the author wrote in one value: a control's, a label or a generated box's. */
static void sel_load_value(lxb_dom_element_t *style, const lxb_char_t *data, size_t len)
{
    CssFontSelectorWalk *w = len != 0 ? css_font_selector_walk_open(style) : NULL;

    if (w == NULL) return;
    for (size_t at = 0; !sel_load_characters(w, data, len, &at);) {}
    css_font_selector_walk_free(w);
}

bool css_font_selector_declared(lxb_dom_node_t *root)
{
    uint32_t n = 0;

    (void)css_author_sheets_font_faces(cssom_author_sheets(root), &n);
    return n != 0;
}

bool css_font_selector_load_text(lxb_dom_element_t *el, CssFontTextPlace *place)
{
    static const lxb_css_selector_pseudo_element_id_t PSEUDO[] = { LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE,
                                                                   LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER };
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    lxb_dom_element_t *marker;
    size_t len = 0;

    DCHECK(place != NULL, "an element's text was walked with nowhere to rest");
    for (lxb_dom_element_t *e = el; e != NULL; e = css_parent_element(e))
        if (css_computed_display_is(e, CSS_KEYWORD_NONE)) return true;
    for (size_t i = 0; i < sizeof PSEUDO / sizeof PSEUDO[0]; i++) {
        lxb_dom_element_t *box;

        if (!generated_content_box_ask(el, PSEUDO[i])) return false;
        box = generated_content_box(el, PSEUDO[i]);
        if (box != NULL && !generated_content_text_ask(box)) return false;
    }
    if (!list_marker_ask(el)) return false;
    marker = list_marker_box_generated(el) ? list_marker_pseudo_element(el) : NULL;
    if (marker != NULL && !generated_content_text_ask(marker)) return false;
    if (place->text == NULL) {
        for (size_t i = 0; i < sizeof PSEUDO / sizeof PSEUDO[0]; i++) {
            lxb_dom_element_t *box = generated_content_box(el, PSEUDO[i]);
            const lxb_char_t *text = box != NULL ? generated_content_text(box, &len) : NULL;

            if (text != NULL) sel_load_value(box, text, len);
        }
        if (marker != NULL) {
            const lxb_char_t *text = generated_content_text(marker, &len);

            sel_load_value(marker, text, len);
        }
        if (control_text_kind(el) != CONTROL_TEXT_NONE || button_label_generated(el)) {
            const lxb_char_t *text = button_label_generated(el) ? button_label_text(el, &len) : control_text(el, &len);

            sel_load_value(el, text, len);
            return true;
        }
        for (place->text = n->first_child; place->text != NULL && place->text->type != LXB_DOM_NODE_TYPE_TEXT;)
            place->text = place->text->next;
    }
    if (place->text != NULL) {
        CssFontSelectorWalk *w = css_font_selector_walk_open(el);
        bool done = true;

        for (; w != NULL && place->text != NULL; place->text = place->text->next, place->at = 0) {
            const lexbor_str_t *data;

            if (place->text->type != LXB_DOM_NODE_TYPE_TEXT) continue;
            data = &lxb_dom_interface_character_data(place->text)->data;
            done = sel_load_characters(w, data->data, data->length, &place->at);
            if (!done) break;
        }
        if (w != NULL) css_font_selector_walk_free(w);
        if (!done) return false;
    }
    *place = (CssFontTextPlace){ NULL, 0 };
    return true;
}

/* ---- declaration ------------------------------------------------------------------------------------------- */

void css_font_selector_init(JSContext *ctx)
{
    DCHECK(g_rt == NULL, "css_font_selector_init ran twice; one declaration per agent");
    g_rt = JS_GetRuntime(ctx);
    g_reply_stepid = JS_RegisterStepDef(g_rt, &font_reply_def);
    CHECK(g_reply_stepid >= 0, "no step id for a font reply's processResponse");
    agent_state_id("css_font_selector", &g_reply_stepid, "a font reply's processResponse (core/css/css_font_selector.c)");
    g_slot = realm_value_declare(ctx, "css-fonts-4 §4.8.2 a document's font resources");
    agent_state_ptr("css_font_selector", &g_rt, "the runtime the font-resource realm-value slot was declared in");
    agent_state_realm_slot("css_font_selector", &g_slot, "the per-realm slot a document's font resources live in");
    realm_declare_intrinsic(css_font_selector_install);
}

void css_font_selector_install(JSContext *ctx)
{
    JSValue rec;

    DCHECK(g_rt != NULL, "a realm asked for its font-resource record before the component was declared");
    /* Built with the realm, so a flow's write to it is captured by that flow's delta and a fork inherits its
       parent's requests. */
    rec = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(rec), "a document's font-resource record could not be allocated");
    realm_value_set(ctx, g_slot, rec);
}

void css_font_selector_free(JSRuntime *rt)
{
    DCHECK(g_rt != NULL, "the font selector was released in an agent that never declared it");
    DCHECK(g_rt == rt, "the font selector was released against a runtime other than the one it was declared in");
    g_slot = JS_INVALID_CLASS_ID;
    g_reply_stepid = -1;
    g_rt = NULL;
}
