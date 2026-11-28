#include "request_referrer.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "../egress/egress_url.h"
#include "lexbor/url/url.h"

static const char *const POLICIES[REFERRER_POLICY_COUNT] = {
    "no-referrer", "no-referrer-when-downgrade", "same-origin", "origin", "strict-origin",
    "origin-when-cross-origin", "strict-origin-when-cross-origin", "unsafe-url",
};

int referrer_policy_named(const char *token) {
    for (int i = 0; i < REFERRER_POLICY_COUNT; i++)
        if (strcmp(POLICIES[i], token) == 0) return i;
    return -1;
}

typedef struct Str { char *p; size_t n; } Str;

static lxb_status_t put(const lxb_char_t *d, size_t len, void *ctx) {
    Str *s = ctx;
    s->p = realloc(s->p, s->n + len + 1);
    CHECK(s->p != NULL, "out of memory serializing a referrer");
    memcpy(s->p + s->n, d, len);
    s->n += len;
    s->p[s->n] = '\0';
    return LXB_STATUS_OK;
}

static bool scheme_is(const lxb_url_t *u, const char *s) {
    return u->scheme.name.length == strlen(s) && memcmp(u->scheme.name.data, s, u->scheme.name.length) == 0;
}

/* §8.4: a local scheme (about, blob, data) has no referrer; otherwise URL §4.5's serialization without
   credentials and fragment, and with `origin_only` also without path and query. Owned, or NULL. */
static char *strip_for_referrer(const char *href, bool origin_only) {
    lxb_url_parser_t *parser = lxb_url_parser_create();
    CHECK(parser != NULL && lxb_url_parser_init(parser, NULL) == LXB_STATUS_OK, "out of memory parsing a referrer");
    lxb_url_t *u = lxb_url_parse(parser, NULL, (const lxb_char_t *) href, strlen(href));
    CHECK(u != NULL, "a referrer source is not a URL; the zone's document record holds parsed URLs");
    Str s = { 0 };
    if (!scheme_is(u, "about") && !scheme_is(u, "blob") && !scheme_is(u, "data")) {
        put(u->scheme.name.data, u->scheme.name.length, &s);
        put((const lxb_char_t *) ":", 1, &s);
        if (u->host.type != LXB_URL_HOST_TYPE__UNDEF) {
            put((const lxb_char_t *) "//", 2, &s);
            lxb_url_serialize_host(&u->host, put, &s);
            if (u->has_port) {
                char port[8];
                int n = snprintf(port, sizeof port, ":%u", (unsigned) u->port);
                put((const lxb_char_t *) port, (size_t) n, &s);
            }
        }
        if (origin_only && !u->path.opaque) {
            put((const lxb_char_t *) "/", 1, &s);
        } else {
            lxb_url_serialize_path(&u->path, put, &s);
            if (!origin_only && u->query.data != NULL) {
                put((const lxb_char_t *) "?", 1, &s);
                put(u->query.data, u->query.length, &s);
            }
        }
    }
    lxb_url_parser_memory_destroy(parser);
    lxb_url_parser_destroy(parser, true);
    return s.p;
}

static char *origin_of(const char *href) {
    EgressUrl u;
    CHECK(egress_url_read(href, &u), "a referrer computation was handed something that is not a URL");
    char *o = strdup(u.origin);
    egress_url_release(&u);
    CHECK(o != NULL, "out of memory serializing an origin");
    return o;
}

/* Whether a serialized host is 127.d.d.d, the IPv4 loopback block, as dotted decimal. */
static bool loopback_v4(const char *h) {
    if (strncmp(h, "127.", 4) != 0) return false;
    int groups = 1, digits = 0;
    for (const char *c = h + 4; *c; c++) {
        if (*c >= '0' && *c <= '9') { digits++; continue; }
        if (*c != '.' || digits == 0) return false;
        groups++;
        digits = 0;
    }
    return groups == 3 && digits > 0;
}

