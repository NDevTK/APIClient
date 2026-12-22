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
    /* Step 1: of a `data:` or `blob:` URL, whose text is the content, a report says the scheme only. */
    if (!url_scheme_is_http_s(url->scheme)) {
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

/* §2.4's strings, in the order of CspResourceKind, whose length is asserted below. */
static const char *const CSP_RESOURCE_STRING[] = {
    NULL,                     /* CSP_RESOURCE_URL has none */
    "inline",
    "eval",
    "wasm-eval",
    "trusted-types-policy",
    "trusted-types-sink",
};

/* §5.2. Returns an owned string, never NULL. */
static char *csp_violation_blocked_uri(CspResourceKind kind, const char *resource_url)
{
    char *out;

    DCHECK((int)kind >= (int)CSP_RESOURCE_URL && (int)kind <= (int)CSP_RESOURCE_TRUSTED_TYPES_SINK,
           "CSP §5.2's step 1 assert: a violation's resource was outside §2.4's domain. §2.4 lists the URL "
           "arm and five strings and gives no sixth, and the null it also lists is only allowed while the "
           "violation is being populated — which is a state no caller of this file can hold, since a "
           "violation here is created and reported in one act");
    DCHECK((int)(sizeof(CSP_RESOURCE_STRING) / sizeof(CSP_RESOURCE_STRING[0])) ==
               (int)CSP_RESOURCE_TRUSTED_TYPES_SINK + 1,
           "CSP §2.4's resource enumeration and the string table beside it disagree about how many arms §2.4 "
           "lists — a short initializer list zero-fills, so an arm added to the enum alone would name a NULL "
           "string and §5.2 step 3 would return it as a blockedURI");
    if (kind == CSP_RESOURCE_URL) {
        DCHECK(resource_url != NULL,
               "CSP §5.2 was handed the URL arm of §2.4's resource with no URL. The two are one statement — "
               "a violation whose resource is a URL HAS that URL — so a NULL here is a caller that named the "
               "arm and never placed its operand");
        return csp_strip_serialized_url(resource_url);
    }
    DCHECK(CSP_RESOURCE_STRING[kind] != NULL,
           "§2.4's resource table names no string for an arm that is not the URL one — only CSP_RESOURCE_URL "
           "carries a NULL there, and §5.2 step 2 has already answered for it");
    out = lexbor_malloc(strlen(CSP_RESOURCE_STRING[kind]) + 1);
    CHECK(out != NULL, "CSP §5.2's result could not be allocated");
    strcpy(out, CSP_RESOURCE_STRING[kind]);
    return out;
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

/* §5.5's target, owned: the element if its shadow-including root is the global's associated Document, and
   otherwise that Document. The node document would not do, since a detached element has one too. */
static JSValue csp_violation_target(JSContext *ctx, JSValueConst element)
{
    JSValueConst doc = document_object(ctx);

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

/* §5.5 for a violation whose fields are all known. `resource_url` belongs to CSP_RESOURCE_URL, and `sample` is
   already cut. */

/* Named residual. Not covered: `originalPolicy` as delivered. The policy is serialized from its parse; Chrome
   159 gives the header's text with its ends trimmed, so extra spaces, empty and unknown directives stay. Next
   diff builds: each policy's own slice of the delivered text in CspPolicy. Absence shows as: `script-src
   'none';;` is read back with one space and no ";;". */
static void csp_fire_violation(JSContext *ctx, const CspPolicy *policy, const char *effective_directive,
                               CspResourceKind kind, const char *resource_url,
                               const char *sample, size_t sample_len, const lxb_dom_element_t *element)
{
    SecurityPolicyViolationEventFields f;
    JSValueConst argv[2];
    JSValue fn, rec, el;
    char *document_uri, *blocked_uri, *original_policy, *sample_z;

    g_csp_violation_reports++;   /* counted before the task decides whether anything is fired */
    /* Named residual. Not covered: a worker's violation. §2.4.1 gives it the worker's url and no referrer, and
       §5.5 fires at the global itself. Next diff builds: that arm here and in csp_violation_target. Absence
       shows as: a worker whose policy refuses or reports one request ends its instance, in a release build too,
       since document_url CHECKs that the realm has a Document. */
    if (realm_global_is_worker(ctx))
        DFAIL("CSP §5.5 Report a violation was reached for a WorkerGlobalScope client — build the worker arm: "
              "§2.4.1's url from the worker's environment record, no referrer, and step 3.2's target the "
              "global itself (csp_violation_target and the fields record both assume a Document)");
    DCHECK(g_csp_task_stepid >= 0, "a CSP violation was reported before csp_violation_init declared §5.5's task");
    document_uri = csp_strip_serialized_url(document_url(ctx));
    blocked_uri = csp_violation_blocked_uri(kind, resource_url);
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
    /* Named residual. Not covered: the source position, which Chrome 159 gives for a violation by the parser as
       well as by a script. Next diff builds: the running flow's current script, line and column, and the
       parser's position for a violation in markup (report_exception_position answers where an exception was
       thrown, which is another question). Absence shows as: `e.sourceFile` is "" and `e.lineNumber` 0 where
       Chrome names the document and the line. */
    f.source_file = NULL;
    f.sample = sample_z;
    f.disposition = csp_policy_is_enforced(policy) ? "enforce" : "report";
    /* Named residual. Not covered: the status of the response that the Document came from. Next diff builds:
       that status on the Document's record. Absence shows as: `e.statusCode` is 0 where Chrome gives 200. */
    f.status_code = 0;
    f.line_number = 0;
    f.column_number = 0;

    rec = csp_fields_record(ctx, &f);
    free(document_uri);
    free(blocked_uri);
    free(original_policy);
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

void csp_report_violation_for_request(CspReporter r, const CspPolicy *policy, const char *destination,
                                      const char *request_url)
{
    const char *directive;

    DCHECK(r.stated,
           "CSP §4.1.2 step 3.3.1 was reached with a reporter nobody built — a zero-filled struct is neither "
           "of csp_violation.h's two claims, and a walk that took it would decide a request and report "
           "nothing with no site anywhere saying so. Build one with csp_reporter or csp_reporter_none");
    DCHECK(policy != NULL && request_url != NULL,
           "CSP §2.4.2 was reached with no policy or no request URL — it creates a violation FOR a request "
           "and a policy, so neither operand has an absent form");
    if (!r.ctx) return;
    /* §2.4.2 asks §6.8.1 itself. */
    directive = csp_effective_directive_for_request(destination);
    DCHECK(directive != NULL,
           "CSP §2.4.2 was reached for a request §6.8.1 governs with no fetch directive. §4.1.2 runs §6.7.2.1 "
           "over every policy and can only reach step 3.3.1 for a request some directive governs, so a null "
           "here is a violation reported for a request no policy could have blocked — §6.8.1's `report` row "
           "is the one destination that answers null and it is refused before the walk starts");
    /* §2.4.2's resource is the request's URL. */
    csp_fire_violation(r.ctx, policy, directive, CSP_RESOURCE_URL, request_url, "", 0, NULL);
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
    DCHECK(resource != CSP_RESOURCE_URL,
           "CSP §2.4.1 was reached with the URL arm of §2.4's resource. §2.4.1 sets the resource to NULL and "
           "leaves it to its caller; the only caller that makes it a URL is §2.4.2, which has a request to "
           "take one from and is csp_report_violation_for_request");
    if (!r.ctx) return;
    /* The sample, when the directive's value holds 'report-sample'. The directive is looked up only where there
       is content: a `base-uri` violation has none, and that directive has no fallback list to look it up by. */

    /* Named residual. Not covered: a `base-uri` violation's blockedURI. §6.3.1.1 says "inline", and Chrome 159
       reports the refused URL. Next diff builds: the URL as this call's resource. Absence shows as:
       `e.blockedURI` is "inline" for a refused `<base href>`. */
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
    csp_fire_violation(r.ctx, policy, effective_directive, resource, NULL,
                       sample_len ? source : "", sample_len, element);
}
