/* css-cascade-5 §6.2 "Cascading Origins"' author origin as one root's sheets present it — see
   core/css/css_author_sheets.h. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "core/css/css_author_sheets.h"
#include "core/css/css_layer_order.h"
#include "core/css/media_query.h"   /* the memo of `@media` answers one run's emission reads */
#include "core/css/css_rule.h"
#include "core/css/css_style_sheet.h"
#include "core/css/style_sheet_list.h"
#include "core/dom/document.h"
#include "core/dom/shadow_root.h"
#include "core/layout/layout_cost.h"
#include "core/timing/thread_work.h"
#include "solver/flow.h"
#include "solver/metrics.h"   /* `_cssParseUnitsReplayed` */
#include "solver/static_guard.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

/* What the sheets of one root emit in one state of them, which nothing writes once it is sealed: named by the sets that
   present it and, where a flow built it, by `g_kept`. */
typedef struct {
    int                 refs;
    lxb_dom_node_t     *root;     /* borrowed, and compared alone once no set names the body */
    CssSheetContent     key;      /* cas_key of the sheets it was made from; none where their content has no name */
    bool                scoped;   /* a rule in it is scoped, so it holds scoping roots of `root`'s own tree */
    CssLayerOrder      *order;    /* owned; sealed by the build's last run */
    CssAuthorSheet     *v;        /* owned, `n` long, in the sheet list's order */
    uint32_t            n, cap;
    CssPropertyRegistrationEntry *regs;   /* every applying sheet's `@property` registrations, in order, owned */
    uint32_t            nregs, regs_cap;
    CssRuleKeyframes   *keyframes;   /* every applying sheet's `@keyframes` rules, in document order, owned */
    uint32_t            nkeyframes, keyframes_cap;
    CssRuleFontFace    *font_faces;  /* every applying sheet's `@font-face` rules, in document order, owned */
    uint32_t            nfont_faces, font_faces_cap;
    CssRuleCounterStyle *counter_styles;  /* every applying sheet's `@counter-style` rules, in order, owned */
    uint32_t            ncounter_styles, counter_styles_cap;
    MediaQueryMemo     *media;    /* owned: every media answer the build read */
    bool               *in_set;   /* owned, `nsheets` long: style_sheet_in_enabled_set's answer by sheet list position */
    uint32_t            nsheets;
    uint32_t            emits;    /* the rules the build took from an allowance, or would have */
} CasBody;

/* The set a layout job holds: a body, or the build of one. */
struct CssAuthorSheets {
    lxb_dom_node_t     *root;
    CasBody            *b;        /* one name; built by this set while `building` */
    uint32_t            at;       /* the sheet list position the build reads next */
    CssRuleCascadeWalk *walk;     /* owned: the walk over the sheet at `at`, NULL between sheets */
    bool                begun, building, sealed;
    bool                settled, parses_settled;   /* the path has paid for the emission, and for the parses */
};

/* The bodies last asked, the latest first, each under the root and the state of its sheets it was asked for. An ask in that
   state is served from there; one in another state is served by a body made of sheets of the same content, whichever flow and
   for whichever root it was made. How many are kept is a retention policy: a document's own and its shadow trees', in the few
   states the flows in turn stand in.
   A registry whose members are the same in every world: a body is written by its build alone, and an ask compares the root
   and the state's name (which two flows share only while they read the same sheets) or the sheets' content, and every media
   answer. A path pays for one what its build cost, whoever built it (css_author_sheets_owed). */
typedef struct {
    const lxb_dom_node_t *root;    /* borrowed, compared alone */
    uint64_t              state;   /* flow_running_sheets' name */
    CasBody              *b;       /* one name; NULL is empty, and the empty entries are last */
} CasKept;
#define CAS_KEPT 64
STATIC_REGISTRY static CasKept g_kept[CAS_KEPT];

