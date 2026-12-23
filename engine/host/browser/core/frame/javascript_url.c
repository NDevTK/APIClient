/* HTML §7.4.2.3.2 The javascript: URL special case, with the two checks a policy makes of such a navigation: CSP
   §4.2.4's inline check of the type "navigation" and Trusted Types §4.2.1.1's require-trusted-types-for
   Pre-Navigation check. See javascript_url.h.

   Chrome 159.0.8154.112 is followed where it differs from the two specifications. It asks CSP of the document that
   navigates, at the navigate, and of the target's document when the task runs, so a policy added in between counts;
   the specification asks the first alone. A hash is taken over the whole URL, percent-decoded, where §4.2.4 gives
   the serialized URL. Trusted Types are asked in the target's realm in the task, over the decoded script source,
   and what the default policy returns runs as it is, where §4.2.1.1 asks the request's client over the encoded
   source and decodes the answer again. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/encoding/encoding.h"
#include "core/frame/javascript_url.h"
#include "core/frame/policy_container.h"
#include "core/frame/session_history.h"
#include "core/frame/window_proxy.h"
#include "core/html/html_iframe.h"
#include "core/html/trusted_types.h"
#include "core/url/url.h"
#include "solver/concolic.h"
#include "solver/engine.h"

static const char SCHEME[] = "javascript:";
#define SCHEME_N (sizeof SCHEME - 1)

/* The UTF-8 of `n` bytes read as code points. Owned. */
static char *jsu_isomorphic_decode(const char *p, size_t n, size_t *out_n)
{
    char *out = lexbor_malloc(2 * n + 1);
    size_t i, w = 0;

    CHECK(out != NULL, "javascript: URL: OOM decoding a script source");
    for (i = 0; i < n; i++) {
        unsigned char c = (unsigned char)p[i];

        if (c < 0x80) {
            out[w++] = (char)c;
        } else {
            out[w++] = (char)(0xC0 | (c >> 6));
            out[w++] = (char)(0x80 | (c & 0x3F));
        }
    }
    out[w] = 0;
    *out_n = w;
    return out;
}

/* Step 3 is "the UTF-8 decoding of the percent-decoding of encodedScriptSource". Chrome 159 keeps a leading U+FEFF,
   and reads bytes that are not well-formed UTF-8 as code points: `%FF%41` is U+00FF U+0041, where the step gives
   U+FFFD. */
char *javascript_url_script_source(const char *url, size_t *out_n)
{
    size_t n = 0;
    char *raw, *out;

    DCHECK(url != NULL && strncmp(url, SCHEME, SCHEME_N) == 0,
           "evaluate a javascript: URL was handed a URL of another scheme — its caller parsed it");
    raw = url_percent_decode(url + SCHEME_N, strlen(url + SCHEME_N), &n);
    if (encoding_is_scalar_value_string(raw, n)) {
        *out_n = n;
        return raw;
    }
    out = jsu_isomorphic_decode(raw, n, out_n);
    free(raw);
    return out;
}

/* The source of the inline check, whose hash is over the scheme and the decoded script source. Owned. */
static char *jsu_decoded_url(const char *source, size_t n, size_t *out_n)
{
    char *out = lexbor_malloc(SCHEME_N + n + 1);

    CHECK(out != NULL, "javascript: URL: OOM composing the source of its inline check");
    memcpy(out, SCHEME, SCHEME_N);
    memcpy(out + SCHEME_N, source, n);
    out[SCHEME_N + n] = 0;
    *out_n = SCHEME_N + n;
    return out;
}

/* CSP §4.2.4's inline check in `ctx`'s document. `element` is what a violation is reported at, or NULL. */
static bool jsu_policy_allows(JSContext *ctx, const lxb_dom_element_t *element, const char *source, size_t n)
{
    size_t url_n = 0;
    char *url = jsu_decoded_url(source, n, &url_n);
    bool allowed = policy_allows_inline(csp_reporter(ctx), document_policy(ctx), CSP_INLINE_NAVIGATION, element,
                                        /*nonce*/ "", url, url_n);

    free(url);
    return allowed;
}

/* Named residual. Not covered: navigate to a javascript: URL's steps 2-3, the ongoing navigation, and its step 4
   asked when the task runs, against the initiator origin snapshot. Next diff builds: the navigation ID and that
   snapshot on the task's row. Absence shows as: a load begun before a `javascript:` navigation of the same navigable
   commits after it, or a document.domain write between the two decides nothing. */
