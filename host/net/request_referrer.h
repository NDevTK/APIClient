/* The Origin and Referer of a request the zone sends as a document, derived from its record of that document (its
   URL, its serialized origin and its referrer policy): Fetch §3.2 `Origin` header, Referrer Policy §8.3 Determine
   request's Referrer and §8.4 Strip url for use as a referrer, over Secure Contexts §3.2 Is url potentially
   trustworthy?. The native port of extension/lib/referrer-policy.js and speak-as.js's speakAsOrigin. */
#ifndef APICLIENT_HOST_NET_REQUEST_REFERRER_H
#define APICLIENT_HOST_NET_REQUEST_REFERRER_H

#include <stdbool.h>

/* Referrer Policy §3 Referrer Policies; the empty string is the policy container's, substituted before §8.3. */
typedef enum {
    REFERRER_NO_REFERRER, REFERRER_NO_REFERRER_WHEN_DOWNGRADE, REFERRER_SAME_ORIGIN, REFERRER_ORIGIN,
    REFERRER_STRICT_ORIGIN, REFERRER_ORIGIN_WHEN_CROSS_ORIGIN, REFERRER_STRICT_ORIGIN_WHEN_CROSS_ORIGIN,
    REFERRER_UNSAFE_URL, REFERRER_POLICY_COUNT
} ReferrerPolicy;

/* The policy a token names, or -1 for none. */
int referrer_policy_named(const char *token);

bool url_potentially_trustworthy(const char *url);

/* §8.3 for a request whose client is a Window: `referrer` is "client" or an absolute URL, `client_url` the
   document's URL, `current_url` the request's. Returns the Referer value (owned), or NULL for no referrer. */
char *request_referrer(const char *referrer, ReferrerPolicy policy, const char *client_url, const char *current_url);

/* Fetch §3.2 for a request whose serialized origin is `origin` (already "null" for a tainted redirect): the
   Origin value (owned), or NULL where Fetch appends none. `mode` is the request's mode. */
char *request_origin_header(const char *origin, const char *method, const char *mode, const char *url,
                            ReferrerPolicy policy);

#endif