static void cas_body_unref(CasBody *b)
{
    uint32_t i;

    DCHECK(b->refs > 0, "an author origin's body was let go by more than named it");
    if (--b->refs > 0) return;
    for (i = 0; i < b->n; i++) {
        css_rule_cascade_sheet_free(&b->v[i].view);
        free(b->v[i].location);
    }
    for (i = 0; i < b->nregs; i++) css_property_registration_entry_free(&b->regs[i]);
    free(b->regs);
    for (i = 0; i < b->nkeyframes; i++) css_rule_keyframes_free(&b->keyframes[i]);
    free(b->keyframes);
    for (i = 0; i < b->nfont_faces; i++) css_rule_font_face_free(&b->font_faces[i]);
    free(b->font_faces);
    for (i = 0; i < b->ncounter_styles; i++) css_rule_counter_style_free(&b->counter_styles[i]);
    free(b->counter_styles);
    free(b->v);
    free(b->in_set);
    if (b->media != NULL) media_query_memo_close(b->media);
    css_layer_order_free(b->order);
    free(b);
}

/* Puts `b` first of the kept for `root` in `state`; the last goes where there is no room. */
static void cas_keep(const lxb_dom_node_t *root, uint64_t state, CasBody *b)
{
    uint32_t at = 0;

    b->refs++;
    while (at < CAS_KEPT - 1 && g_kept[at].b != NULL && !(g_kept[at].root == root && g_kept[at].state == state)) at++;
    if (g_kept[at].b != NULL) cas_body_unref(g_kept[at].b);
    memmove(g_kept + 1, g_kept, at * sizeof *g_kept);
    g_kept[0] = (CasKept){ root, state, b };
}

void css_author_sheets_drop_kept(void)
{
    for (uint32_t i = 0; i < CAS_KEPT; i++) {
        if (g_kept[i].b != NULL) cas_body_unref(g_kept[i].b);
        g_kept[i] = (CasKept){ NULL, 0, NULL };
    }
}

/* CSS Cascade 6 §3.5.4 "Identifying Scoping Roots and Limits"' root for an `@scope` with no `<scope-start>` in
   `sheet`: "the parent element of the owner node"; with none, the shadow host of a shadow tree; otherwise "the root
   of the containing node tree", the document, which Chrome 155.0.8059.84 never matches as a scoping root
   (measured: a document's adopted `@scope { p { z-index: 11 } }` leaves every `p` at `auto`), so NULL. */
static const lxb_dom_node_t *cas_implicit_scope_root(const CasBody *s, JSValueConst sheet)
{
    const lxb_dom_node_t *owner = css_style_sheet_owner_node(sheet);

    if (owner && owner->parent && owner->parent->type == LXB_DOM_NODE_TYPE_ELEMENT) return owner->parent;
    if (shadow_root_is(s->root)) return lxb_dom_interface_node(shadow_root_host(s->root));
    return NULL;
}

/* `sheet`'s location as an owned string, or NULL for an embedded sheet. */
static char *cas_location(JSContext *ctx, JSValueConst sheet)
{
    JSValue loc = css_style_sheet_location(ctx, sheet);
    const char *held = JS_IsString(loc) ? JS_ToCString(ctx, loc) : NULL;
    char *out = held != NULL ? reclaim_strdup(held) : NULL;

    CHECK(!JS_IsString(loc) || out != NULL, "cssom: OOM recording a sheet's location");
    if (held != NULL) JS_FreeCString(ctx, held);
    JS_FreeValue(ctx, loc);
    return out;
}