/* Secure Contexts §3.2, with §3.1 over the URL's origin; `chrome-extension:` is not a scheme this host loads. */
bool url_potentially_trustworthy(const char *url) {
    if (strcmp(url, "about:blank") == 0 || strcmp(url, "about:srcdoc") == 0 || strncmp(url, "data:", 5) == 0)
        return true;
    EgressUrl u;
    CHECK(egress_url_read(url, &u), "a trustworthiness question was asked of something that is not a URL");
    bool r;
    if (strcmp(u.origin, "null") == 0) r = false;
    else if (strncmp(url, "https:", 6) == 0 || strncmp(url, "wss:", 4) == 0 || strncmp(url, "file:", 5) == 0) r = true;
    else {
        const char *h = u.hostname;
        size_t n = strlen(h);
        r = loopback_v4(h) ||
            strcmp(h, "[::1]") == 0 || strcmp(h, "localhost") == 0 || strcmp(h, "localhost.") == 0 ||
            (n > 10 && strcmp(h + n - 10, ".localhost") == 0) || (n > 11 && strcmp(h + n - 11, ".localhost.") == 0);
    }
    egress_url_release(&u);
    return r;
}

char *request_referrer(const char *referrer, ReferrerPolicy policy, const char *client_url, const char *current_url) {
    CHECK((int) policy >= 0 && policy < REFERRER_POLICY_COUNT && referrer != NULL && client_url != NULL &&
          current_url != NULL, "request_referrer needs a policy, a referrer, the document's URL and the request's");
    const char *source = referrer;
    if (strcmp(referrer, "client") == 0) {
        char *o = origin_of(client_url);
        bool opaque = strcmp(o, "null") == 0;
        free(o);
        if (opaque) return NULL;
        source = client_url;
    }
    char *url = strip_for_referrer(source, false);
    char *origin = strip_for_referrer(source, true);
    if (url == NULL) {
        free(origin);
        return NULL;
    }
    if (strlen(url) > 4096) {
        free(url);
        url = strdup(origin);
        CHECK(url != NULL, "out of memory composing a referrer");
    }
    char *ro = origin_of(url), *co = origin_of(current_url);
    bool same_origin = strcmp(ro, co) == 0 && strcmp(ro, "null") != 0;
    bool downgrade = url_potentially_trustworthy(url) && !url_potentially_trustworthy(current_url);
    free(ro);
    free(co);
    char *keep = NULL;
    switch (policy) {
    case REFERRER_NO_REFERRER: break;
    case REFERRER_ORIGIN: keep = origin; break;
    case REFERRER_UNSAFE_URL: keep = url; break;
    case REFERRER_STRICT_ORIGIN: keep = downgrade ? NULL : origin; break;
    case REFERRER_STRICT_ORIGIN_WHEN_CROSS_ORIGIN: keep = same_origin ? url : downgrade ? NULL : origin; break;
    case REFERRER_SAME_ORIGIN: keep = same_origin ? url : NULL; break;
    case REFERRER_ORIGIN_WHEN_CROSS_ORIGIN: keep = same_origin ? url : origin; break;
    case REFERRER_NO_REFERRER_WHEN_DOWNGRADE: keep = downgrade ? NULL : url; break;
    default: CHECK_FAIL("request_referrer reached a policy the enumeration does not list");
    }
    if (keep != url) free(url);
    if (keep != origin) free(origin);
    return keep;
}

char *request_origin_header(const char *origin, const char *method, const char *mode, const char *url,
                            ReferrerPolicy policy) {
    char *uo = origin_of(url);
    bool same_origin = strcmp(uo, origin) == 0;
    free(uo);
    const char *v = origin;
    if (!same_origin && strcmp(mode, "cors") == 0) v = origin;
    else if (strcmp(method, "GET") == 0 || strcmp(method, "HEAD") == 0) v = NULL;
    else if (strcmp(mode, "cors") != 0) {
        /* Outside cors mode, the referrer policy decides whether the origin is sent as "null". */
        if (policy == REFERRER_NO_REFERRER) v = "null";
        else if ((policy == REFERRER_NO_REFERRER_WHEN_DOWNGRADE || policy == REFERRER_STRICT_ORIGIN ||
                  policy == REFERRER_STRICT_ORIGIN_WHEN_CROSS_ORIGIN) &&
                 strncmp(origin, "https:", 6) == 0 && strncmp(url, "https:", 6) != 0) v = "null";
        else if (policy == REFERRER_SAME_ORIGIN && !same_origin) v = "null";
    }
    if (v == NULL) return NULL;
    char *out = strdup(v);
    CHECK(out != NULL, "out of memory composing an Origin header");
    return out;
}
