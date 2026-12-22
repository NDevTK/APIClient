/* CSP §2.4 Violations, §5.2 Obtain the blockedURI of a violation's resource, §5.4 Strip URL for use in reports
   and §5.5 Report a violation. A violation is created and reported in one call, so none is held by a caller. */

/* Named residual. Not covered: §5.5's `report-uri` and `report-to` arms. Next diff builds: §5.3's deprecated
   serialization and Reporting's queue, composed here and stated as a request with its provenance, which the
   trusted zone decides (SECURITY.md). Absence shows as: no `application/csp-report` POST for a document whose
   policy names a `report-uri`. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/static_guard.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event_target.h"
#include "core/events/security_policy_violation_event.h"
#include "core/frame/csp_directive_list.h"
#include "core/frame/csp_source_list.h"
#include "core/frame/csp_violation.h"
#include "core/realm.h"
#include "core/url/origin.h"
#include "core/url/url.h"
#include <lexbor/core/base.h>   /* the engine's allocator */

CspReporter csp_reporter(JSContext *ctx)
{
    CspReporter r;

    DCHECK(ctx != NULL,
           "a CSP reporter was built with no realm. CSP §2.4.1 reads the GLOBAL OBJECT's url and §5.5 fires "
           "at that global's associated Document, so there is no reporting to be done without one — a caller "
           "running the decision outside any global object says so with csp_reporter_none, which is a "
           "different claim about a named algorithm and reads as one");
    r.ctx = ctx;
    r.stated = true;
    return r;
}

CspReporter csp_reporter_none(void)
{
    CspReporter r;

    r.ctx = NULL;
    r.stated = true;
    return r;
}

/* §5.4, over a copy. Returns an owned string, or NULL when an allocation fails.

   Step 2 says that the fragment becomes the empty string, which the URL serializer would write as a "#" at the
   end. It is set to null here, as Referrer Policy §8.4 Strip url for use as a referrer does. Chrome writes no
   "#" either. */
static char *csp_strip_url_for_reports(const UrlRecord *url)
{
    UrlRecord stripped;
    char *out;

    DCHECK(url != NULL && url->scheme != NULL,
           "CSP §5.4 was run over a URL with no scheme — §4.1's URL record gives every URL one, so a record "
           "without it is zero-filled rather than parsed");
    /* Step 1: of a `data:` or `blob:` URL, whose text is the content, a report says the scheme only. Chrome
       159.0.8154.112 reports a socket's address whole. */
    if (!url_scheme_is_http_s(url->scheme) && strcmp(url->scheme, "ws") && strcmp(url->scheme, "wss")) {
        out = lexbor_malloc(strlen(url->scheme) + 1);
        if (out) strcpy(out, url->scheme);
        return out;
    }
    url_record_init(&stripped);
    if (!url_record_copy(&stripped, url)) {
        url_record_free(&stripped);
        return NULL;
    }
    free(stripped.fragment);                    /* step 2 */
    stripped.fragment = NULL;
    free(stripped.username);                    /* step 3 */
    stripped.username = lexbor_malloc(1);
    if (stripped.username) stripped.username[0] = 0;
    free(stripped.password);                    /* step 4 */
    stripped.password = lexbor_malloc(1);
    if (stripped.password) stripped.password[0] = 0;
    /* Step 5. The fragment is null by now, so it is no sign of a failed allocation. */
    out = (stripped.username && stripped.password)
              ? url_serialize(&stripped, /*exclude_fragment*/ false)
              : NULL;
    url_record_free(&stripped);
    return out;
}

/* §5.4 over a serialized URL. Returns an owned string, never NULL: "" for bytes that are no URL. */
static char *csp_strip_serialized_url(const char *url)
{
    UrlRecord rec;
    char *out = NULL;

    url_record_init(&rec);
    if (url && url_parse(&rec, url, strlen(url), NULL))
        out = csp_strip_url_for_reports(&rec);
    url_record_free(&rec);
    if (!out) {
        out = lexbor_malloc(1);
        CHECK(out != NULL, "CSP §5.4's result could not be allocated");
        out[0] = 0;
    }
    return out;
}

/* §5.2 for a resource that is one of §2.4's strings, in the order of CspResourceKind. */
static const char *csp_resource_string(CspResourceKind kind)
{
    static const char *const STRINGS[CSP_RESOURCE_COUNT] = {
        "inline", "eval", "wasm-eval", "trusted-types-policy", "trusted-types-sink",
    };

    DCHECK((int)kind >= 0 && kind < CSP_RESOURCE_COUNT && STRINGS[kind] != NULL,
           "a violation's resource is outside CSP §2.4's domain");
    return STRINGS[kind];
}