static void cas_push(CasBody *s, uint32_t si, CssRuleCascadeSheet view, const lxb_dom_node_t *implicit, char *location)
{
    if (s->n == s->cap) {
        uint32_t cap = s->cap ? s->cap * 2 : 8;
        CssAuthorSheet *grown = lexbor_realloc(s->v, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "cssom: OOM recording an applying sheet of the author origin");
        s->v = grown;
        s->cap = cap;
    }
    s->v[s->n].si = si;
    s->v[s->n].parse_units = 0;
    s->v[s->n].parse_price = 0;
    s->v[s->n].parse_paid = false;
    s->v[s->n].view = view;
    s->v[s->n].implicit_scope_root = implicit;
    s->v[s->n].location = location;
    s->v[s->n].len = strlen(view.text);
    s->v[s->n].digest = css_style_sheet_content_digest(CSS_SHEET_CONTENT_NONE, "emission", 0, view.text, s->v[s->n].len);
    s->n++;
}

/* `view`'s registrations moved onto the set's, after every earlier sheet's (document order across sheets). */
static void cas_take_registrations(CasBody *s, CssRuleCascadeSheet *view)
{
    uint32_t i;

    if (view->nregs == 0) return;
    if (s->nregs + view->nregs > s->regs_cap) {
        uint32_t cap = s->regs_cap ? s->regs_cap : 8;
        CssPropertyRegistrationEntry *grown;

        while (cap < s->nregs + view->nregs) cap *= 2;
        grown = lexbor_realloc(s->regs, (size_t)cap * sizeof *grown);
        CHECK(grown != NULL, "cssom: OOM recording the author origin's `@property` registrations");
        s->regs = grown;
        s->regs_cap = cap;
    }
    for (i = 0; i < view->nregs; i++) s->regs[s->nregs++] = view->regs[i];
    free(view->regs);
    view->regs = NULL;
    view->nregs = 0;
}

/* `view`'s `@keyframes` rules moved onto the set's, after every earlier sheet's. */
static void cas_take_keyframes(CasBody *s, CssRuleCascadeSheet *view)
{
    uint32_t i;

    if (view->nkeyframes == 0) return;
    if (s->nkeyframes + view->nkeyframes > s->keyframes_cap) {
        uint32_t cap = s->keyframes_cap ? s->keyframes_cap : 8;
        CssRuleKeyframes *grown;

        while (cap < s->nkeyframes + view->nkeyframes) cap *= 2;
        grown = lexbor_realloc(s->keyframes, (size_t)cap * sizeof *grown);
        CHECK(grown != NULL, "cssom: OOM recording the author origin's `@keyframes` rules");
        s->keyframes = grown;
        s->keyframes_cap = cap;
    }
    for (i = 0; i < view->nkeyframes; i++) s->keyframes[s->nkeyframes++] = view->keyframes[i];
    free(view->keyframes);
    view->keyframes = NULL;
    view->nkeyframes = 0;
}

/* `view`'s `@font-face` rules moved onto the set's, after every earlier sheet's. */
static void cas_take_font_faces(CasBody *s, CssRuleCascadeSheet *view)
{
    uint32_t i;

    if (view->nfont_faces == 0) return;
    if (s->nfont_faces + view->nfont_faces > s->font_faces_cap) {
        uint32_t cap = s->font_faces_cap ? s->font_faces_cap : 8;
        CssRuleFontFace *grown;

        while (cap < s->nfont_faces + view->nfont_faces) cap *= 2;
        grown = lexbor_realloc(s->font_faces, (size_t)cap * sizeof *grown);
        CHECK(grown != NULL, "cssom: OOM recording the author origin's `@font-face` rules");
        s->font_faces = grown;
        s->font_faces_cap = cap;
    }
    for (i = 0; i < view->nfont_faces; i++) s->font_faces[s->nfont_faces++] = view->font_faces[i];
    free(view->font_faces);
    view->font_faces = NULL;
    view->nfont_faces = 0;
}