void javascript_url_navigate(JSContext *source, JSValueConst proxy, const char *url, bool initial_insertion)
{
    JSValue container;
    char *src;
    size_t n = 0;
    bool allowed;

    /* Step 4. */
    if (!window_proxy_same_origin_domain_of(source, proxy)) return;
    /* Chrome reports a frame's refused navigation at the frame's element. */
    container = window_proxy_container(source, proxy);
    src = javascript_url_script_source(url, &n);
    allowed = jsu_policy_allows(source, JS_IsObject(container) ? lxb_dom_interface_element(node_of(container)) : NULL,
                                src, n);
    free(src);
    JS_FreeValue(source, container);
    /* A refusal here returns from the navigate, so no null arm runs and a frame fires no `load`. */
    if (!allowed) return;
    /* The task is queued for the target's active document by the proxy's record, never by a realm: a navigable
       nothing has read through yet holds its initial about:blank with no realm built, and the task materializes it,
       not this navigate, which can run inside another document's parse (§4.8.5's post-connection steps). */
    engine_queue_javascript_url(window_proxy_doc(proxy), url, strlen(url), initial_insertion);
}

bool javascript_url_is_string(JSContext *ctx, JSValueConst completion)
{
    JSValue ex;
    bool string;

    if (!concolic_is(completion)) return JS_IsString(completion);
    ex = concolic_example(ctx, completion);
    string = JS_IsString(ex);
    JS_FreeValue(ctx, ex);
    return string;
}

/* ---- the task's checks ------------------------------------------------------------------------------------- */

#define JSU_STAGES(X)                                                                                         \
    X(JSU_INLINE,  "CSP §4.2.4 Should navigation request of type be blocked by Content Security Policy? — the " \
                   "inline check of a javascript: URL in the target's document")                              \
    X(JSU_TRUSTED, "Trusted Types §4.2.1.1 require-trusted-types-for Pre-Navigation check — process value with " \
                   "a default policy, whose createScript is the page's code")
enum { JSU_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const JSU_STEPS[] = { JSU_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr                hdr;      /* first: the driver writes the def and the operand bounds through it */
    uint8_t                  started;
    JSValue                  source;   /* the script source as the check stands: a String, or null once refused */
    TrustedTypesCompliantRun tt;
} JavascriptUrlCheck;

static void jsu_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JavascriptUrlCheck *s = st;

    if (!s->started) return;   /* the block is zeroed, and a zeroed JSValue is not JS_UNDEFINED */
    v->val(ctx, &s->source);
    trusted_types_compliant_run_visit(ctx, &s->tt, v);
}

static JSValue jsu_fini(JSContext *ctx, void *st, bool take_result)
{
    JavascriptUrlCheck *s = st;

    return take_result ? JS_DupValue(ctx, s->source) : JS_UNDEFINED;
}

static int jsu_refuse(JSContext *ctx, JavascriptUrlCheck *s)
{
    JS_FreeValue(ctx, s->source);
    s->source = JS_NULL;
    return JS_STEP_DONE;
}

/* Steps 5-7 over what the default policy returned: "Let newURL be the result of running the URL parser on
   urlString. If the parser returns a failure, return "Blocked"", which Chrome reports as a violation, and a
   report-only policy lets the source as given run. Consumes `converted`. */
static int jsu_take_converted(JSContext *ctx, JavascriptUrlCheck *s, JSValue converted)
{
    UrlRecord rec;
    const char *text;
    char *url;
    size_t n = 0, url_n = 0;
    bool parsed;

    if (concolic_is(converted)) {
        JSValue ex = concolic_example_string(ctx, converted);

        JS_FreeValue(ctx, converted);
        converted = ex;
        /* An unknown with no example gives no program to run; the @S search supplies one. */
        if (!JS_IsString(converted)) {
            JS_FreeValue(ctx, converted);
            return jsu_refuse(ctx, s);
        }
    }
    text = JS_ToCStringLen(ctx, &n, converted);
    CHECK(text != NULL, "javascript: URL: OOM reading what the default policy returned");
    url = jsu_decoded_url(text, n, &url_n);
    JS_FreeCString(ctx, text);
    url_record_init(&rec);
    parsed = url_parse(&rec, url, url_n, NULL);
    url_record_free(&rec);
    free(url);
    if (parsed) {
        JS_FreeValue(ctx, s->source);
        s->source = converted;
        return JS_STEP_DONE;
    }
    JS_FreeValue(ctx, converted);
    if (trusted_types_sink_mismatch_blocked(ctx, TRUSTED_TYPE_SCRIPT, TRUSTED_TYPES_NAVIGATION_SINK, s->source))
        return jsu_refuse(ctx, s);
    return JS_STEP_DONE;
}

