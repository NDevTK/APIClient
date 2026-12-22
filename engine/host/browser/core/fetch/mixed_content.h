/* Mixed Content §4.1 Upgrade a mixed content request to a potentially trustworthy URL, if appropriate (Fetch
   §4.1 Main fetch step 6), §4.3 Does settings prohibit mixed security contexts? and §4.4 Should fetching
   request be blocked as mixed content? (step 7). See mixed_content.c.

   The upgrade is its own entry because it runs first: §4.4 is asked of the address that it may have rewritten.
   In the other order an `<img src="http://…">` on an https page would be refused, where a browser upgrades it
   and loads it. */
#ifndef ENGINE_HOST_BROWSER_CORE_FETCH_MIXED_CONTENT_H
#define ENGINE_HOST_BROWSER_CORE_FETCH_MIXED_CONTENT_H
#include <stdbool.h>

#include "quickjs.h"
#include "core/url/url.h"

/* §4.3, true for "Prohibits Mixed Security Contexts", over the environment settings object of `ctx`. */
bool mixed_content_settings_prohibit(JSContext *ctx);

/* §4.4, true for "blocked". `url` is the request's current URL, after §4.1 has run. `destination` is Fetch
   §2.2.5's string. `has_parent` is whether the request's target browsing context has a parent, which only a
   "document" request is asked. */
bool mixed_content_should_block_fetching(JSContext *ctx, const UrlRecord *url, const char *destination,
                                         bool has_parent);

/* Upgrade Insecure Requests §4.1 Upgrade request to a potentially trustworthy URL, if appropriate, its rewrite: `url`
   over https (an `ws:` one over wss), owned, or NULL for one that is not http or is trustworthy already. Chrome
   159.0.8154.112 leaves loopback addresses alone by the second. */
char *insecure_request_upgrade_url(const char *url);

/* §4.1. Returns the upgraded address, owned, or NULL for a request that is left as it is, which is no failure.
   `initiator` is Fetch §2.2.5's, where NULL is its initial value; step 1.5 reads "imageset". */
char *mixed_content_upgrade_url(JSContext *ctx, const char *url, const char *destination,
                                const char *initiator);

#endif