/* `view`'s `@counter-style` rules moved onto the set's, after every earlier sheet's. */
static void cas_take_counter_styles(CasBody *s, CssRuleCascadeSheet *view)
{
    uint32_t i;

    if (view->ncounter_styles == 0) return;
    if (s->ncounter_styles + view->ncounter_styles > s->counter_styles_cap) {
        uint32_t cap = s->counter_styles_cap ? s->counter_styles_cap : 8;
        CssRuleCounterStyle *grown;

        while (cap < s->ncounter_styles + view->ncounter_styles) cap *= 2;
        grown = lexbor_realloc(s->counter_styles, (size_t)cap * sizeof *grown);
        CHECK(grown != NULL, "cssom: OOM recording the author origin's `@counter-style` rules");
        s->counter_styles = grown;
        s->counter_styles_cap = cap;
    }
    for (i = 0; i < view->ncounter_styles; i++) s->counter_styles[s->ncounter_styles++] = view->counter_styles[i];
    free(view->counter_styles);
    view->counter_styles = NULL;
    view->ncounter_styles = 0;
}

/* The sheets hang off the root's wrapper, which belongs to the realm whose record owns the document. */
static JSContext *cas_realm(const CssAuthorSheets *s)
{
    JSContext *ctx = document_realm_of(s->root);

    DCHECK(ctx != NULL,
           "the author origin was built for a root whose document has no realm record — CSSOM §6.2's sheet "
           "list lives on that document's root wrapper, so give the caller's document a record");
    return ctx;
}

CssAuthorSheets *css_author_sheets_open(lxb_dom_node_t *root)
{
    CssAuthorSheets *s;

    DCHECK(root != NULL && root->parent == NULL, "the author origin was built for a node that is not a root");
    s = lexbor_calloc(1, sizeof *s);
    CHECK(s != NULL, "cssom: OOM building the author origin's sheet set");
    s->root = root;
    return s;
}

static uint32_t cas_length(JSContext *ctx, JSValueConst sheets)
{
    uint32_t n = 0;

    if (JS_IsArray(sheets)) {
        JSValue len = JS_GetPropertyStr(ctx, sheets, "length");

        JS_ToUint32(ctx, &n, len);
        JS_FreeValue(ctx, len);
    }
    return n;
}

/* The content of `root`'s `ns` sheets and what else of them the emission reads, but for what an ask verifies (cas_holds);
   none where a sheet's content has no name. */
static CssSheetContent cas_key(JSContext *ctx, JSValueConst sheets, uint32_t ns)
{
    CssSheetContent key = css_style_sheet_content_digest(CSS_SHEET_CONTENT_NONE, "sheets", ns, NULL, 0);

    for (uint32_t k = 0; k < ns && css_sheet_content_named(&key); k++) {
        JSValue sheet = JS_GetPropertyUint32(ctx, sheets, k);
        CssSheetContent content = css_style_sheet_content(sheet);

        if (!css_sheet_content_named(&content)) {
            key = CSS_SHEET_CONTENT_NONE;
        } else {
            MediaQuerySet *media = css_style_sheet_media(ctx, sheet);
            char *text = media_query_serialize(media), *location = cas_location(ctx, sheet);

            CHECK(text != NULL, "cssom: OOM keying a sheet's media");
            key = css_style_sheet_content_digest(key, "sheet", k, (const char *)content.sha256, sizeof content.sha256);
            key = css_style_sheet_content_digest(key, location != NULL ? location : "",
                                                 css_style_sheet_disabled(sheet), text, strlen(text));
            free(text);
            free(location);
            media_query_free(media);
        }
        JS_FreeValue(ctx, sheet);
    }
    return key;
}

/* Whether `b`, made of sheets of the same content, is what `root`'s `ns` sheets emit here and now: they are in the enabled
   sets those were in, the media answers it read hold, and the scoping roots it has are this tree's. */