/* §5.2 for a resource that is a URL, as a report on `ctx`'s global spells it. A framed document's address is
   another origin's to know, so Chrome 159.0.8154.112 gives a `frame-src` violation the origin of a cross-origin
   address alone, and "" for an opaque one, where §5.2 gives the URL. Owned, never NULL. */
static char *csp_blocked_url(const char *effective_directive, const char *url)
{
    UrlRecord rec;
    char *origin = NULL;

    if (strcmp(effective_directive, "frame-src")) return csp_strip_serialized_url(url);
    url_record_init(&rec);
    if (url_parse(&rec, url, strlen(url), NULL)) {
        origin = origin_serialize_of_url(&rec);
        CHECK(origin != NULL, "CSP §5.2's result could not be allocated");
    }
    url_record_free(&rec);
    if (origin == NULL || !strcmp(origin, origin_serialized(origin_agent()))) {
        free(origin);
        return csp_strip_serialized_url(url);
    }
    if (!strcmp(origin, "null")) origin[0] = 0;
    return origin;
}

/* The byte length of the first 40 characters of `source`, by counting UTF-8 lead bytes. */
#define CSP_SAMPLE_CHARS 40

static size_t csp_sample_bytes(const char *source, size_t source_len)
{
    size_t i = 0, chars = 0;

    while (i < source_len && chars < CSP_SAMPLE_CHARS) {
        i++;
        while (i < source_len && ((unsigned char)source[i] & 0xC0) == 0x80) i++;
        chars++;
    }
    return i;
}

/* §5.5's target, owned: a worker's global itself; the element if its shadow-including root is the global's
   associated Document, and otherwise that Document. The node document would not do, since a detached element has
   one too. */
static JSValue csp_violation_target(JSContext *ctx, JSValueConst element)
{
    JSValueConst doc;

    if (realm_global_is_worker(ctx)) return JS_GetGlobalObject(ctx);
    doc = document_object(ctx);
    if (JS_IsObject(element) && shadow_root_shadow_including_root(node_of(element)) == node_of(doc))
        return JS_DupValue(ctx, element);
    return JS_DupValue(ctx, doc);
}

/* The event's attributes as an Array, in SecurityPolicyViolationEventFields's order, for the task to read:
   eight strings, of which `source_file` may be null, then three integers. */
enum { CSPF_DOCUMENT_URI, CSPF_REFERRER, CSPF_BLOCKED_URI, CSPF_DIRECTIVE, CSPF_POLICY, CSPF_SOURCE_FILE,
       CSPF_SAMPLE, CSPF_DISPOSITION, CSPF_STATUS, CSPF_LINE, CSPF_COLUMN, CSPF_N };

static JSValue csp_fields_record(JSContext *ctx, const SecurityPolicyViolationEventFields *f)
{
    JSValue rec = JS_NewArray(ctx);

    CHECK(!JS_IsException(rec), "CSP §5.5: OOM carrying a violation's attributes into its task");
    JS_DefinePropertyValueUint32(ctx, rec, CSPF_DOCUMENT_URI, JS_NewString(ctx, f->document_uri), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, CSPF_REFERRER, JS_NewString(ctx, f->referrer), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, CSPF_BLOCKED_URI, JS_NewString(ctx, f->blocked_uri), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, CSPF_DIRECTIVE, JS_NewString(ctx, f->effective_directive), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, CSPF_POLICY, JS_NewString(ctx, f->original_policy), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, CSPF_SOURCE_FILE,
                                 f->source_file ? JS_NewString(ctx, f->source_file) : JS_NULL, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, CSPF_SAMPLE, JS_NewString(ctx, f->sample), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, CSPF_DISPOSITION, JS_NewString(ctx, f->disposition), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, CSPF_STATUS, JS_NewInt32(ctx, f->status_code), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, CSPF_LINE, JS_NewUint32(ctx, f->line_number), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, rec, CSPF_COLUMN, JS_NewUint32(ctx, f->column_number), JS_PROP_C_W_E);
    return rec;
}

