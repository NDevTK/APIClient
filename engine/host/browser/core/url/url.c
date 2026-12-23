/* THE WHATWG URL PARSER — the URL Standard's §4, as the state machine it is written as.
 *
 * WHY IT EXISTS. Three things need a URL and none of them can have one without this: `Response.redirect`
 * parses its argument and throws on failure, `new Request(input)` parses a relative string against the
 * document's base, and `location` had a HAND-ROLLED SPLITTER — strstr("://"), strrchr(':'), fixed 256-byte
 * buffers — which is an approximation of a specified algorithm and is wrong in every way the spec is
 * interesting: `http://0x7f.1/` is 127.0.0.1, `http://x/a/../b` is `/b`, `http:/example.com/` has a host,
 * `/a` against a base is not a scheme, and a URL with no `://` at all is not a crash.
 *
 * IT IS THE SPEC'S STATE MACHINE, not a tidier equivalent. The states are named as §4.4 names them and the
 * pointer moves as §4.4 moves it, because the algorithm's edges ARE the behaviour: the difference between
 * "special authority slashes" and "path or authority" is what makes `http:/x` and `nonspecial:/x` disagree,
 * and a parser written from the shape of a URL rather than from the algorithm gets that wrong quietly.
 *
 * VALIDATION ERRORS ARE NOT FAILURES. The spec reports many inputs as "validation error" and keeps parsing;
 * only an explicit "return failure" is a failure. Treating the first as the second is the single most common
 * way a URL parser is wrong, so this file never conflates them — a validation error is not recorded at all,
 * because nothing in the platform surfaces it.
 *
 * §3.3 IDNA's DOMAIN PARSER IS ITS OWN COMPONENT, core/url/idna.c, which this file calls. The standard
 * RENAMED that algorithm from "domain to ASCII" and kept the old anchor, so a citation of the OLD NAME now
 * resolves to §1.1 Writing's validation-error label of the same spelling — a live section, a real definition,
 * and the wrong one. It is Unicode's UTS-46
 * table plus RFC 3492's Punycode — one assertable contract with nothing of the state machine in it — and this
 * header used to say instead that it did not exist and that a non-ASCII domain reached a DFAIL naming it. That
 * sentence outlived the DFAIL: idna.c's own header records that this file's crash is why it was written. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/url/url.h"
#include "core/url/origin.h"   /* §4.7's origin is a RECORD; this file only ever serializes one */
#include "core/encoding/encoding.h"   /* §6's "UTF-8 decode without BOM", which §5.1 runs on a percent-decoding */
#include "solver/concolic.h"   /* §6.1 over unknown input answers at the operator, not at the coercion */
#include "solver/solve.h"      /* a candidate's payload entering a parse is kept for its sink's witness */
#include "core/file/blob.h"
#include "core/url/idna.h"
#include "core/timing/thread_work.h"
#include "core/idl_args.h"
#include "core/agent_state.h"
#include "core/realm.h"
#include "core/url/url_search_params.h"
#include "solver/c_alloc.h"
#include "solver/cow.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

/* ---- a growable byte string --------------------------------------------------------------------------- */

typedef struct { char *p; size_t n, cap; } UStr;

static void ustr_init(UStr *s) { s->p = NULL; s->n = 0; s->cap = 0; }

static void ustr_reserve(UStr *s, size_t extra)
{
    if (s->n + extra + 1 <= s->cap) return;
    s->cap = s->cap ? s->cap * 2 : 32;
    while (s->n + extra + 1 > s->cap) s->cap *= 2;
    s->p = lexbor_realloc(s->p, s->cap);
    CHECK(s->p, "url: OOM building a URL string");
}

static void ustr_putc(UStr *s, char c) { ustr_reserve(s, 1); s->p[s->n++] = c; s->p[s->n] = 0; }

static void ustr_put(UStr *s, const char *b, size_t n)
{
    if (!n) { ustr_reserve(s, 1); s->p[s->n] = 0; return; }
    ustr_reserve(s, n);
    memcpy(s->p + s->n, b, n);
    s->n += n;
    s->p[s->n] = 0;
}

static void ustr_puts(UStr *s, const char *b) { ustr_put(s, b, strlen(b)); }

/* Hand the buffer over; the UStr owns nothing afterwards. Never NULL — an empty string is a string. */
static char *ustr_take(UStr *s)
{
    char *r = s->p;
    if (!r) { r = lexbor_malloc(1); CHECK(r, "url: OOM"); r[0] = 0; }
    ustr_init(s);
    return r;
}

static void ustr_free(UStr *s) { free(s->p); ustr_init(s); }

/* `add`'s bytes appended to the owned string `*field` (NULL reads as empty), `add` left empty. */
static void ustr_append_to(char **field, UStr *add)
{
    UStr t = { *field, *field ? strlen(*field) : 0, *field ? strlen(*field) + 1 : 0 };

    if (t.n == 0) {
        free(*field);
        *field = ustr_take(add);
        return;
    }
    ustr_put(&t, add->p ? add->p : "", add->n);
    ustr_free(add);
    *field = ustr_take(&t);
}

static char *xstrdup(const char *s)
{
    char *r = reclaim_strdup(s ? s : "");
    CHECK(r, "url: OOM copying a URL part");
    return r;
}

/* ---- character classes the spec names ------------------------------------------------------------------ */

