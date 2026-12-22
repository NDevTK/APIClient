/* The checks of navigation_request.h, as Chrome 159.0.8154.112's NavigationRequest makes them: the initiator's
   policies are asked about a form's action, and the parent document's about the frame, whichever document navigates
   it. An `about:` address is asked nothing.

   What a refusal does is measured there too. frame-src and a bad port give the frame an error document, whose `load`
   the frame element hears; form-action and mixed content cancel the navigation, and nothing is heard. frame-src
   decides where both refuse. */

/* Named residual. Not covered: a frame whose parent another instance holds, and the ancestors above the parent for
   mixed content. Next diff builds: the parent's frame-src and its secure-context answer carried on the navigable by
   the instance that creates it. Absence shows as: a cross-origin frame that navigates itself to an address its
   parent's `frame-src` refuses loads it.

   Named residual. Not covered: a refused navigation of a top-level traversable, whose document Chrome replaces with an
   error page, and an http form on an https page, before which Chrome asks the person. Next diff builds: the error
   document in the traversable. Absence shows as: `location = "https://x:25/"` leaves the page running.

   Named residual. Not covered: a report-only policy's second report, which Chrome makes when the response arrives. */
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/fetch/mixed_content.h"
#include "core/fetch/port_blocking.h"
#include "core/frame/navigation_request.h"
#include "core/frame/policy_container.h"
#include "core/url/url.h"

/* The parent document's checks of a frame's request. */
static NavigationRequestVerdict nr_frame_check(JSContext *parent, const UrlRecord *url, int redirect_count)
{
    const CspRequestMetadata none = csp_request_metadata_unstated();

    policy_report_violations_for_request(csp_reporter(parent), document_policy(parent), url, "iframe", none,
                                         redirect_count);
    if (policy_should_block_request(csp_reporter(parent), document_policy(parent), url, "iframe", none,
                                    redirect_count) == CSP_REQUEST_BLOCKED)
        return NAVIGATION_REQUEST_FAILED;
    if (mixed_content_should_block_fetching(parent, url, "iframe", /*has_parent*/ true))
        return NAVIGATION_REQUEST_CANCELED;
    return NAVIGATION_REQUEST_PROCEEDS;
}

/* Upgrade Insecure Requests §3.1's insecure navigations set, as far as a source document fills it: its own host. */
static bool nr_same_host(JSContext *source, const char *url)
{
    UrlRecord a, b;
    char *x = NULL, *y = NULL;
    bool same;

    url_record_init(&a);
    url_record_init(&b);
    if (url_parse(&a, url, strlen(url), NULL)) x = url_serialize_host(&a.host);
    if (url_parse(&b, document_url(source), strlen(document_url(source)), NULL)) y = url_serialize_host(&b.host);
    same = x != NULL && y != NULL && !strcmp(x, y);
    free(x);
    free(y);
    url_record_free(&a);
    url_record_free(&b);
    return same;
}

char *navigation_request_upgrade(JSContext *source, JSValueConst container, const char *url, bool form_submission)
{
    if (!document_upgrades_insecure_requests(source)) return NULL;
    if (!form_submission && !JS_IsObject(container) && !nr_same_host(source, url)) return NULL;
    return insecure_request_upgrade_url(url);
}

NavigationRequestVerdict navigation_request_check(JSContext *source, JSValueConst container, const char *url,
                                                  bool form_submission)
{
    return navigation_request_check_redirect(source, container, url, url, 0, form_submission);
}

NavigationRequestVerdict navigation_request_check_redirect(JSContext *source, JSValueConst container, const char *url,
                                                           const char *first, int count, bool form_submission)
{
    NavigationRequestVerdict verdict = NAVIGATION_REQUEST_PROCEEDS;
    UrlRecord rec;
    bool parsed;

    DCHECK(url != NULL && first != NULL && count >= 0, "a navigation's request was checked with no address");
    if (count > 0) {
        /* Fetch §4.5 HTTP-redirect fetch refuses a target that is not http(s). Chrome shows the error document, but for
           a `javascript:` one, which it drops. */
        if (!strncmp(url, "javascript:", 11)) return NAVIGATION_REQUEST_CANCELED;
        if (strncmp(url, "http:", 5) && strncmp(url, "https:", 6)) return NAVIGATION_REQUEST_FAILED;
    } else if (!strncmp(url, "about:", 6)) {
        return NAVIGATION_REQUEST_PROCEEDS;
    }
    url_record_init(&rec);
    parsed = url_parse(&rec, url, strlen(url), NULL);
    DCHECK(parsed, "a navigation's serialized address does not parse");
    if (parsed) {
        DCHECK(strcmp(rec.scheme, "javascript"), "a javascript: URL was checked as a navigation's request");
        if (form_submission &&
            !policy_allows_form_action(csp_reporter(source), document_policy(source), &rec, first, count))
            verdict = NAVIGATION_REQUEST_CANCELED;
        if (JS_IsObject(container)) {
            JSContext *parent = document_realm_of(node_of(container));
            NavigationRequestVerdict framed;

            DCHECK(parent != NULL, "a navigable's container element is in a document with no realm");
            framed = nr_frame_check(parent, &rec, count);
            if (framed == NAVIGATION_REQUEST_FAILED || verdict == NAVIGATION_REQUEST_PROCEEDS) verdict = framed;
        }
        if (verdict == NAVIGATION_REQUEST_PROCEEDS && fetch_block_bad_port(&rec) == FETCH_PORT_BLOCKED)
            verdict = NAVIGATION_REQUEST_FAILED;
    }
    url_record_free(&rec);
    return verdict;
}