/* Reads the record back. `strs` receives the eight strings, which csp_fields_release frees. */
static void csp_fields_read(JSContext *ctx, JSValueConst rec, SecurityPolicyViolationEventFields *f,
                            const char **strs)
{
    static const int STR[] = { CSPF_DOCUMENT_URI, CSPF_REFERRER, CSPF_BLOCKED_URI, CSPF_DIRECTIVE, CSPF_POLICY,
                               CSPF_SOURCE_FILE, CSPF_SAMPLE, CSPF_DISPOSITION };
    uint32_t num[3];
    int i;

    for (i = 0; i < 8; i++) {
        JSValue v = JS_GetPropertyUint32(ctx, rec, (uint32_t)STR[i]);

        DCHECK(JS_IsString(v) || (STR[i] == CSPF_SOURCE_FILE && JS_IsNull(v)),
               "a CSP violation's task carries an attribute record csp_fields_record did not write");
        strs[i] = JS_IsNull(v) ? NULL : JS_ToCString(ctx, v);
        CHECK(JS_IsNull(v) || strs[i] != NULL, "CSP §5.5: OOM reading a violation's attributes in its task");
        JS_FreeValue(ctx, v);
    }
    for (i = 0; i < 3; i++) {
        JSValue v = JS_GetPropertyUint32(ctx, rec, (uint32_t)(CSPF_STATUS + i));

        DCHECK(JS_IsNumber(v), "a CSP violation's task carries a non-numeric status, line or column");
        JS_ToUint32(ctx, &num[i], v);
        JS_FreeValue(ctx, v);
    }
    f->document_uri = strs[0];
    f->referrer = strs[1];
    f->blocked_uri = strs[2];
    f->effective_directive = strs[3];
    f->original_policy = strs[4];
    f->source_file = strs[5];
    f->sample = strs[6];
    f->disposition = strs[7];
    f->status_code = (uint16_t)num[0];
    f->line_number = num[1];
    f->column_number = num[2];
}

static void csp_fields_release(JSContext *ctx, const char **strs)
{
    int i;

    for (i = 0; i < 8; i++) if (strs[i]) JS_FreeCString(ctx, strs[i]);
}

/* §5.5's queued task: the target is chosen and the event created after the script responsible has finished with
   the DOM. The dispatch is a request, so that a listener runs on a flow base. Arguments: the element's wrapper
   or undefined, and csp_fields_record's Array. */
#define CSP_TASK_STAGES(X) \
    X(CSPT_FIRE, "CSP §5.5 Report a violation step 3 — the queued task's targeting and fire")
enum { CSP_TASK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const csp_task_steps[] = { CSP_TASK_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr   hdr;       /* must be first */
    uint8_t     fphase;
    uint8_t     started;
    JSValue     target;    /* owned */
    JSValue     ev;        /* owned */
    EventFireCb cb;
} CspTask;

static int g_csp_task_stepid = -1;

static void csp_task_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    CspTask *s = stp;
    int k;

    if (!s->started) return;
    v->val(ctx, &s->target);
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static int csp_task_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    CspTask *s = stp;
    int r;

    STEP_DISPATCH(CSP_TASK_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(CSPT_FIRE);
        if (!s->started) {
            SecurityPolicyViolationEventFields f;
            const char *strs[8];
            int k;

            s->started = 1;
            s->fphase = 0;
            s->ev = JS_UNDEFINED;
            STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
            s->target = csp_violation_target(ctx, step_arg(&s->hdr, 0));
            /* No EventTarget: nothing is fired. */
            if (!JS_IsObject(s->target)) return JS_STEP_DONE;
            csp_fields_read(ctx, step_arg(&s->hdr, 1), &f, strs);
            s->ev = security_policy_violation_event_new_to_fire(ctx, &f);
            csp_fields_release(ctx, strs);
            /* An allocation failed, which §5.5 has no arm for. */
            if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return JS_STEP_DONE; }
        }
        r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), s->target, s->ev, JS_UNDEFINED, cb_result,
                                  NULL, out_cb, out_argc);
        if (r > 0) return r;   /* parked in the dispatch, whose listeners are the page's code */
        if (r < 0) return JS_STEP_ABRUPT;
        return JS_STEP_DONE;
}

static const JSTrampStepDef csp_task_def = {
    sizeof(CspTask), csp_task_step, NULL, 0,
    .visit = csp_task_visit,
    .algorithm = "CSP §5.5 Report a violation — the task step 3 queues",
    .steps = csp_task_steps,
    .host_steps = 1
};

void csp_violation_init(JSContext *ctx)
{
    DCHECK(g_csp_task_stepid < 0, "csp_violation_init ran twice — §5.5's task is declared once per agent");
    g_csp_task_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &csp_task_def);
    agent_state_id("event", &g_csp_task_stepid,
                   "CSP §5.5 \"Report a violation\" — the task its step 3 queues to target and fire");
}

void csp_violation_free(JSRuntime *rt)
{
    (void)rt;
    DCHECK(g_csp_task_stepid >= 0, "§5.5's task was released in an agent that never declared it");
    g_csp_task_stepid = -1;
}