static int is_ascii_digit(int c)      { return c >= '0' && c <= '9'; }
static int is_ascii_hex(int c)        { return is_ascii_digit(c) || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F'); }
static int is_ascii_alpha(int c)      { return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z'); }
static int is_ascii_alnum(int c)      { return is_ascii_alpha(c) || is_ascii_digit(c); }
static int lower(int c)               { return (c >= 'A' && c <= 'Z') ? c - 'A' + 'a' : c; }
static int hexval(int c)              { return is_ascii_digit(c) ? c - '0' : lower(c) - 'a' + 10; }

/* §3.2 Host miscellaneous's "forbidden host code point" and "forbidden domain code point". The second is the
   first plus the C0 controls, DEL and `%` — a domain may not carry a percent-encoding, an opaque host may. */
static int is_forbidden_host(int c)
{
    return c == 0x00 || c == 0x09 || c == 0x0a || c == 0x0d || c == ' ' || c == '#' || c == '/' ||
           c == ':' || c == '<' || c == '>' || c == '?' || c == '@' || c == '[' || c == '\\' ||
           c == ']' || c == '^' || c == '|';
}

static int is_forbidden_domain(int c)
{
    return is_forbidden_host(c) || (unsigned char)c <= 0x1f || c == '%' || c == 0x7f;
}

/* §1.3's "single-dot path segment" / "double-dot path segment", which are case-insensitive and accept the
   percent-encoded spellings — `/%2e%2E/` pops a segment exactly as `/../` does. */
static int seg_is_dot(const char *s)
{
    return !strcmp(s, ".") || !strcasecmp(s, "%2e");
}

static int seg_is_dotdot(const char *s)
{
    return !strcmp(s, "..") || !strcasecmp(s, ".%2e") || !strcasecmp(s, "%2e.") || !strcasecmp(s, "%2e%2e");
}

/* §4.2's special schemes. The list IS the definition — there is no property of a scheme that makes it
   special, so a test against a table is the algorithm and not a shortcut. */
static const struct { const char *scheme; int port; } SPECIAL[] = {
    { "ftp", 21 }, { "file", -1 }, { "http", 80 }, { "https", 443 }, { "ws", 80 }, { "wss", 443 },
};

bool url_scheme_is_special(const char *scheme)
{
    size_t i;
    if (!scheme) return false;
    for (i = 0; i < sizeof(SPECIAL) / sizeof(SPECIAL[0]); i++)
        if (!strcmp(scheme, SPECIAL[i].scheme)) return true;
    return false;
}

/* FETCH §2.1 "URL": "A local scheme is `about`, `blob`, or `data`." The list IS the definition here for the
   same reason SPECIAL's is — there is no property of a scheme that makes it local — and it is a SEPARATE table
   rather than a column of SPECIAL because the two sets are disjoint and a shared row would invite a reader to
   look for a relation between them that the two standards do not state. */
static const char *const LOCAL[] = { "about", "blob", "data" };

bool url_scheme_is_local(const char *scheme)
{
    size_t i;
    if (!scheme) return false;
    for (i = 0; i < sizeof(LOCAL) / sizeof(LOCAL[0]); i++)
        if (!strcmp(scheme, LOCAL[i])) return true;
    return false;
}

/* FETCH §2.1 "URL", the sentence after the one above: "An HTTP(S) scheme is `http` or `https`." It sits here
   for the reason `local` does — the same section, the same KIND of question, and no property of a scheme makes
   it one. Its caller is HTML §7.2.4's protocol setter, whose step 6 is "if copyURL's scheme is not an HTTP(S)
   scheme, then terminate these steps": that step is what makes `location.protocol = "data"` a silent no-op on
   an http document while `location.protocol = "†"` is a SyntaxError, which is two whole WPT files. */
bool url_scheme_is_http_s(const char *scheme)
{
    return scheme && (!strcmp(scheme, "http") || !strcmp(scheme, "https"));
}

int url_default_port(const char *scheme)
{
    size_t i;
    if (!scheme) return -1;
    for (i = 0; i < sizeof(SPECIAL) / sizeof(SPECIAL[0]); i++)
        if (!strcmp(scheme, SPECIAL[i].scheme)) return SPECIAL[i].port;
    return -1;
}

bool url_path_kept(const char *path)
{
    const char *at = path;

    for (;;) {
        size_t n = strcspn(at, "/");
        char seg[8];

        if (n && n < sizeof seg) {
            memcpy(seg, at, n);
            seg[n] = '\0';
            if (seg_is_dot(seg) || seg_is_dotdot(seg)) return false;
        }
        if (!at[n]) return true;
        at += n + 1;
    }
}

/* ---- §1.3's percent encode sets ------------------------------------------------------------------------- */

/* Each set is the previous one plus a few code points, exactly as the spec builds them. Written as the
   inclusion chain rather than as eight tables, because the chain is what the spec states and a table copied
   per set is eight places for one code point to go missing. */
static int in_encode_set(unsigned char c, int set)
{
    if (c < 0x20 || c > 0x7e) return 1;                                        /* C0 control */
    if (set == URL_SET_C0) return 0;
    if (c == ' ' || c == '"' || c == '<' || c == '>') return 1;                /* fragment */
    if (set == URL_SET_FRAGMENT) return c == '`';
    if (c == '#') return 1;                                                    /* query */
    if (set == URL_SET_QUERY) return 0;
    if (set == URL_SET_SPECIAL_QUERY) return c == '\'';
    /* path; Chrome 159.0.8154.112 also encodes `|` in one, in new URL and on the wire, where §1.3's set has not. */
    if (c == '?' || c == '^' || c == '`' || c == '{' || c == '}' || c == '|') return 1;
    if (set == URL_SET_PATH) return 0;
    if (set == URL_SET_SPECIAL_PATH) return c == '\\';
    if (c == '/' || c == ':' || c == ';' || c == '=' || c == '@' ||            /* userinfo */
        c == '[' || c == '\\' || c == ']') return 1;                          /* ^ and | are already in path */
    if (set == URL_SET_USERINFO) return 0;
    if (c == '$' || c == '%' || c == '&' || c == '+' || c == ',') return 1;    /* component */
    if (set == URL_SET_COMPONENT) return 0;
    DCHECK(set == URL_SET_URLENCODED, "a percent-encode set this file does not define was asked for");
    return c == '!' || c == '\'' || c == '(' || c == ')' || c == '~';
}

int url_component_units(int set, uint32_t pairs[2 * URL_COMPONENT_UNIT_PAIRS])
{
    int n = 0;

    for (uint32_t c = 0; c < 0x80; c++) {
        if (in_encode_set((unsigned char)c, set)) continue;
        if (n && pairs[2 * n - 1] + 1 == c) { pairs[2 * n - 1] = c; continue; }
        pairs[2 * n] = pairs[2 * n + 1] = c;
        n++;
    }
    return n;
}

static void ustr_put_encoded(UStr *out, const char *s, size_t n, int set)
{
    size_t i;
    for (i = 0; i < n; i++) {
        unsigned char c = (unsigned char)s[i];
        /* §5.2 application/x-www-form-urlencoded serializing's urlencoded serializer maps 0x20 to `+`
           rather than percent-encoding it. It is part of THAT
           SET's rule, so it is here — doing it in the caller means replacing spaces in an already-encoded
           string, which finds none because the space is already `%20`. */
        if (set == URL_SET_URLENCODED && c == ' ') { ustr_putc(out, '+'); continue; }
        if (in_encode_set(c, set)) {
            char buf[4];
            snprintf(buf, sizeof buf, "%%%02X", c);
            ustr_put(out, buf, 3);
        } else {
            ustr_putc(out, (char)c);
        }
    }
}

char *url_percent_encode(const char *s, size_t len, int set)
{
    UStr o;
    ustr_init(&o);
    ustr_put_encoded(&o, s, len, set);
    return ustr_take(&o);
}

/* §1.3 "percent-decode": `%` followed by two hex digits, and anything else is itself. Public because §5.1's
   urlencoded parser is the other user, and it is one algorithm. */
char *url_percent_decode(const char *s, size_t n, size_t *out_n)
{
    UStr o;
    size_t i;
    ustr_init(&o);
    for (i = 0; i < n; i++) {
        if (s[i] == '%' && i + 2 < n && is_ascii_hex((unsigned char)s[i + 1]) &&
            is_ascii_hex((unsigned char)s[i + 2])) {
            ustr_putc(&o, (char)(hexval((unsigned char)s[i + 1]) * 16 + hexval((unsigned char)s[i + 2])));
            i += 2;
        } else {
            ustr_putc(&o, s[i]);
        }
    }
    if (out_n) *out_n = o.n;
    return ustr_take(&o);
}

/* ---- the record ------------------------------------------------------------------------------------------ */

void url_host_free(UrlHost *h) { free(h->domain); h->domain = NULL; h->kind = URL_HOST_NULL; }

/* §4.2's HOST EQUALITY, BY VALUE OVER THE PARSED HOST — "identical" wherever a standard compares two hosts:
   §7.1.1 step 2's same origin, §7.1.1's same origin-domain over two DOMAINS, §7.2.5's can-have-its-URL-rewritten
   and §7.1.1.2's "hostSuffix does not equal originalHost". It lived TWICE — once in origin.c and once in
   history.c — and the two had already drifted at the edge that matters least until it matters: origin.c closed
   its switch with `default: return true`, so a host of a kind url.h does not declare compared EQUAL to
   anything, where history.c's crashed. One rule, one implementation, and the crashing reading is the one that
   survived. Two hosts of different KINDS are
   different however they spell, an IPv4 is a number, an IPv6 is eight of them, and a domain is already
   lowercased ASCII by domain-to-ASCII when the parser built it. */
bool url_host_equal(const UrlHost *a, const UrlHost *b)
{
    DCHECK(a != NULL && b != NULL, "§4.2's host equality was asked with nothing on one side");
    if (a->kind != b->kind) return false;
    switch (a->kind) {
    case URL_HOST_DOMAIN:
    case URL_HOST_OPAQUE: return a->domain && b->domain && !strcmp(a->domain, b->domain);
    case URL_HOST_IPV4:   return a->ipv4 == b->ipv4;
    case URL_HOST_IPV6:   return memcmp(a->ipv6, b->ipv6, sizeof a->ipv6) == 0;
    case URL_HOST_NULL:
    case URL_HOST_EMPTY:  return true;   /* the null and empty hosts carry no payload to compare */
    }
    DFAIL("a URL host of a kind url.h does not declare was compared — the parser produces exactly the five, so "
          "a sixth came from a record built by hand");
    return false;
}

void url_record_init(UrlRecord *u)
{
    memset(u, 0, sizeof *u);
    u->port = -1;
}

/* HTML §2.4.1: "A URL matches about:blank if its scheme is `about`, its path contains a single string `blank`,
   its username and password are the empty string, and its host is null" — its query and fragment MAY be
   non-null, which is why they are not tested. "A URL matches about:srcdoc if its scheme is `about`, its path
   contains a single string `srcdoc`, its QUERY IS NULL, its username and password are the empty string, and
   its host is null." A non-special scheme's path is the record's opaque path, which is where `blank` lands.
   IT IS HERE AND NOT IN core/url/origin.c, where it began, because it has two askers now: §7.3.2.1 "Creating
   browsing contexts"' determine the origin and §2.4.3's fallback base URL. The asymmetry between the two
   relations (one tests the query, the other must not) is exactly the detail a second copy loses. */
bool url_matches_about(const UrlRecord *u, const char *what, bool query_must_be_null)
{
    if (!u->scheme || strcmp(u->scheme, "about")) return false;
    if (!u->opaque_path || strcmp(u->opaque_path, what)) return false;
    if (u->username && *u->username) return false;
    if (u->password && *u->password) return false;
    if (query_must_be_null && u->query) return false;
    return u->host.kind == URL_HOST_NULL;
}

void url_record_free(UrlRecord *u)
{
    int i;
    if (!u) return;
    free(u->scheme); free(u->username); free(u->password);
    url_host_free(&u->host);
    for (i = 0; i < u->npath; i++) free(u->path[i]);
    free(u->path);
    free(u->opaque_path); free(u->query); free(u->fragment);
    url_record_init(u);
}

static void path_push(UrlRecord *u, const char *seg, size_t n)
{
    char *s;
    if (u->npath >= u->cpath) {
        u->cpath = u->cpath ? u->cpath * 2 : 4;
        u->path = lexbor_realloc(u->path, (size_t)u->cpath * sizeof(char *));
        CHECK(u->path, "url: OOM growing a path");
    }
    s = lexbor_malloc(n + 1);
    CHECK(s, "url: OOM copying a path segment");
    if (n) memcpy(s, seg, n);
    s[n] = 0;
    u->path[u->npath++] = s;
}

static void path_pop(UrlRecord *u)
{
    if (u->npath > 0) free(u->path[--u->npath]);
}

/* §4.4 "shorten a url's path": a `file:` URL whose single segment is a Windows drive letter keeps it. */
static int is_windows_drive(const char *s, size_t n)
{
    return n == 2 && is_ascii_alpha((unsigned char)s[0]) && (s[1] == ':' || s[1] == '|');
}

static int is_normalized_drive(const char *s)
{
    return strlen(s) == 2 && is_ascii_alpha((unsigned char)s[0]) && s[1] == ':';
}

static void path_shorten(UrlRecord *u)
{
    if (u->scheme && !strcmp(u->scheme, "file") && u->npath == 1 && is_normalized_drive(u->path[0]))
        return;
    path_pop(u);
}

bool url_record_copy(UrlRecord *dst, const UrlRecord *src)
{
    int i;
    url_record_init(dst);
    dst->scheme = xstrdup(src->scheme);
    dst->username = xstrdup(src->username);
    dst->password = xstrdup(src->password);
    dst->host.kind = src->host.kind;
    dst->host.ipv4 = src->host.ipv4;
    memcpy(dst->host.ipv6, src->host.ipv6, sizeof dst->host.ipv6);
    if (src->host.domain) dst->host.domain = xstrdup(src->host.domain);
    dst->port = src->port;
    for (i = 0; i < src->npath; i++) path_push(dst, src->path[i], strlen(src->path[i]));
    if (src->opaque_path) dst->opaque_path = xstrdup(src->opaque_path);
    if (src->query) dst->query = xstrdup(src->query);
    if (src->fragment) dst->fragment = xstrdup(src->fragment);
    return true;
}

/* ---- §3.5 Host parsing's host parser -------------------------------------------------------------------- */

/* "ends in a number": what decides whether a domain is really an IPv4 address written in one of the four
   legacy radices. `http://1.2.3.4.5/` is a DOMAIN and `http://0x7f.1/` is 127.0.0.1, and this is the whole of
   the difference. */
static int last_part_is_number(const char *s, size_t n)
{
    const char *b, *e = s + n;
    size_t i;
    /* the last part, after dropping one trailing empty part */
    if (n && s[n - 1] == '.') e--;
    b = e;
    while (b > s && b[-1] != '.') b--;
    if (b == e) return 0;
    if ((size_t)(e - b) >= 2 && b[0] == '0' && lower((unsigned char)b[1]) == 'x') {
        for (i = 2; b + i < e; i++) if (!is_ascii_hex((unsigned char)b[i])) return 0;
        return 1;
    }
    for (i = 0; b + i < e; i++) if (!is_ascii_digit((unsigned char)b[i])) return 0;
    return 1;
}

/* §3.5 Host parsing's "IPv4 number parser": the radix comes from the prefix, and an empty body after `0x`
   is zero. */
static int ipv4_number(const char *b, const char *e, uint64_t *out, int *validation)
{
    int radix = 10;
    uint64_t v = 0;
    if (b == e) return 0;
    if ((size_t)(e - b) >= 2 && b[0] == '0' && lower((unsigned char)b[1]) == 'x') {
        *validation = 1; radix = 16; b += 2;
    } else if ((size_t)(e - b) >= 2 && b[0] == '0') {
        *validation = 1; radix = 8; b += 1;
    }
    if (b == e) { *out = 0; return 1; }
    for (; b < e; b++) {
        int d;
        if (radix == 16) { if (!is_ascii_hex((unsigned char)*b)) return 0; d = hexval((unsigned char)*b); }
        else if (radix == 8) { if (*b < '0' || *b > '7') return 0; d = *b - '0'; }
        else { if (!is_ascii_digit((unsigned char)*b)) return 0; d = *b - '0'; }
        v = v * (uint64_t)radix + (uint64_t)d;
        if (v > 0xffffffffull) return 0;
    }
    *out = v;
    return 1;
}

static bool parse_ipv4(const char *s, size_t n, uint32_t *out)
{
    const char *parts[8];
    size_t lens[8];
    int np = 0, i, validation = 0;
    const char *b = s, *e = s + n;
    uint64_t nums[8], v;

    if (n && s[n - 1] == '.') e--;                    /* one trailing empty part is dropped */
    for (;;) {
        const char *dot = memchr(b, '.', (size_t)(e - b));
        const char *pe = dot ? dot : e;
        if (np >= 8) return false;
        parts[np] = b; lens[np] = (size_t)(pe - b); np++;
        if (!dot) break;
        b = dot + 1;
    }
    if (np > 4) return false;
    for (i = 0; i < np; i++)
        if (!ipv4_number(parts[i], parts[i] + lens[i], &nums[i], &validation)) return false;
    for (i = 0; i < np - 1; i++)
        if (nums[i] > 255) return false;
    if (nums[np - 1] >= (uint64_t)1 << (8 * (5 - np))) return false;
    v = nums[np - 1];
    for (i = 0; i < np - 1; i++)
        v += nums[i] << (8 * (3 - i));
    *out = (uint32_t)v;
    return true;
}

/* §3.5 Host parsing's IPv6 parser, written as the spec writes it — the compressed `::` piece index and
   all. */
static bool parse_ipv6(const char *s, size_t n, uint16_t out[8])
{
    int piece = 0, compress = -1, i;
    const char *p = s, *e = s + n;

    memset(out, 0, 8 * sizeof(uint16_t));
    if (p < e && *p == ':') {
        if (e - p < 2 || p[1] != ':') return false;
        p += 2;
        piece++;
        compress = piece;
    }
    while (p < e) {
        unsigned value = 0, length = 0;
        if (piece == 8) return false;
        if (*p == ':') {
            if (compress >= 0) return false;
            p++;
            piece++;
            compress = piece;
            continue;
        }
        while (length < 4 && p < e && is_ascii_hex((unsigned char)*p)) {
            value = value * 16 + (unsigned)hexval((unsigned char)*p);
            p++; length++;
        }
        if (p < e && *p == '.') {
            int numbers = 0;
            if (length == 0) return false;
            p -= length;
            if (piece > 6) return false;
            while (p < e) {
                unsigned ipv4piece = 0;
                int have = 0;
                if (numbers > 0) {
                    if (*p == '.' && numbers < 4) p++;
                    else return false;
                }
                if (p >= e || !is_ascii_digit((unsigned char)*p)) return false;
                while (p < e && is_ascii_digit((unsigned char)*p)) {
                    if (!have) { ipv4piece = (unsigned)(*p - '0'); have = 1; }
                    else if (ipv4piece == 0) return false;
                    else ipv4piece = ipv4piece * 10 + (unsigned)(*p - '0');
                    if (ipv4piece > 255) return false;
                    p++;
                }
                out[piece] = (uint16_t)(out[piece] * 0x100 + ipv4piece);
                numbers++;
                if (numbers == 2 || numbers == 4) piece++;
                if (numbers == 4) break;
            }
            if (numbers != 4) return false;
            /* §3.5 Host parsing's IPv6 parser RETURNS after the embedded IPv4, so anything still in the
               input is a FAILURE — `[::127.0.0.1.]`, `[::1.2.3.4x]` and `[::127.0.0.0.1]` all parsed as valid because
               this loop merely stopped reading rather than refusing what it had not read. */
            if (p != e) return false;
            break;
        }
        if (p < e && *p == ':') {
            p++;
            if (p >= e) return false;
        } else if (p < e) {
            return false;
        }
        out[piece++] = (uint16_t)value;
    }
    if (compress >= 0) {
        int swaps = piece - compress;
        piece = 7;
        while (piece != 0 && swaps > 0) {
            uint16_t t = out[piece];
            out[piece] = out[compress + swaps - 1];
            out[compress + swaps - 1] = t;
            piece--; swaps--;
        }
    } else if (piece != 8) {
        return false;
    }
    return true;
}

/* §3.5 Host parsing's "opaque-host parser": every forbidden HOST code point is a failure, and the rest is
   percent-encoded with the C0 control set. */
static bool parse_opaque_host(const char *s, size_t n, UrlHost *out)
{
    UStr o;
    size_t i;
    for (i = 0; i < n; i++)
        if (is_forbidden_host((unsigned char)s[i])) return false;
    ustr_init(&o);
    ustr_put_encoded(&o, s, n, URL_SET_C0);
    out->kind = URL_HOST_OPAQUE;
    out->domain = ustr_take(&o);
    return true;
}

/* §3.3 IDNA's domain parser for the ASCII case, which is a lowercase and the validity tests. A non-ASCII
   domain is UTS-46 plus Punycode and goes to idna.c: answering with the bytes lowercased would put a domain in the
   record that no resolver would agree with, and this comment used to say that case reached a DFAIL — which it
   has not since idna.c was built, and the call to it is in the body this sentence sits on. */
static bool parse_host(const char *s, size_t n, bool is_opaque, UrlHost *out)
{
    char *decoded;
    size_t dn = 0, i;
    bool ok = true;

    memset(out, 0, sizeof *out);
    if (n >= 2 && s[0] == '[') {
        if (s[n - 1] != ']') return false;
        if (!parse_ipv6(s + 1, n - 2, out->ipv6)) return false;
        out->kind = URL_HOST_IPV6;
        return true;
    }
    /* THE EMPTY HOST IS THE EMPTY HOST, opaque scheme or not. Sending an empty opaque input through the
       opaque-host parser produced URL_HOST_OPAQUE with an empty string, which serializes identically and is
       therefore invisible — except to "cannot have a username/password/port", which tests for the empty host
       and so let `sc:///`.username = "x" write `sc://x@/`. */
    if (n == 0) { out->kind = URL_HOST_EMPTY; return true; }
    if (is_opaque)
        return parse_opaque_host(s, n, out);

    /* §3.5 "Host parsing" step 5: "Let domain be the result of running UTF-8 decode without BOM on the
       percent-decoding of input." A malformed sequence becomes U+FFFD, on which the domain parser fails, so an
       overlong spelling never names the character it is not allowed to spell.

       A URL parse retires nothing on the flow's clock: a computed style, a font source and an SVG reference parse
       their URL again after the record that held it was shed, which the flow's path has no part in. */
    {
        size_t rawn = 0;
        char *raw = url_percent_decode(s, n, &rawn);
        ThreadWorkAnalysis span;

        thread_work_analysis_begin(&span);
        decoded = encoding_utf8_decode_without_bom(raw, rawn, &dn);
        thread_work_analysis_end(&span);
        free(raw);
    }
    /* §4.2 step 4: DOMAIN TO ASCII. A non-ASCII domain is not lowercased and hoped for — `münchen.de` IS
       `xn--mnchen-3ya.de` in the record, and every comparison a page makes against `location.host` is against
       that A-label. The ASCII path stays here because UTS-46's answer for it is exactly this lowercase, and
       running the whole of IDNA on `example.com` would allocate four times to reach the same bytes. */
    for (i = 0; i < dn; i++) if ((unsigned char)decoded[i] >= 0x80) break;
    if (i < dn) {
        char *ascii = NULL;
        size_t an = 0;
        int r = idna_domain_to_ascii(decoded, dn, &ascii, &an);
        free(decoded);
        if (r < 0) return false;
        decoded = ascii;
        dn = an;
    }
    for (i = 0; i < dn; i++) {
        if (is_forbidden_domain((unsigned char)decoded[i])) { ok = false; break; }
        decoded[i] = (char)lower((unsigned char)decoded[i]);
    }
    if (!ok || dn == 0) { free(decoded); return false; }
    if (last_part_is_number(decoded, dn)) {
        uint32_t v;
        bool r = parse_ipv4(decoded, dn, &v);
        free(decoded);
        if (!r) return false;
        out->kind = URL_HOST_IPV4;
        out->ipv4 = v;
        return true;
    }
    out->kind = URL_HOST_DOMAIN;
    out->domain = decoded;
    return true;
}

/* §3.5 Host parsing's HOST PARSER, AS ITS OWN ENTRY, because a host is parsed in places that have no URL
   to parse it into.
   HTML §7.1.1.2's `document.domain` setter is one: its step 2 is "let hostSuffix be the result of PARSING
   hostSuffixString" and there is no scheme, no base and no record anywhere in that algorithm — the answer is a
   HOST and the caller compares it against another host. Routing that through a scratch URL would make the
   answer depend on a scheme the algorithm never mentions (`isNotSpecial` decides between the domain parser and
   the opaque-host parser, so a scratch `sc:` URL would percent-encode where the standard wants domain-to-ASCII).
   `is_opaque` is §4.2's own parameter. `*out` is left zeroed on failure and is the CALLER's to url_host_free
   whatever the answer was. */
bool url_parse_host(UrlHost *out, const char *s, size_t len, bool is_opaque)
{
    DCHECK(out != NULL && s != NULL,
           "§3.5 Host parsing's host parser was called with nothing to parse or nowhere to put it");
    if (parse_host(s, len, is_opaque, out)) return true;
    /* ZEROED ON FAILURE, and asserted rather than re-zeroed here: §4.2's parser clears `out` before it starts
       and every failure path of it returns before allocating, so a partially built host arriving here is that
       contract broken — and quietly memsetting it would turn a LEAK into a clean-looking return. */
    DCHECK(out->kind == URL_HOST_NULL && out->domain == NULL,
           "§3.5 Host parsing's host parser left a partially built host behind on FAILURE — whatever it "
           "allocated is now unreachable, and the caller is about to free a record that no longer names it");
    return false;
}

/* §3.6 Host serializing's host serializer. The IPv6 form is the compressed one, which is why the record
   keeps the pieces. */
char *url_serialize_host(const UrlHost *h)
{
    UStr o;
    ustr_init(&o);
    switch (h->kind) {
    case URL_HOST_DOMAIN:
    case URL_HOST_OPAQUE:
        ustr_puts(&o, h->domain ? h->domain : "");
        break;
    case URL_HOST_IPV4: {
        char buf[16];
        uint32_t v = h->ipv4;
        snprintf(buf, sizeof buf, "%u.%u.%u.%u", (v >> 24) & 255, (v >> 16) & 255, (v >> 8) & 255, v & 255);
        ustr_puts(&o, buf);
        break;
    }
    case URL_HOST_IPV6: {
        /* the longest run of two or more zero pieces is the one that compresses, and only that one */
        int best = -1, best_len = 0, i, run = -1, run_len = 0;
        for (i = 0; i < 8; i++) {
            if (h->ipv6[i] == 0) {
                if (run < 0) { run = i; run_len = 1; } else run_len++;
                if (run_len > best_len) { best = run; best_len = run_len; }
            } else {
                run = -1; run_len = 0;
            }
        }
        if (best_len < 2) best = -1;
        ustr_putc(&o, '[');
        for (i = 0; i < 8; i++) {
            if (best >= 0 && i == best) {
                ustr_puts(&o, i == 0 ? "::" : ":");
                i += best_len - 1;
                continue;
            }
            {
                char buf[8];
                snprintf(buf, sizeof buf, "%x", h->ipv6[i]);
                ustr_puts(&o, buf);
            }
            if (i != 7) ustr_putc(&o, ':');
        }
        ustr_putc(&o, ']');
        break;
    }
    default:
        break;   /* null and empty both serialize to nothing */
    }
    return ustr_take(&o);
}

/* `host` and `port` AS THEY ARE READ — the same serialization for URL and for Location, which is why they are
   here and not written twice. §5.1's `host` is the host with the port appended when there is one; `port` is
   the empty string when the port is null, which is what a default port becomes at parse time. */
char *url_serialize_host_port(const UrlRecord *u)
{
    UStr o;
    char *h;
    ustr_init(&o);
    if (u->host.kind == URL_HOST_NULL) return ustr_take(&o);
    h = url_serialize_host(&u->host);
    ustr_puts(&o, h);
    free(h);
    if (u->port >= 0) { char b[8]; snprintf(b, sizeof b, ":%d", u->port); ustr_puts(&o, b); }
    return ustr_take(&o);
}

char *url_serialize_port(const UrlRecord *u)
{
    char b[8];
    if (u->port < 0) return xstrdup("");
    snprintf(b, sizeof b, "%d", u->port);
    return xstrdup(b);
}

/* §4.5's "URL PATH SERIALIZING", which is what §5.1's `pathname` returns: the opaque path, or the segments
   each preceded by a slash. The `/.` prefix is NOT here — that belongs to the whole-URL serializer, and
   putting it here made `pathname` report `/.//path` where the spec says `//path`. */
char *url_serialize_path(const UrlRecord *u)
{
    UStr o;
    int i;
    ustr_init(&o);
    if (u->opaque_path) { ustr_puts(&o, u->opaque_path); return ustr_take(&o); }
    for (i = 0; i < u->npath; i++) {
        ustr_putc(&o, '/');
        ustr_puts(&o, u->path[i]);
    }
    return ustr_take(&o);
}

char *url_serialize(const UrlRecord *u, bool exclude_fragment)
{
    UStr o;
    char *host, *path;

    ustr_init(&o);
    ustr_puts(&o, u->scheme ? u->scheme : "");
    ustr_putc(&o, ':');
    if (u->host.kind != URL_HOST_NULL) {
        ustr_puts(&o, "//");
        if ((u->username && *u->username) || (u->password && *u->password)) {
            ustr_puts(&o, u->username ? u->username : "");
            if (u->password && *u->password) { ustr_putc(&o, ':'); ustr_puts(&o, u->password); }
            ustr_putc(&o, '@');
        }
        host = url_serialize_host(&u->host);
        ustr_puts(&o, host);
        free(host);
        if (u->port >= 0) {
            char buf[8];
            snprintf(buf, sizeof buf, ":%d", u->port);
            ustr_puts(&o, buf);
        }
    }
    /* §4.5: a host-less URL whose first segment is empty gets `/.` in FRONT of its path, so the result cannot
       be re-read as an authority — `/​/path` would parse back with the host `path`. It is the SERIALIZER's
       step and not the path's, which is why `pathname` does not show it. */
    if (u->host.kind == URL_HOST_NULL && !u->opaque_path && u->npath > 1 && u->path[0][0] == 0)
        ustr_puts(&o, "/.");
    path = url_serialize_path(u);
    ustr_puts(&o, path);
    free(path);
    if (u->query) { ustr_putc(&o, '?'); ustr_puts(&o, u->query); }
    if (!exclude_fragment && u->fragment) { ustr_putc(&o, '#'); ustr_puts(&o, u->fragment); }
    return ustr_take(&o);
}

/* §4.7's ORIGIN OF A URL, SERIALIZED. THE RULE ITSELF LIVES IN core/url/origin.c, WHICH OWNS THE TYPE — an
   origin is a RECORD (a nonce for the opaque kind, a scheme/host/port/domain tuple otherwise) and this is one
   operation over it, so this file no longer holds a second copy of §4.7's scheme switch. The copy mattered:
   the two answers were the same only while nothing compared origins by IDENTITY, and every same-origin check
   in the engine now does. */
char *url_serialize_origin(const UrlRecord *u)
{
    return origin_serialize_of_url(u);
}

/* ---- §4.4's basic URL parser ------------------------------------------------------------------------------ */

enum {
    ST_SCHEME_START, ST_SCHEME, ST_NO_SCHEME, ST_SPECIAL_RELATIVE_OR_AUTHORITY, ST_PATH_OR_AUTHORITY,
    ST_RELATIVE, ST_RELATIVE_SLASH, ST_SPECIAL_AUTHORITY_SLASHES, ST_SPECIAL_AUTHORITY_IGNORE_SLASHES,
    ST_AUTHORITY, ST_HOST, ST_PORT, ST_FILE, ST_FILE_SLASH, ST_FILE_HOST, ST_PATH_START, ST_PATH,
    ST_OPAQUE_PATH, ST_QUERY, ST_FRAGMENT,
    /* §4.4 lists `hostname state` as its own state; it differs from host state only in refusing the `:` that
       would start a port, so it is spelled as a distinct OVERRIDE value over the one implementation rather
       than as a copy of the state. */
    ST_HOSTNAME_OVERRIDE,
};

/* §4.2 "URL miscellaneous": "A URL cannot have a username/password/port if its host is null or the empty
   string, or its scheme is "file"." The three setters that write those parts all return early on it.
   THE QUOTATION SAID "the empty host" AND THE STANDARD SAYS "the empty string" — one word, and the word is
   the one that matters here: the EMPTY HOST is §4.1's own named host value, so the mis-transcription read as
   a claim about a host variant rather than about a host that serializes to nothing, which is a different
   predicate over the same three setters.
   IT CARRIES THE SPEC'S WHOLE NAME AND IS PUBLIC. It was `url_cannot_have_credentials`, private — a name that
   drops the PORT, which is the one of the three another standard asks about: HTML §7.2.4's port setter opens
   with this predicate word for word. A shortened name invites the reader who needs the port arm to re-read
   three fields in their own file, which is the second answer that drifts. (The section is §4.2, not §4.1 as
   the line above this used to cite: §4.1 is URL representation and defines the record's FIELDS; the
   predicates over them — special, includes credentials, opaque path, this one — are §4.2's.) */
bool url_cannot_have_username_password_port(const UrlRecord *u)
{
    return u->host.kind == URL_HOST_NULL || u->host.kind == URL_HOST_EMPTY ||
           (u->scheme && !strcmp(u->scheme, "file"));
}

static bool url_includes_credentials(const UrlRecord *u)
{
    return (u->username && *u->username) || (u->password && *u->password);
}

/* The query state's percent-encode after encoding of the buffer `p[0 .. n)`, UTF-8, with `set`. The state sets the
   encoding to UTF-8 for a URL that is not special and for ws and wss. */
static void url_put_query(UStr *t, const char *p, size_t n, int set, const char *scheme, int encoding)
{
    int out = encoding_output_encoding(encoding);
    char *scalar, *bytes;
    size_t sn, bn;

    if (out == encoding_utf8() || set != URL_SET_SPECIAL_QUERY || !strcmp(scheme, "ws") || !strcmp(scheme, "wss")) {
        ustr_put_encoded(t, p, n, set);
        return;
    }
    scalar = encoding_scalar_value_string(p, n, &sn);
    CHECK(scalar != NULL, "url: OOM reading a query to encode");
    bytes = encoding_encode(out, scalar, sn, ENCODE_PERCENT_REFERENCE, &bn);
    ustr_put_encoded(t, bytes, bn, set);
    free(bytes);
    free(scalar);
}

/* §4.4 WITH A STATE OVERRIDE is the same algorithm entered part-way through, and every setter is one call to
   it. The override also changes what several states DO — a scheme that would change specialness is refused
   rather than applied, and the host, port and hostname states return the moment they have their answer
   instead of running on into the path. Writing the setters as field assignments instead would be eleven
   places to get `u.protocol = "https:"` wrong; this is one. */
static bool url_parse_into(UrlRecord *url, const char *input_raw, size_t raw_len, const UrlRecord *base,
                           int encoding, int state_override, int *eof_state, unsigned *from_base)
{
    char *input;
    size_t len = 0, i;
    /* the hostname override runs the HOST state; only its `:` arm differs, which the override value selects */
    int state = state_override < 0 ? ST_SCHEME_START
              : (state_override == ST_HOSTNAME_OVERRIDE ? ST_HOST : state_override);
    size_t pointer;
    UStr buffer;
    int at_sign_seen = 0, inside_brackets = 0, password_token_seen = 0;
    bool ok = false;

    if (state_override < 0)
        url_record_init(url);
    if (from_base) *from_base = 0;
    ustr_init(&buffer);

    /* §4.4 steps 1-3. The leading/trailing C0-control-or-space STRIP is step 1, which runs only "if url is not
       given" — so a SETTER does not strip, and `u.protocol = "\0http"` therefore fails to parse and leaves the
       URL alone rather than quietly setting `http`. The tab/newline removal is step 3 and is unconditional,
       which is why those three characters ARE stripped from a setter's input. */
    input = lexbor_malloc(raw_len + 1);
    CHECK(input, "url: OOM copying a URL input");
    {
        size_t b = 0, e = raw_len;
        if (state_override < 0) {
            while (b < e && (unsigned char)input_raw[b] <= 0x20) b++;
            /* A prefix (`eof_state`) is not the input's end, so its trailing bytes are not stripped. */
            while (!eof_state && e > b && (unsigned char)input_raw[e - 1] <= 0x20) e--;
        }
        for (i = b; i < e; i++) {
            char c = input_raw[i];
            if (c == 0x09 || c == 0x0a || c == 0x0d) continue;
            input[len++] = c;
        }
    }
    input[len] = 0;

    if (state_override < 0) {
        url->scheme = xstrdup("");
        url->username = xstrdup("");
        url->password = xstrdup("");
    }

    /* The pointer walks one PAST the end: the spec's EOF is a real position every state may act on. */
    for (pointer = 0; pointer <= len; pointer++) {
        int c = (pointer < len) ? (unsigned char)input[pointer] : -1;
        int reprocess = 1;
        /* The first arrival alone: §4.4's authority state reads its bytes again once their end has ended it. */
        if (c < 0 && eof_state && *eof_state < 0) *eof_state = state;
        while (reprocess) {
            reprocess = 0;
            switch (state) {
            case ST_SCHEME_START:
                if (c >= 0 && is_ascii_alpha(c)) { ustr_putc(&buffer, (char)lower(c)); state = ST_SCHEME; }
                else if (state_override >= 0) goto fail;   /* §4.4: a setter's non-alpha start IS a failure */
                /* §4.4 "decrease pointer by 1" and the loop's increment cancel: the SAME character is
                   reprocessed in no-scheme state. Writing the decrement literally and leaving `c` behind made
                   the next state read a character that was not in the input — `new URL("./foo", base)` came
                   out as `/%FE./foo`, which is that stale byte percent-encoded into the path. */
                else { state = ST_NO_SCHEME; reprocess = 1; }
                break;

            case ST_SCHEME:
                if (c >= 0 && (is_ascii_alnum(c) || c == '+' || c == '-' || c == '.')) {
                    ustr_putc(&buffer, (char)lower(c));
                } else if (c == ':') {
                    const char *nb = buffer.p ? buffer.p : "";
                    if (state_override >= 0) {
                        /* §4.4 refuses a scheme change that would change SPECIALNESS, that would give a
                           `file:` URL credentials or a port, or that would make a credential-bearing URL
                           `file:` — each of those would leave a record no parse could have produced. */
                        if (url_scheme_is_special(url->scheme) != url_scheme_is_special(nb)) goto done_ok;
                        if (!strcmp(nb, "file") && (url_includes_credentials(url) || url->port >= 0))
                            goto done_ok;
                        if (!strcmp(url->scheme, "file") && url->host.kind == URL_HOST_EMPTY) goto done_ok;
                    }
                    free(url->scheme);
                    url->scheme = xstrdup(nb);
                    ustr_free(&buffer);
                    if (state_override >= 0) {
                        if (url->port == url_default_port(url->scheme)) url->port = -1;
                        goto done_ok;
                    }
                    if (!strcmp(url->scheme, "file")) {
                        state = ST_FILE;
                    } else if (url_scheme_is_special(url->scheme) && base &&
                               base->scheme && !strcmp(base->scheme, url->scheme)) {
                        state = ST_SPECIAL_RELATIVE_OR_AUTHORITY;
                    } else if (url_scheme_is_special(url->scheme)) {
                        state = ST_SPECIAL_AUTHORITY_SLASHES;
                    } else if (pointer + 1 < len && input[pointer + 1] == '/') {
                        state = ST_PATH_OR_AUTHORITY;
                        pointer++;
                    } else {
                        free(url->opaque_path);
                        url->opaque_path = xstrdup("");
                        state = ST_OPAQUE_PATH;
                    }
                } else if (state_override >= 0) {
                    goto fail;
                } else {
                    /* not a scheme after all: start over from the beginning in no-scheme state */
                    ustr_free(&buffer);
                    state = ST_NO_SCHEME;
                    pointer = (size_t)-1;   /* the for's ++ brings it back to 0 */
                    goto next_char;
                }
                break;

            case ST_NO_SCHEME:
                if (!base || (base->opaque_path && c != '#')) goto fail;
                if (base->opaque_path && c == '#') {
                    free(url->scheme); url->scheme = xstrdup(base->scheme);
                    free(url->opaque_path); url->opaque_path = xstrdup(base->opaque_path);
                    if (base->query) url->query = xstrdup(base->query);
                    if (from_base) *from_base = URL_FROM_BASE_PATH | URL_FROM_BASE_QUERY;
                    free(url->fragment); url->fragment = xstrdup("");
                    state = ST_FRAGMENT;
                } else if (strcmp(base->scheme, "file")) {
                    state = ST_RELATIVE;
                    reprocess = 1;
                } else {
                    state = ST_FILE;
                    reprocess = 1;
                }
                break;

            case ST_SPECIAL_RELATIVE_OR_AUTHORITY:
                if (c == '/' && pointer + 1 < len && input[pointer + 1] == '/') {
                    state = ST_SPECIAL_AUTHORITY_IGNORE_SLASHES;
                    pointer++;
                } else {
                    state = ST_RELATIVE;
                    reprocess = 1;
                }
                break;

            case ST_PATH_OR_AUTHORITY:
                if (c == '/') state = ST_AUTHORITY;
                else { state = ST_PATH; reprocess = 1; }
                break;

            case ST_RELATIVE:
                DCHECK(base != NULL && strcmp(base->scheme, "file") != 0,
                       "the relative state was entered with no base or with a file base — §4.4 asserts both");
                free(url->scheme); url->scheme = xstrdup(base->scheme);
                if (c == '/' || (c == '\\' && url_scheme_is_special(url->scheme))) {
                    state = ST_RELATIVE_SLASH;
                } else {
                    int k;
                    free(url->username); url->username = xstrdup(base->username);
                    free(url->password); url->password = xstrdup(base->password);
                    url_host_free(&url->host);
                    url->host.kind = base->host.kind;
                    url->host.ipv4 = base->host.ipv4;
                    memcpy(url->host.ipv6, base->host.ipv6, sizeof url->host.ipv6);
                    if (base->host.domain) url->host.domain = xstrdup(base->host.domain);
                    url->port = base->port;
                    for (k = 0; k < base->npath; k++) path_push(url, base->path[k], strlen(base->path[k]));
                    if (c == '?') {
                        free(url->query); url->query = xstrdup("");
                        if (from_base) *from_base = URL_FROM_BASE_PATH;
                        state = ST_QUERY;
                    } else if (c == '#') {
                        if (base->query) url->query = xstrdup(base->query);
                        if (from_base) *from_base = URL_FROM_BASE_PATH | URL_FROM_BASE_QUERY;
                        free(url->fragment); url->fragment = xstrdup("");
                        state = ST_FRAGMENT;
                    } else if (c != -1) {
                        if (base->query) { /* the base's query is dropped, per §4.4 */ }
                        path_shorten(url);
                        state = ST_PATH;
                        reprocess = 1;
                    } else {
                        if (base->query) url->query = xstrdup(base->query);
                        if (from_base) *from_base = URL_FROM_BASE_PATH | URL_FROM_BASE_QUERY;
                    }
                }
                break;

            case ST_RELATIVE_SLASH:
                if (url_scheme_is_special(url->scheme) && (c == '/' || c == '\\')) {
                    state = ST_SPECIAL_AUTHORITY_IGNORE_SLASHES;
                } else if (c == '/') {
                    state = ST_AUTHORITY;
                } else {
                    free(url->username); url->username = xstrdup(base->username);
                    free(url->password); url->password = xstrdup(base->password);
                    url_host_free(&url->host);
                    url->host.kind = base->host.kind;
                    url->host.ipv4 = base->host.ipv4;
                    memcpy(url->host.ipv6, base->host.ipv6, sizeof url->host.ipv6);
                    if (base->host.domain) url->host.domain = xstrdup(base->host.domain);
                    url->port = base->port;
                    state = ST_PATH;
                    reprocess = 1;
                }
                break;

            case ST_SPECIAL_AUTHORITY_SLASHES:
                if (c == '/' && pointer + 1 < len && input[pointer + 1] == '/') {
                    state = ST_SPECIAL_AUTHORITY_IGNORE_SLASHES;
                    pointer++;
                } else {
                    state = ST_SPECIAL_AUTHORITY_IGNORE_SLASHES;
                    reprocess = 1;
                }
                break;

            case ST_SPECIAL_AUTHORITY_IGNORE_SLASHES:
                if (c != '/' && c != '\\') { state = ST_AUTHORITY; reprocess = 1; }
                break;

            case ST_AUTHORITY:
                if (c == '@') {
                    size_t k;
                    if (at_sign_seen) {
                        UStr t;
                        ustr_init(&t);
                        ustr_puts(&t, "%40");
                        ustr_put(&t, buffer.p ? buffer.p : "", buffer.n);
                        ustr_free(&buffer);
                        buffer = t;
                    }
                    at_sign_seen = 1;
                    for (k = 0; k < buffer.n; k++) {
                        char ch = buffer.p[k];
                        if (ch == ':' && !password_token_seen) { password_token_seen = 1; continue; }
                        {
                            UStr t;
                            char *cur = password_token_seen ? url->password : url->username;
                            ustr_init(&t);
                            ustr_puts(&t, cur);
                            ustr_put_encoded(&t, &ch, 1, URL_SET_USERINFO);
                            free(cur);
                            if (password_token_seen) url->password = ustr_take(&t);
                            else url->username = ustr_take(&t);
                        }
                    }
                    ustr_free(&buffer);
                } else if (c == -1 || c == '/' || c == '?' || c == '#' ||
                           (c == '\\' && url_scheme_is_special(url->scheme))) {
                    if (at_sign_seen && buffer.n == 0) goto fail;
                    pointer -= buffer.n + 1;
                    ustr_free(&buffer);
                    state = ST_HOST;
                    goto next_char;
                } else {
                    ustr_putc(&buffer, (char)c);
                }
                break;

            case ST_HOST:
                if (state_override >= 0 && url->scheme && !strcmp(url->scheme, "file")) {
                    pointer--;
                    state = ST_FILE_HOST;
                    goto next_char;
                }
                if (c == ':' && !inside_brackets) {
                    UrlHost h;
                    /* §4.4: `u.hostname = "x:8080"` stops AT the colon — the hostname setter is not a host
                       setter, and writing the port through it is exactly what the override refuses. */
                    if (state_override == ST_HOSTNAME_OVERRIDE) goto done_ok;
                    if (buffer.n == 0) goto fail;
                    if (!parse_host(buffer.p, buffer.n, !url_scheme_is_special(url->scheme), &h)) goto fail;
                    url_host_free(&url->host);
                    url->host = h;
                    ustr_free(&buffer);
                    state = ST_PORT;
                } else if (c == -1 || c == '/' || c == '?' || c == '#' ||
                           (c == '\\' && url_scheme_is_special(url->scheme))) {
                    UrlHost h;
                    pointer--;
                    if (url_scheme_is_special(url->scheme) && buffer.n == 0) goto fail;
                    if (state_override >= 0 && buffer.n == 0 &&
                        (url_includes_credentials(url) || url->port >= 0)) goto done_ok;
                    if (!parse_host(buffer.p ? buffer.p : "", buffer.n,
                                    !url_scheme_is_special(url->scheme), &h)) goto fail;
                    url_host_free(&url->host);
                    url->host = h;
                    ustr_free(&buffer);
                    if (state_override >= 0) goto done_ok;
                    state = ST_PATH_START;
                    goto next_char;
                } else {
                    if (c == '[') inside_brackets = 1;
                    if (c == ']') inside_brackets = 0;
                    ustr_putc(&buffer, (char)c);
                }
                break;

            case ST_PORT:
                if (c >= 0 && is_ascii_digit(c)) {
                    ustr_putc(&buffer, (char)c);
                } else if (c == -1 || c == '/' || c == '?' || c == '#' ||
                           (c == '\\' && url_scheme_is_special(url->scheme)) || state_override >= 0) {
                    /* §4.4's port state ends on "or state override is given" — which is why `u.port = "90\0"`
                       is port 90 and not a failure: a setter takes the digits it has and stops, where a fresh
                       parse would call the same character invalid. */
                    if (buffer.n) {
                        long v = 0;
                        size_t k;
                        for (k = 0; k < buffer.n; k++) {
                            v = v * 10 + (buffer.p[k] - '0');
                            if (v > 65535) goto fail;
                        }
                        url->port = (v == url_default_port(url->scheme)) ? -1 : (int)v;
                        ustr_free(&buffer);
                    }
                    if (state_override >= 0) goto done_ok;
                    state = ST_PATH_START;
                    reprocess = 1;
                } else {
                    goto fail;
                }
                break;

            case ST_FILE:
                free(url->scheme); url->scheme = xstrdup("file");
                url_host_free(&url->host);
                url->host.kind = URL_HOST_EMPTY;
                if (c == '/' || c == '\\') {
                    state = ST_FILE_SLASH;
                } else if (base && !strcmp(base->scheme, "file")) {
                    int k;
                    url_host_free(&url->host);
                    url->host.kind = base->host.kind;
                    url->host.ipv4 = base->host.ipv4;
                    memcpy(url->host.ipv6, base->host.ipv6, sizeof url->host.ipv6);
                    if (base->host.domain) url->host.domain = xstrdup(base->host.domain);
                    for (k = 0; k < base->npath; k++) path_push(url, base->path[k], strlen(base->path[k]));
                    if (c == '?') {
                        free(url->query); url->query = xstrdup("");
                        if (from_base) *from_base = URL_FROM_BASE_PATH;
                        state = ST_QUERY;
                    } else if (c == '#') {
                        if (base->query) url->query = xstrdup(base->query);
                        if (from_base) *from_base = URL_FROM_BASE_PATH | URL_FROM_BASE_QUERY;
                        free(url->fragment); url->fragment = xstrdup("");
                        state = ST_FRAGMENT;
                    } else if (c != -1) {
                        /* a Windows drive letter starts a fresh path rather than continuing the base's */
                        if (!(len - pointer >= 2 && is_windows_drive(input + pointer, 2) &&
                              (len - pointer == 2 || strchr("/\\?#", input[pointer + 2]))))
                            path_shorten(url);
                        else
                            while (url->npath) path_pop(url);
                        state = ST_PATH;
                        reprocess = 1;
                    } else {
                        /* EOF with a file base takes the base's QUERY too — §4.4 sets host, path AND query
                           together, and leaving the query out made `new URL("", "file:///t?q#f")` come back
                           as `file:///t`, silently dropping the query the base carried. */
                        if (base->query) url->query = xstrdup(base->query);
                        if (from_base) *from_base = URL_FROM_BASE_PATH | URL_FROM_BASE_QUERY;
                    }
                } else {
                    state = ST_PATH;
                    reprocess = 1;
                }
                break;

            case ST_FILE_SLASH:
                if (c == '/' || c == '\\') {
                    state = ST_FILE_HOST;
                } else {
                    if (base && !strcmp(base->scheme, "file")) {
                        url_host_free(&url->host);
                        url->host.kind = base->host.kind;
                        url->host.ipv4 = base->host.ipv4;
                        memcpy(url->host.ipv6, base->host.ipv6, sizeof url->host.ipv6);
                        if (base->host.domain) url->host.domain = xstrdup(base->host.domain);
                        if (!(len - pointer >= 2 && is_windows_drive(input + pointer, 2)) &&
                            base->npath > 0 && is_normalized_drive(base->path[0]))
                            path_push(url, base->path[0], strlen(base->path[0]));
                    }
                    state = ST_PATH;
                    reprocess = 1;
                }
                break;

            case ST_FILE_HOST:
                if (c == -1 || c == '/' || c == '\\' || c == '?' || c == '#') {
                    pointer--;
                    if (is_windows_drive(buffer.p ? buffer.p : "", buffer.n)) {
                        /* NOT A HOST AT ALL: `file://C:/` is a PATH, and §4.4 keeps the buffer so the path
                           state consumes it as the first segment. Freeing it here dropped the drive letter,
                           so `file://C:/` came out as `file:////` — a different URL with an empty host. */
                        state = ST_PATH;
                        goto next_char;
                    } else if (buffer.n == 0) {
                        url_host_free(&url->host);
                        url->host.kind = URL_HOST_EMPTY;
                        if (state_override >= 0) { ustr_free(&buffer); goto done_ok; }
                        state = ST_PATH_START;
                    } else {
                        UrlHost h;
                        if (!parse_host(buffer.p, buffer.n, false, &h)) goto fail;
                        if (h.kind == URL_HOST_DOMAIN && h.domain && !strcmp(h.domain, "localhost")) {
                            url_host_free(&h);
                            h.kind = URL_HOST_EMPTY;
                        }
                        url_host_free(&url->host);
                        url->host = h;
                        ustr_free(&buffer);
                        if (state_override >= 0) goto done_ok;
                        state = ST_PATH_START;
                    }
                    ustr_free(&buffer);
                    goto next_char;
                }
                ustr_putc(&buffer, (char)c);
                break;

            case ST_PATH_START:
                if (url_scheme_is_special(url->scheme)) {
                    state = ST_PATH;
                    if (c != '/' && c != '\\') reprocess = 1;
                } else if (state_override < 0 && c == '?') {
                    free(url->query); url->query = xstrdup("");
                    state = ST_QUERY;
                } else if (state_override < 0 && c == '#') {
                    free(url->fragment); url->fragment = xstrdup("");
                    state = ST_FRAGMENT;
                } else if (c != -1) {
                    state = ST_PATH;
                    if (c != '/') reprocess = 1;
                } else if (state_override >= 0 && url->host.kind == URL_HOST_NULL) {
                    /* §4.4's last path-start clause, which only a SETTER reaches: an empty pathname on a
                       host-less URL is one EMPTY SEGMENT, not no path at all — `foo:/some/path` with
                       `pathname = ""` is `foo:/`, and without this it collapsed to `foo:` and could never get
                       a path back. */
                    path_push(url, "", 0);
                }
                break;

            case ST_PATH:
                /* §4.4: `?` and `#` end the path only when NO state override is given. A setter is writing one
                   component, so they are ordinary path characters there and get percent-encoded —
                   `u.pathname = "?"` is `/%3F`, and terminating on them made it `/?`, which is a query. */
                if (c == -1 || c == '/' || (c == '\\' && url_scheme_is_special(url->scheme)) ||
                    (state_override < 0 && (c == '?' || c == '#'))) {
                    const char *b = buffer.p ? buffer.p : "";
                    if (seg_is_dotdot(b)) {
                        path_shorten(url);
                        if (c != '/' && !(c == '\\' && url_scheme_is_special(url->scheme)))
                            path_push(url, "", 0);
                    } else if (seg_is_dot(b) && c != '/' &&
                               !(c == '\\' && url_scheme_is_special(url->scheme))) {
                        path_push(url, "", 0);
                    } else if (!seg_is_dot(b)) {
                        if (!strcmp(url->scheme, "file") && url->npath == 0 && is_windows_drive(b, buffer.n)) {
                            char fixed[3] = { b[0], ':', 0 };
                            path_push(url, fixed, 2);
                        } else {
                            path_push(url, b, buffer.n);
                        }
                    }
                    ustr_free(&buffer);
                    if (c == '?') { free(url->query); url->query = xstrdup(""); state = ST_QUERY; }
                    else if (c == '#') { free(url->fragment); url->fragment = xstrdup(""); state = ST_FRAGMENT; }
                } else {
                    ustr_put_encoded(&buffer, (const char *)&(char){ (char)c }, 1, URL_SET_PATH);
                }
                break;

            /* The bytes this state appends gather in `buffer`, which reaches the record as the state ends: a `data:`
               URL's opaque path is as long as the resource it carries. */
            case ST_OPAQUE_PATH:
                if (c == '?' || c == '#' || c == -1) ustr_append_to(&url->opaque_path, &buffer);
                if (c == '?') {
                    free(url->query); url->query = xstrdup("");
                    state = ST_QUERY;
                } else if (c == '#') {
                    free(url->fragment); url->fragment = xstrdup("");
                    state = ST_FRAGMENT;
                } else if (c != -1) {
                    /* §4.4's ONE special case in this state: a SPACE becomes `%20` when what REMAINS starts
                       with `?` or `#`, and stays a literal space otherwise. The C0 control set does not encode
                       space, so without this `non-special:opaque  ?hi` kept both spaces literal — and a
                       trailing space before a terminator is exactly what re-parsing would strip. */
                    if (c == ' ' && pointer + 1 < len && (input[pointer + 1] == '?' || input[pointer + 1] == '#'))
                        ustr_puts(&buffer, "%20");
                    else
                        ustr_put_encoded(&buffer, (const char *)&(char){ (char)c }, 1, URL_SET_C0);
                }
                break;

            case ST_QUERY:
                /* Same rule: `#` ends the query only without a state override, so `u.search = "#"` encodes it. */
                if ((state_override < 0 && c == '#') || c == -1) {
                    UStr t;
                    int set = url_scheme_is_special(url->scheme) ? URL_SET_SPECIAL_QUERY : URL_SET_QUERY;
                    ustr_init(&t);
                    ustr_puts(&t, url->query ? url->query : "");
                    url_put_query(&t, buffer.p ? buffer.p : "", buffer.n, set, url->scheme, encoding);
                    free(url->query);
                    url->query = ustr_take(&t);
                    ustr_free(&buffer);
                    if (c == '#') { free(url->fragment); url->fragment = xstrdup(""); state = ST_FRAGMENT; }
                } else {
                    ustr_putc(&buffer, (char)c);
                }
                break;

            case ST_FRAGMENT:
                if (c == -1) ustr_append_to(&url->fragment, &buffer);
                else ustr_put_encoded(&buffer, (const char *)&(char){ (char)c }, 1, URL_SET_FRAGMENT);
                break;

            default:
                DFAIL("the URL parser reached a state it does not define");
            }
        }
    next_char: ;
    }
done_ok:
    ok = true;

fail:
    ustr_free(&buffer);
    free(input);
    /* A SETTER THAT FAILS LEAVES THE URL ALONE. §6.1's setters "return" on a parse failure, so wiping the
       record here would turn a no-op into a destroyed URL — only a fresh parse owns what it built. And HTML
       §7.2.4's setters depend on it twice over: each of them parses into a COPY of the Location's url, so a
       refusal that wiped the copy would navigate to an empty URL rather than doing nothing. */
    if (!ok && state_override < 0) {
        url_record_free(url);
        url_record_init(url);
    }
    return ok;
}

/* The solver sees every parse made here (solve_url_parsed): an @S candidate's bytes may reach a URL sink through
   a getter that parses and serializes them, and the sink's breakout is derived where they first entered a parse. */
bool url_parse(UrlRecord *out, const char *input, size_t len, const UrlRecord *base)
{
    bool ok = url_parse_into(out, input, len, base, encoding_utf8(), -1, NULL, NULL);

    solve_url_parsed(input, len, base, ok ? out : NULL);
    return ok;
}

bool url_parse_in_encoding(UrlRecord *out, const char *input, size_t len, const UrlRecord *base, int encoding)
{
    bool ok = url_parse_into(out, input, len, base, encoding, -1, NULL, NULL);

    solve_url_parsed(input, len, base, ok ? out : NULL);
    return ok;
}

bool url_parse_from_base(UrlRecord *out, const char *input, size_t len, const UrlRecord *base, int encoding,
                         unsigned *from_base)
{
    bool ok = url_parse_into(out, input, len, base, encoding, -1, NULL, from_base);

    DCHECK(base != NULL || !*from_base, "a parse with no base answered that a component is the base's");
    solve_url_parsed(input, len, base, ok ? out : NULL);
    return ok;
}

/* url_prefix_state, with the record the prefix's bytes build left in `out` (initialised here; the caller frees). */
static UrlPrefixState url_prefix_parse(const char *prefix, size_t len, const UrlRecord *base, int encoding,
                                       UrlRecord *out)
{
    int st = -1;

    (void)url_parse_into(out, prefix, len, base, encoding, -1, &st, NULL);
    switch (st) {
    case -1:                                  return URL_PREFIX_FAILED;
    case ST_SCHEME_START:                     return URL_PREFIX_SCHEME_START;
    case ST_SCHEME:                           return URL_PREFIX_SCHEME;
    case ST_NO_SCHEME:                        return URL_PREFIX_NO_SCHEME;
    case ST_SPECIAL_RELATIVE_OR_AUTHORITY:    return URL_PREFIX_SPECIAL_RELATIVE_OR_AUTHORITY;
    case ST_PATH_OR_AUTHORITY:                return URL_PREFIX_PATH_OR_AUTHORITY;
    case ST_RELATIVE:                         return URL_PREFIX_RELATIVE;
    case ST_RELATIVE_SLASH:                   return URL_PREFIX_RELATIVE_SLASH;
    case ST_SPECIAL_AUTHORITY_SLASHES:        return URL_PREFIX_SPECIAL_AUTHORITY_SLASHES;
    case ST_SPECIAL_AUTHORITY_IGNORE_SLASHES: return URL_PREFIX_SPECIAL_AUTHORITY_IGNORE_SLASHES;
    case ST_AUTHORITY:                        return URL_PREFIX_AUTHORITY;
    case ST_FILE:                             return URL_PREFIX_FILE;
    case ST_FILE_SLASH:                       return URL_PREFIX_FILE_SLASH;
    case ST_FILE_HOST:                        return URL_PREFIX_FILE_HOST;
    case ST_PATH_START:                       return URL_PREFIX_PATH_START;
    case ST_PATH:                             return URL_PREFIX_PATH;
    case ST_OPAQUE_PATH:                      return URL_PREFIX_OPAQUE_PATH;
    case ST_QUERY:                            return URL_PREFIX_QUERY;
    case ST_FRAGMENT:                         return URL_PREFIX_FRAGMENT;
    }
    DFAIL("§4.4's basic URL parser first reached the end of a prefix in a state no fresh parse is in there: the "
          "host and port states read an authority already ended, and the hostname override is url_parse_override's");
    return URL_PREFIX_FAILED;
}

UrlPrefixState url_prefix_state(const char *prefix, size_t len, const UrlRecord *base)
{
    UrlRecord u;
    UrlPrefixState s = url_prefix_parse(prefix, len, base, encoding_utf8(), &u);

    url_record_free(&u);
    return s;
}

UrlPrefixState url_prefix_record(const char *prefix, size_t len, const UrlRecord *base, UrlRecord *out)
{
    return url_prefix_parse(prefix, len, base, encoding_utf8(), out);
}

bool url_prefix_decides_host(UrlPrefixState s)
{
    return s == URL_PREFIX_FAILED || s == URL_PREFIX_PATH_START || s == URL_PREFIX_PATH ||
           s == URL_PREFIX_OPAQUE_PATH || s == URL_PREFIX_QUERY || s == URL_PREFIX_FRAGMENT;
}

/* §4.4's STATE OVERRIDE, NAMED BY THE STATE RATHER THAN NUMBERED — the entry another standard reaches this
   parser through. The numbering above is this file's own and stays that way; what crosses the header is the
   spec's vocabulary, so a caller writes the state its own section names ("with copyURL as url and host state
   as state override") and cannot express a state no standard sends it to.
   IT EXISTS BECAUSE THE SETTERS ARE NOT ALL IN THIS FILE. url.h used to publish `url_parse_into` with a raw
   `int state_override` and a comment calling the values private to url.c, which is where the setters live —
   a header that hands out a numbering while saying it is not public, and a claim the URL Standard itself
   contradicts in the scheme state: "This indication of failure is used exclusively by the Location object's
   protocol setter". HTML §7.2.4's setters are the other caller, and they are in core/frame/location.c.
   The mapping is a SWITCH and not a table, so a value added to one enum and not the other is a compile
   diagnostic on the missing case rather than a row that reads as the wrong state. */
bool url_parse_override(UrlRecord *url, const char *input, size_t len, UrlStateOverride state)
{
    int st;

    switch (state) {
    case URL_OVERRIDE_SCHEME_START: st = ST_SCHEME_START; break;
    case URL_OVERRIDE_HOST:         st = ST_HOST;         break;
    case URL_OVERRIDE_HOSTNAME:     st = ST_HOSTNAME_OVERRIDE; break;
    case URL_OVERRIDE_PORT:         st = ST_PORT;         break;
    case URL_OVERRIDE_PATH_START:   st = ST_PATH_START;   break;
    case URL_OVERRIDE_QUERY:        st = ST_QUERY;        break;
    case URL_OVERRIDE_FRAGMENT:     st = ST_FRAGMENT;     break;
    default:
        DFAIL("§4.4's basic URL parser was entered at a state override no standard names — the public enum is "
              "the seven states other specifications invoke this parser at, so a value outside it is a caller "
              "inventing an entry point rather than citing one");
        return false;
    }
    /* §4.4's `base` is not passed with a state override and never can be: every one of the seven states above
       is reached with the record ALREADY built, and a base is what a state before them would have consumed. */
    return url_parse_into(url, input, len, NULL, encoding_utf8(), st, NULL, NULL);
}



/* ---- §5 application/x-www-form-urlencoded's list ------------------------------------------------------
 *
 * It is the URL STANDARD's §5, not URLSearchParams' — that interface is one view over it, and `.formData()`
 * is the other: a Request or a Response whose Content-Type says urlencoded parses its body with exactly this
 * parser. It lived inside url_search_params.c, which is where it was first needed; a second copy for FormData
 * would have been a second place for `+` decoding and the `%` rules to drift. */
char *url_encoded_strdup(const char *s, size_t n)
{
    char *r = lexbor_malloc(n + 1);
    CHECK(r, "url: OOM copying a pair");
    if (n) memcpy(r, s, n);
    r[n] = 0;
    return r;
}

void url_encoded_list_free(UrlEncodedList *l)
{
    int i;
    for (i = 0; i < l->n; i++) { free(l->e[i].name); free(l->e[i].value); }
    free(l->e);
    l->e = NULL; l->n = l->cap = 0;
}

void url_encoded_list_append(UrlEncodedList *l, const char *name, size_t nn, int nhole,
                             const char *value, size_t vn, int vhole)
{
    /* WHAT A HOLE HALF MUST SATISFY IS THAT IT IS MEASURABLE, AND NOT THAT IT IS BRACED. This asserted a brace
       first, on the reasoning that a display shape carries its provenance in braces — and that is true of a
       DECLARED source only. `concolic_source_wrap` requires the braced spelling exactly where
       `concolic_source_encodes(src)` answers, i.e. for a source with a delivery declaration; a modelled
       environment value is minted with a bare dotted path (`navigator.language`), and a derivation over one
       composes on that (`navigator.language.toLowerCase()`). So the brace test would have aborted on the very
       call this whole mechanism was built for, which is what a condition written from a rule rather than from
       the values that reach it does.
       WHAT §5.2 ACTUALLY NEEDS HERE is that the half copies verbatim and measures with strlen, so U+0000 is
       the invariant and it is asserted where the half is BORN rather than where it is written out. */
    DCHECK(!nhole || (name && memchr(name, 0, nn) == NULL),
           "an urlencoded pair's NAME was appended as a hole containing U+0000 — a hole is a concolic's "
           "display shape, and §5.2 copies one verbatim and measures it with strlen, so an embedded NUL would "
           "truncate the half. A real USVString may contain U+0000 and must not be labelled a hole");
    DCHECK(!vhole || (value && memchr(value, 0, vn) == NULL),
           "an urlencoded pair's VALUE was appended as a hole containing U+0000 — a hole is a concolic's "
           "display shape, and §5.2 copies one verbatim and measures it with strlen, so an embedded NUL would "
           "truncate the half. A real USVString may contain U+0000 and must not be labelled a hole");
    if (l->n >= l->cap) {
        l->cap = l->cap ? l->cap * 2 : 8;
        l->e = lexbor_realloc(l->e, (size_t)l->cap * sizeof(UrlEncodedPair));
        CHECK(l->e, "url: OOM growing the list");
    }
    l->e[l->n].name = url_encoded_strdup(name, nn);
    l->e[l->n].value = url_encoded_strdup(value, vn);
    l->e[l->n].nlen = nn;
    l->e[l->n].vlen = vn;
    l->e[l->n].nhole = nhole ? 1u : 0u;
    l->e[l->n].vhole = vhole ? 1u : 0u;
    l->n++;
}

/* ---- §5.1 application/x-www-form-urlencoded parsing ------------------------------------------------------------ */

/* THE PARSER. Split on `&`; each sequence splits at its FIRST `=` (and is all-name when it has none); `+`
   becomes a space in BOTH halves and only then is the percent-decoding run. Doing the two in the other order
   would decode a `%2B` into a `+` and then turn that into a space, which is a different string.
 *
 * AND THE PERCENT-DECODING IS NOT YET THE STRING. Step 3.5: "Let nameString and valueString be the result of
 * running UTF-8 decode without BOM on the percent-decoding of name and value, respectively." The percent-decode
 * answers BYTES, and `a=%FF` answers one byte that no UTF-8 sequence contains — so the decode is the step that
 * makes them text, one U+FFFD per the standard's "replacement" error mode. Storing the raw bytes was invisible
 * through `get`, whose JS string conversion replaces them the same way, and visible through the SERIALIZER,
 * which re-percent-encoded the byte it had been handed: `new URLSearchParams("a=%FF").toString()` answered
 * `a=%FF` where every browser answers `a=%EF%BF%BD`. */
void url_encoded_parse(UrlEncodedList *out, const char *s, size_t len)
{
    size_t i = 0;
    while (i <= len) {
        size_t start = i, eq = (size_t)-1, end;
        while (i < len && s[i] != '&') {
            if (s[i] == '=' && eq == (size_t)-1) eq = i;
            i++;
        }
        end = i;
        i++;   /* past the '&' */
        if (end == start) { if (end >= len) break; else continue; }   /* an empty sequence is skipped */
        {
            const char *nb = s + start, *vb = s + end;
            size_t nn = (eq == (size_t)-1) ? end - start : eq - start;
            size_t vn = (eq == (size_t)-1) ? 0 : end - eq - 1;
            char *nplus = url_encoded_strdup(nb, nn), *vplus;
            char *ndec, *vdec, *nstr, *vstr;
            size_t ndn = 0, vdn = 0, nsn = 0, vsn = 0, k;
            if (eq != (size_t)-1) vb = s + eq + 1;
            vplus = url_encoded_strdup(vb, vn);
            for (k = 0; k < nn; k++) if (nplus[k] == '+') nplus[k] = ' ';
            for (k = 0; k < vn; k++) if (vplus[k] == '+') vplus[k] = ' ';
            ndec = url_percent_decode(nplus, nn, &ndn);
            vdec = url_percent_decode(vplus, vn, &vdn);
            nstr = encoding_utf8_decode_without_bom(ndec, ndn, &nsn);   /* step 3.5 */
            vstr = encoding_utf8_decode_without_bom(vdec, vdn, &vsn);
            url_encoded_list_append(out, nstr, nsn, 0, vstr, vsn, 0);   /* bytes off the wire are always data */
            free(nplus); free(vplus); free(ndec); free(vdec); free(nstr); free(vstr);
        }
        if (end >= len) break;
    }
}

bool url_encoded_list_has_hole(const UrlEncodedList *l)
{
    int i;

    for (i = 0; i < l->n; i++)
        if (l->e[i].nhole || l->e[i].vhole) return true;
    return false;
}

/* §1.3 "percent-encode after encoding" with the urlencoded set, whose own rule writes SPACE as `+`: the
   scalar value string `p[0 .. n)` encoded with `encoding` by Encoding §6.1's encode or fail loop, each byte
   percent-encoded. Owned. */
static char *url_encode_urlencoded(const char *p, size_t n, int encoding)
{
    char *bytes, *out;
    size_t bn;

    if (encoding == encoding_utf8()) return url_percent_encode(p, n, URL_SET_URLENCODED);
    bytes = encoding_encode(encoding, p, n, ENCODE_OR_FAIL, &bn);
    out = url_percent_encode(bytes, bn, URL_SET_URLENCODED);
    free(bytes);
    return out;
}

/* §5.2 application/x-www-form-urlencoded serializing (see url.h). */
char *url_encoded_serialize(const UrlEncodedList *l, int encoding, size_t *out_n)
{
    char *out = NULL;
    size_t cap = 0, n = 0;
    int i;

    for (i = 0; i < l->n; i++) {
        char *en, *ev;
        size_t need;
        /* URL §5.2 application/x-www-form-urlencoded serializing step 3.1, WORD FOR WORD: "Assert: tuple's
           name and tuple's value are scalar value strings."
           It is the serializer's assert and it is about its PRODUCERS — every one of them has to make it hold,
           which §5.1's parser does by running UTF-8 decode without BOM and §6.2's members do by taking
           USVString. It could not be written while the parser stored the raw percent-decoded bytes, because
           the bytes of `a=%FF` are not a scalar value string and this is the line that would have said so. */
        DCHECK(encoding_is_scalar_value_string(l->e[i].name, l->e[i].nlen) &&
               encoding_is_scalar_value_string(l->e[i].value, l->e[i].vlen),
               "§5.2's assert: an urlencoded tuple's name or value is not a scalar value string — the producer "
               "of this list skipped UTF-8 decode without BOM");
        /* A hole's bytes are a display shape. Fatal in release too: the output is a request's address or
           body, so a shape serialized here leaves the machine as bytes no run computed. */
        CHECK(!l->e[i].nhole && !l->e[i].vhole,
              "§5.2's serializer was handed a tuple whose name or value is unknown input, held as its display "
              "shape. Serialize the halves' examples, or answer the unknown the list's serialization derives");
        en = url_encode_urlencoded(l->e[i].name,  l->e[i].nlen, encoding);
        ev = url_encode_urlencoded(l->e[i].value, l->e[i].vlen, encoding);
        need = strlen(en) + strlen(ev) + 3;
        if (n + need > cap) {
            cap = (n + need) * 2;
            out = lexbor_realloc(out, cap);
            CHECK(out, "url: OOM serializing");
        }
        if (i) out[n++] = '&';
        memcpy(out + n, en, strlen(en)); n += strlen(en);
        out[n++] = '=';
        memcpy(out + n, ev, strlen(ev)); n += strlen(ev);
        out[n] = 0;
        free(en); free(ev);
    }
    if (!out) { out = lexbor_malloc(1); CHECK(out, "url: OOM"); out[0] = 0; }
    if (out_n) *out_n = n;
    return out;
}


/* ---- §5's URL interface ------------------------------------------------------------------------------------
 *
 * The interface is THIN over the record on purpose: every member is a serializer or a re-parse of one
 * component, and the algorithms live above where the spec states them once. A setter is not a field write —
 * `u.protocol = "https"` re-runs the basic URL parser in that component's state override and does nothing at
 * all when the result would be invalid, which is why they all route through the same parse. */

static JSClassID g_url_class;
static JSRuntime *g_url_rt;
static int       g_url_ctor_stepid = -1;

/* The wrapper holds the record AND the [SameObject] `searchParams` — §6.1 URL class declares that attribute
   SameObject, so the object is built at most once per URL and the two hold each other (the params write
   §6.2 URLSearchParams class's update steps back onto this record). A real cycle, which is what gc_mark is for.
   THE RECORD IS PER-FLOW STATE AND IS NEVER CHANGED IN PLACE. `rec` points into `rec_box`, a payload whose
   storage the box owns (url_rec_box); a write builds a changed copy in a new box (url_rec_edit), so the
   capture below restores a sibling's `rec` and `rec_box` together and no arm sees another's write.
   `unknown` is the unknown URL record this object's URL is (url_construct_unknown), JS_UNDEFINED for a known
   one; where it is set, `rec` is NULL and `rec_box` undefined, and every member derives from it. */
typedef struct { JSValue rec_box; UrlRecord *rec; JSValue params; JSValue unknown; } UrlObj;
#define URL_OBJ_OFF(f) (uint16_t)offsetof(UrlObj, f)
static const uint16_t URL_OBJ_VALS[] = { URL_OBJ_OFF(rec_box), URL_OBJ_OFF(params), URL_OBJ_OFF(unknown) };
static const CowRecord URL_OBJ_REC = { sizeof(UrlObj), URL_OBJ_VALS,
                                       (int)(sizeof URL_OBJ_VALS / sizeof *URL_OBJ_VALS) };

/* The box's release: the record and the block that held it. */
static void url_rec_box_free(JSRuntime *rt, void *opaque, void *ptr)
{
    (void)rt; (void)opaque;
    url_record_free(ptr);
    free(ptr);
}

/* A GC-owned payload for one record (an ArrayBuffer no page can reach, whose release is url_rec_box_free),
   taking `r`, which is malloc'd. Owned. */
static JSValue url_rec_box(JSContext *ctx, UrlRecord *r)
{
    JSValue b = JS_NewArrayBuffer(ctx, (uint8_t *)r, sizeof *r, url_rec_box_free, NULL, false);

    CHECK(!JS_IsException(b), "url: OOM boxing a URL record");
    return b;
}

/* NEITHER OF THESE MAY LOOK THE CLASS ID UP, because the collector runs AFTER core/platform.h's release
   column — every host's teardown is platform_agent_free(), JS_RunGC, JS_FreeRuntime in that order — and
   §6.1's class id is agent state the `url` row's release now puts back at 0. `JS_GetOpaque(val, g_url_class)`
   here would be `JS_GetOpaque(val, 0)`, NULL for every live URL, and the two would then fail DIFFERENTLY: the
   finalizer would leak the record and the [SameObject] `searchParams` it holds, silent in dev AND release
   because a malloc'd block appears in neither of JS_FreeRuntime's censuses; the MARK is worse, because an
   unmarked child keeps the internal reference gc_decref subtracts, so gc_scan reads that URLSearchParams as
   rooted from OUTSIDE the heap and it is never collected at all — which is the exact pair core/agent_state.h
   records for core/geometry/dom_rect.c. The id is not needed: the collector dispatched here THROUGH the
   class, so it is a fact both functions already have. See core/agent_state.h's closing paragraph. */
static void url_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id = 0;
    UrlObj *u = JS_GetAnyOpaque(val, &id);

    (void)id;
    if (u) {
        JS_FreeValueRT(rt, u->rec_box);
        JS_FreeValueRT(rt, u->params);
        JS_FreeValueRT(rt, u->unknown);
        c_free_record(u);
    }
}

static void url_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id = 0;
    const UrlObj *u = JS_GetAnyOpaque(val, &id);

    (void)id;
    if (u) {
        JS_MarkValue(rt, u->rec_box, mark_func);
        JS_MarkValue(rt, u->params, mark_func);
        JS_MarkValue(rt, u->unknown, mark_func);
    }
}

