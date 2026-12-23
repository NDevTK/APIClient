/* A document's declarative refresh. See http_refresh.h. */
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/frame/navigable.h"
#include "core/frame/sandboxing.h"
#include "core/frame/session_history.h"
#include "core/frame/user_navigation_involvement.h"
#include "core/html/parse_url.h"
#include "core/loader/http_refresh.h"
#include "core/realm.h"
#include "core/timing/timer.h"
#include "solver/concolic.h"
#include "solver/dom_cow.h"

/* The realm's record: `url` is the refresh's address value, JS_NULL for no refresh; `delay` its seconds; `timer` §8.7's key
   while its wait runs, else 0; `turn` counts the refreshes held, which the wait's steps name theirs by. */
static JSClassID g_slot = JS_INVALID_CLASS_ID;
static int g_stepid = -1;

/* The longest wait, in seconds: Chromium's kMaxScheduledDelay, INT32_MAX milliseconds. */
#define REFRESH_MAX_DELAY 2147483

static JSValue refresh_record(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_slot);

    DCHECK(JS_IsObject(rec), "a realm's document was asked for its refresh with no record for one");
    return rec;
}

static int32_t record_int(JSContext *ctx, JSValueConst rec, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, rec, name);
    int32_t n = 0;

    DCHECK(JS_IsNumber(v), "a document's refresh record holds a field that is no number");
    JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

/* ---- parsing ------------------------------------------------------------------------------------------------- */

/* HTML's ASCII whitespace for an attribute, and Fetch's HTTP tab or space for a header. */
static bool refresh_space(char c, bool header)
{
    return c == ' ' || c == '\t' || (!header && (c == '\n' || c == '\f' || c == '\r'));
}

static bool strip_space(char c) { return c == ' ' || (c >= '\t' && c <= '\r'); }

/* The time in `s[0..n)`: digits, with a second full stop ending the number. -1 where it is none. */
static double refresh_time(const char *s, size_t n)
{
    double t = 0;
    int stops = 0;
    bool digit = false;
    size_t i;

    while (n && strip_space(s[0])) s++, n--;
    while (n && strip_space(s[n - 1])) n--;
    for (i = 0; i < n; i++) {
        if (s[i] == '.') { stops++; continue; }
        if (s[i] < '0' || s[i] > '9') return -1;
        if (stops < 2) digit = true;
        if (!stops) t = t * 10 + (s[i] - '0');
    }
    return digit ? t : -1;
}

/* The shared declarative refresh steps over the `n` bytes at `s`: the time, and where the URL stands in them, an empty range
   for none. False where no refresh is stated. */
static bool refresh_parse(const char *s, size_t n, bool header, double *delay, size_t *from, size_t *to)
{
    size_t i = 0, e = n, k;

    while (i < n && refresh_space(s[i], header)) i++;
    for (k = i; k < n && s[k] != ',' && s[k] != ';' && !refresh_space(s[k], header); k++) {}
    *delay = refresh_time(s + i, k - i);
    if (*delay < 0) return false;
    i = k;
    while (i < n && refresh_space(s[i], header)) i++;
    if (i < n && (s[i] == ',' || s[i] == ';')) i++;
    while (i < n && refresh_space(s[i], header)) i++;
    /* `url` counts only before an equals sign; otherwise the URL starts with it. */
    if (n - i >= 3 && !strncasecmp(s + i, "url", 3)) {
        for (k = i + 3; k < n && refresh_space(s[k], header); k++) {}
        if (k < n && s[k] == '=') {
            for (k++; k < n && refresh_space(s[k], header); k++) {}
            i = k;
        }
    }
    if (i < n && (s[i] == '"' || s[i] == '\'')) {
        char quote = s[i++];

        for (k = n; k > i && s[k - 1] != quote; k--) {}
        if (k > i) e = k - 1;
    }
    while (i < e && strip_space(s[i])) i++;
    while (e > i && strip_space(s[e - 1])) e--;
    *from = i;
    *to = e;
    return true;
}