static bool cas_holds(JSContext *ctx, const CasBody *b, const lxb_dom_node_t *root, JSValueConst sheets, uint32_t ns)
{
    if (b->nsheets != ns || (b->scoped && b->root != root)) return false;
    for (uint32_t k = 0, v = 0; k < ns; k++) {
        JSValue sheet = JS_GetPropertyUint32(ctx, sheets, k);
        bool same = style_sheet_in_enabled_set(ctx, sheet) == b->in_set[k];

        while (v < b->n && b->v[v].si < k) v++;
        if (b->scoped && v < b->n && b->v[v].si == k)
            same = same && cas_implicit_scope_root(b, sheet) == b->v[v].implicit_scope_root;
        JS_FreeValue(ctx, sheet);
        if (!same) return false;
    }
    return media_query_memo_holds(b->media, ctx);
}

/* The kept body for `root`'s `ns` sheets in state `state`, or NULL with `*key` their content's. */
static CasBody *cas_kept(JSContext *ctx, const lxb_dom_node_t *root, JSValueConst sheets, uint32_t ns, uint64_t state,
                         CssSheetContent *key)
{
    uint32_t i;

    *key = CSS_SHEET_CONTENT_NONE;
    for (i = 0; i < CAS_KEPT && g_kept[i].b != NULL; i++)
        if (g_kept[i].root == root && g_kept[i].state == state && cas_holds(ctx, g_kept[i].b, root, sheets, ns))
            return g_kept[i].b;
    *key = cas_key(ctx, sheets, ns);
    for (i = 0; css_sheet_content_named(key) && i < CAS_KEPT && g_kept[i].b != NULL; i++)
        if (css_sheet_content_same(&g_kept[i].b->key, key) && cas_holds(ctx, g_kept[i].b, root, sheets, ns)) return g_kept[i].b;
    return NULL;
}

/* The build of `s`'s body from where the last run stopped, charged by the rules it visits; false when one was refused. */
static bool cas_build_run(JSContext *ctx, CssAuthorSheets *s, JSValueConst sheets, bool rests)
{
    CasBody *b = s->b;

    for (; s->at < b->nsheets; s->at++) {
        CssRuleCascadeSheet view = { 0 };
        CssRuleCascadeStep step;

        if (s->walk == NULL) {
            JSValue sheet = JS_GetPropertyUint32(ctx, sheets, s->at), rules;
            MediaQuerySet *media;
            bool applies;

            DCHECK(css_style_sheet_is(sheet),
                   "CSSOM §6.2's list holds something that is not a CSS style sheet — its add is the one thing "
                   "that ever puts one in");
            /* CSSOM §6.1's disabled flag, §6.2's style sheet sets, then HTML §4.2.4.1 "Processing the media attribute"'s outer gate; a
               conditional group rule inside the sheet is the emission's own question. */
            b->in_set[s->at] = style_sheet_in_enabled_set(ctx, sheet);
            media = css_style_sheet_media(ctx, sheet);
            applies = !css_style_sheet_disabled(sheet) && b->in_set[s->at] && media_query_matches_memo(b->media, media);
            media_query_free(media);
            if (!applies) {
                JS_FreeValue(ctx, sheet);
                continue;
            }
            rules = css_style_sheet_rules(ctx, sheet);
            s->walk = css_rule_cascade_walk_open(ctx, rules, b->order);
            JS_FreeValue(ctx, rules);
            JS_FreeValue(ctx, sheet);
        }
        step = css_rule_cascade_walk_run(ctx, s->walk, rests, b->media, &b->emits, &view);
        if (step == CSS_RULE_CASCADE_PARKED) return false;
        css_rule_cascade_walk_free(ctx, s->walk);
        s->walk = NULL;
        if (step == CSS_RULE_CASCADE_FAILED) continue;
        cas_take_registrations(b, &view);
        cas_take_keyframes(b, &view);
        cas_take_font_faces(b, &view);
        cas_take_counter_styles(b, &view);
        /* A sheet of `@layer a, b;` alone emits no rule and has already declared its layers. */
        if (view.text == NULL) { css_rule_cascade_sheet_free(&view); continue; }
        {
            JSValue sheet = JS_GetPropertyUint32(ctx, sheets, s->at);

            b->scoped = b->scoped || view.nscope_owned > 0;
            cas_push(b, s->at, view, cas_implicit_scope_root(b, sheet), cas_location(ctx, sheet));
            JS_FreeValue(ctx, sheet);
        }
    }
    css_layer_order_seal(b->order);
    return true;
}