/* The read accessor: the flow's view of the record, captured by nothing. */
static const UrlObj *url_obj_of(JSValueConst v)
{
    const UrlObj *u = JS_GetOpaque(v, g_url_class);
    return u;
}

/* The write accessor: captures the record into the running flow's head before answering it mutable. */
static UrlObj *url_obj_of_for_write(JSValueConst v)
{
    UrlObj *u = JS_GetOpaque(v, g_url_class);

    if (u) cow_capture_host_record(v, u, &URL_OBJ_REC);
    return u;
}

/* The record as this flow may change it: a copy in a new box, held by the record from here. */
static UrlRecord *url_rec_edit(JSContext *ctx, JSValueConst owner)
{
    UrlObj *u = url_obj_of_for_write(owner);
    UrlRecord *r = lexbor_malloc(sizeof *r);

    DCHECK(JS_IsUndefined(u->unknown), "a known URL record's write was asked of a URL whose record is unknown");
    CHECK(r != NULL, "url: OOM copying a URL record for a write");
    url_record_init(r);
    CHECK(url_record_copy(r, u->rec), "url: OOM copying a URL record for a write");
    cow_record_set(ctx, owner, u, &URL_OBJ_REC, &u->rec_box, url_rec_box(ctx, r));
    u->rec = r;
    return r;
}

