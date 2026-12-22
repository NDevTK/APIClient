/* Fetch §2.9 Port blocking. See port_blocking.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_FETCH_PORT_BLOCKING_H
#define ENGINE_HOST_BROWSER_CORE_FETCH_PORT_BLOCKING_H
#include "core/url/url.h"

typedef enum {
    FETCH_PORT_ALLOWED = 0,
    FETCH_PORT_BLOCKED = 1,
} FetchPortVerdict;

/* Whether fetching a request with this current URL should be blocked due to a bad port. `url` is a record that
   the URL parser produced: it has dropped a scheme's default port. */
FetchPortVerdict fetch_block_bad_port(const UrlRecord *url);

#endif
