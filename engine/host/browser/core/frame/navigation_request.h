/* The checks a navigation's request passes before it is made: CSP §4.2.4 Should navigation request of type be blocked
   by Content Security Policy? (form-action), CSP §4.1.2 for the destination "iframe" (frame-src), Mixed Content §4.4
   and Fetch §2.9 Port blocking. See navigation_request.c. A `javascript:` URL makes no request, and its checks are
   core/frame/javascript_url.h's. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGATION_REQUEST_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGATION_REQUEST_H
#include <stdbool.h>

#include "quickjs.h"

typedef enum {
    NAVIGATION_REQUEST_PROCEEDS = 0,
    /* The navigation does not happen: the navigable keeps its document and its container hears nothing. */
    NAVIGATION_REQUEST_CANCELED,
    /* The response is a network error, for which the navigable is given an error document. */
    NAVIGATION_REQUEST_FAILED,
} NavigationRequestVerdict;

/* Where a failed navigation of a nested navigable goes: a Document of an opaque origin with nothing in it, which is
   all a container can learn of the error page Chrome shows there. */
#define NAVIGATION_REQUEST_ERROR_URL "data:text/html,"

/* Upgrade Insecure Requests' rewrite of a navigation's address, asked before the check below: the new serialized address,
   owned, or NULL to leave it. A frame's and a form's are upgraded, and a top-level one's to `source`'s own host. */
char *navigation_request_upgrade(JSContext *source, JSValueConst container, const char *url, bool form_submission);

/* The verdict on a navigation that `source`'s realm begins to the serialized `url`. `container` is the navigable
   container element of the navigable it navigates, or no object where it is a top-level traversable. `form_submission`
   is CSP's navigation type "form-submission". Every policy that refuses reports, to the document whose policy it is.
   Asked when the navigation begins, so a policy added later in the same task does not count, as in Chrome 159. */
NavigationRequestVerdict navigation_request_check(JSContext *source, JSValueConst container, const char *url,
                                                  bool form_submission);
/* The same of the target `url` of redirect number `count` of a navigation that began at `first`, before the target is
   requested. */
NavigationRequestVerdict navigation_request_check_redirect(JSContext *source, JSValueConst container, const char *url,
                                                           const char *first, int count, bool form_submission);

#endif