static bool cas_build(JSContext *ctx, CssAuthorSheets *s, JSValueConst sheets, bool rests)
{
    const uint32_t before = s->b->emits;
    ThreadWorkSpan tw;
    bool done;

    thread_work_begin(&tw);
    done = cas_build_run(ctx, s, sheets, rests);
    thread_work_end(&tw, THREAD_WORK_SHEET_EMIT, s->b->emits - before);
    layout_cost_open_style(NULL, false);
    thread_work_charge(THREAD_WORK_SHEET_EMIT, s->b->emits - before);
    layout_cost_close_style(NULL);
    return done;
}

static CasBody *cas_body_new(JSContext *ctx, lxb_dom_node_t *root, uint32_t ns)
{
    CasBody *b = lexbor_calloc(1, sizeof *b);

    CHECK(b != NULL, "cssom: OOM building the author origin's sheet set");
    b->refs = 1;
    b->root = root;
    b->nsheets = ns;
    b->in_set = lexbor_calloc((size_t)ns + 1, sizeof *b->in_set);
    CHECK(b->in_set != NULL, "cssom: OOM recording which sheets of the author origin are in an enabled set");
    b->order = css_layer_order_create();
    b->media = media_query_memo_open(ctx);
    return b;
}

#if APICLIENT_DEV
/* A body served again is what a build would make now. Asked of each doubling count of the hits. */
static void cas_served_check(JSContext *ctx, const CasBody *b, lxb_dom_node_t *root, JSValueConst sheets)
{
    STATIC_INSTRUMENT static uint64_t g_hits;
    CssAuthorSheets again = { .root = root };

    g_hits++;
    if ((g_hits & (g_hits - 1)) != 0) return;
    again.b = cas_body_new(ctx, root, b->nsheets);
    if (!cas_build_run(ctx, &again, sheets, false)) DFAIL("an author origin built with no resting drive rested");
    DCHECKF(again.b->n == b->n && again.b->emits == b->emits && again.b->nregs == b->nregs &&
                again.b->nkeyframes == b->nkeyframes && again.b->nfont_faces == b->nfont_faces &&
                again.b->ncounter_styles == b->ncounter_styles,
            "an author origin was served from a kept one of %u sheets and %u rules, and a build now makes %u and %u: a write "
            "to a sheet, a rule or a list did not call css_cascade_sheets_written, or left the sheet the name of its content", b->n, b->emits, again.b->n,
            again.b->emits);
    for (uint32_t i = 0; i < b->n; i++)
        DCHECKF(css_sheet_content_same(&again.b->v[i].digest, &b->v[i].digest) &&
                    (!b->scoped || again.b->v[i].implicit_scope_root == b->v[i].implicit_scope_root),
                "sheet %u of an author origin served from a kept one emits other text or has another scoping root now", i);
    cas_body_unref(again.b);
}
#endif