/* ---- the refresh a document holds ----------------------------------------------------------------------------- */

void http_refresh_cancel(JSContext *ctx)
{
    JSValue rec = refresh_record(ctx);
    int32_t key = record_int(ctx, rec, "timer");

    if (key) {
        timer_cancel(ctx, key);
        JS_SetPropertyStr(ctx, rec, "timer", JS_NewInt32(ctx, 0));
    }
    JS_SetPropertyStr(ctx, rec, "url", JS_NULL);
    JS_SetPropertyStr(ctx, rec, "turn", JS_NewInt32(ctx, record_int(ctx, rec, "turn") + 1));
    JS_FreeValue(ctx, rec);
}

static bool refresh_held(JSContext *ctx, JSValueConst rec)
{
    JSValue url = JS_GetPropertyStr(ctx, rec, "url");
    bool held = !JS_IsNull(url);

    DCHECK(!held || JS_IsString(url) || concolic_is(url), "a document's refresh goes to neither an address nor an unknown");
    JS_FreeValue(ctx, url);
    return held;
}

void http_refresh_document_loaded(JSContext *ctx)
{
    JSValue rec = refresh_record(ctx);

    DCHECK(document_completely_loaded(ctx), "a refresh's wait began before its document had completely loaded");
    if (refresh_held(ctx, rec) && !record_int(ctx, rec, "timer")) {
        JSValue turn = JS_NewInt32(ctx, record_int(ctx, rec, "turn"));
        JSValue steps = JS_NewStepClosure(ctx, g_stepid, 0, 1, (JSValueConst *)&turn);
        JSValue ms = JS_NewFloat64(ctx, 1000.0 * record_int(ctx, rec, "delay"));

        CHECK(!JS_IsException(steps), "refresh: OOM scheduling a document's refresh");
        JS_SetPropertyStr(ctx, rec, "timer", JS_NewInt32(ctx, timer_after(ctx, ms, steps)));
        JS_FreeValue(ctx, ms);
        JS_FreeValue(ctx, steps);
    }
    JS_FreeValue(ctx, rec);
}

/* The document's refresh becomes one to `url` (consumed) after `delay` seconds, unless it holds a sooner one. */
static void refresh_schedule(JSContext *ctx, double delay, JSValue url)
{
    JSValue rec = refresh_record(ctx);
    bool sooner = refresh_held(ctx, rec) && record_int(ctx, rec, "delay") < delay;

    if (delay > REFRESH_MAX_DELAY || sooner) {
        JS_FreeValue(ctx, url);
        JS_FreeValue(ctx, rec);
        return;
    }
    http_refresh_cancel(ctx);
    JS_SetPropertyStr(ctx, rec, "url", url);
    JS_SetPropertyStr(ctx, rec, "delay", JS_NewInt32(ctx, (int32_t)delay));
    JS_FreeValue(ctx, rec);
    if (document_completely_loaded(ctx)) http_refresh_document_loaded(ctx);
}

static bool is_javascript_url(const char *serialized)
{
    return strncmp(serialized, "javascript:", sizeof "javascript:" - 1) == 0;
}

/* The steps for the known bytes `s`. `input` is the unknown they are the example of, or the known beginning of where it has
   none (`open`), else JS_UNDEFINED.
   Named residual. Not covered: an unknown that decides the time, or anything before the URL, whose example alone is read, and
   none at all without one. Next diff builds: the parse asked of the unknown's string domain. Absence shows as: a page whose
   refresh is taken whole from its address having no refresh. */