void url_query_assign(JSContext *ctx, JSValueConst url, char *query)
{
    const UrlObj *u = url_obj_of(url);
    UrlRecord *r;

    DCHECK(u != NULL, "a URLSearchParams' associated URL stopped being one");
    DCHECK(JS_IsUndefined(u->unknown), "a URLSearchParams wrote known bytes onto a URL whose record is unknown: "
                                       "that update is url_query_assign_unknown");
    r = url_rec_edit(ctx, url);
    free(r->query);
    r->query = query;
}

/* Web IDL §3.7 Interfaces' implementation-check an object, step 3 — "If object does not implement interface,
   then throw a TypeError" — for §6.1 URL class, as the predicate a DECLARED member's receiver brand is asked
   through. It answers the same question url_of does and by the same test, which is what keeps the two from
   drifting; what it is FOR is the ORDER. idl_args.h states it: a member's body runs after every conversion,
   so a brand test written in the body lets `URL.prototype.href = {toString(){…}}` run the page's toString and
   only then throw, where a browser throws with nothing of the page's code having run. */
static bool url_is(JSValueConst v)
{
    return JS_GetOpaque(v, g_url_class) != NULL;
}

static JSValue url_wrap(JSContext *ctx, UrlRecord *rec)
{
    UrlObj *held;
    JSValue proto = JS_GetClassProto(ctx, g_url_class);
    JSValue obj;

    DCHECK(!JS_IsNull(proto), "a URL was minted in a realm that never ran its install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_url_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj))
        return obj;
    held = c_alloc_record(sizeof *held);   /* a record the capture opens to a flow's writes (solver/c_alloc.h) */
    held->rec = lexbor_malloc(sizeof *held->rec);
    CHECK(held->rec, "url: OOM holding a URL record");
    *held->rec = *rec;
    url_record_init(rec);   /* the wrapper owns it now */
    held->rec_box = url_rec_box(ctx, held->rec);
    held->params = JS_UNDEFINED;
    held->unknown = JS_UNDEFINED;
    JS_SetOpaque(obj, held);
    return obj;
}

/* A URL object whose URL is the unknown record `unknown` (taken). */
static JSValue url_wrap_unknown(JSContext *ctx, JSValue unknown)
{
    UrlObj *held;
    JSValue proto = JS_GetClassProto(ctx, g_url_class);
    JSValue obj;

    DCHECK(concolic_is(unknown), "a URL object over an unknown record was handed a known value");
    DCHECK(!JS_IsNull(proto), "a URL was minted in a realm that never ran its install");
    obj = JS_NewObjectProtoClass(ctx, proto, g_url_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(obj)) {
        JS_FreeValue(ctx, unknown);
        return obj;
    }
    held = c_alloc_record(sizeof *held);   /* a record the capture opens to a flow's writes (solver/c_alloc.h) */
    held->rec = NULL;
    held->rec_box = JS_UNDEFINED;
    held->params = JS_UNDEFINED;
    held->unknown = unknown;
    JS_SetOpaque(obj, held);
    return obj;
}

/* URL §6.1 URL class's getters' names, by URL_* member: an unknown record's member is the derivation its getter
   names. */
static const char *const URL_MEMBER_NAMES[] = { "href", "origin", "protocol", "username", "password", "host",
                                                "hostname", "port", "pathname", "search", "hash" };

/* The example record of the unknown URL record `unknown`: its example's own record, or NULL where it holds none.
   `*hold` keeps the example alive and is the caller's to free. */
static const UrlRecord *url_unknown_example(JSContext *ctx, JSValueConst unknown, JSValue *hold)
{
    const UrlObj *eo;

    *hold = concolic_example(ctx, unknown);
    eo = JS_GetOpaque(*hold, g_url_class);
    DCHECK(!eo || JS_IsUndefined(eo->unknown), "an unknown URL record's example is a URL whose record is unknown");
    return eo ? eo->rec : NULL;
}

static int url_base_page_record(JSContext *ctx, JSValueConst base, UrlRecord *b);

/* The origin of `new URL(input, base)` asked against the base's origin alone. URL §4.7 Origin gives an ftp, http,
   https, ws or wss URL the tuple (scheme, host, port), and §4.4 URL parsing's relative, relative slash and
   authority states take exactly those from the base or from the input, never the base's path, query or
   fragment. So where the base's scheme, host and port are determined (a concrete base, or an unknown one whose
   own bytes decide them), the base is replaced by its serialized origin: two records over one input and two
   bases sharing an origin ask one question (`new URL(u, location.href).origin` and §4.1 main fetch's same-origin
   test against the document base). JS_UNINITIALIZED where the base's origin is not so determined. Owned. */
static JSValue url_origin_over_base_origin(JSContext *ctx, JSValueConst unknown)
{
    const JSValue *ops;
    UrlRecord b;
    JSValueConst argv[2];
    JSValue o = JS_UNINITIALIZED;
    int have = 0, same = 0;
    char *bo;

    if (concolic_kept_operands(unknown, "URL", &ops) != 2) return JS_UNINITIALIZED;
    url_record_init(&b);
    if (concolic_is(ops[1])) {
        have = url_base_page_record(ctx, ops[1], &b);
    } else if (JS_IsString(ops[1])) {
        const char *bs = JS_ToCString(ctx, ops[1]);

        CHECK(bs != NULL, "url: OOM reading a URL base");
        have = url_parse(&b, bs, strlen(bs), NULL);
        bo = have ? url_serialize_origin(&b) : NULL;
        same = bo && !strcmp(bo, bs);   /* already the base's origin: the record is the one this asks of */
        free(bo);
        JS_FreeCString(ctx, bs);
    }
    if (!have || same || !b.scheme || !url_scheme_is_special(b.scheme) || !strcmp(b.scheme, "file")) {
        url_record_free(&b);
        return JS_UNINITIALIZED;
    }
    bo = url_serialize_origin(&b);
    url_record_free(&b);
    CHECK(bo != NULL, "url: OOM serializing a base's origin");
    argv[0] = ops[0];
    argv[1] = JS_NewString(ctx, bo);
    CHECK(!JS_IsException(argv[1]), "url: OOM spelling a base's origin");
    if (concolic_is(ops[0])) {
        JSValue rec = url_construct_unknown(ctx, 2, argv);

        o = url_member_unknown(ctx, rec, URL_ORIGIN);
        JS_FreeValue(ctx, rec);
    } else {
        /* A concrete input over a base whose origin is determined: the origin is the real parse's. */
        const char *in = JS_ToCString(ctx, ops[0]);
        UrlRecord base_rec, r;

        CHECK(in != NULL, "url: OOM reading a URL input");
        url_record_init(&base_rec);
        url_record_init(&r);
        CHECK(url_parse(&base_rec, bo, strlen(bo), NULL), "url: a serialized tuple origin does not parse");
        if (url_parse(&r, in, strlen(in), &base_rec)) {
            char *ro = url_serialize_origin(&r);

            CHECK(ro != NULL, "url: OOM serializing an origin");
            o = JS_NewString(ctx, ro);
            free(ro);
        }
        url_record_free(&r);
        url_record_free(&base_rec);
        JS_FreeCString(ctx, in);
    }
    JS_FreeValue(ctx, argv[1]);
    free(bo);
    return o;
}

/* The bytes the page itself wrote at the start of URL input `v`, owned, with their count in `*n`: all of a known
   String, and of an unknown its spelling's bytes ahead of its first hole (concolic_page_prefix). */
static char *url_page_prefix(JSContext *ctx, JSValueConst v, size_t *n)
{
    char *disp;

    *n = 0;
    if (concolic_is(v)) return concolic_page_prefix(v, n);
    {
        const char *c = JS_ToCString(ctx, v);

        CHECK(c != NULL, "url: OOM reading a known URL input");
        disp = reclaim_strdup(c);
        JS_FreeCString(ctx, c);
        CHECK(disp, "url: OOM reading a known URL input");
        *n = strlen(disp);
        return disp;
    }
}

/* The state §4.4 is in after the page bytes `in` (`v`'s url_page_prefix) of URL input `v`, whose record is left in
   `page` (initialised here; the caller frees). An authority `v`'s next unit or its end ends in every world is past:
   the record holds its host and port. */
static UrlPrefixState url_input_state(JSValueConst v, const char *in, size_t len, const UrlRecord *base, int encoding,
                                      UrlRecord *page)
{
    UrlPrefixState st = url_prefix_parse(in, len, base, encoding, page);

    if ((st == URL_PREFIX_AUTHORITY || st == URL_PREFIX_FILE_HOST) &&
        (!concolic_is(v) || concolic_rest_after_prefix(v, "/?#") == CONCOLIC_REST_ENDS))
        return page->scheme ? URL_PREFIX_PATH_START : URL_PREFIX_FAILED;
    return st;
}

/* The URL_* members, as bits, that a §4.4 parse whose page bytes end in state `s` (building `page`) has decided
   whatever bytes follow. Past the authority (path start, path, opaque path, query, fragment) no later byte
   returns the machine to the scheme, userinfo, host or port states or fails the parse, so those members are the
   page bytes', and so is the origin except a blob URL's, which §4.7 Origin reads off its path. The query state
   has also ended the path, and the fragment state the query; `href` and `hash` are never decided. */
static unsigned url_prefix_decided(UrlPrefixState s, const UrlRecord *page)
{
    unsigned m = 0;

    if (s == URL_PREFIX_PATH_START || s == URL_PREFIX_PATH || s == URL_PREFIX_OPAQUE_PATH ||
        s == URL_PREFIX_QUERY || s == URL_PREFIX_FRAGMENT) {
        DCHECK(page->scheme && *page->scheme, "a prefix past the authority built a record with no scheme");
        m |= 1u << URL_PROTOCOL | 1u << URL_USERNAME | 1u << URL_PASSWORD | 1u << URL_HOST | 1u << URL_HOSTNAME |
             1u << URL_PORT;
        if (strcmp(page->scheme, "blob")) m |= 1u << URL_ORIGIN;
    }
    if (s == URL_PREFIX_QUERY || s == URL_PREFIX_FRAGMENT) m |= 1u << URL_PATHNAME;
    if (s == URL_PREFIX_FRAGMENT) m |= 1u << URL_SEARCH;
    return m;
}

static unsigned url_record_page_decided(JSContext *ctx, JSValueConst rec, UrlRecord *page);
static unsigned url_record_decided(JSContext *ctx, JSValueConst rec, UrlRecord *page, JSValue *reads);

/* What §4.4 parses the path, the query and the fragment of a URL input from: the same bytes in every world, or one
   whole read of an address component (`read`, the input's), or neither. In the order of URL_PATHNAME, URL_SEARCH and
   URL_HASH. */
typedef enum { URL_PART_KNOWN, URL_PART_READ, URL_PART_MIXED } UrlPartFrom;
enum { UP_PATH, UP_QUERY, UP_FRAGMENT, UP_N };
typedef struct { UrlPartFrom from; JSValueConst read; } UrlPart;

/* Appends the bytes `b` to the malloc'd `*in` of `*len` bytes. */
static void url_bytes_append(char **in, size_t *len, const char *b)
{
    size_t n = strlen(b);

    *in = reclaim_realloc(*in, *len + n + 1);
    CHECK(*in != NULL, "url: OOM joining a URL input's known bytes");
    memcpy(*in + *len, b, n + 1);
    *len += n;
}

/* The bytes `b` of a URL input reached in state `*at`: they end the path at `?` or `#` and the query at `#`. */
static void url_part_bytes(UrlPart *of, int *at, const char *b, char *last)
{
    if (*at == UP_PATH) {
        size_t n = strcspn(b, "?#");

        if (n && of[UP_PATH].from == URL_PART_READ) of[UP_PATH].from = URL_PART_MIXED;
        if (n) *last = b[n - 1];
        b += n;
        if (*b) *at = *b == '?' ? UP_QUERY : UP_FRAGMENT;
        if (*b == '?') *last = *b++;
    }
    if (*at == UP_QUERY) {
        size_t n = strcspn(b, "#");

        if (n) *last = b[n - 1];
        if (b[n]) *at = UP_FRAGMENT;
    }
}

/* Fills `of` for an input whose page bytes `in` ended the parse in `st`, past the host, building `page`, and are
   followed by the `n` parts at `part`. A path component's value holds no `?` and no `#`, a query's is empty or `?` and
   bytes holding no `#`, and a fragment's is empty or begins with `#`, so the parts alone say where each state ends,
   except that only a `#` ends what an empty query or fragment may have left open (`open`). §4.4 step 2 strips a
   trailing space, so known bytes ending in one ahead of such a component differ where it is empty. */
static void url_input_parts(const ConcolicPart *part, int n, UrlPrefixState st, const UrlRecord *page, char last,
                            UrlPart *of)
{
    int at = st == URL_PREFIX_FRAGMENT ? UP_FRAGMENT : st == URL_PREFIX_QUERY ? UP_QUERY : UP_PATH;
    bool open = false;

    for (int i = 0; i < UP_N; i++) of[i] = (UrlPart){ n < 0 ? URL_PART_MIXED : URL_PART_KNOWN, JS_UNDEFINED };
    for (int i = 0; i < n; i++) {
        const char *b = part[i].bytes;
        char first = b ? b[0] : part[i].prefix;

        if (open && first != '#') {
            for (int k = 0; k < UP_N; k++) of[k].from = URL_PART_MIXED;
            return;
        }
        if (at == UP_FRAGMENT) {
            if (open || !b) of[UP_FRAGMENT].from = URL_PART_MIXED;
            return;
        }
        open = false;
        if (b) {
            url_part_bytes(of, &at, b, &last);
        } else if (first == '/') {
            /* A first `/` alone precedes a path, whose own segments hold no dot segment left to remove. */
            bool whole = at == UP_PATH && i == 0 && last == '/' && page->npath == 1 && !*page->path[0] &&
                         url_scheme_is_http_s(page->scheme);

            of[at] = (UrlPart){ whole ? URL_PART_READ : URL_PART_MIXED, part[i].read };
            last = '/';
        } else if (first == '?' && at == UP_QUERY) {
            of[UP_QUERY].from = URL_PART_MIXED;
            last = '?';
        } else {
            if ((unsigned char)last <= ' ') of[at].from = URL_PART_MIXED;
            at = first == '?' ? UP_QUERY : UP_FRAGMENT;
            of[at] = (UrlPart){ URL_PART_READ, part[i].read };
            open = true;
        }
    }
}

/* The members a setter derivation (url_set_unknown) writes and reads, as bits, and the steps it runs: URL §6.1
   URL class's setter steps, and §6.2 URLSearchParams class's update steps for `query=`. `protocol=` can drop a
   default port, so it writes the host and port too; `host=` parses a port when its value carries one. A blob
   URL's origin, which `pathname=` would write, is never decided (url_prefix_decided). The href always changes.
   `reads` is what the steps branch on besides the value: the scheme start state's file, credential and port
   tests, cannot have a username/password/port (scheme and host), an opaque path, the host and hostname
   states' credential and port tests, and the special-ness the path and query states read off the scheme. */
static int url_query_set(UrlRecord *u, int member, const char *v, size_t vlen);
static int url_location_hash_set(UrlRecord *u, int member, const char *v, size_t vlen);
#define URL_BIT(m) (1u << (m))
static const struct {
    const char *op;
    int member;
    unsigned writes, reads;
    int (*apply)(UrlRecord *u, int member, const char *v, size_t vlen);
} URL_SETTER_WRITES[] = {
#define URL_SETTERS_OF(P, HASH_APPLY)                                                                         \
    { P "protocol=", URL_PROTOCOL, URL_BIT(URL_PROTOCOL) | URL_BIT(URL_ORIGIN) | URL_BIT(URL_HOST) |          \
                                   URL_BIT(URL_PORT),                                                        \
      URL_BIT(URL_PROTOCOL) | URL_BIT(URL_USERNAME) | URL_BIT(URL_PASSWORD) | URL_BIT(URL_HOST) |              \
      URL_BIT(URL_PORT), url_member_set },                                                                    \
    { P "host=", URL_HOST, URL_BIT(URL_HOST) | URL_BIT(URL_HOSTNAME) | URL_BIT(URL_PORT) | URL_BIT(URL_ORIGIN), \
      URL_BIT(URL_PROTOCOL) | URL_BIT(URL_USERNAME) | URL_BIT(URL_PASSWORD) | URL_BIT(URL_PORT) |              \
      URL_BIT(URL_PATHNAME), url_member_set },                                                                \
    { P "hostname=", URL_HOSTNAME, URL_BIT(URL_HOST) | URL_BIT(URL_HOSTNAME) | URL_BIT(URL_ORIGIN),           \
      URL_BIT(URL_PROTOCOL) | URL_BIT(URL_USERNAME) | URL_BIT(URL_PASSWORD) | URL_BIT(URL_PORT) |              \
      URL_BIT(URL_PATHNAME), url_member_set },                                                                \
    { P "port=", URL_PORT, URL_BIT(URL_PORT) | URL_BIT(URL_HOST) | URL_BIT(URL_ORIGIN),                       \
      URL_BIT(URL_PROTOCOL) | URL_BIT(URL_HOST), url_member_set },                                            \
    { P "pathname=", URL_PATHNAME, URL_BIT(URL_PATHNAME), URL_BIT(URL_PROTOCOL) | URL_BIT(URL_PATHNAME),     \
      url_member_set },                                                                                       \
    { P "search=", URL_SEARCH, URL_BIT(URL_SEARCH), URL_BIT(URL_PROTOCOL), url_member_set },                  \
    { P "hash=", URL_HASH, URL_BIT(URL_HASH), 0, HASH_APPLY }
    URL_SETTERS_OF("", url_member_set),
    { "username=", URL_USERNAME, URL_BIT(URL_USERNAME), URL_BIT(URL_PROTOCOL) | URL_BIT(URL_HOST), url_member_set },
    { "password=", URL_PASSWORD, URL_BIT(URL_PASSWORD), URL_BIT(URL_PROTOCOL) | URL_BIT(URL_HOST), url_member_set },
    { "query=", URL_SEARCH, URL_BIT(URL_SEARCH), 0, url_query_set },
    /* HTML §7.2.4 "The Location interface"'s component setters (url_location_set_unknown) run §6.1's steps on a
       copy of the address, except that its hash setter does not special-case the empty string. */
    URL_SETTERS_OF("Location.", url_location_hash_set),
#undef URL_SETTERS_OF
};

/* Whether `v` is an unknown URL record a derivation url.c keeps minted: the constructor's or a setter's. */
static bool url_record_kept(JSValueConst v)
{
    const JSValue *ops;

    if (concolic_kept_operands(v, "URL", &ops)) return true;
    for (size_t i = 0; i < sizeof URL_SETTER_WRITES / sizeof *URL_SETTER_WRITES; i++)
        if (concolic_kept_operands(v, URL_SETTER_WRITES[i].op, &ops) == 2) return true;
    return false;
}

/* url_record_page_decided's answer for a record a setter derived: the members the record it ran on decides,
   less those the setter writes, with `page` that record's. A record known before the write was handed to the
   setter as its serialization, which parses back to it whole. `href=` parses its value with no base. `reads` as
   url_record_decided's. */
static unsigned url_setter_page_decided(JSContext *ctx, JSValueConst rec, UrlRecord *page, JSValue *reads)
{
    const JSValue *ops;

    if (concolic_kept_operands(rec, "href=", &ops) == 2) {
        size_t len;
        char *in = url_page_prefix(ctx, ops[1], &len);
        unsigned m = url_prefix_decided(url_input_state(ops[1], in, len, NULL, encoding_utf8(), page), page);

        free(in);
        return m;
    }
    for (size_t i = 0; i < sizeof URL_SETTER_WRITES / sizeof *URL_SETTER_WRITES; i++) {
        unsigned m;

        if (concolic_kept_operands(rec, URL_SETTER_WRITES[i].op, &ops) != 2) continue;
        if (concolic_is(ops[0])) {
            m = url_record_decided(ctx, ops[0], page, reads);
            for (int k = 0; reads && k < UP_N; k++)
                if (URL_SETTER_WRITES[i].writes & URL_BIT(URL_PATHNAME + k)) {
                    JS_FreeValue(ctx, reads[k]);
                    reads[k] = JS_UNDEFINED;
                }
        } else {
            const char *ser = JS_ToCString(ctx, ops[0]);

            DCHECK(JS_IsString(ops[0]), "a URL setter derivation ran on neither an unknown record nor a serialization");
            CHECK(ser != NULL, "url: OOM reading a known record's serialization");
            m = url_parse(page, ser, strlen(ser), NULL) ? ~(1u << URL_HREF) : 0;
            JS_FreeCString(ctx, ser);
            DCHECK(m == 0 || page->scheme, "a URL serialization parsed back with no scheme");
            if (m && !strcmp(page->scheme, "blob")) m &= ~(1u << URL_ORIGIN);   /* §4.7 reads a blob's off its path */
        }
        /* A known value decides what the steps write wherever what they read is decided: they run on the
           decided members alone, so every world computes the same result. */
        if (JS_IsString(ops[1]) && (m & URL_SETTER_WRITES[i].reads) == URL_SETTER_WRITES[i].reads) {
            size_t vlen;
            const char *v = JS_ToCStringLen(ctx, &vlen, ops[1]);

            CHECK(v != NULL, "url: OOM reading a setter's known value");
            URL_SETTER_WRITES[i].apply(page, URL_SETTER_WRITES[i].member, v, vlen);
            JS_FreeCString(ctx, v);
            m |= URL_SETTER_WRITES[i].writes;
            if (page->scheme && !strcmp(page->scheme, "blob")) m &= ~URL_BIT(URL_ORIGIN);
            return m & ~URL_BIT(URL_HREF);
        }
        return m & ~(URL_SETTER_WRITES[i].writes | 1u << URL_HREF);
    }
    DFAIL("an unknown URL record was minted by no derivation url.c keeps — url_construct_unknown and "
          "url_set_unknown are its only mints, so a third must keep its operands and answer here");
    return 0;
}

/* The `encoding` argument the parse that made the unknown record `rec` had: UTF-8 unless url_parse_unknown kept one. */
static int url_record_encoding(JSContext *ctx, JSValueConst rec)
{
    const JSValue *ops;
    int32_t encoding = encoding_utf8();

    if (concolic_kept_operands(rec, "URL", &ops) == 3) {
        DCHECK(JS_IsNumber(ops[2]), "a URL record's parse kept a third operand that is no encoding");
        JS_ToInt32(ctx, &encoding, ops[2]);
    }
    return encoding;
}

/* The base of URL record operands `ops` (`n` of them) into `b` (initialised here; the caller frees), true where there is
   one to parse against. An unknown base's own page bytes stand for it, and `*mask` holds the members they decide; it is
   0 where a base the call has does not parse or cannot be read. */
static bool url_input_base(JSContext *ctx, const JSValue *ops, int n, UrlRecord *b, unsigned *mask)
{
    const JSValue *of;
    size_t len;

    url_record_init(b);
    *mask = ~0u;
    if (n < 2 || JS_IsUndefined(ops[1])) return false;
    if (concolic_kept_operands(ops[1], "href", &of) == 1) {
        /* The href of a record this file keeps is that record: what it decides of the base is its own answer. */
        *mask = url_record_page_decided(ctx, of[0], b);
    } else if (concolic_is(ops[1])) {
        char *bd = url_page_prefix(ctx, ops[1], &len);

        *mask = url_prefix_decided(url_input_state(ops[1], bd, len, NULL, encoding_utf8(), b), b);
        free(bd);
    } else if (JS_IsString(ops[1])) {
        const char *bs = JS_ToCString(ctx, ops[1]);

        CHECK(bs != NULL, "url: OOM reading a URL base");
        if (!url_parse(b, bs, strlen(bs), NULL)) *mask = 0;
        JS_FreeCString(ctx, bs);
    } else {
        *mask = 0;
    }
    return *mask != 0;
}

/* The members of the unknown URL record `rec` that are the same in every world, as bits, with `page` (initialised
   here; the caller frees) holding them: what the input's page bytes decide (url_prefix_decided), and past the host
   each part whose bytes are all known (url_input_parts), or for a record a setter derived, the members it keeps
   (url_setter_page_decided). Where `reads` is given, its UP_N undefined values are filled, owned, with the component
   each other part is one whole read of. */
static unsigned url_record_decided(JSContext *ctx, JSValueConst rec, UrlRecord *page, JSValue *reads)
{
    const JSValue *ops;
    int n = concolic_kept_operands(rec, "URL", &ops), np;
    unsigned base_mask, decided, known = 0;
    ConcolicPart part[6];
    UrlPrefixState st;
    UrlRecord base, whole;
    UrlPart of[UP_N];
    bool have_base;
    char *in;
    size_t len;

    url_record_init(page);
    if (!n) return url_setter_page_decided(ctx, rec, page, reads);
    if (!(concolic_is(ops[0]) || JS_IsString(ops[0]))) return 0;
    np = concolic_is(ops[0]) ? concolic_component_parts(ops[0], part, (int)(sizeof part / sizeof *part)) : 0;
    in = url_page_prefix(ctx, ops[0], &len);
    if (np > 0 && part[0].prefix == '/' && part[0].led) url_bytes_append(&in, &len, "/");   /* its first unit */
    have_base = url_input_base(ctx, ops, n, &base, &base_mask);
    st = url_input_state(ops[0], in, len, have_base ? &base : NULL, url_record_encoding(ctx, rec), page);
    decided = url_prefix_decided(st, page) & base_mask;
    if (decided & 1u << URL_HOST) {
        url_input_parts(part, np, st, page, len ? in[len - 1] : 0, of);
        for (int i = 0; i < UP_N; i++) {
            if (of[i].from == URL_PART_KNOWN) known |= 1u << (URL_PATHNAME + i);
            else if (of[i].from == URL_PART_READ && reads) reads[i] = JS_DupValue(ctx, of[i].read);
        }
        known &= base_mask;
    }
    /* A part known in every world is the one of the world whose components are all empty. */
    for (int i = 0; known && i < np; i++)
        if (part[i].bytes) url_bytes_append(&in, &len, part[i].bytes);
    if (known && url_parse_into(&whole, in, len, have_base ? &base : NULL, url_record_encoding(ctx, rec), -1, NULL, NULL)) {
        if (!(known & 1u << URL_HASH)) {
            free(whole.fragment);
            whole.fragment = NULL;
        }
        url_record_free(page);
        *page = whole;
        decided |= known;
    } else if (known) {
        url_record_free(&whole);
    }
    url_record_free(&base);
    if (np > 0) concolic_parts_free(part, np);
    free(in);
    return decided;
}

static unsigned url_record_page_decided(JSContext *ctx, JSValueConst rec, UrlRecord *page)
{
    return url_record_decided(ctx, rec, page, NULL);
}

JSValue url_member_unknown(JSContext *ctx, JSValueConst unknown, int member)
{
    JSValue hold, ex = JS_UNDEFINED, r;
    const UrlRecord *er;
    UrlRecord page;
    JSValue reads[UP_N] = { JS_UNDEFINED, JS_UNDEFINED, JS_UNDEFINED }, read = JS_UNDEFINED;

    DCHECK(member >= URL_HREF && member <= URL_HASH, "an unknown URL record's member was asked by no URL_* index");
    /* A member the page's own bytes decide is the same in every world, so it is that string and no unknown. */
    if (url_record_decided(ctx, unknown, &page, reads) & 1u << member) {
        char *m = url_member_get(&page, member);
        JSValue v;

        for (int i = 0; i < UP_N; i++) JS_FreeValue(ctx, reads[i]);
        url_record_free(&page);
#if APICLIENT_DEV
        APICLIENT_UNPRICED_BLOCK {
        er = url_unknown_example(ctx, unknown, &hold);
        if (er) {
            char *em = url_member_get(er, member);

            DCHECKF(!strcmp(m, em), "the page bytes of an unknown URL decide its %s as `%s`, and its example's is "
                    "`%s` — the example is not a parse of bytes that begin with the page's", URL_MEMBER_NAMES[member],
                    m, em);
            free(em);
        }
        JS_FreeValue(ctx, hold);
        }
#endif
        v = JS_NewString(ctx, m);
        free(m);
        CHECK(!JS_IsException(v), "url: OOM spelling a decided member of an unknown URL");
        return v;
    }
    url_record_free(&page);
    if (member >= URL_PATHNAME && concolic_is(reads[member - URL_PATHNAME]))
        read = concolic_component_getter(ctx, reads[member - URL_PATHNAME]);
    for (int i = 0; i < UP_N; i++) JS_FreeValue(ctx, reads[i]);
    if (!JS_IsUndefined(read)) return read;   /* §6.1's getter over that component is the component's own getter */
    if (member == URL_ORIGIN) {
        JSValue o = url_origin_over_base_origin(ctx, unknown);

        if (!JS_IsUninitialized(o)) return o;
    }
    er = url_unknown_example(ctx, unknown, &hold);
    if (er) {
        char *m = url_member_get(er, member);

        ex = JS_NewString(ctx, m);
        free(m);
        CHECK(!JS_IsException(ex), "url: OOM spelling an unknown record's member example");
    }
    JS_FreeValue(ctx, hold);
    /* URL §4.4 URL parsing maps §4.5 URL serializing's output back to the record, which the standard's goals
       guarantee for any record the API produced; url_construct_unknown reads that back. */
    if (member == URL_HREF) return concolic_new_derived_kept(ctx, "href", &unknown, 1, ex);
    r = concolic_new_derived(ctx, URL_MEMBER_NAMES[member], &unknown, 1, ex);
    /* §6.1's search and hash getters: "" for an empty component, else its prefix and units §4.4's query or
       fragment state left, the query set being the narrower special one only where the scheme is special. */
    if (member == URL_SEARCH || member == URL_HASH) {
        uint32_t pairs[2 * URL_COMPONENT_UNIT_PAIRS];

        DCHECK(concolic_is(r), "an unknown URL record's component derived a known value");
        concolic_state_url_component(ctx, r, member == URL_HASH ? '#' : '?', URL_LEAD_GETTER, pairs,
                                     url_component_units(member == URL_HASH ? URL_SET_FRAGMENT : URL_SET_QUERY, pairs));
    }
    return r;
}

JSValue url_serialize_unknown(JSContext *ctx, JSValueConst unknown, bool exclude_fragment)
{
    JSValue hold, ex = JS_UNDEFINED, r;
    const UrlRecord *er;

    if (!exclude_fragment) return url_member_unknown(ctx, unknown, URL_HREF);
    er = url_unknown_example(ctx, unknown, &hold);
    if (er) {
        char *ser = url_serialize(er, /*exclude_fragment*/ true);

        CHECK(ser != NULL, "url: OOM serializing an unknown record's example");
        ex = JS_NewString(ctx, ser);
        free(ser);
        CHECK(!JS_IsException(ex), "url: OOM spelling an unknown record's serialization example");
    }
    JS_FreeValue(ctx, hold);
    r = concolic_new_derived(ctx, "serialize(excludeFragment)", &unknown, 1, ex);
    DCHECK(concolic_is(r), "an unknown URL record's serialization derived a known value");
    return r;
}

/* The query of the unknown URL record `unknown`, which §6.1's searchParams initializes its list with. URL_PART_KNOWN
   leaves it in `*known` (owned, NULL for null), and the others leave an unknown in `*query` (owned): URL_PART_READ the
   `search` getter's read, which §6.2's constructor parses to the same list, and URL_PART_MIXED the derivation `query`,
   whose example is the example's query ("" for null). */
static UrlPartFrom url_query_of_unknown(JSContext *ctx, JSValueConst unknown, char **known, JSValue *query)
{
    JSValue reads[UP_N] = { JS_UNDEFINED, JS_UNDEFINED, JS_UNDEFINED };
    UrlRecord page;
    bool decided = url_record_decided(ctx, unknown, &page, reads) & 1u << URL_SEARCH;
    UrlPartFrom from = decided ? URL_PART_KNOWN : concolic_is(reads[UP_QUERY]) ? URL_PART_READ : URL_PART_MIXED;

    *known = decided && page.query ? xstrdup(page.query) : NULL;
    *query = JS_UNDEFINED;
    url_record_free(&page);
    if (from == URL_PART_READ) {
        *query = concolic_component_getter(ctx, reads[UP_QUERY]);
    } else if (from == URL_PART_MIXED) {
        JSValue hold, ex = JS_UNDEFINED;
        const UrlRecord *er = url_unknown_example(ctx, unknown, &hold);

        if (er) {
            ex = JS_NewString(ctx, er->query ? er->query : "");
            CHECK(!JS_IsException(ex), "url: OOM spelling an unknown record's query example");
        }
        JS_FreeValue(ctx, hold);
        *query = concolic_new_derived(ctx, "query", &unknown, 1, ex);
    }
    for (int i = 0; i < UP_N; i++) JS_FreeValue(ctx, reads[i]);
    if (JS_IsString(*query)) {   /* the path pinned the getter since the record was made */
        const char *q = JS_ToCString(ctx, *query);

        CHECK(q != NULL, "url: OOM reading a pinned query");
        *known = xstrdup(*q == '?' ? q + 1 : q);
        JS_FreeCString(ctx, q);
        JS_FreeValue(ctx, *query);
        *query = JS_UNDEFINED;
        from = URL_PART_KNOWN;
    }
    DCHECK(from == URL_PART_KNOWN || concolic_is(*query), "an unknown URL record's query is neither known nor unknown");
    return from;
}

/* §5.1's `searchParams`, [SameObject]: built on the first read from this URL's query and held afterwards, so
   `u.searchParams === u.searchParams` and a mutation of it is a mutation of the URL. */
static JSValue js_url_get_params(JSContext *ctx, JSValueConst this_val, int magic)
{
    const UrlObj *u = url_obj_of(this_val);
    JSValue p;
    (void)magic;
    if (!u) return JS_ThrowTypeError(ctx, "not a URL");
    if (JS_IsUndefined(u->params)) {
        char *q = NULL;
        JSValue query = JS_UNDEFINED;
        UrlPartFrom from = URL_PART_KNOWN;

        if (JS_IsUndefined(u->unknown)) q = u->rec->query ? xstrdup(u->rec->query) : NULL;
        else from = url_query_of_unknown(ctx, u->unknown, &q, &query);
        p = from == URL_PART_KNOWN ? usp_new(ctx, this_val, q, q ? strlen(q) : 0)
                                   : usp_new_unknown(ctx, this_val, query, from == URL_PART_READ);
        free(q);
        if (JS_IsException(p)) return JS_EXCEPTION;
        {
            UrlObj *w = url_obj_of_for_write(this_val);

            cow_record_set(ctx, this_val, w, &URL_OBJ_REC, &w->params, p);
        }
    }
    return JS_DupValue(ctx, u->params);
}

/* §5.1: `href` and `search` both re-initialise the query, and §6.1 says the associated params object is
   re-initialised with it — otherwise `u.search = "?b=2"` would leave `u.searchParams` reporting the old pairs. */
static void url_params_resync(JSContext *ctx, JSValueConst this_val)
{
    const UrlObj *u = url_obj_of(this_val);
    if (!u || JS_IsUndefined(u->params)) return;
    if (!JS_IsUndefined(u->unknown)) {
        char *q;
        JSValue query;

        UrlPartFrom from = url_query_of_unknown(ctx, u->unknown, &q, &query);

        if (from == URL_PART_KNOWN) usp_reset(ctx, u->params, q, q ? strlen(q) : 0);
        else usp_reset_unknown(ctx, u->params, query, from == URL_PART_READ);
        free(q);
        return;
    }
    usp_reset(ctx, u->params, u->rec->query, u->rec->query ? strlen(u->rec->query) : 0);
}

/* §4.4's PER-MEMBER READ, over a bare record. It is public because §4.6.3's HTMLHyperlinkElementUtils —
   `a.protocol`, `area.hostname`, and the rest — is the SAME eleven algorithms over a URL that happens to live
   in an element's href attribute instead of in a URL object. Two copies of these would be two answers to
   "what is this URL's host", and the second one is always the one that is subtly wrong.
   Returns an OWNED string. */
char *url_member_get(const UrlRecord *u, int magic)
{
    char *s;

    switch (magic) {
    case URL_HREF:     s = url_serialize(u, false); break;
    case URL_ORIGIN:   s = url_serialize_origin(u); break;
    case URL_PROTOCOL: {
        UStr o; ustr_init(&o); ustr_puts(&o, u->scheme); ustr_putc(&o, ':'); s = ustr_take(&o); break;
    }
    case URL_USERNAME: s = xstrdup(u->username); break;
    case URL_PASSWORD: s = xstrdup(u->password); break;
    case URL_HOST:     s = url_serialize_host_port(u); break;
    case URL_HOSTNAME: s = url_serialize_host(&u->host); break;
    case URL_PORT:     s = url_serialize_port(u); break;
    case URL_PATHNAME: s = url_serialize_path(u); break;
    case URL_SEARCH:
        /* §5.1: the empty query serializes to "" and not to "?", which is what makes `?` round-trip. */
        if (!u->query || !*u->query) return xstrdup("");
        { UStr o; ustr_init(&o); ustr_putc(&o, '?'); ustr_puts(&o, u->query); s = ustr_take(&o); }
        break;
    default:
        DCHECK(magic == URL_HASH, "a URL accessor was declared with a magic this component does not answer");
        if (!u->fragment || !*u->fragment) return xstrdup("");
        { UStr o; ustr_init(&o); ustr_putc(&o, '#'); ustr_puts(&o, u->fragment); s = ustr_take(&o); }
        break;
    }
    return s;
}

static JSValue js_url_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    const UrlObj *o = url_obj_of(this_val);
    char *s;
    JSValue r;

    if (!o) return JS_ThrowTypeError(ctx, "not a URL");
    if (!JS_IsUndefined(o->unknown)) return url_member_unknown(ctx, o->unknown, magic);
    s = url_member_get(o->rec, magic);
    r = JS_NewString(ctx, s);
    free(s);
    return r;
}