bool css_author_sheets_run(CssAuthorSheets *s, bool rests)
{
    JSContext *ctx = cas_realm(s);
    JSValue sheets = style_sheet_list_of(ctx, s->root);
    uint32_t ns = cas_length(ctx, sheets);
    uint64_t state = 0, writes = 0;
    CssSheetContent key = CSS_SHEET_CONTENT_NONE;
    bool named = flow_running_sheets(&state, &writes) && ns > 0, done = true;

    DCHECK(!s->sealed, "the author origin's sheet set was built on after it was sealed");
    if (!s->begun) {
        CasBody *kept;

        s->begun = true;
        /* Which bodies are kept is other flows' history, so looking among them is no work of this path's. */
        thread_work_residency_begin();
        kept = named ? cas_kept(ctx, s->root, sheets, ns, state, &key) : NULL;
#if APICLIENT_DEV
        if (kept != NULL) cas_served_check(ctx, kept, s->root, sheets);
#endif
        thread_work_residency_end();
        if (kept == NULL) {
            s->b = cas_body_new(ctx, s->root, ns);
            s->b->key = key;
            s->building = true;
        } else {
            kept->refs++;
            s->b = kept;
        }
    }
    if (s->building) {
        /* The JS objects a build makes (a media query's asked value) are the shared body's, as its work is, so their births
           are on no path's clock and take no ordinal. */
        JS_FlowAnalysisBegin();
        done = cas_build(ctx, s, sheets, rests);
        JS_FlowAnalysisEnd();
        s->building = !done;
    }
    if (done && named) cas_keep(s->root, state, s->b);
    JS_FreeValue(ctx, sheets);
    s->sealed = done;
    return done;
}

/* What the emission of `s` costs the running path that it has not paid: nothing where it paid for these sheets under the
   same media answers in another job. */
static uint64_t cas_emission_owed(CssAuthorSheets *s)
{
    JSContext *ctx = cas_realm(s);
    const uint64_t answers = media_query_memo_digest(s->b->media);
    uint64_t state, writes, paid_writes, paid_answers;

    if (s->b->nsheets > 0 && flow_running_sheets(&state, &writes)) {
        if (style_sheet_list_paid(ctx, s->root, &paid_writes, &paid_answers) && paid_writes == writes &&
            paid_answers == answers)
            return 0;
        style_sheet_list_pay(ctx, s->root, writes, answers);
    }
    return thread_work_price(THREAD_WORK_SHEET_EMIT, s->b->emits);
}

void css_author_sheets_parse_cost(const CssAuthorSheets *s, uint32_t i, uint32_t units, uint64_t price)
{
    CssAuthorSheet *v = &s->b->v[i];

    DCHECK(s->sealed && i < s->b->n && units > 0, "a parse was priced of no sheet of a sealed set, or with no unit run");
    DCHECKF(v->parse_units == 0 || (v->parse_units == units && v->parse_price == price),
            "a sheet's text parsed in %u units for %llu, and before in %u for %llu: a path would pay by who parsed it", units,
            (unsigned long long)price, v->parse_units, (unsigned long long)v->parse_price);
    v->parse_units = units;
    v->parse_price = price;
}

uint64_t css_author_sheets_owed(CssAuthorSheets *s, bool parsed)
{
    uint64_t owed = 0;

    DCHECK(s->sealed, "a path pays for an author origin whose sheet set is still open");
    if (!s->settled) owed = cas_emission_owed(s);
    s->settled = true;
    if (!parsed || s->parses_settled) return owed;
    s->parses_settled = true;
    for (uint32_t i = 0; i < s->b->n; i++) {
        CssAuthorSheet *v = &s->b->v[i];
        const uint64_t name = css_sheet_content_short(&v->digest);

        if (v->len == 0) continue;
        DCHECK(v->parse_units > 0, "a path pays for a style matched under a sheet whose text was not parsed");
        if (flow_running_paid(FLOW_PAID_SHEET_UNITS, name, v->len) != 0) continue;
        flow_running_pay(FLOW_PAID_SHEET_UNITS, name, v->len, v->parse_units);
        owed += v->parse_price;
        if (v->parse_paid) METRIC_ADD(css_parse_units_replayed, v->parse_units);
        v->parse_paid = true;
    }
    return owed;
}

bool css_author_sheets_sealed(const CssAuthorSheets *s)
{
    DCHECK(s != NULL, "the author origin's sheet set's state was read through nothing");
    return s->sealed;
}

