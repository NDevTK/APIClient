#include "egress_url.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "lexbor/url/url.h"

typedef struct Buf { char *p; size_t n, cap; } Buf;

static lxb_status_t buf_put(const lxb_char_t *data, size_t len, void *ctx) {
    Buf *b = ctx;
    if (b->n + len + 1 > b->cap) {
        size_t cap = (b->n + len + 1) * 2;
        char *p = realloc(b->p, cap);
        CHECK(p != NULL, "out of memory serializing a URL for the egress decision");
        b->p = p;
        b->cap = cap;
    }
    memcpy(b->p + b->n, data, len);
    b->n += len;
    b->p[b->n] = '\0';
    return LXB_STATUS_OK;
}

static char *buf_take(Buf *b) {
    if (b->p == NULL) buf_put((const lxb_char_t *) "", 0, b);
    return b->p;
}

/* URL §4.7 Origin for the schemes it gives a tuple origin, serialized per HTML §7.1.1 Origins: scheme, "://",
   the serialized host, and ":" with the port when it is non-null. Every other scheme is opaque, "null". */
static void origin_serialize(const lxb_url_t *u, lxb_url_parser_t *parser, Buf *out, int depth) {
    lxb_url_scheme_type_t t = u->scheme.type;
    if (t == LXB_URL_SCHEMEL_TYPE_HTTP || t == LXB_URL_SCHEMEL_TYPE_HTTPS || t == LXB_URL_SCHEMEL_TYPE_WS ||
        t == LXB_URL_SCHEMEL_TYPE_WSS || t == LXB_URL_SCHEMEL_TYPE_FTP) {
        buf_put(u->scheme.name.data, u->scheme.name.length, out);
        buf_put((const lxb_char_t *) "://", 3, out);
        lxb_url_serialize_host(&u->host, buf_put, out);
        if (u->has_port) {
            char port[8];
            int n = snprintf(port, sizeof port, ":%u", (unsigned) u->port);
            buf_put((const lxb_char_t *) port, (size_t) n, out);
        }
        return;
    }
    /* §4.7's "blob" arm with no blob URL entry (this zone holds no blob URL store): the origin of the URL the
       path serializes to, when that is http(s) or file; file's origin is opaque here as below. */
    if (depth == 0 && u->scheme.name.length == 4 && memcmp(u->scheme.name.data, "blob", 4) == 0) {
        Buf path = { 0 };
        lxb_url_serialize_path(&u->path, buf_put, &path);
        lxb_url_parser_clean(parser);
        lxb_url_t *inner = lxb_url_parse(parser, NULL, (const lxb_char_t *) buf_take(&path), path.n);
        free(path.p);
        if (inner != NULL && (inner->scheme.type == LXB_URL_SCHEMEL_TYPE_HTTP ||
                              inner->scheme.type == LXB_URL_SCHEMEL_TYPE_HTTPS)) {
            origin_serialize(inner, parser, out, depth + 1);
            return;
        }
    }
    buf_put((const lxb_char_t *) "null", 4, out);
}

/* URL-carried authority, matched in the deny direction only: a hit is a fact and a miss reads `unknown`. The
   names are what authorize a stranger without a session (presigned object-store signatures, reset and invite
   tokens, signed webhooks); `key` and `api_key` are the application's authority, not the person's. */
static const char *const AUTHORITY_PARAMS[] = {
    "x-amz-signature", "x-goog-signature", "x-ms-signature", "sig", "signature", "hmac", "token",
    "access_token", "auth_token", "reset_token", "invite_token",
};

/* A query parameter name lowercased as ECMAScript's String.prototype.toLowerCase does, for comparison with the
   ASCII list above: ASCII letters, plus U+212A KELVIN SIGN, the one code point outside ASCII whose lowercase is
   an ASCII letter. Any other non-ASCII byte cannot lowercase into the list and is kept. */