/* URL Standard §6.1 URL class — `toJSON()` and the stringifier are both `href`. TWO MEMBERS, ONE ALGORITHM:
   §6.1 declares `stringifier;` and `USVString toJSON();` separately, so each gets its own declaration and its
   own minted function (its own `name`), and they share this body because the standard gives them one answer. */
static JSValue js_url_tojson(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)argc; (void)argv; (void)magic;
    return js_url_get(ctx, this_val, URL_HREF);
}

/* THE REAL PARSE, RUN ON THE OPERAND'S OWN EXAMPLE — the concrete half of the concolic triple, shared by every
 * §6.1 URL class entry point that takes an address the page did not determine. §Solver allows exactly one way
 * for an example to propagate: the engine RUNS the real algorithm (§6.1's API URL parser) on the concrete it
 * already holds. Nothing here predicts what running it would have produced, and with no example there is
 * nothing to parse — which is an absent answer, not a guessed one.
 *
 * THREE OUTCOMES, NOT TWO, because canParse's example depends on telling them apart: an example that PARSED
 * (1, `*out` is the record and the caller frees it), an example that DID NOT parse (0 — `canParse` really is
 * false for that concrete), and NO EXAMPLE AT ALL (-1 — this engine knows nothing and must not say false).
 * A `||`-style collapse of the last two into "false" is the defaulted field §Offensive-programming names: a
 * plausible datum indistinguishable from a measurement.
 *
 * `*out` IS OWNED BY THIS FUNCTION UNLESS IT RETURNS 1. url_parse fills the record whether or not it succeeds
 * — which is why every other caller in this file frees it on the failure path too — so the failure is released
 * here and the caller is left with exactly one rule: free on 1, touch nothing otherwise. Splitting that rule
 * across the callers is how the version this replaced leaked a record on every address that did not parse.
 *
 * THE BASE IS AN OPERAND LIKE THE ADDRESS, AND THIS USED TO DROP IT WHENEVER IT WAS UNKNOWN. The rule it
 * stated for doing so — "an unknown base has no bytes to parse either" — is false of this engine's own value
 * class: §Solver-half's triple is a domain AND a concrete EXAMPLE, and a source mints one (`location.search`
 * carries the query the document was actually loaded with). What the old line described is a source with no
 * example, which is the -1 arm below and is a different state. Dropping a base that HAS one does not decline
 * to answer, it answers WRONG: §4.4's basic parser fails outright on a relative input with no base, so
 * `URL.canParse(rel, unknownBase)` came back a computed-looking `false` and `URL.parse` a computed-looking
 * `null` — from a parse the run never performed. That is the defaulted-field defect exactly, and it is worse
 * here than a missing answer because `if (URL.canParse(x))` is how a bundle spells a validity gate: the false
 * arm is the one the flow then takes.
 * So each operand's BYTES are its example when the page did not determine it and itself when it did — one
 * rule, asked of both, which is also what removes the `!concolic_is(argv[1])` this used to carry. */