/* STATIC_TOKEN: its reader, main.c's request-policy answer, compares two reads within one synchronous host call. */
STATIC_TOKEN static unsigned long g_csp_violation_reports;

unsigned long csp_violation_reports(void) { return g_csp_violation_reports; }

/* §2.4.1's source file, line number and column number, "if the user agent is currently executing script": the innermost
   script's. NULL for code made from a string, whose position Chrome 159.0.8154.112 gives all the same. Owned.

   Named residual. Not covered: a violation the parser meets, for which Chrome gives the parser's position, and an inline
   script, whose lines Chrome counts from the document's start, or which has no address where script or a string timer
   made it. Next diff builds: the parser's line at a script's start on its compile, and a program's origin beside its
   name. Absence shows as: `e.lineNumber` 1 for the first line of an inline script. */
static char *csp_source_position(JSContext *ctx, uint32_t *line, uint32_t *column)
{
    JSAtom name;
    int ln = 0, col = 0;
    const char *text;
    char *out = NULL;
    UrlRecord url;

    if (!JS_ActiveScriptPosition(ctx, &name, &ln, &col)) return NULL;
    *line = ln > 0 ? (uint32_t)ln : 0;
    *column = col > 0 ? (uint32_t)col : 0;
    if (name == JS_ATOM_NULL) return NULL;
    text = JS_AtomToCString(ctx, name);
    CHECK(text != NULL, "CSP §2.4.1: OOM reading a script's address");
    url_record_init(&url);
    if (url_parse(&url, text, strlen(text), NULL)) {
        free(url.query);   /* as Chrome does, which leaves a documentURI's */
        url.query = NULL;
        out = csp_strip_url_for_reports(&url);
        CHECK(out != NULL, "CSP §2.4.1: OOM recording a source file");
    }
    url_record_free(&url);
    JS_FreeCString(ctx, text);
    JS_FreeAtom(ctx, name);
    return out;
}

/* §5.5 for a violation whose fields are all known: `blocked_uri` is §5.2's answer and `sample` is already cut. */
static void csp_fire_violation(JSContext *ctx, const CspPolicy *policy, const char *effective_directive,
                               const char *blocked_uri, const char *sample, size_t sample_len,
                               const lxb_dom_element_t *element)
{
    SecurityPolicyViolationEventFields f;
    JSValueConst argv[2];
    JSValue fn, rec, el;
    char *document_uri, *original_policy, *sample_z, *source_file;
    uint32_t line = 0, column = 0;

    g_csp_violation_reports++;   /* counted before the task decides whether anything is fired */
    DCHECK(g_csp_task_stepid >= 0, "a CSP violation was reported before csp_violation_init declared §5.5's task");
    /* §2.4.1's url: the Document's address, or a worker global scope's url, which is its API base URL. */
    document_uri = csp_strip_serialized_url(realm_global_is_worker(ctx) ? document_base_url(ctx) : document_url(ctx));
    original_policy = csp_policy_serialize(policy);
    CHECK(original_policy != NULL,
          "CSP §5.5's originalPolicy could not be allocated — an allocation failure while composing a "
          "violation, and a flow that continued would report a refusal the page cannot attribute to a rule");
    sample_z = lexbor_malloc(sample_len + 1);
    CHECK(sample_z != NULL, "CSP §2.4's sample could not be allocated");
    if (sample_len) memcpy(sample_z, sample, sample_len);
    sample_z[sample_len] = 0;

    f.document_uri = document_uri;
    /* Named residual. Not covered: the referrer (§2.4.1). `document.referrer` has no concrete bytes to give,
       being unknown external input (core/dom/document_metadata.c). Next diff builds: the referrer of the
       navigation that created the Document, stored beside its URL. Absence shows as: `e.referrer` is "" on a
       document that a link opened. */
    f.referrer = "";
    f.blocked_uri = blocked_uri;
    f.effective_directive = effective_directive;
    f.original_policy = original_policy;
    source_file = csp_source_position(ctx, &line, &column);
    f.source_file = source_file;
    f.sample = sample_z;
    f.disposition = csp_policy_is_enforced(policy) ? "enforce" : "report";
    /* Named residual. Not covered: the status of the response that the Document came from. Next diff builds:
       that status on the Document's record. Absence shows as: `e.statusCode` is 0 where Chrome gives 200 (a
       worker's is 0 there too). */
    f.status_code = 0;
    f.line_number = line;
    f.column_number = column;

    rec = csp_fields_record(ctx, &f);
    free(document_uri);
    free(original_policy);
    free(source_file);
    free(sample_z);
    /* §5.5's queued task. Its callee is minted in the violation's realm, the global that it targets. */
    el = element ? node_wrap(ctx, lxb_dom_interface_node((lxb_dom_element_t *)element)) : JS_UNDEFINED;
    fn = JS_NewCFunction2(ctx, NULL, "reportViolation", 2, JS_CFUNC_step, g_csp_task_stepid);
    CHECK(!JS_IsException(fn), "CSP §5.5: the queued task's callee could not be allocated");
    argv[0] = el;
    argv[1] = rec;
    JS_EnqueueCallTask(ctx, fn, 2, argv, TASK_SOURCE_UNNAMED_BY_ITS_STANDARD);
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, rec);
    JS_FreeValue(ctx, el);
}