static void refresh_declare(JSContext *ctx, const char *s, size_t n, JSValueConst input, bool open, bool header)
{
    double delay = 0;
    size_t from = 0, to = 0;
    char *url;

    if (!refresh_parse(s, n, header, &delay, &from, &to)) return;
    if (open) {
        /* The unknown follows the known beginning, so the URL starts at the last byte of it at the latest. A quote before the
           URL would end it where the unknown's own text does, which is not known. */
        refresh_schedule(ctx, delay, concolic_slice(ctx, input, concolic_utf8_units(s, from), UINT32_MAX, JS_UNDEFINED));
        return;
    }
    if (from == to && !concolic_is(input)) {
        JSValue here = JS_NewString(ctx, document_url(ctx));

        CHECK(!JS_IsException(here), "refresh: OOM spelling a document's address");
        refresh_schedule(ctx, delay, here);
        return;
    }
    url = html_encoding_parse_and_serialize_url(ctx, s + from, to - from);
    if (url && !is_javascript_url(url)) {
        JSValue v;

        if (concolic_is(input)) {
            JSValue part = JS_NewStringLen(ctx, s + from, to - from);

            CHECK(!JS_IsException(part), "refresh: OOM spelling a refresh's URL");
            part = concolic_slice(ctx, input, concolic_utf8_units(s, from), concolic_utf8_units(s, to), part);

            v = concolic_is(part) ? html_encoding_parse_unknown_url(ctx, part) : JS_NewString(ctx, url);
            JS_FreeValue(ctx, part);
        } else {
            v = JS_NewString(ctx, url);
        }
        CHECK(!JS_IsException(v), "refresh: OOM spelling a refresh's address");
        refresh_schedule(ctx, delay, v);
    }
    free(url);
}

void http_refresh_meta_changed(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    const lxb_char_t *equiv, *content;
    size_t equiv_n = 0, content_n = 0;
    JSValueConst unknown;
    JSContext *ctx;

    DCHECK(el != NULL, "§4.2.5.3's refresh steps ran for no element");
    if (n->local_name != LXB_TAG_META || n->ns != LXB_NS_HTML) return;
    if (node_root(n)->type != LXB_DOM_NODE_TYPE_DOCUMENT) return;
    equiv = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"http-equiv", 10, &equiv_n);
    if (!equiv || equiv_n != 7 || strncasecmp((const char *)equiv, "refresh", 7) != 0) return;
    ctx = document_realm_of(n);
    /* A document with no navigable has nothing to refresh. */
    if (!ctx || n->owner_document != document_associated(ctx)) return;
    if (document_active_sandbox_flags(ctx) & SANDBOX_AUTOMATIC_FEATURES) return;
    unknown = dom_cow_attr_taint(el, "content");
    if (concolic_is(unknown)) {
        JSValue text = concolic_example_string(ctx, unknown);
        const char *s;
        bool open = JS_IsUndefined(text);
        uint64_t tail[2];
        size_t len = 0;
        int wide;

        if (open && !concolic_string_domain(ctx, unknown, &text, tail, &wide)) return;
        s = JS_ToCStringLen(ctx, &len, text);
        CHECK(s != NULL, "refresh: OOM reading a <meta>'s content");
        refresh_declare(ctx, s, len, unknown, open, /*header*/ false);
        JS_FreeCString(ctx, s);
        JS_FreeValue(ctx, text);
        return;
    }
    content = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"content", 7, &content_n);
    if (!content || content_n == 0) return;
    refresh_declare(ctx, (const char *)content, content_n, JS_UNDEFINED, false, /*header*/ false);
}

void http_refresh_response(JSContext *ctx, const HeaderList *headers)
{
    /* Two fields are one value, joined, as Chrome reads them. */
    char *value = headers ? header_list_get(headers, "refresh") : NULL, *text;
    size_t n, i, k = 0;

    if (!value) return;
    /* The isomorphic decoding, each byte a code point. */
    n = strlen(value);
    text = malloc(2 * n + 1);
    CHECK(text != NULL, "refresh: OOM decoding a Refresh header");
    for (i = 0; i < n; i++) {
        unsigned char c = (unsigned char)value[i];

        if (c < 0x80) { text[k++] = (char)c; continue; }
        text[k++] = (char)(0xC0 | c >> 6);
        text[k++] = (char)(0x80 | (c & 0x3F));
    }
    refresh_declare(ctx, text, k, JS_UNDEFINED, false, /*header*/ true);
    free(text);
    free(value);
}