static const char *url_operand_bytes(JSContext *ctx, JSValueConst v)
{
    if (JS_IsUndefined(v)) return NULL;
    if (concolic_is(v)) {
        /* The operand is a USVString, so its bytes are the example's ToString: a held `undefined` or number is
           text to parse, and an example with no ToString this engine may run is no bytes. */
        JSValue ex = concolic_example_string(ctx, v);
        const char *s;

        if (!JS_IsString(ex)) { JS_FreeValue(ctx, ex); return NULL; }
        s = JS_ToCString(ctx, ex);
        JS_FreeValue(ctx, ex);
        return s;
    }
    return JS_ToCString(ctx, v);
}

static int url_example_parse(JSContext *ctx, JSValueConst v, int argc, JSValueConst *argv, UrlRecord *out)
{
    UrlRecord b2;
    bool have_base = false;
    const char *a, *bs2;
    int r = -1;

    DCHECK(concolic_is(v) || (argc > 1 && concolic_is(argv[1])),
           "the example parse was handed a call the page DETERMINED BOTH OPERANDS of — this runs only on the "
           "arm that answers over unknown input, and on a known call it would parse the value twice and hand "
           "the result back as an example OF ITSELF");
    a = url_operand_bytes(ctx, v);
    if (!a) return -1;
    url_record_init(&b2);
    if (argc > 1 && !JS_IsUndefined(argv[1])) {
        /* A BASE THE CALL HAS AND THIS ENGINE HAS NO BYTES FOR IS THE -1 ARM, NOT A PARSE WITHOUT ONE, and
           getting that wrong is the same fabricated verdict this helper's own three outcomes exist to prevent
           — reached one operand further in. §4.4 FAILS on a relative input with a null base, so parsing
           `rel/path` with the base dropped answers a confident `did not parse` for a call that had a base all
           along: `URL.canParse(rel, unknownBase)` renders that as `false` and the flow takes the arm nothing
           computed. An operand present with no example is this engine knowing NOTHING about the call, which is
           exactly what -1 means and what @H reports as absent. Only an operand the call does not HAVE
           (`argc < 2`, or an explicit undefined) is a genuine null base and parses as one. */
        if (!(bs2 = url_operand_bytes(ctx, argv[1]))) {
            url_record_free(&b2);
            JS_FreeCString(ctx, a);
            return -1;
        }
        have_base = url_parse(&b2, bs2, strlen(bs2), NULL);
        JS_FreeCString(ctx, bs2);
    }
    r = url_parse(out, a, strlen(a), have_base ? &b2 : NULL) ? 1 : 0;
    if (r == 0)
        url_record_free(out);   /* url_parse fills the record either way; only a SUCCESS is handed on */
    url_record_free(&b2);
    JS_FreeCString(ctx, a);
    return r;
}

/* WHETHER A §6.1 ANSWER IS UNKNOWN AT ALL, asked ONCE for the constructor and both statics because they run
 * one algorithm over one pair of operands and a second copy of this question is a second answer.
 *
 * THIS USED TO ANSWER *WHICH* OPERAND, AND THAT IS THE QUESTION THAT HAD NO HONEST ANSWER. The base decides the
 * result exactly as the address does (§4.4 resolves the input against it), so `new URL(path, cfg.apiBase)` over
 * server-injected state is an unknown derived from BOTH — and a picker has to name one, which states one
 * source's percent-encode set and one source's delivery mechanism as the whole constraint on bytes that came
 * from two. It crashed rather than picking, and the crash was right about the representation and wrong about
 * where to stand: it refused at the MINT, where a two-source value is perfectly legitimate, for the benefit of
 * a consumer three components downstream that cannot state ONE delivery for it. A value that never reaches an
 * @S sink never needs that statement at all, and the two real bundles this took down at boot were both a CHUNK
 * LOADER — `new URL(chunk + ".js", base)` — which has no sink behind it.
 *
 * THE REFUSAL WAS ALSO WIDER THAN ITS OWN MESSAGE, which is the half worth keeping. Its text said the result
 * was `a function of two attacker SOURCES` and its predicate tested `concolic_is` on each operand, and those
 * are two different populations: two operands derived from ONE source hold ONE root between them and have one
 * honest answer. A diagnostic naming a MECHANISM above a predicate testing PRESENCE is the shape CLAUDE.md
 * names at §AND-OPENING-IT-IS-NOT-ENOUGH, and here it cost the ordinary case as well as the hard one.
 *
 * SO THE ANSWER IS THE OPERAND LIST AND NOT AN OPERAND. solver/concolic.h's `concolic_new_derived` is the one
 * derivation speller over an ORDERED operand list: it composes the identity and the display shape from all of
 * them, and its delivery root is the SET of the roots they entered through (derived_root_join), which composes
 * to a single member for the ordinary case and is then byte-identical to what a picker would have returned.
 * Nothing here picks any more, so there is nothing here to refuse. Where the two operands really did enter
 * through two DECLARING components, the refusal is made by the three sites that need the single answer and
 * already crash asking for it — root_declared_row's, concolic_deliver's and solve.c's cand_learn_root — each
 * naming the same mechanism to build: one candidate seeded per declaring member, each with its own envelope,
 * and the one that fires emitted. */
static int url_any_unknown(int argc, JSValueConst *argv)
{
    return (argc > 0 && concolic_is(argv[0])) || (argc > 1 && concolic_is(argv[1]));
}

/* THE OPERANDS §6.1's ALGORITHM HAS, which is what a derivation over it is composed from. `constructor(USVString
   url, optional USVString base)` and `static URL? parse(USVString url, optional USVString base)` each declare
   TWO, so a call that supplied more carries arguments this algorithm never reads and a shape naming them would
   render an expression the page's URL parse did not perform. It is the DECLARATION's number and not a cap: a
   third operand is not work deferred, it is an argument §6.1 has no step for. */
static int url_operand_count(int argc) { return argc > 1 ? 2 : 1; }

JSValue url_can_parse_unknown(JSContext *ctx, int argc, JSValueConst *argv)
{
    UrlRecord ex_rec;
    int got;
    JSValue real = JS_UNDEFINED;

    DCHECK(argc >= 1 && url_any_unknown(argc, argv),
           "URL.canParse's unknown arm was asked of a call with no unknown operand — a known call is parsed, "
           "and a derivation over it would name a verdict the parser can state");
    got = url_example_parse(ctx, argv[0], argc, argv, &ex_rec);
    DCHECK(got >= -1 && got <= 1,
           "the example parse answered with an outcome §6.1 does not have — parsed, did not parse and no "
           "example are the whole space");
    if (got == 1) url_record_free(&ex_rec);
    /* A boolean is the answer's type, so the example is the real parse's own verdict; no example is absent,
       never a fabricated `false`. */
    if (got >= 0) real = JS_NewBool(ctx, got == 1);
    return concolic_new_derived(ctx, "URL.canParse", argv, url_operand_count(argc), real);
}

/* §6.1 URL class's static `parse` and `canParse` — the constructor's parse without the throw. */
enum { URL_STATIC_PARSE = 0, URL_STATIC_CANPARSE };

static JSValue js_url_static(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    const char *in = NULL, *bs = NULL;
    size_t in_len = 0, bs_len = 0;
    UrlRecord base, rec;
    bool have_base = false, okp;
    JSValue r;

    (void)this_val;
    /* §6.1 declares `url` REQUIRED, so the args machine has already thrown for a call that did not supply it
       — Web IDL §3.6 Overload resolution algorithm's count against the surviving entry, performed once for
       every declared member. This used to read `argc > 0 ? argv[0] : JS_UNDEFINED`, which turned
       `URL.parse()` into a parse of the string "undefined" and answered `null` where the IDL owes a
       TypeError; the declaration is what makes that state unreachable, so it is asserted rather than
       defaulted past. */
    DCHECK(argc >= 1, "§6.1's URL.parse/canParse reached its body with no address — the declaration makes the "
                      "first argument required, so the args machine owed a TypeError before this ran");
    /* §6.1's `static URL? parse(USVString url, ...)` and `static boolean canParse(USVString url, ...)` OVER
       UNKNOWN INPUT. They are the constructor's own algorithm without the throw, so they answer the way the
       constructor answers: a derived unknown that keeps the source's identity, so a later branch still forks
       and a later sink still solves for the original source. The parser underneath owes C real bytes and can
       only abort on a concolic — and `if (URL.canParse(x))` is how a real bundle spells a validity gate, so
       aborting there ends the document at the exact branch the solver exists to fork.
       THE ANSWER IS DERIVED FROM THE WHOLE OPERAND LIST and not from one of them: the base decides the result
       the same way the address does, so both are operands of the derivation, and which of them carried the
       attacker's bytes is the DELIVERY ROOT's question rather than this function's. */
    if (url_any_unknown(argc, argv)) {
        UrlRecord ex_rec;
        int got;
        JSValue real = JS_UNDEFINED;

        DCHECK(magic == URL_STATIC_PARSE || magic == URL_STATIC_CANPARSE,
               "a URL static was installed with a magic this function does not implement — the derived "
               "value's name is composed from it, so an unknown one would label the result as canParse");
        if (magic == URL_STATIC_CANPARSE) return url_can_parse_unknown(ctx, argc, argv);
        got = url_example_parse(ctx, argv[0], argc, argv, &ex_rec);
        DCHECK(got >= -1 && got <= 1,
               "the example parse answered with an outcome §6.1 does not have — parsed, did not parse and no "
               "example are the whole space, and a fourth would be read here as one of them");
        if (got == 1) {
            real = url_wrap(ctx, &ex_rec);
            if (JS_IsException(real)) { JS_FreeValue(ctx, JS_GetException(ctx)); real = JS_UNDEFINED; }
            url_record_free(&ex_rec);
        } else if (got == 0) {
            real = JS_NULL;   /* §6.1: parse returns null for an address that does not parse */
        }
        return concolic_new_derived(ctx, "URL.parse", argv, url_operand_count(argc), real);
    }
    in = JS_ToCStringLen(ctx, &in_len, argv[0]);
    if (!in) return JS_EXCEPTION;
    url_record_init(&base);
    if (argc > 1 && !JS_IsUndefined(argv[1])) {
        bs = JS_ToCStringLen(ctx, &bs_len, argv[1]);
        if (!bs) { JS_FreeCString(ctx, in); return JS_EXCEPTION; }
        have_base = url_parse(&base, bs, bs_len, NULL);
        JS_FreeCString(ctx, bs);
        if (!have_base) {
            JS_FreeCString(ctx, in);
            url_record_free(&base);
            return magic == URL_STATIC_CANPARSE ? JS_NewBool(ctx, false) : JS_NULL;
        }
    }
    okp = url_parse(&rec, in, in_len, have_base ? &base : NULL);
    JS_FreeCString(ctx, in);
    url_record_free(&base);
    if (magic == URL_STATIC_CANPARSE) {
        url_record_free(&rec);
        return JS_NewBool(ctx, okp);
    }
    if (!okp) { url_record_free(&rec); return JS_NULL; }
    r = url_wrap(ctx, &rec);
    url_record_free(&rec);
    return r;
}

/* THE CONSTRUCTOR IS A MACHINE because both of its arguments are USVStrings the page may compute: `new
   URL({toString(){…}})` runs that toString, and running it from C is the drive-to-completion this engine
   aborts on. The declaration converts them; §5.1's own steps are the two parses and the throw. */
/* WHERE THIS MACHINE RESTS. §5.1's constructor is three steps and NONE of them can run the page's code — the
   declaration has already converted both arguments to USVStrings, and what is left is the API URL parser and
   a throw. So the machine has exactly one stage and never returns to it. It carried a `stage` byte nothing
   read: a resume point that did not exist, which is the other half of the defect a private counter has. */
#define URL_CTOR_STAGES(X) \
    X(URL_CTOR_PARSE = IDL_STEP_FIRST, \
      "URL §5.1 new URL(url, base) steps 1-3 (the API URL parser over url and base, the TypeError a failure " \
      "is, and initializing this with the result)")
enum { URL_CTOR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const URL_CTOR_STEPS[] = { URL_CTOR_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { int unused; } JSUrlCtorState;

#define URL_CTOR_PARSED_OP "URL §6.1 URL class constructor step 2: parsedURL is not failure"

/* Whether some value of the unknown operands fails the parse that made the record `rec`: not where the input is a
   record's own href, nor where the page's bytes end the authority, past which no byte fails it (url_prefix_decided).
   A candidate's record is its payload's. */
static bool url_unknown_may_fail(JSContext *ctx, JSValueConst *argv, JSValueConst rec)
{
    const JSValue *of;
    UrlRecord page;
    unsigned mask;

    if (!concolic_is(rec) || concolic_kept_operands(argv[0], "href", &of) == 1) return false;
    mask = url_record_page_decided(ctx, rec, &page);
    url_record_free(&page);
    return !(mask & 1u << URL_HOST);
}

static void js_url_ctor_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int js_url_ctor_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    const char *in = NULL, *bs = NULL;
    size_t in_len = 0, bs_len = 0;
    UrlRecord base, rec;
    bool have_base = false;