static char *name_lowercased(const lxb_char_t *s, size_t n) {
    char *out = malloc(n + 1);
    size_t o = 0;
    CHECK(out != NULL, "out of memory lowercasing a query parameter name");
    for (size_t i = 0; i < n; i++) {
        if (i + 2 < n && s[i] == 0xE2 && s[i + 1] == 0x84 && s[i + 2] == 0xAA) {
            out[o++] = 'k';
            i += 2;
            continue;
        }
        out[o++] = (s[i] >= 'A' && s[i] <= 'Z') ? (char) (s[i] + 32) : (char) s[i];
    }
    out[o] = '\0';
    return out;
}

static const char *authority_marker(const lxb_url_t *u) {
    const char *found = NULL;
    if (u->query.data != NULL && u->query.length > 0) {
        /* URL §5.1 application/x-www-form-urlencoded parsing, as URLSearchParams runs it over the query. */
        lxb_url_search_params_t *sp = lxb_url_search_params_init(u->mraw, u->query.data, u->query.length);
        CHECK(sp != NULL, "out of memory parsing a query for the egress decision");
        for (lxb_url_search_entry_t *e = sp->first; e != NULL && found == NULL; e = e->next) {
            char *name = name_lowercased(e->name.data, e->name.length);
            for (size_t i = 0; i < sizeof AUTHORITY_PARAMS / sizeof *AUTHORITY_PARAMS; i++)
                if (strcmp(name, AUTHORITY_PARAMS[i]) == 0) { found = AUTHORITY_PARAMS[i]; break; }
            free(name);
        }
        lxb_url_search_params_destroy(sp);
        if (found != NULL) return found;
    }
    /* A JWS compact serialization in the path or query (RFC 7515 §3.1): its first component is base64url of a
       JSON object whose first member name begins with a letter, which encodes as `eyJ`. */
    Buf ps = { 0 };
    lxb_url_serialize_path(&u->path, buf_put, &ps);
    if (u->query.data != NULL && u->query.length > 0) {
        buf_put((const lxb_char_t *) "?", 1, &ps);
        buf_put(u->query.data, u->query.length, &ps);
    }
    bool jws = strstr(buf_take(&ps), "eyJ") != NULL;
    free(ps.p);
    return jws ? "jws" : NULL;
}

bool egress_url_read(const char *href, EgressUrl *out) {
    memset(out, 0, sizeof *out);
    lxb_url_parser_t *parser = lxb_url_parser_create();
    CHECK(parser != NULL && lxb_url_parser_init(parser, NULL) == LXB_STATUS_OK,
          "out of memory creating the egress decision's URL parser");
    lxb_url_t *u = lxb_url_parse(parser, NULL, (const lxb_char_t *) href, strlen(href));
    if (u == NULL) {
        lxb_url_parser_memory_destroy(parser);
        lxb_url_parser_destroy(parser, true);
        return false;
    }
    Buf origin = { 0 }, host = { 0 };
    origin_serialize(u, parser, &origin, 0);
    if (u->host.type != LXB_URL_HOST_TYPE__UNDEF) lxb_url_serialize_host(&u->host, buf_put, &host);
    out->origin = buf_take(&origin);
    out->hostname = buf_take(&host);
    out->authority = authority_marker(u);
    lxb_url_parser_memory_destroy(parser);
    lxb_url_parser_destroy(parser, true);
    return true;
}

void egress_url_release(EgressUrl *u) {
    free(u->origin);
    free(u->hostname);
    memset(u, 0, sizeof *u);
}

const char *egress_url_widenable(const char *origin) {
    EgressUrl u;
    if (strstr(origin, "://") == NULL || !egress_url_read(origin, &u)) return "not-an-origin";
    bool same = strcmp(u.origin, origin) == 0;
    egress_url_release(&u);
    if (!same) return "not-an-origin";
    if (strncmp(origin, "http://", 7) != 0 && strncmp(origin, "https://", 8) != 0) return "not-http";
    return NULL;
}