/* ---- the refresh come due -------------------------------------------------------------------------------------- */

#define REFRESH_STAGES(X)                                                                                               \
    X(REFRESH_TAKE,     "HTML §4.2.5.3 the refresh has come due: its address, an unknown's holes proposed first")        \
    X(REFRESH_FRAGMENT, "HTML §7.4.2.3.3 navigate to a fragment")                                                        \
    X(REFRESH_RELOAD,   "HTML §7.4.3 reload, for the document's own address")                                            \
    X(REFRESH_NAVIGATE, "HTML §7.4.2.2 navigate, its navigate event and then the load")
enum { REFRESH_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const refresh_steps[] = { REFRESH_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;   /* first — the driver writes the def and the operand bounds through it */
    uint8_t started;
    unsigned proposed;
    int32_t delay;
    JSValue url;     /* the refresh's address value (owned) */
    SessionHistoryFragmentNav frag;
    NavigableReloadWork reload;
    NavigableNavigateWork nav;
} RefreshRun;

static void refresh_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    RefreshRun *s = st;

    if (!s->started) return;   /* the zeroed state owns nothing before its first step */
    v->val(ctx, &s->url);
    session_history_fragment_nav_visit(ctx, &s->frag, v);
    navigable_reload_visit(ctx, &s->reload, v);
    navigable_navigate_visit(ctx, &s->nav, v);
}

/* Whether the serialized `a` and `b` are one URL once their fragments are left out. */
static bool same_without_fragment(const char *a, const char *b)
{
    size_t n = strcspn(a, "#");

    return strcspn(b, "#") == n && !memcmp(a, b, n);
}