    (void)st; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == URL_CTOR_PARSE, "the URL constructor resumed at a stage §5.1 does not have");
    if (argc < 1) {
        JS_ThrowTypeError(ctx, "URL requires at least 1 argument");
        return -1;
    }
    /* §6.1 URL class's `constructor(USVString url, optional USVString base)` OVER UNKNOWN INPUT. The parser
       needs real bytes and the coercion below owes C them, so a concolic operand can only crash there; the
       constructor's URL is instead the unknown record derived from the operands, and each getter derives from
       that record (url_member_unknown), so `.href` keeps the source's injection identity.
       THAT THE BASE IS AN OPERAND is url_any_unknown's — the same question the two statics ask, asked once.
       `new URL(rel, base)` resolves the input AGAINST the base (§4.4), so an unknown base decides the result
       exactly as an unknown address does, and this arm used to test only the address: an unknown base fell
       through to the coercion below and took the document down at the ToString.
       The example is the real parse over the operands' own concretes, through the SAME helper §6.1's statics
       use — one algorithm, one answer, and no second copy of it to drift. */
    if (url_any_unknown(argc, argv)) {
        JSValue rec = url_construct_unknown(ctx, argc, argv);
        int parsed = 1;

        /* Step 2's failure is an outcome of its own where some value of the operands does not parse: the page's own
           run takes the arm its example takes, asked as `URL.canParse` over the same operands is. */
        if (url_unknown_may_fail(ctx, argv, rec)) {
            JSValue pred = url_can_parse_unknown(ctx, argc, argv);
            int rc = step_tobool_run(ctx, hdr, pred, URL_CTOR_PARSED_OP, &parsed);

            JS_FreeValue(ctx, pred);
            if (rc) { JS_FreeValue(ctx, rec); return rc; }
        }
        if (!parsed) {
            JS_FreeValue(ctx, rec);
            JS_ThrowTypeError(ctx, "the string is not a valid URL");
            return -1;
        }
        *presult = url_wrap_unknown(ctx, rec);
        return JS_IsException(*presult) ? -1 : 0;
    }
    in = JS_ToCStringLen(ctx, &in_len, argv[0]);
    if (!in) return -1;
    url_record_init(&base);
    if (argc > 1 && !JS_IsUndefined(argv[1])) {
        bs = JS_ToCStringLen(ctx, &bs_len, argv[1]);
        if (!bs) { JS_FreeCString(ctx, in); return -1; }
        have_base = url_parse(&base, bs, bs_len, NULL);
        JS_FreeCString(ctx, bs);
        if (!have_base) {
            JS_FreeCString(ctx, in);
            url_record_free(&base);
            JS_ThrowTypeError(ctx, "the base URL is not a valid URL");
            return -1;
        }
    }
    if (!url_parse(&rec, in, in_len, have_base ? &base : NULL)) {
        JS_FreeCString(ctx, in);
        url_record_free(&base);
        url_record_free(&rec);
        JS_ThrowTypeError(ctx, "the string is not a valid URL");
        return -1;
    }
    JS_FreeCString(ctx, in);
    url_record_free(&base);
    *presult = url_wrap(ctx, &rec);
    url_record_free(&rec);
    return JS_IsException(*presult) ? -1 : 0;
}

JSValue url_construct_unknown(JSContext *ctx, int argc, JSValueConst *argv)
{
    UrlRecord ex_rec;
    JSValue real = JS_UNDEFINED;
    const JSValue *of;

    DCHECK(argc >= 1 && url_any_unknown(argc, argv),
           "the URL constructor's unknown arm was asked of a call with no unknown operand — a known call is "
           "parsed, and a derivation over it would name a value the parser can state");
    /* An unknown record's href parses back to that record: it is absolute, so the base takes no part. */
    if (concolic_kept_operands(argv[0], "href", &of) == 1) return JS_DupValue(ctx, of[0]);
    /* The failure is the caller's: the constructor forks it. Named residual. Not covered: the other callers
       (fetch, Request, a hyperlink, history), whose parse of an unknown input may fail too. Next diff builds: their
       ask beside the constructor's. How its absence shows: a page's catch around `new Request(x)` never runs for an
       unknown `x`. */
    if (url_example_parse(ctx, argv[0], argc, argv, &ex_rec) == 1) {
        real = url_wrap(ctx, &ex_rec);
        url_record_free(&ex_rec);
        if (JS_IsException(real)) { JS_FreeValue(ctx, JS_GetException(ctx)); real = JS_UNDEFINED; }
    }
    return concolic_new_derived_kept(ctx, "URL", argv, url_operand_count(argc), real);
}

JSValue url_parse_unknown(JSContext *ctx, JSValueConst input, const char *base, int encoding, const UrlRecord *example)
{
    const JSValue *of;
    JSValue ops[3] = { JS_UNDEFINED, JS_UNDEFINED, JS_UNDEFINED }, ex = JS_UNDEFINED, rec, href;
    int n = 1;

    DCHECK(concolic_is(input), "the unknown arm of a URL parse was asked of an input the page determined");
    /* The href of a record this file keeps parses back to that record. */
    if (concolic_kept_operands(input, "href", &of) == 1) return JS_DupValue(ctx, input);
    ops[0] = JS_DupValue(ctx, input);
    if (base && *base) {
        ops[n++] = JS_NewString(ctx, base);
        CHECK(!JS_IsException(ops[1]), "url: OOM spelling the base of an unknown URL's parse");
        if (encoding != encoding_utf8()) ops[n++] = JS_NewInt32(ctx, encoding);
    }
    if (example) {
        UrlRecord copy;

        url_record_init(&copy);
        CHECK(url_record_copy(&copy, example), "url: OOM copying the parse of an unknown input's example");
        ex = url_wrap(ctx, &copy);
        CHECK(!JS_IsException(ex), "url: OOM wrapping the parse of an unknown input's example");
    }
    rec = concolic_new_derived_kept(ctx, "URL", (JSValueConst *)ops, n, ex);
    DCHECK(concolic_is(rec), "a URL record parsed from an unknown input is no unknown");
    href = url_member_unknown(ctx, rec, URL_HREF);
    JS_FreeValue(ctx, rec);
    for (int i = 0; i < n; i++) JS_FreeValue(ctx, ops[i]);
    return href;
}

/* Whether the last path segment of the input bytes `in` is one §4.4's path state would drop at their end though
   more bytes make it another segment: a single- or double-dot URL path segment (URL §4.3). */
static bool url_prefix_ends_in_dots(const char *in, size_t len)
{
    size_t at = len, dots = 0;

    while (at > 0 && in[at - 1] != '/' && in[at - 1] != '\\') at--;
    while (at < len) {
        if (in[at] == '.') at++;
        else if (len - at >= 3 && in[at] == '%' && in[at + 1] == '2' && (in[at + 2] | 0x20) == 'e') at += 3;
        else return false;
        dots++;
    }
    return dots == 1 || dots == 2;
}

/* url_address_spelling for a record the query setters derived: what precedes the query, where the record they ran
   on decides it, then the value past its own `?`. */
static char *url_query_set_spelling(JSContext *ctx, JSValueConst rec, JSValueConst *of, size_t *skip)
{
    static const char *const OP[] = { "search=", "Location.search=", "query=" };
    const unsigned want = 1u << URL_HOST | 1u << URL_PATHNAME;

    for (size_t i = 0; i < sizeof OP / sizeof *OP; i++) {
        const JSValue *ops;
        UrlRecord page;
        char *out = NULL, *value;
        size_t n;

        if (concolic_kept_operands(rec, OP[i], &ops) != 2 || !concolic_is(ops[1])) continue;
        if ((url_record_page_decided(ctx, rec, &page) & want) == want) {
            free(page.query);
            page.query = xstrdup("");
            out = url_serialize(&page, /*exclude_fragment*/ true);
            CHECK(out != NULL, "url: OOM spelling what precedes an unknown query");
            value = url_page_prefix(ctx, ops[1], &n);
            *of = ops[1];
            *skip = strcmp(OP[i], "query=") && n > 0 && value[0] == '?';
            free(value);
        }
        url_record_free(&page);
        return out;
    }
    return NULL;
}

char *url_address_spelling(JSContext *ctx, JSValueConst v, const char *document_base, JSValueConst *of, size_t *skip)
{
    const JSValue *rec, *ops;
    UrlRecord page;
    UrlRecord base;
    unsigned base_mask;
    bool have_base;
    char *in, *out = NULL;
    size_t len;
    int n;

    if (concolic_kept_operands(v, "href", &rec) != 1) return NULL;
    n = concolic_kept_operands(rec[0], "URL", &ops);
    if (!n) return url_query_set_spelling(ctx, rec[0], of, skip);
    if (!concolic_is(ops[0])) return NULL;
    in = url_page_prefix(ctx, ops[0], &len);
    have_base = url_input_base(ctx, ops, n, &base, &base_mask);
    if ((url_prefix_decided(url_input_state(ops[0], in, len, have_base ? &base : NULL, url_record_encoding(ctx, rec[0]),
                                            &page), &page) & base_mask & 1u << URL_HOST) && !url_prefix_ends_in_dots(in, len)) {
        out = url_serialize(&page, /*exclude_fragment*/ false);
        CHECK(out != NULL, "url: OOM spelling what an unknown URL's page bytes decide");
        *skip = len;
    } else if (n == 1 || (JS_IsString(ops[1]) && document_base != NULL)) {
        const char *base = n > 1 ? JS_ToCString(ctx, ops[1]) : NULL;

        CHECK(n == 1 || base != NULL, "url: OOM reading an unknown URL's base");
        if (n == 1 || !strcmp(base, document_base)) out = xstrdup("");
        if (base) JS_FreeCString(ctx, base);
        *skip = 0;
    }
    if (out) *of = ops[0];
    url_record_free(&base);
    url_record_free(&page);
    free(in);
    return out;
}

JSValue url_location_set_unknown(JSContext *ctx, const char *op, JSValueConst address, JSValueConst value,
                                 const UrlRecord *example)
{
    const JSValue *of;
    JSValueConst ops[2];
    JSValue ex = JS_UNDEFINED, rec, href;

    DCHECK(!strncmp(op, "Location.", 9) && op[strlen(op) - 1] == '=',
           "a Location destination was derived by an operation that names no §7.2.4 setter");
    ops[0] = concolic_kept_operands(address, "href", &of) == 1 ? of[0] : address;
    DCHECKF(JS_IsString(ops[0]) || url_record_kept(ops[0]),
            "a Document's address `%s` is no URL record url.c keeps nor a serialization, so the members its "
            "page bytes decide cannot be read after %s", concolic_shape_c(ops[0]) ? concolic_shape_c(ops[0]) : "",
            op);
    ops[1] = value;
    if (example) {
        UrlRecord copy;

        url_record_init(&copy);
        CHECK(url_record_copy(&copy, example), "url: OOM copying a Location destination's example");
        ex = url_wrap(ctx, &copy);
        CHECK(!JS_IsException(ex), "url: OOM wrapping a Location destination's example");
    }
    rec = concolic_new_derived_kept(ctx, op, ops, 2, ex);
    if (JS_IsUninitialized(rec)) return rec;
    href = url_member_unknown(ctx, rec, URL_HREF);
    JS_FreeValue(ctx, rec);
    return href;
}

char *url_unknown_in_fragment_alone(JSContext *ctx, JSValueConst address)
{
    const JSValue *rec, *ops;
    UrlRecord page;
    unsigned want = 0;
    char *out = NULL;

    if (concolic_kept_operands(address, "href", &rec) != 1) return NULL;
    for (int m = URL_ORIGIN; m < URL_HASH; m++) want |= 1u << m;
    if ((url_record_page_decided(ctx, rec[0], &page) & want) == want) {
        /* HTML §7.2.4's hash setter step 6 makes the fragment non-null whatever the value, and §7.4.2.2's
           fragment-navigation test reads exactly that, so its destination keeps an empty fragment. */
        if (concolic_kept_operands(rec[0], "Location.hash=", &ops) == 2) {
            free(page.fragment);
            page.fragment = xstrdup("");
        }
        out = url_serialize(&page, /*exclude_fragment*/ !page.fragment);
        CHECK(out != NULL, "url: OOM serializing an address unknown in its fragment alone");
    }
    url_record_free(&page);
    return out;
}

/* The record of an unknown base's own page bytes ahead of its first unknown byte, into `b` (initialised here; the
   caller frees), where those bytes already decide the base's scheme and host: the unknown bytes after them reach its
   path, query or fragment and no later byte returns §4.4's machine to the host states. 0 where they do not. */
static int url_base_page_record(JSContext *ctx, JSValueConst base, UrlRecord *b)
{
    size_t n;
    char *disp;
    UrlPrefixState st;

    DCHECK(concolic_is(base), "a base's page record was asked of a known base, which is parsed whole");
    disp = url_page_prefix(ctx, base, &n);
    st = url_input_state(base, disp, n, NULL, encoding_utf8(), b);
    free(disp);
    return st != URL_PREFIX_FAILED && url_prefix_decides_host(st);
}

/* Whether the attacker's bytes in `input` can pick the host of its parse against `base` (JS_UNDEFINED for
   null): the page's own bytes ahead of the first unknown byte leave §4.4's machine short of deciding it, and what
   follows them is no Number, whose spelling moves a host the page began to no site of the attacker's. An
   unknown base decides the host of every input that does not decide it alone, with a null base, unless the
   base's own page bytes decide it (url_base_page_record): `new URL(path, location.href)` resolves against an
   address whose unknown bytes are its query and fragment, so the input is asked against those page bytes. */
static int url_input_host_open(JSContext *ctx, JSValueConst input, JSValueConst base)
{
    UrlRecord b, page;
    UrlPrefixState st;
    char *disp;
    size_t n;
    int have_base = 0;

    if (JS_IsString(base)) {
        const char *bs = JS_ToCString(ctx, base);

        CHECK(bs != NULL, "url: OOM reading a URL base");
        have_base = url_parse(&b, bs, strlen(bs), NULL);
        JS_FreeCString(ctx, bs);
    } else if (concolic_is(base)) {
        have_base = url_base_page_record(ctx, base, &b);
    } else {
        url_record_init(&b);
    }
    disp = url_page_prefix(ctx, input, &n);
    st = url_input_state(input, disp, n, have_base ? &b : NULL, encoding_utf8(), &page);
    free(disp);
    url_record_free(&page);
    url_record_free(&b);
    if (concolic_is(base) && !have_base) return st == URL_PREFIX_FAILED || !url_prefix_decides_host(st);
    if (st == URL_PREFIX_AUTHORITY && concolic_rest_after_prefix(input, "/?#") == CONCOLIC_REST_NUMBER) return 0;
    return !url_prefix_decides_host(st);
}

/* The same question of the unknown URL record `rec`: its parse's input and base, or for a record a setter
   derived (url_set_unknown), the setter's: `href=` parses its value with no base, `host=` and `hostname=` set
   the host from their value, and every other setter keeps the host of the record it was run on. */
static int url_record_host_open(JSContext *ctx, JSValueConst rec)
{
    static const char *const KEEP[] = { "protocol=", "username=", "password=", "port=", "pathname=", "search=",
                                        "hash=", "query=", "Location.protocol=", "Location.port=",
                                        "Location.pathname=", "Location.search=", "Location.hash=" };
    const JSValue *ops;
    int n = concolic_kept_operands(rec, "URL", &ops);

    if (!concolic_is(rec)) return url_input_host_open(ctx, rec, JS_UNDEFINED);
    if (n) return url_input_host_open(ctx, ops[0], n > 1 ? ops[1] : JS_UNDEFINED);
    if (concolic_kept_operands(rec, "href=", &ops) == 2) return url_input_host_open(ctx, ops[1], JS_UNDEFINED);
    if (concolic_kept_operands(rec, "host=", &ops) == 2 || concolic_kept_operands(rec, "hostname=", &ops) == 2 ||
        concolic_kept_operands(rec, "Location.host=", &ops) == 2 ||
        concolic_kept_operands(rec, "Location.hostname=", &ops) == 2)
        return concolic_is(ops[1]) || url_record_host_open(ctx, ops[0]);
    for (size_t i = 0; i < sizeof KEEP / sizeof *KEEP; i++)
        if (concolic_kept_operands(rec, KEEP[i], &ops) == 2) return url_record_host_open(ctx, ops[0]);
    DFAIL("an unknown URL record was minted by no derivation url.c keeps — url_construct_unknown and "
          "url_set_unknown are its only mints, so a third must keep its operands and answer here");
    return 1;
}

int url_unknown_host_open(JSContext *ctx, JSValueConst address, const char *base)
{
    const JSValue *rec;
    JSValue b;
    int r;

    DCHECK(concolic_is(address), "the host question over unknown input was asked of a known address");
    if (concolic_kept_operands(address, "href", &rec) == 1) return url_record_host_open(ctx, rec[0]);
    b = base ? JS_NewString(ctx, base) : JS_UNDEFINED;
    CHECK(!JS_IsException(b), "url: OOM spelling a URL base");
    r = url_input_host_open(ctx, address, b);
    JS_FreeValue(ctx, b);
    return r;
}

static const IdlStepDecl js_url_ctor_decl = {
    js_url_ctor_step, sizeof(JSUrlCtorState), js_url_ctor_visit, NULL,
    "URL §5.1 new URL(url, base)", URL_CTOR_STEPS
};

/* §6.1 "URL class"'s SETTERS — the interface's, and NOT the ones HTML §7.2.4 gives a Location, which
   core/frame/location.c implements separately over the same parser because three of them genuinely differ
   (protocol throws, search parses in the document's encoding, hash has no empty-string case and bails out on
   an unchanged fragment). This comment used to cite §5.1, which is `application/x-www-form-urlencoded`
   parsing — a real section of this standard that this block has nothing to do with, which is the shape of
   wrong citation that reads as authoritative.
   Each is the basic URL parser with a state override plus the component's own preamble, and
   every one of those preambles is a spec step rather than a guard someone thought of: `pathname` on an
   opaque-path URL does nothing, `port` on a URL that cannot have one does nothing, and an empty `search` or
   `hash` sets the component to NULL rather than to the empty string — which is the difference between
   `http://x/` and `http://x/?`. */
/* §4.4's PER-MEMBER WRITE, over a bare record — the setter half of url_member_get and public for the same
   reason. Returns 0, or -1 when `href` was handed something that is not a URL (the caller decides what that
   means: the URL interface throws, §4.6.3's `a.href` does not).
   EVERY OTHER MEMBER IS A NO-OP ON BAD INPUT, which is the spec's own answer — a setter's failure leaves the
   URL alone rather than throwing, so `a.port = "x"` is silently ignored exactly as in a browser. */
int url_member_set(UrlRecord *u, int magic, const char *v, size_t vlen)
{
    switch (magic) {
    case URL_HREF: {
        UrlRecord fresh;
        if (!url_parse(&fresh, v, vlen, NULL)) {
            url_record_free(&fresh);
            return -1;
        }
        url_record_free(u);
        *u = fresh;
        break;
    }
    case URL_PROTOCOL: {
        UStr t;
        ustr_init(&t);
        ustr_put(&t, v, vlen);
        ustr_putc(&t, ':');
        url_parse_override(u, t.p, t.n, URL_OVERRIDE_SCHEME_START);
        ustr_free(&t);
        break;
    }
    case URL_USERNAME:
        if (!url_cannot_have_username_password_port(u)) {
            free(u->username);
            u->username = url_percent_encode(v, vlen, URL_SET_USERINFO);
        }
        break;
    case URL_PASSWORD:
        if (!url_cannot_have_username_password_port(u)) {
            free(u->password);
            u->password = url_percent_encode(v, vlen, URL_SET_USERINFO);
        }
        break;
    case URL_HOST:
        if (!u->opaque_path) url_parse_override(u, v, vlen, URL_OVERRIDE_HOST);
        break;
    case URL_HOSTNAME:
        if (!u->opaque_path) url_parse_override(u, v, vlen, URL_OVERRIDE_HOSTNAME);
        break;
    case URL_PORT:
        if (!url_cannot_have_username_password_port(u)) {
            if (vlen == 0) u->port = -1;
            else url_parse_override(u, v, vlen, URL_OVERRIDE_PORT);
        }
        break;
    case URL_PATHNAME:
        if (!u->opaque_path) {
            while (u->npath) path_pop(u);
            url_parse_override(u, v, vlen, URL_OVERRIDE_PATH_START);
        }
        break;
    case URL_SEARCH:
        if (vlen == 0) {
            free(u->query);
            u->query = NULL;
        } else {
            const char *in = v[0] == '?' ? v + 1 : v;
            size_t n = v[0] == '?' ? vlen - 1 : vlen;
            free(u->query);
            u->query = xstrdup("");
            url_parse_override(u, in, n, URL_OVERRIDE_QUERY);
        }
        break;
    default:
        DCHECK(magic == URL_HASH, "a URL setter was declared with a magic this component does not answer");
        if (vlen == 0) {
            free(u->fragment);
            u->fragment = NULL;
        } else {
            const char *in = v[0] == '#' ? v + 1 : v;
            size_t n = v[0] == '#' ? vlen - 1 : vlen;
            free(u->fragment);
            u->fragment = xstrdup("");
            url_parse_override(u, in, n, URL_OVERRIDE_FRAGMENT);
        }
        break;
    }
    return 0;
}

/* The unknown record `op` derives from the record operand `rec` (an unknown record, or a known URL's serialization)
   and the value `v`, either of them unknown: `apply` is the algorithm run on the examples (url_member_set's
   signature), `er` being the record operand's, or NULL where it has none, and its result is the new record's example.
   Owned. */
static JSValue url_derive_set(JSContext *ctx, JSValueConst rec, const UrlRecord *er, const char *op, int member,
                              JSValueConst v, int (*apply)(UrlRecord *u, int member, const char *v, size_t vlen))
{
    JSValue vex = concolic_is(v) ? concolic_example_string(ctx, v) : JS_DupValue(ctx, v), ex = JS_UNDEFINED, r;
    JSValueConst ops[2] = { rec, v };

    if (er && JS_IsString(vex)) {
        size_t n = 0;
        const char *b = JS_ToCStringLen(ctx, &n, vex);
        UrlRecord nr;

        CHECK(b != NULL, "url: OOM reading a setter value's example");
        url_record_init(&nr);
        CHECK(url_record_copy(&nr, er), "url: OOM copying a URL record for a write");
        if (apply(&nr, member, b, n) == 0) ex = url_wrap(ctx, &nr);
        url_record_free(&nr);
        JS_FreeCString(ctx, b);
        CHECK(!JS_IsException(ex), "url: OOM wrapping an unknown record's example");
    }
    JS_FreeValue(ctx, vex);
    r = concolic_new_derived_kept(ctx, op, ops, 2, ex);
    DCHECK(concolic_is(r), "a URL write over an unknown operand derived a known record");
    return r;
}

