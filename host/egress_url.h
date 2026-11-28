/* The facts the egress decision reads off a request's address: its origin's serialization, its host, and
   whether authority rides in it. Parsed with Lexbor's URL parser (WHATWG URL §4.4 basic URL parser). */
#ifndef APICLIENT_HOST_EGRESS_URL_H
#define APICLIENT_HOST_EGRESS_URL_H

#include <stdbool.h>

typedef struct EgressUrl {
    char *origin;              /* HTML §7.1.1 Origins' serialization of URL §4.7's origin; "null" when opaque */
    char *hostname;            /* URL §3.6 host serializing of the host; "" when the host is null */
    const char *authority;     /* the authority marker found (a static string), or NULL */
} EgressUrl;

/* Parses `href` as an absolute URL into `out` (owned; released with egress_url_release). Returns false for the
   parser's failure, leaving `out` empty. */
bool egress_url_read(const char *href, EgressUrl *out);
void egress_url_release(EgressUrl *u);

/* Whether `origin` is the serialization of an http(s) origin, answering the reason it is not or NULL:
   "not-an-origin" where it does not re-serialize to itself, "not-http" for another scheme. */
const char *egress_url_widenable(const char *origin);

#endif
