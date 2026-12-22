/* Subresource Integrity §3.8 Integrity-Policy: the policy that a response's header states, and §3.8.2 Should
   request be blocked by Integrity Policy, which Fetch §4.1 Main fetch step 7 asks. See integrity_policy.c. The
   policy is an item of the policy container (HTML §7.1.7), which holds its text and this parse of it. */
#ifndef ENGINE_HOST_BROWSER_CORE_FETCH_INTEGRITY_POLICY_H
#define ENGINE_HOST_BROWSER_CORE_FETCH_INTEGRITY_POLICY_H
#include <stdbool.h>
#include <stddef.h>

#include "quickjs.h"
#include "core/fetch/fetch.h"
#include "core/url/url.h"

/* §3.8's integrity policy. Its sources can only be "inline", and its destinations "script" and "style", so each
   is a boolean. */

/* Named residual. Not covered: the endpoints, the `Integrity-Policy-Report-Only` header, and §3.8.3 Report
   violations. Next diff builds: §3.8.3 over the Reporting standard, with the report-only policy as a second
   item of the container. Absence shows as: a ReportingObserver for `integrity-violation` is told nothing of a
   script that this component refused. */
/* Tagged, so that core/frame/policy_container.h can declare it: that header cannot include this one, which
   includes fetch.h, which includes it. */
typedef struct IntegrityPolicy {
    bool sources_inline;
    bool blocks_script;
    bool blocks_style;
} IntegrityPolicy;

/* §3.8's new integrity policy, every list empty. */
IntegrityPolicy integrity_policy_new(void);

bool integrity_policy_is_empty(const IntegrityPolicy *p);

/* §3.8's processing, over the header's value, the text a container carries. `text` may be NULL or empty, for a
   response with no such header: the answer is then a new policy, as it is for a value that does not parse. */
IntegrityPolicy integrity_policy_parse(const char *text, size_t len);

typedef enum {
    INTEGRITY_POLICY_ALLOWED = 0,
    INTEGRITY_POLICY_BLOCKED = 1,
} IntegrityPolicyVerdict;

/* §3.8.2, over the fields of a request that it reads: its current URL, destination, integrity metadata and mode.
   `ctx` is its client. `integrity_unknown` says that the metadata is unknown external input with no example; the
   bytes are then "". Only `cors` and `same-origin` requests are allowed by step 3, so the mode must be stated. */
IntegrityPolicyVerdict integrity_policy_should_block_request(JSContext *ctx, const IntegrityPolicy *policy,
                                                            const UrlRecord *url, const char *destination,
                                                            const char *integrity, size_t integrity_len,
                                                            bool integrity_unknown, FetchMode mode);

#endif