JSValue url_href_set_unknown(JSContext *ctx, JSValueConst url, int member, JSValueConst value)
{
    JSValue hold = JS_UNDEFINED, rec, href;
    UrlRecord known;
    const UrlRecord *er = NULL;
    char op[16];

    DCHECK(concolic_is(url) || concolic_is(value), "an unknown URL write was asked with nothing unknown");
    url_record_init(&known);
    if (concolic_is(url)) {
        DCHECK(url_record_kept(url), "a URL member was written over an unknown that is no URL record");
        er = url_unknown_example(ctx, url, &hold);
    } else {
        const char *s = JS_ToCString(ctx, url);

        CHECK(s != NULL && url_parse(&known, s, strlen(s), NULL), "url: a serialization did not parse back");
        JS_FreeCString(ctx, s);
        er = &known;
    }
    snprintf(op, sizeof op, "%s=", URL_MEMBER_NAMES[member]);
    rec = url_derive_set(ctx, url, er, op, member, value, url_member_set);
    JS_FreeValue(ctx, hold);
    url_record_free(&known);
    href = url_member_unknown(ctx, rec, URL_HREF);
    JS_FreeValue(ctx, rec);
    return href;
}

/* `o`'s URL becomes the record url_derive_set derives from it and the value `v`, where either is unknown. */
static void url_set_unknown(JSContext *ctx, JSValueConst owner, const char *op, int member, JSValueConst v,
                            int (*apply)(UrlRecord *u, int member, const char *v, size_t vlen))
{
    const UrlObj *o = url_obj_of(owner);
    UrlObj *w;
    JSValue hold = JS_UNDEFINED, r;
    JSValueConst rec;
    const UrlRecord *er;

    DCHECK(!JS_IsUndefined(o->unknown) || concolic_is(v), "an unknown URL write was asked with nothing unknown");
    if (!JS_IsUndefined(o->unknown)) {
        rec = o->unknown;
        er = url_unknown_example(ctx, o->unknown, &hold);
    } else {
        char *h = url_serialize(o->rec, false);

        hold = JS_NewString(ctx, h);
        free(h);
        CHECK(!JS_IsException(hold), "url: OOM spelling a URL's serialization");
        rec = hold;
        er = o->rec;
    }
    r = url_derive_set(ctx, rec, er, op, member, v, apply);
    JS_FreeValue(ctx, hold);
    w = url_obj_of_for_write(owner);
    cow_record_set(ctx, owner, w, &URL_OBJ_REC, &w->unknown, r);
    cow_record_set(ctx, owner, w, &URL_OBJ_REC, &w->rec_box, JS_UNDEFINED);
    w->rec = NULL;
}

/* URL §6.2 URLSearchParams class's update steps' query write: the empty serialization is a null query. */
static int url_query_set(UrlRecord *u, int member, const char *v, size_t vlen)
{
    (void)member;
    free(u->query);
    u->query = vlen ? url_encoded_strdup(v, vlen) : NULL;
    return 0;
}

/* HTML §7.2.4's hash setter steps 5-7 on `u`: the given value with a single leading "#" removed, parsed into an
   emptied fragment in fragment state. Unlike §6.1's, the empty string writes the empty fragment. */
static int url_location_hash_set(UrlRecord *u, int member, const char *v, size_t vlen)
{
    const char *in = vlen && v[0] == '#' ? v + 1 : v;
    size_t n = vlen && v[0] == '#' ? vlen - 1 : vlen;

    DCHECK(member == URL_HASH, "§7.2.4's hash setter steps were run for another member");
    free(u->fragment);
    u->fragment = xstrdup("");
    url_parse_override(u, in, n, URL_OVERRIDE_FRAGMENT);
    return 0;
}

void url_query_assign_unknown(JSContext *ctx, JSValueConst url, JSValueConst query)
{
    const UrlObj *u = url_obj_of(url);

    DCHECK(u != NULL && (concolic_is(query) || !JS_IsUndefined(u->unknown)),
           "a URLSearchParams' unknown update reached no URL, or wrote a known query onto a known record");
    url_set_unknown(ctx, url, "query=", 0, query, url_query_set);
}

bool url_record_is_unknown(JSValueConst url)
{
    const UrlObj *u = url_obj_of(url);

    DCHECK(u != NULL, "a URLSearchParams' associated URL stopped being one");
    return !JS_IsUndefined(u->unknown);
}

static JSValue js_url_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const UrlObj *o = url_obj_of(this_val);
    const char *v;
    size_t vlen = 0;
    int rc;

    if (!o) return JS_ThrowTypeError(ctx, "not a URL");
    /* §6.1's setter steps over an unknown record or value: the record they produce is unknown too. */
    if (!JS_IsUndefined(o->unknown) || concolic_is(val)) {
        char op[16];

        snprintf(op, sizeof op, "%s=", URL_MEMBER_NAMES[magic]);
        url_set_unknown(ctx, this_val, op, magic, val, url_member_set);
        if (magic == URL_HREF || magic == URL_SEARCH)
            url_params_resync(ctx, this_val);
        return JS_UNDEFINED;
    }
    v = JS_ToCStringLen(ctx, &vlen, val);
    if (!v) return JS_EXCEPTION;
    rc = url_member_set(url_rec_edit(ctx, this_val), magic, v, vlen);
    JS_FreeCString(ctx, v);
    if (rc < 0) return JS_ThrowTypeError(ctx, "the string is not a valid URL");
    if (magic == URL_HREF || magic == URL_SEARCH)
        url_params_resync(ctx, this_val);
    return JS_UNDEFINED;
}

/* §6.1 URL class's REGULAR ATTRIBUTES, IN THE ORDER THE IDL DECLARES THEM.
 *
 * WHY THIS IS A TABLE AND NOT A `JSCFunctionListEntry` LIST ANY MORE. `JS_SetPropertyFunctionList` gives a
 * member ECMAScript-BUILTIN attributes — non-enumerable, which is right for `Array.prototype.map` and wrong
 * for every Web IDL member there has ever been. Web IDL §3.7.6 Attributes' define the attributes states the
 * descriptor outright: "Let desc be the PropertyDescriptor{[[Getter]]: getter, [[Setter]]: setter,
 * [[Enumerable]]: true, [[Configurable]]: configurable}", with the preceding step being the only thing an
 * unforgeable member changes — "Let configurable be false if attr is unforgeable and true otherwise." So
 * every one of these twelve answered `Object.getOwnPropertyDescriptor(URL.prototype,"href").enumerable` with
 * false, and `for (const k in url)` enumerated nothing, in an engine whose whole job is to run a page's own
 * bundle over its own objects. WPT's own oracle names each of them: `url/idlharness.any.js` reported
 * `property should be enumerable expected true got false` once per member.
 *
 * THE REPAIR IS TO ROUTE, NOT TO SPELL A DESCRIPTOR HERE. `idl_install_accessor` performs §3.7.6's define at
 * the one place the engine states it, and it carries the rest of the section with it — the getter minted with
 * §3.7.6's own name ("Let name be the string \"get \" prepended to attribute's identifier"), the setter as a
 * declared member of the args machine rather than a raw C function the coercion of whose operand would run
 * the page's `toString` from a C activation. A second correct answer written here is the shape that drifts.
 *
 * `readonly` IS THE IDL'S OWN COLUMN and decides whether a setter is declared at all; §3.7.6's create an
 * attribute setter "returns undefined if attr is read only", which is the -1 the declaration loop passes.
 * `searchParams` carries a different getter and the magic it is declared with is unread by that getter, which
 * is why the table names the getter per row rather than deriving it from the member. */
static const struct {
    const char *name;
    IdlGetter   get;
    int         member;      /* the magic `get` is declared with — URL_* for js_url_get, unread otherwise */
    bool        readonly;    /* §6.1's `readonly` — no setter is declared and none is installed */
} URL_ATTRS[] = {
    { "href",         js_url_get,        URL_HREF,     false },
    { "origin",       js_url_get,        URL_ORIGIN,   true  },
    { "protocol",     js_url_get,        URL_PROTOCOL, false },
    { "username",     js_url_get,        URL_USERNAME, false },
    { "password",     js_url_get,        URL_PASSWORD, false },
    { "host",         js_url_get,        URL_HOST,     false },
    { "hostname",     js_url_get,        URL_HOSTNAME, false },
    { "port",         js_url_get,        URL_PORT,     false },
    { "pathname",     js_url_get,        URL_PATHNAME, false },
    { "search",       js_url_get,        URL_SEARCH,   false },
    { "searchParams", js_url_get_params, 0,            true  },
    { "hash",         js_url_get,        URL_HASH,     false },
};
#define URL_NATTRS ((int)(sizeof(URL_ATTRS) / sizeof(URL_ATTRS[0])))

/* DECLARED ONCE PER AGENT, INSTALLED PER REALM — the IDL pool is sealed after agent init, so a declaration
   made from a per-realm install works for the first realm and aborts on the second. */
static int g_url_attr_set[URL_NATTRS];
static int g_url_tojson    = -1;
static int g_url_tostring  = -1;
static int g_url_static_id[2] = { -1, -1 };   /* indexed by URL_STATIC_PARSE / URL_STATIC_CANPARSE */
static int g_url_objurl_id[2] = { -1, -1 };   /* File API §8.4 Creating and Revoking a blob URL */

/* File API §8's two members, DECLARED on the URL interface and DEFINED by File API — so they install here and
   the blob URL store lives with the component that knows what a Blob is, which is this engine's own.
   NEITHER BODY RUNS THE PAGE'S CODE, and the two reach that by different routes now that both are declared
   members: `createObjectURL` takes its `(Blob or MediaSource)` UNCONVERTED (IDL_ANY) and brand-tests it, so
   nothing here coerces; `revokeObjectURL` takes a DOMString, and the ToString that may be the page's runs on
   the args machine BEFORE this body, which is where a coercion that can suspend belongs. This comment used to
   say the argument is brand-tested rather than converted, full stop — true of one member and, once the second
   was declared with its IDL's type, no longer true of the other. */
static JSValue js_url_object_url(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)this_val;
    /* File API §8.4 Creating and Revoking a blob URL declares both arguments REQUIRED, so Web IDL §3.6
       Overload resolution algorithm's count has already thrown for a call that omitted one. It is asserted
       rather than defaulted past for the reason the statics' is. */
    DCHECK(argc >= 1, "File API §8.4's createObjectURL/revokeObjectURL reached its body with no argument — "
                      "the declaration makes it required, so the args machine owed a TypeError before this "
                      "ran");
    if (magic == 0) {
        char *url = blob_url_create(ctx, argv[0]);
        JSValue r;
        if (!url) return JS_EXCEPTION;
        r = JS_NewString(ctx, url);
        free(url);
        return r;
    }
    {
        size_t len = 0;
        const char *url = JS_ToCStringLen(ctx, &len, argv[0]);
        if (!url) return JS_EXCEPTION;
        blob_url_revoke(ctx, url, len);
        JS_FreeCString(ctx, url);
        return JS_UNDEFINED;
    }
}

void url_init(JSContext *ctx)
{
    JSClassDef def = { "URL", .finalizer = url_finalizer, .gc_mark = url_gc_mark };
    JSRuntime *rt = JS_GetRuntime(ctx);
    static const IdlArgType CTOR_ARGS[2] = { IDL_USVSTRING, IDL_USVSTRING };
    /* §6.1's `static URL? parse(USVString url, optional USVString base)` and `static boolean canParse(...)` —
       the constructor's own argument list, declared the same way for the same reason. */
    static const IdlArgType STATIC_ARGS[2] = { IDL_USVSTRING, IDL_USVSTRING };
    /* File API §8.4 Creating and Revoking a blob URL's `static DOMString createObjectURL((Blob or
       MediaSource) obj)`. IDL_ANY is this pool's spelling for an argument passed through unconverted, which
       is what a UNION OF INTERFACE TYPES needs here: the body brand-tests the object and there is no single
       class for idl_iface_brand to name. The conversion therefore stays exactly what it was; what changes is
       that the member is now DECLARED, so its arity is Web IDL §3.7.7 Operations' and a zero-argument call is
       the TypeError the IDL owes. */
    static const IdlArgType OBJURL_ARGS[1] = { IDL_ANY };
    /* File API §8.4's `static undefined revokeObjectURL(DOMString url)`. */
    static const IdlArgType REVOKE_ARGS[1] = { IDL_DOMSTRING };
    int i;

    DCHECK(g_url_rt == NULL || g_url_rt == rt,
           "URL was installed into a second runtime — its class id and step id belong to the first, and one "
           "WASM instance is one document");
    if (g_url_rt == rt)
        return;
    g_url_rt = rt;
    JS_NewClassID(rt, &g_url_class);
    JS_NewClass(rt, g_url_class, &def);
    /* THE AGENT STATE THIS LINE JUST CREATED, DECLARED BESIDE IT. `url` is this file's own row on
       core/platform.c's list, and the row could not declare anything at all until it had a release column:
       a row with agent state and an EMPTY release is what platform_check_agent_state fires on. The id is
       also inside the window that file's declare column brackets with `minted == declared`. */
    agent_state_class("url", &g_url_class,
                      "URL §6.1's URL class — the brand every member's receiver is checked against and the "
                      "per-realm prototype slot");
    g_url_ctor_stepid = idl_method_id_step(ctx, CTOR_ARGS, 2, NULL, 0, &js_url_ctor_decl, 0);
    idl_optional_from(1);   /* §5.1: `constructor(USVString url, optional USVString base)` */
    /* §6.1'S SETTERS, DECLARED RATHER THAN HANDED TO A PROPERTY LIST. Each is `attribute USVString`, so the
       type is what performs the coercion — and that is not a descriptor detail: the constructor's own comment
       says why, "`new URL({toString(){…}})` runs that toString, and running it from C is the
       drive-to-completion this engine aborts on", and `url.href = {toString(){…}}` is the same page code
       reached through the same standard's setter. A raw JS_CGETSET setter coerces from a C activation. */
    for (i = 0; i < URL_NATTRS; i++) {
        if (URL_ATTRS[i].readonly) { g_url_attr_set[i] = -1; continue; }
        g_url_attr_set[i] = idl_setter_id(ctx, IDL_USVSTRING, false, js_url_set, URL_ATTRS[i].member);
        /* §3.7.6's setter checks the RECEIVER before it converts V, and idl_args.h says why that cannot be
           left to the body: the body runs after every conversion, so `URL.prototype.href = {toString(){…}}`
           would run the page's toString and only then throw. */
        idl_this_iface(url_is, "URL");
    }
    /* §6.1's `USVString toJSON()` and its `stringifier;`. Two members of the interface, so two declarations —
       each mints its own function object and so answers `name` with its own identifier. */
    g_url_tojson   = idl_method_id(ctx, NULL, 0, js_url_tojson, 0);
    idl_this_iface(url_is, "URL");
    g_url_tostring = idl_method_id(ctx, NULL, 0, js_url_tojson, 0);
    idl_this_iface(url_is, "URL");
    /* THE STATICS ARE MEMBERS TOO. Their arguments were reaching `JS_ToCStringLen` straight out of a C body,
       which is the constructor's abort one member over, and their arity was a hand-written 1 that the args
       machine derives instead: Web IDL §3.7.7 Operations' create an operation function ends "Let length be
       the length of the shortest argument list in the entries in S", which is min(first optional, declared
       positions) and is why an install has no length to pass and no length to get wrong.
       NO RECEIVER BRAND IS DECLARED FOR THEM, and that is §3.7.7's own condition rather than an omission:
       create an operation function performs the implementation-check only "If target is an interface, and op
       is not a static operation", so `URL.parse` is reached on the interface object and has no `this` to
       check. */
    g_url_static_id[URL_STATIC_PARSE] = idl_method_id(ctx, STATIC_ARGS, 2, js_url_static, URL_STATIC_PARSE);
    idl_optional_from(1);
    g_url_static_id[URL_STATIC_CANPARSE] =
        idl_method_id(ctx, STATIC_ARGS, 2, js_url_static, URL_STATIC_CANPARSE);
    idl_optional_from(1);
    g_url_objurl_id[0] = idl_method_id(ctx, OBJURL_ARGS, 1, js_url_object_url, 0);
    g_url_objurl_id[1] = idl_method_id(ctx, REVOKE_ARGS, 1, js_url_object_url, 1);
    realm_declare_intrinsic(url_install_realm);
}

/* Web IDL §3.7.3 Interface prototype object's OBJECT FOR §6.1 URL class, ITS §3.7.1 INTERFACE OBJECT, AND
   §3.8's PROPERTY REFERENCES FOR BOTH ITS NAMES — FOR ONE REALM. `searchParams` hands back a URLSearchParams,
   which is minted from THIS realm's class slot, so the two interfaces have to be per-realm together or a URL
   built in one document answers `.searchParams` with an object belonging to another.
   THE INTERFACE OBJECT IS HERE BECAUSE §3.8 IS GIVEN A REALM. `define the global property references` is "To
   define the global property references on target, given realm realm", step 1 being "Let interfaces be a
   list that contains every interface that is exposed in realm" — the population is a REALM's and the
   algorithm names no Document. §6.1 declares `[Exposed=*]`, so EVERY realm owes this name — and while it was
   placed from core/platform.c's per-document column, a worker realm, which reaches no
   platform_document_install, got none of it. The prototype is in hand here, so the separate per-document
   entry's JS_GetClassProto re-read is gone: re-reading it would be a second answer to a question this
   function has just settled.
   THIS LINE CITED §4.4 — which under this file's standard is URL §4.4 URL parsing, an algorithm over a string
   that has nothing to do with an interface's prototype. The concept is Web IDL's and is named above; the
   number was wrong in the way this project rates worse than an absent one, since it resolves and reads as
   authoritative. */
void url_install_realm(JSContext *ctx)
{
    JSValue proto, prev;
    int i;

    DCHECK(g_url_class != 0, "a realm asked for URL.prototype before the class was declared");
    prev = JS_GetClassProto(ctx, g_url_class);
    DCHECK(JS_IsNull(prev), "url_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);

    DCHECK(g_url_tojson >= 0 && g_url_tostring >= 0,
           "URL.prototype was built in an agent that never declared §6.1's members — the ids are the pool's "
           "and the pool is sealed after agent init, so there is nothing to install and nothing to mint");
    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "URL.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "URL");
    /* Web IDL §3.7.6 Attributes and §3.7.7 Operations, both through the one define each of them states. */
    for (i = 0; i < URL_NATTRS; i++)
        idl_install_accessor(ctx, proto, URL_ATTRS[i].name, URL_ATTRS[i].get, URL_ATTRS[i].member,
                             g_url_attr_set[i]);
    idl_install_method(ctx, proto, "toJSON", g_url_tojson);
    idl_install_method(ctx, proto, "toString", g_url_tostring);

    {
        JSValue global = JS_GetGlobalObject(ctx);
        JSValue ctor;

        DCHECK(g_url_ctor_stepid >= 0, "URL was installed before url_init declared its constructor");
        ctor = idl_step_constructor(ctx, "URL", g_url_ctor_stepid);
        CHECK(!JS_IsException(ctor), "the URL interface object could not be allocated");
        JS_SetConstructor(ctx, ctor, proto);
        /* Web IDL §3.7.7 Operations' define the static operations, on the interface object exactly as its opening
           sentence puts them: "Static operations are exposed of the interface object." The descriptor is the same
           one the regular half gets — "Let desc be the PropertyDescriptor{[[Value]]: method, [[Writable]]:
           modifiable, [[Enumerable]]: true, [[Configurable]]: modifiable}" — which is what a property list does
           not give and what idl_install_method does. §6.1's two, then File API §8.4's two. */
        idl_install_method(ctx, ctor, "parse",           g_url_static_id[URL_STATIC_PARSE]);
        idl_install_method(ctx, ctor, "canParse",        g_url_static_id[URL_STATIC_CANPARSE]);
        idl_install_method(ctx, ctor, "createObjectURL", g_url_objurl_id[0]);
        idl_install_method(ctx, ctor, "revokeObjectURL", g_url_objurl_id[1]);
        /* WEB IDL §3.8 Platform objects implementing interfaces' STEP 3.1.3, then STEP 3.1.4 — in that order,
           because that is the order the algorithm performs them in and the alias's value is the object step 3.1.3
           has already defined. URL §6.1 URL class declares `[Exposed=*, LegacyWindowAlias=webkitURL]`.

           THE DUP COMES FIRST BECAUSE THE DOOR CONSUMES. Both entries take ownership of the reference they are
           handed (idl_args.h says so of the door and the alias follows it), so the second reference is taken while
           `ctor` is still this function's, and the two names then share ONE object — which is what §3.8 step
           3.1.4.1.1 means by defining the alias over `interfaceObject`: `webkitURL === URL` is true in a browser,
           `webkitURL.name` is "URL", and `new webkitURL(...)` runs §6.1's constructor because it IS §6.1's
           constructor.

           THE ALIAS IS WINDOW-ONLY WHERE THE INTERFACE IS `*`, and neither half of that is decided here: §3.8 step
           3.1.4's realm condition is asked inside idl_define_legacy_window_alias, and §3.3.7 [Exposed] step 1 is
           asked inside the door off browser/idl_exposure.h's generated row. This component states the two names
           and nothing about which realms they reach. */
        {
            JSValue alias = JS_DupValue(ctx, ctor);
            idl_define_global_property_reference(ctx, global, "URL", ctor);
            idl_define_legacy_window_alias(ctx, global, "webkitURL", alias);
        }
        JS_FreeValue(ctx, global);
    }
    JS_SetClassProto(ctx, g_url_class, proto);   /* the realm owns it from here */
}

/* THE AGENT'S — core/platform.h's release column. IT TAKES NOTHING, and that is what it always did: this
   body's first statement was `(void)ctx;`, so the JSContext was a parameter no line read. core/platform.h
   says the test is WHAT A RELEASE GIVES BACK and that the signature follows from it — what this gives back
   is a class id, a runtime handle and eleven pool indices, none of which is a value or an atom, so there is
   no JS_FreeValueRT to want a runtime either. A release that wanted a real per-realm JSContext would be a
   component in the wrong column; this one wanted nothing. */
void url_free(void)
{
    int i;

    /* the prototypes are the REALMS' — released with their contexts */
    g_url_rt = NULL;
    /* §6.1'S CLASS ID GOES BACK AT 0, which is core/agent_state.h's ONE policy for a class id and not this
       file's choice. A carried id names a class in a RUNTIME THAT IS GONE, and because the id doubles as no
       latch here the next agent's JS_NewClassID would be handed a non-zero id and RETURN IT unchanged — so
       every URL that agent mints would be branded with a number the live runtime never gave out. */
    g_url_class = 0;
    g_url_ctor_stepid = -1;
    /* THE POOL IDS GO BACK WITH THE POOL. They index the agent's IDL pool, which the next agent rebuilds from
       zero, so an id left standing is a live-looking index into a pool that no longer holds that member —
       which the installs' own DCHECKs would then read as "already declared". */
    for (i = 0; i < URL_NATTRS; i++) g_url_attr_set[i] = -1;
    g_url_tojson = g_url_tostring = -1;
    g_url_static_id[0] = g_url_static_id[1] = -1;
    g_url_objurl_id[0] = g_url_objurl_id[1] = -1;
}