static int refresh_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    RefreshRun *s = st;
    JSValue r = JS_UNDEFINED;
    int rc;

    STEP_DISPATCH(REFRESH_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(REFRESH_TAKE);
    {
        const char *addr = NULL, *here = document_url(ctx);
        NavigationComputed computed = NAVIGATION_COMPUTED_NONE;
        bool known, owed;

        JS_FreeValue(ctx, cb_result);
        if (!s->started) {
            JSValue rec = refresh_record(ctx);

            /* Dropped between the end of its wait and this task. */
            if (record_int(ctx, rec, "turn") != JS_VALUE_GET_INT(JS_StepClosureData(&s->hdr, 0))) {
                JS_FreeValue(ctx, rec);
                return JS_STEP_DONE;
            }
            DCHECK(refresh_held(ctx, rec), "a refresh came due whose document holds none under its turn");
            s->started = 1;
            s->url = JS_GetPropertyStr(ctx, rec, "url");
            s->delay = record_int(ctx, rec, "delay");
            session_history_fragment_nav_start(&s->frag);
            navigable_reload_start(&s->reload);
            navigable_navigate_start(&s->nav);
            JS_SetPropertyStr(ctx, rec, "url", JS_NULL);
            JS_SetPropertyStr(ctx, rec, "timer", JS_NewInt32(ctx, 0));
            JS_FreeValue(ctx, rec);
        }
        if (document_address_propose(s->url, &s->proposed)) return JS_STEP_YIELD;
        known = !concolic_is(s->url);
        if (!known && !concolic_example_present(s->url)) {
            /* Stated with no example, so not parsed then. */
            JSValue a = concolic_rederive(ctx, s->url);

            JS_FreeValue(ctx, s->url);
            s->url = html_encoding_parse_unknown_url(ctx, a);
            JS_FreeValue(ctx, a);
        }
        if (!document_address_unstated(ctx, s->url)) {
            addr = document_address_example(ctx, s->url);
            if (is_javascript_url(addr)) {
                JS_FreeCString(ctx, addr);
                return JS_STEP_DONE;
            }
        }
        if (!known) computed.url = s->url;
        if (addr && session_history_is_fragment_navigation(ctx, addr)) {
            session_history_fragment_nav_begin(ctx, &s->frag, s->url, /*url_nav*/ 0, navigable_history_handling(ctx, addr, "auto"),
                                               USER_NAVIGATION_INVOLVEMENT_NONE, /*source_element*/ JS_NULL);
            JS_FreeCString(ctx, addr);
            STEP_GOTO(s->hdr.stage, REFRESH_FRAGMENT, NULL);
            return JS_STEP_YIELD;
        }
        if (known && !strcmp(addr, here)) {
            JS_FreeCString(ctx, addr);
            navigable_reload_begin(ctx, &s->reload);
            STEP_GOTO(s->hdr.stage, REFRESH_RELOAD, NULL);
            return JS_STEP_YIELD;
        }
        owed = navigable_navigate_computed_begin(ctx, &s->nav, document_window_proxy(ctx), addr, &computed,
                                                 /*documentResource*/ NULL, /*post*/ NULL, "",
                                                 s->delay <= 1 || (addr && same_without_fragment(addr, here)) ? "replace" : "auto",
                                                 USER_NAVIGATION_INVOLVEMENT_NONE, /*source_element*/ JS_NULL,
                                                 /*form_data_entry_list*/ JS_NULL, /*exceptionsEnabled*/ false, &r);
        if (addr) JS_FreeCString(ctx, addr);
        if (owed) {
            STEP_GOTO(s->hdr.stage, REFRESH_NAVIGATE, NULL);
            return JS_STEP_YIELD;
        }
        DCHECK(!JS_IsException(r) && !JS_IsUndefined(r), "a refresh to an address its declaration parsed was refused as one "
                                                         "that does not parse, or threw");
        JS_FreeValue(ctx, r);
        return JS_STEP_DONE;
    }

    STEP_ARM(REFRESH_FRAGMENT);
    rc = session_history_fragment_nav_run(ctx, &s->hdr, &s->frag, cb_result, out_cb, out_argc);
    return rc != 0 ? rc : JS_STEP_DONE;

    STEP_ARM(REFRESH_RELOAD);
    rc = navigable_reload_run(ctx, &s->reload, cb_result, out_cb, out_argc);
    return rc != 0 ? rc : JS_STEP_DONE;

    STEP_ARM(REFRESH_NAVIGATE);
    rc = navigable_navigate_run(ctx, &s->hdr, &s->nav, cb_result, out_cb, out_argc, &r);
    if (rc != 0) return rc;
    JS_FreeValue(ctx, r);
    return JS_STEP_DONE;
}

static const JSTrampStepDef refresh_def = {
    sizeof(RefreshRun), refresh_step, NULL, 0, .visit = refresh_visit,
    .algorithm = "HTML §4.2.5.3 shared declarative refresh steps, the refresh come due",
    .steps = refresh_steps,
    .host_steps = 1   /* minted only as the callee of http_refresh_document_loaded's timer */
};

/* ---- declaration and install ------------------------------------------------------------------------------------ */

void http_refresh_init(JSContext *ctx)
{
    DCHECK(g_stepid < 0, "the refresh's machine was declared twice in one agent");
    g_slot = realm_value_declare(ctx, "HTML §4.2.5.3 the Document's declarative refresh");
    agent_state_realm_slot("document", &g_slot, "HTML §4.2.5.3 the Document's declarative refresh");
    g_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &refresh_def);
}

void http_refresh_install_document(JSContext *ctx)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);

    CHECK(!JS_IsException(rec), "refresh: this realm's record could not be allocated");
    JS_SetPropertyStr(ctx, rec, "url", JS_NULL);
    JS_SetPropertyStr(ctx, rec, "delay", JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, rec, "timer", JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, rec, "turn", JS_NewInt32(ctx, 0));
    realm_value_set(ctx, g_slot, rec);
}

void http_refresh_free(void)
{
    DCHECK(g_stepid >= 0, "the refresh's machine was released in an agent that never declared it");
    g_stepid = -1;
    agent_state_reached("document");
}