void csp_report_violation_for_url(CspReporter r, const CspPolicy *policy, const char *effective_directive,
                                  const char *url)
{
    char *blocked;

    DCHECK(r.stated, "a violation's report was asked for through a reporter nobody built");
    DCHECK(policy != NULL && effective_directive != NULL && url != NULL,
           "a violation about a URL was reported without its policy, its directive or its URL");
    if (!r.ctx) return;
    blocked = csp_blocked_url(effective_directive, url);
    csp_fire_violation(r.ctx, policy, effective_directive, blocked, "", 0, NULL);
    free(blocked);
}

void csp_report_violation_for_global(CspReporter r, const CspPolicy *policy, const char *effective_directive,
                                     CspResourceKind resource, const char *source, size_t source_len,
                                     const lxb_dom_element_t *element)
{
    size_t sample_len = 0;

    DCHECK(r.stated,
           "CSP §5.5 was reached with a reporter nobody built — a zero-filled struct is neither of "
           "csp_violation.h's two claims. Build one with csp_reporter or csp_reporter_none");
    DCHECK(policy != NULL && effective_directive != NULL,
           "CSP §2.4.1 was reached with no policy or no directive — it creates a violation FOR a global, a "
           "policy and a directive, so neither operand has an absent form");
    if (!r.ctx) return;
    /* The sample, when the directive's value holds 'report-sample'. */
    if (source && source_len) {
        /* §4.4.1's own source list, which is not a §6.8.4 lookup. */
        const CspDirective *d = resource == CSP_RESOURCE_EVAL
                                    ? csp_policy_string_compilation_directive(policy)
                                    : csp_policy_governing_directive(policy, effective_directive);

        DCHECK(d != NULL,
               "CSP §5.5 was handed the CONTENT of a violation by a policy that carries no directive "
               "governing that violation's own effective directive. A caller with content found the "
               "refusing directive by running §6.8.4 over this policy and this name one step earlier, so a "
               "NULL here means the two walks were given different names");
        if (csp_source_list_contains(d, "'report-sample'"))
            sample_len = csp_sample_bytes(source, source_len);
    }
    csp_fire_violation(r.ctx, policy, effective_directive, csp_resource_string(resource),
                       sample_len ? source : "", sample_len, element);
}

/* Trusted Types §4.2.4 and §4.2.5 set the sample of their violations whatever the directive's value holds. */
void csp_report_violation_for_trusted_type_sink(CspReporter r, const CspPolicy *policy, const char *sink,
                                                const char *source, size_t source_len)
{
    size_t sink_n = strlen(sink), n = csp_sample_bytes(source, source_len);
    char *sample;

    DCHECK(r.stated, "Trusted Types §4.2.4 was reached with a reporter nobody built");
    if (!r.ctx) return;
    sample = lexbor_malloc(sink_n + 1 + n + 1);
    CHECK(sample != NULL, "Trusted Types §4.2.4's sample could not be allocated");
    memcpy(sample, sink, sink_n);
    sample[sink_n] = '|';
    memcpy(sample + sink_n + 1, source, n);
    csp_fire_violation(r.ctx, policy, "require-trusted-types-for",
                       csp_resource_string(CSP_RESOURCE_TRUSTED_TYPES_SINK), sample, sink_n + 1 + n, NULL);
    free(sample);
}

void csp_report_violation_for_trusted_type_policy(CspReporter r, const CspPolicy *policy, const char *name,
                                                  size_t name_len)
{
    DCHECK(r.stated, "Trusted Types §4.2.5 was reached with a reporter nobody built");
    if (!r.ctx) return;
    csp_fire_violation(r.ctx, policy, "trusted-types", csp_resource_string(CSP_RESOURCE_TRUSTED_TYPES_POLICY), name,
                       csp_sample_bytes(name, name_len), NULL);
}
