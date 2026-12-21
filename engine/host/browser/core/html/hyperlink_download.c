/* HTML §4.6.6 "Downloading resources"' download the hyperlink. The document stays: a download loads nothing in a
   navigable, and its request is recorded as one.

   Named residual. Not covered: step 9 on, the request and handle as a download, so the person's click saves no file.
   Next diff builds: a download notice to the host, which fetches with the initiator "download" and saves the
   response under §4.6.6's suggested filename. Absence shows as: a click on `<a download>` in the browser window that
   writes nothing to the downloads folder. */
#include <string.h>

#include "check.h"
#include "core/html/hyperlink_download.h"

#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/frame/navigate_event_fire.h"
#include "core/frame/sandboxing.h"
#include "core/frame/window_proxy.h"
#include "core/idl_args.h"
#include "core/url/origin.h"
#include "core/url/url.h"
#include "quickjs-step.h"
#include "solver/concolic.h"
#include "solver/endpoint.h"
#include "solver/engine.h"

bool hyperlink_download_wanted(JSContext *ctx, JSValueConst el, const char *url)
{
    JSValue v = element_attr_get_value(ctx, el, "download");
    bool has = !JS_IsNull(v), readable;
    UrlRecord rec;

    JS_FreeValue(ctx, v);
    if (!has) return false;
    /* §4.6.2 downloads whatever the URL's origin is. Chrome 159.0.8154.112 downloads only what the document can read, a
       same-origin URL or a `data:` one, and follows any other. */
    url_record_init(&rec);
    CHECK(url_parse(&rec, url, strlen(url), NULL), "hyperlink download: a serialized URL did not parse back");
    readable = !strcmp(rec.scheme, "data") ||
               origin_same_as_url(window_proxy_origin(document_window_proxy(ctx)), &rec);
    url_record_free(&rec);
    return readable;
}

#define DOWNLOAD_STAGES(X)                                                                                    \
    X(DL_BEGIN, "HTML §4.6.6 download the hyperlink steps 2-7 (the sandboxed downloads flag, and the download "  \
                "request navigate event's operands)")                                                           \
    X(DL_EVENT, "HTML §4.6.6 download the hyperlink steps 7.4-9 (fire a download request navigate event, then "  \
                "the request)")
enum { IDL_STEP_STAGE_BASE(DOWNLOAD_STAGES) DOWNLOAD_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DOWNLOAD_STEPS[] = { DOWNLOAD_STAGES(JS_STEP_STAGE_LABEL) NULL };
static int g_id_download = -1;

static void download_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    navigate_event_fire_work_visit(ctx, st, v);
}

/* `download(sourceElement, url, userInvolvement)`. */
static int js_download(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                       JSValue *presult, JSValue **out_cb, int *out_argc)
{
    NavigateEventFireWork *w = st;
    bool proceed = false;
    uint32_t involvement = 0;
    JSValue filename;
    int r;

    *presult = JS_UNDEFINED;
    STEP_DISPATCH(DOWNLOAD_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(DL_BEGIN);
    JS_FreeValue(ctx, cb_result);
    navigate_event_fire_work_start(w);
    DCHECK(argc == 3 && JS_IsObject(argv[0]) && JS_IsNumber(argv[2]),
           "a download was called without its element, URL and user involvement");
    if (document_active_sandbox_flags(ctx) & SANDBOX_DOWNLOADS) return JS_STEP_DONE;
    JS_ToUint32(ctx, &involvement, argv[2]);
    /* Steps 7.1 to 7.4. Chrome 159.0.8154.112 leaves the event ongoing, so step 7.6's abort is made by the next
       navigation. */
    filename = element_attr_get_value(ctx, argv[0], "download");
    navigate_event_fire_download_request_begin(ctx, w, argv[1], (UserNavigationInvolvement)involvement, argv[0],
                                               filename);
    JS_FreeValue(ctx, filename);
    STEP_GOTO(hdr->stage, DL_EVENT, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(DL_EVENT);
    r = navigate_event_fire_run(ctx, w, cb_result, out_cb, out_argc, &proceed);
    if (r != 0) return r;
    if (proceed)
        endpoint_record(ctx, "GET", argv[1], NULL, 0, NULL, engine_prov_of_running_path(),
                        engine_driven_of_running_path(), EPD_DOWNLOAD, FETCH_CREDENTIALS_UNPLACED);
    return JS_STEP_DONE;
}

static const IdlStepDecl DOWNLOAD_DECL = {
    js_download, sizeof(NavigateEventFireWork), download_visit, NULL, "HTML §4.6.6 download the hyperlink",
    DOWNLOAD_STEPS
};

int hyperlink_download_call(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst el, JSValueConst url,
                            UserNavigationInvolvement involvement, JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue out = JS_UNDEFINED, fn;
    JSValueConst argv[3];
    int r;

    DCHECK(cb_cap >= HYPERLINK_DOWNLOAD_CB_SLOTS, "a download's request buffer is narrower than its call");
    if (*phase != 0) {
        r = step_call_run(ctx, phase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, 3, NULL, in, &out, out_cb, out_argc);
        JS_FreeValue(ctx, out);
        return r;
    }
    DCHECK(g_id_download >= 0, "a download was called before its declaration");
    fn = idl_step_function(ctx, "download", g_id_download);
    CHECK(!JS_IsException(fn), "hyperlink download: OOM allocating the call");
    argv[0] = el;
    argv[1] = url;
    argv[2] = JS_NewUint32(ctx, (uint32_t)involvement);
    r = step_call_run(ctx, phase, cb, cb_cap, fn, JS_UNDEFINED, 3, argv, in, &out, out_cb, out_argc);
    JS_FreeValue(ctx, fn);
    if (r <= 0) JS_FreeValue(ctx, out);
    return r;
}

void hyperlink_download_declare(JSContext *ctx)
{
    static const IdlArgType THREE_ANY[3] = { IDL_ANY, IDL_ANY, IDL_ANY };

    DCHECK(g_id_download < 0, "the download call was declared twice in one agent");
    g_id_download = idl_method_id_step(ctx, THREE_ANY, 3, NULL, 0, &DOWNLOAD_DECL, 0);
}

void hyperlink_download_free(void)
{
    g_id_download = -1;
}