static int jsu_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JavascriptUrlCheck *s = st;
    JSValue out;
    int r;

    STEP_DISPATCH(JSU_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(JSU_INLINE);
    {
        const char *url;
        char *src;
        size_t n = 0;
        bool allowed;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        trusted_types_compliant_run_init(&s->tt);
        s->source = JS_UNDEFINED;
        s->started = 1;
        url = JS_ToCString(ctx, step_arg(&s->hdr, 0));
        CHECK(url != NULL, "javascript: URL: OOM reading the navigation's URL");
        src = javascript_url_script_source(url, &n);
        JS_FreeCString(ctx, url);
        s->source = JS_NewStringLen(ctx, src, n);
        CHECK(!JS_IsException(s->source), "javascript: URL: OOM holding its script source");
        allowed = jsu_policy_allows(ctx, NULL, src, n);
        free(src);
        if (!allowed) return jsu_refuse(ctx, s);
        /* Chrome's createScript of a default policy that has none throws, and the navigation swallows the throw:
           nothing runs and nothing is reported, under a report-only policy too. */
        if (trusted_types_required(ctx, TRUSTED_TYPE_SCRIPT, /*include_report_only*/ true) &&
            trusted_types_default_policy_lacks(ctx, TRUSTED_TYPE_SCRIPT))
            return jsu_refuse(ctx, s);
        STEP_GOTO(s->hdr.stage, JSU_TRUSTED, &s->tt.phase, NULL);
    }

    STEP_ARM(JSU_TRUSTED);
        r = trusted_types_compliant_string_run(ctx, &s->hdr, &s->tt, TRUSTED_TYPE_SCRIPT, s->source,
                                               TRUSTED_TYPES_NAVIGATION_SINK, cb_result, &out, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) {
            /* Step 4: a throw is "Blocked". No script receives it, and Chrome reports none. */
            JS_FreeValue(ctx, JS_GetException(ctx));
            return jsu_refuse(ctx, s);
        }
        return jsu_take_converted(ctx, s, out);
}

static const JSTrampStepDef jsu_def = {
    sizeof(JavascriptUrlCheck), jsu_step, jsu_fini, 0, .catches_abrupt = 1, .visit = jsu_visit,
    .algorithm = "HTML §7.4.2.3.2 The javascript: URL special case — the checks of the task that evaluates one",
    .steps = JSU_STEPS
};

static int g_jsu_stepid = -1;

void javascript_url_init(JSContext *ctx)
{
    DCHECK(g_jsu_stepid < 0, "javascript_url_init ran twice in one agent");
    g_jsu_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &jsu_def);
    CHECK(g_jsu_stepid >= 0, "the javascript: URL checks could not be registered with this runtime");
    agent_state_id("javascript_url", &g_jsu_stepid, "HTML §7.4.2.3.2's checks machine");
}

void javascript_url_free(JSRuntime *rt)
{
    (void)rt;
    agent_state_undo("javascript_url");
}

JSValue *javascript_url_check_flow(JSContext *target, const char *url, size_t url_n)
{
    JSValue fn, arg, *base;

    DCHECK(g_jsu_stepid >= 0, "a javascript: URL's task ran before javascript_url_init registered its checks");
    fn = JS_NewCFunction2(target, NULL, "navigateToAJavascriptURL", 1, JS_CFUNC_step, g_jsu_stepid);
    arg = JS_NewStringLen(target, url, url_n);
    CHECK(!JS_IsException(fn) && !JS_IsException(arg), "a javascript: URL's checks could not be allocated");
    base = JS_FlowNewCall(target, fn, JS_UNDEFINED, 1, (JSValueConst *)&arg, true);
    JS_FreeValue(target, arg);
    JS_FreeValue(target, fn);
    CHECK(base != NULL, "a javascript: URL's checks could not be framed");
    return base;
}

/* "Let container be targetNavigable's container. If initialInsertion is true, container is non-null, and
   targetNavigable's active document's is initial about:blank is true: if container is an iframe element, then run
   the iframe load event steps given container." */
void javascript_url_null_document(JSContext *target)
{
    JSValue container = window_proxy_container(target, document_window_proxy(target));
    JSContext *cctx;

    if (JS_IsObject(container) && session_history_is_initial_about_blank(target) &&
        frame_owner_element_is(node_of(container))) {
        cctx = document_realm_of(node_of(container));
        DCHECK(cctx != NULL, "an iframe holding a navigable is in a document with no realm");
        iframe_run_load_event_steps(cctx, container);
    }
    JS_FreeValue(target, container);
}
