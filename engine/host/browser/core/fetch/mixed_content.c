/* Mixed Content §4.1, §4.3 and §4.4. See mixed_content.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/dom/document.h"
#include "core/fetch/mixed_content.h"
#include "core/frame/secure_context.h"
#include "core/realm.h"
#include "core/url/origin.h"
#include "core/url/url.h"
#include "solver/reclaim.h"

bool mixed_content_settings_prohibit(JSContext *ctx)
{
    /* Step 1. The settings' origin is this agent's, since an instance is one origin-keyed agent cluster. It is
       not asked of the document's address: §3.2 of Secure Contexts calls `about:blank` trustworthy, also in a
       frame of an http page. */
    if (secure_context_origin_record_potentially_trustworthy(origin_agent())) return true;

    /* Step 2, for a document. */
    return !realm_global_is_worker(ctx) && document_has_trustworthy_ancestor(ctx);
}

bool mixed_content_should_block_fetching(JSContext *ctx, const UrlRecord *url, const char *destination,
                                         bool has_parent)
{
    char *serialized;
    bool trustworthy;

    DCHECK(url != NULL,
           "§4.4 was asked about a request with no parsed URL — its step 1.2 reads whether that URL is a "
           "potentially trustworthy URL, so a caller with none has not resolved the address it is fetching");
    DCHECK(destination != NULL,
           "§4.4 was asked about a request stating no DESTINATION — Fetch §2.2.5 \"Requests\" gives every "
           "request one and step 1.4 compares it against `document`, so a request without one would be "
           "compared against a pointer nobody wrote");

    /* Step 1.1. */
    if (!mixed_content_settings_prohibit(ctx)) return false;

    /* Step 1.2, over the address that §4.1 may have rewritten. */
    serialized = url_serialize(url, /*exclude_fragment*/ false);
    CHECK(serialized != NULL, "Mixed Content §4.4: OOM serializing a request's URL for Secure Contexts §3.2");
    trustworthy = secure_context_url_potentially_trustworthy(serialized);
    free(serialized);
    if (trustworthy) return false;

    /* Step 1.3 is a control that a person sets in a browser's UI (§7.2). There is none here. */

    /* Step 1.4 exempts a top-level navigation only. An http `<iframe>` in an https page is mixed content. */
    if (!strcmp(destination, "document") && !has_parent) return false;

    return true;
}

char *insecure_request_upgrade_url(const char *url)
{
    UrlRecord u;
    char *out = NULL;

    url_record_init(&u);
    if (url_parse(&u, url, strlen(url), NULL) && u.scheme && (!strcmp(u.scheme, "http") || !strcmp(u.scheme, "ws"))) {
        const bool socket = !strcmp(u.scheme, "ws");
        char *http = NULL;

        /* Secure Contexts §3.2 is stated over the http form. */
        if (socket) {
            free(u.scheme);
            u.scheme = reclaim_strdup("http");
            CHECK(u.scheme != NULL, "Upgrade Insecure Requests: OOM naming a socket's request scheme");
        }
        http = url_serialize(&u, /*exclude_fragment*/ false);
        CHECK(http != NULL, "Upgrade Insecure Requests: OOM serializing a request's URL");
        if (!secure_context_url_potentially_trustworthy(http)) {
            free(u.scheme);
            u.scheme = reclaim_strdup(socket ? "wss" : "https");
            CHECK(u.scheme != NULL, "Upgrade Insecure Requests: OOM upgrading a request's scheme");
            out = url_serialize(&u, /*exclude_fragment*/ false);
            CHECK(out != NULL, "Upgrade Insecure Requests: OOM serializing an upgraded request's URL");
        }
        free(http);
    }
    url_record_free(&u);
    return out;
}

char *mixed_content_upgrade_url(JSContext *ctx, const char *url, const char *destination,
                                const char *initiator)
{
    UrlRecord u;
    char *out = NULL;

    DCHECK(url != NULL, "§4.1 was asked to upgrade no address at all — every caller resolved one before it "
                        "built the request this step is about");
    DCHECK(destination != NULL,
           "§4.1 was asked about a request stating no DESTINATION — Fetch §2.2.5 \"Requests\" gives every "
           "request one and step 1.4 is a membership test over it, so a request without one decides this "
           "step's whole answer on a pointer nobody wrote");

    /* Step 1.4, first because it needs no parse. */
    if (strcmp(destination, "image") && strcmp(destination, "audio") && strcmp(destination, "video"))
        return NULL;

    /* Step 1.5: an `<img srcset>` is blocked by §4.4 where a plain `<img src>` is upgraded, which Chrome 159
       does too. */
    if (!strcmp(destination, "image") && initiator != NULL && !strcmp(initiator, "imageset")) return NULL;

    /* Step 1.3. */
    if (!mixed_content_settings_prohibit(ctx)) return NULL;

    url_record_init(&u);
    /* An address that does not parse is the failure of the algorithm that made the request. */
    if (!url_parse(&u, url, strlen(url), NULL)) { url_record_free(&u); return NULL; }

    /* Steps 1.1 and 1.2. An IP address is not upgraded. The test is of the parsed host, so `0x7f.1` is one. */
    if (u.host.kind != URL_HOST_IPV4 && u.host.kind != URL_HOST_IPV6 &&
        !secure_context_url_potentially_trustworthy(url) &&
        u.scheme && !strcmp(u.scheme, "http")) {
        /* Step 2. A default port is null by now, and becomes https's; any other port stays. */
        free(u.scheme);
        u.scheme = reclaim_strdup("https");
        CHECK(u.scheme != NULL, "Mixed Content §4.1: OOM upgrading a mixed content request's scheme");
        out = url_serialize(&u, /*exclude_fragment*/ false);
        CHECK(out != NULL, "Mixed Content §4.1: OOM serializing an upgraded mixed content request's URL");
    }
    url_record_free(&u);
    return out;
}