void css_author_sheets_free(CssAuthorSheets *s)
{
    DCHECK(s != NULL, "the author origin's sheet set was freed through nothing");
    if (s->walk != NULL) css_rule_cascade_walk_free(cas_realm(s), s->walk);
    if (s->b != NULL) cas_body_unref(s->b);
    free(s);
}

const lxb_dom_node_t *css_author_sheets_root(const CssAuthorSheets *s)
{
    DCHECK(s != NULL, "the author origin's root was read through no sheet set");
    return s->root;
}

CssLayerOrder *css_author_sheets_order(CssAuthorSheets *s)
{
    DCHECK(s != NULL && s->sealed, "the author origin's layer order was read through no sheet set or an open one");
    return s->b->order;
}

uint32_t css_author_sheets_count(const CssAuthorSheets *s)
{
    DCHECK(s != NULL && s->sealed, "the author origin's sheet count was read through no sheet set or an open one");
    return s->b->n;
}

bool css_author_sheets_container_queries(const CssAuthorSheets *s)
{
    uint32_t i;

    DCHECK(s != NULL && s->sealed, "the author origin's container queries were asked of no set or an open one");
    for (i = 0; i < s->b->n; i++)
        if (s->b->v[i].view.ncq_owned > 0) return true;
    return false;
}

bool css_author_sheets_registration(const CssAuthorSheets *s, const char *name, CssPropertyRegistration *out)
{
    uint32_t i;

    DCHECK(s != NULL && s->sealed && name != NULL && out != NULL,
           "a registration was read from no sheet set, an open one, for no name or with nowhere to put it");
    for (i = s->b->nregs; i-- > 0;) {
        const CssPropertyRegistrationEntry *x = &s->b->regs[i];

        if (strcmp(x->name, name) != 0) continue;
        out->syntax = reclaim_strdup(x->reg.syntax);
        out->inherits = x->reg.inherits;
        out->initial_value = x->reg.initial_value != NULL ? reclaim_strdup(x->reg.initial_value) : NULL;
        CHECK(out->syntax != NULL && (x->reg.initial_value == NULL || out->initial_value != NULL),
              "cssom: OOM copying a `@property` registration");
        return true;
    }
    return false;
}

const CssRuleKeyframes *css_author_sheets_keyframes(const CssAuthorSheets *s, const char *name)
{
    const CssRuleKeyframes *best = NULL;
    unsigned best_at = 0;
    uint32_t i;

    DCHECK(s != NULL && s->sealed && name != NULL, "a `@keyframes` name was asked of no sheet set or an open one");
    for (i = 0; i < s->b->nkeyframes; i++) {
        unsigned at;

        if (strcmp(s->b->keyframes[i].name, name) != 0) continue;
        at = css_layer_order_index(s->b->order, s->b->keyframes[i].layer);
        if (best != NULL && at < best_at) continue;
        best = &s->b->keyframes[i];
        best_at = at;
    }
    return best;
}

const CssAuthorSheet *css_author_sheets_at(const CssAuthorSheets *s, uint32_t i)
{
    DCHECKF(s != NULL && s->sealed && i < s->b->n, "the author origin's sheet %u was read from a set of %u that is "
            "absent or open", i, s && s->sealed ? s->b->n : 0);
    return &s->b->v[i];
}

const CssRuleFontFace *css_author_sheets_font_faces(const CssAuthorSheets *s, uint32_t *n)
{
    DCHECK(s != NULL && s->sealed && n != NULL,
           "the `@font-face` rules were asked of no sheet set, an open one, or with nowhere to put their count");
    *n = s->b->nfont_faces;
    return s->b->font_faces;
}

const CssRuleCounterStyle *css_author_sheets_counter_styles(const CssAuthorSheets *s, uint32_t *n)
{
    DCHECK(s != NULL && s->sealed && n != NULL,
           "the `@counter-style` rules were asked of no sheet set, an open one, or with nowhere to put their count");
    *n = s->b->ncounter_styles;
    return s->b->counter_styles;
}
