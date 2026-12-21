/* HTML §4.6.7 "Hyperlink auditing". Each URL of the `ping` attribute gets a POST whose body is `PING`, with the
   followed hyperlink's URL in `Ping-To` and, where §4.6.7 allows it, this document's in `Ping-From`.

   Chrome 159.0.8154.112 also sends `Cache-Control: max-age=0`, and sends the requests before the link is followed or
   downloaded, whatever a `navigate` listener then decides. */
#include <string.h>

#include "check.h"
#include "core/html/hyperlink_audit.h"

#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/fetch/fetch.h"
#include "core/fetch/headers.h"
#include "core/frame/window_proxy.h"
#include "core/url/origin.h"
#include "core/url/url.h"
#include "solver/concolic.h"
#include "solver/endpoint.h"
#include "solver/engine.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* §4.6.7 reads no response. */
static JSValue audit_response(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv)
{
    (void)ctx; (void)this_val; (void)argc; (void)argv;
    return JS_UNDEFINED;
}

/* Whether `request must include a Ping-From header`: the document's URL and `ping` have the same origin, or the
   document's scheme is not "https". */
static bool audit_sends_ping_from(JSContext *ctx, const UrlRecord *ping)
{
    return strncmp(document_url(ctx), "https:", 6) != 0 ||
           origin_same_as_url(window_proxy_origin(document_window_proxy(ctx)), ping);
}

/* One ping URL, `token` relative to the document. */
static void audit_send_one(JSContext *ctx, const char *token, size_t len, const char *target_url)
{
    static const char TYPE[] = "text/ping", BODY[] = "PING";
    EndpointHeader hdrs[4] = { { "Content-Type", TYPE, NULL }, { "Cache-Control", "max-age=0", NULL },
                               { "Ping-To", target_url, NULL } };
    EndpointBody body = { TYPE, BODY, sizeof BODY - 1, EPB_SENT, NULL, 0, NULL };
    HeaderList hl = { 0 };
    FetchRequest req = { 0 };
    UrlRecord rec;
    JSValue deliver, uv;
    char *url;
    int n = 3, i;

    url_record_init(&rec);
    if (!fetch_parse_url(ctx, &rec, token, len)) return;
    if (!url_scheme_is_http_s(rec.scheme)) {
        url_record_free(&rec);
        return;
    }
    if (audit_sends_ping_from(ctx, &rec)) hdrs[n++] = (EndpointHeader){ "Ping-From", document_url(ctx), NULL };
    url = url_serialize(&rec, /*exclude_fragment*/ false);
    url_record_free(&rec);
    CHECK(url != NULL, "hyperlink audit: OOM serializing a ping URL");
    uv = JS_NewString(ctx, url);
    CHECK(!JS_IsException(uv), "hyperlink audit: OOM recording a ping URL");
    endpoint_record(ctx, "POST", uv, hdrs, n, &body, engine_prov_of_running_path(), engine_driven_of_running_path(),
                    EPD_PING, FETCH_CREDENTIALS_UNPLACED);
    JS_FreeValue(ctx, uv);

    for (i = 0; i < n; i++) header_list_append(&hl, hdrs[i].name, hdrs[i].value);
    req.method = "POST";
    req.url = url;
    req.destination = "";
    req.headers = &hl;
    req.body = BODY;
    req.body_len = sizeof BODY - 1;
    req.body_class = FETCH_BODY_CONCRETE;
    req.metadata = csp_request_metadata_unstated();
    req.credentials = FETCH_CREDENTIALS_INCLUDE;
    req.mode = FETCH_MODE_NO_CORS;
    req.referrer = "no-referrer";
    req.referrer_policy = "";
    req.address = FETCH_ADDRESS_CONCRETE;
    req.address_value = req.address_url = JS_UNDEFINED;
    req.method_class = FETCH_METHOD_CONCRETE;
    req.keepalive = true;
    deliver = JS_NewCFunction(ctx, audit_response, "ping", 1);
    CHECK(!JS_IsException(deliver), "hyperlink audit: OOM allocating a ping's processResponse");
    fetch_main_report_csp(ctx, req.url, req.destination, req.metadata);
    engine_pending_resource_url(ctx, deliver, &req);
    JS_FreeValue(ctx, deliver);
    header_list_free(&hl);
    free(url);
}

void hyperlink_audit_send(JSContext *ctx, JSValueConst el, const char *target_url)
{
    JSValue v = element_attr_get_value(ctx, el, "ping"), ex;
    const char *s, *p;

    if (JS_IsNull(v)) return;
    /* Named residual. Not covered: a `ping` value computed from unknown input is split on its example and recorded as
       bytes, and one without an example is not recorded. Next diff builds: the split over the value's spans, each
       token recorded as the unknown it is. Absence shows as: a ping whose recorded address names no source where a
       script built the attribute from one. */
    ex = concolic_is(v) ? concolic_example_string(ctx, v) : JS_DupValue(ctx, v);
    JS_FreeValue(ctx, v);
    if (!JS_IsString(ex)) {
        JS_FreeValue(ctx, ex);
        return;
    }
    s = JS_ToCString(ctx, ex);
    CHECK(s != NULL, "hyperlink audit: OOM reading a ping attribute");
    /* Chrome 159.0.8154.112 sends none for a value holding both a tab or newline and a "<", the tail of an attribute
       an injection left open, as §4.2.3 resets such a target. */
    if (!(strpbrk(s, "\t\n\r") && strchr(s, '<')))
        for (p = s; *p;) {
            size_t n;

            p += strspn(p, " \t\n\f\r");
            n = strcspn(p, " \t\n\f\r");
            if (n > 0) audit_send_one(ctx, p, n, target_url);
            p += n;
        }
    JS_FreeCString(ctx, s);
    JS_FreeValue(ctx, ex);
}
