/* solver/solve_url.c — the request class's breakout, derived from the URL parser's state (see solve_url.h). */
#include "solver/concolic.h"   /* the attacker's site */
#include "solver/solve_url.h"
#include "check.h"
#include "core/url/url.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "solver/reclaim.h"
#include "solver/solve.h"      /* the witness a fired breakout runs */
#include "solver/solve_js.h"   /* a javascript: URL's script source is ECMAScript */
#include "core/frame/navigable.h"   /* §7.4.2.3.2's script source of a javascript: URL */

char *solve_url_witness(const char *base, const char *input)
{
    size_t bn, in;
    char *w;
    int k;

    DCHECK(base && *base && input, "a request witness was composed with no base or no input");
    bn = strlen(base);
    in = strlen(input);
    w = reclaim_malloc(bn + in + 24);
    CHECK(w, "solve_url: OOM composing a request witness");
    k = snprintf(w, 24, "%zu:", bn);
    memcpy(w + k, base, bn);
    memcpy(w + k + bn, input, in + 1);
    return w;
}

/* Split a witness solve_url_witness composed: `*base` is owned by the caller, `*input` points into `w`. */
static void witness_split(const char *w, char **base, const char **input)
{
    char *end;
    unsigned long n = strtoul(w, &end, 10);

    CHECKF(end != w && *end == ':' && strlen(end + 1) >= n, "solve_url: `%s` is not a witness this file composed",
           w);
    *base = strndup(end + 1, n);
    CHECK(*base, "solve_url: OOM splitting a request witness");
    *input = end + 1 + n;
}

/* Emit `s` if every byte of it arrives as itself. */
static int emit_one(const char *s, const SolveDelivered *d, SolveUrlEmit emit, void *user)
{
    if (!solve_delivered_ok(d, s)) return 0;
    emit(user, s);
    return 1;
}

/* §4.4 scheme state holds the scheme buffer: the prefix less the leading C0 control or space bytes step 1
   strips and the tab and newline bytes step 3 removes, ASCII-lowercased as the state appends each byte. The
   attacker reaches an http(s) origin from it only by completing a special scheme the buffer begins. */
static int scheme_breakouts(const char *prefix, size_t len, const char *path, const SolveDelivered *d,
                            SolveUrlEmit emit, void *user)
{
    static const char *const special[2] = { "https", "http" };
    char buf[16], out[300];
    size_t b = 0, n = 0;
    int built = 0;

    while (b < len && (unsigned char)prefix[b] <= 0x20) b++;
    for (; b < len; b++) {
        char c = prefix[b];
        if (c == 0x09 || c == 0x0a || c == 0x0d) continue;
        if (n + 1 >= sizeof buf) return 0;   /* longer than either special scheme: neither can be completed */
        buf[n++] = (char)((c >= 'A' && c <= 'Z') ? c + 32 : c);
    }
    buf[n] = 0;
    for (int i = 0; i < 2; i++) {
        if (strncmp(special[i], buf, n) != 0) continue;
        int w = snprintf(out, sizeof out, "%s://%s/%s", special[i] + n, concolic_attacker_site(), path);

        CHECK(w > 0 && (size_t)w < sizeof out, "solve_url: a scheme breakout over the attacker's site did not fit");
        built += emit_one(out, d, emit, user);
    }
    return built;
}

/* emit_one over `fmt` with the attacker's site in its one `%s`, then `path`. */
static int emit_at(const char *fmt, const char *path, const SolveDelivered *d, SolveUrlEmit emit, void *user)
{
    char out[300];
    int w = snprintf(out, sizeof out, fmt, concolic_attacker_site());
    int p = w > 0 ? snprintf(out + w, sizeof out - (size_t)w, "%s", path) : -1;

    CHECK(w > 0 && p >= 0 && (size_t)(w + p) < sizeof out,
          "solve_url: a breakout over the attacker's site did not fit its room");
    return emit_one(out, d, emit, user);
}

/* The breakouts of one witness, each the shortest input reaching the attacker's site followed by `path`. */
static int url_breakouts(const char *witness, const char *path, const SolveDelivered *d, SolveUrlEmit emit,
                         void *user)
{
    char *base_s;
    const char *input, *at;
    UrlRecord base;
    UrlPrefixState st;
    int built = 0;

    witness_split(witness, &base_s, &input);
    at = strstr(input, SOLVE_URL_LOCATOR);
    if (!at) { free(base_s); return 0; }
    url_record_init(&base);
    CHECKF(url_parse(&base, base_s, strlen(base_s), NULL),
           "solve_url: the document base `%s` a request witness carries does not parse — the engine composed it "
           "from a document's base URL, which HTML §2.4.1 makes a URL record", base_s);
    st = url_prefix_state(input, (size_t)(at - input), &base);
    switch (st) {
    case URL_PREFIX_SCHEME_START:
        built += emit_at("https://%s/", path, d, emit, user);
        built += emit_at("//%s/", path, d, emit, user);
        break;
    case URL_PREFIX_SCHEME:
        built += scheme_breakouts(input, (size_t)(at - input), path, d, emit, user);
        break;
    case URL_PREFIX_NO_SCHEME:
    case URL_PREFIX_RELATIVE:
    case URL_PREFIX_SPECIAL_RELATIVE_OR_AUTHORITY:
    case URL_PREFIX_SPECIAL_AUTHORITY_SLASHES:
        built += emit_at("//%s/", path, d, emit, user);
        break;
    case URL_PREFIX_RELATIVE_SLASH:
        built += emit_at("/%s/", path, d, emit, user);
        break;
    case URL_PREFIX_SPECIAL_AUTHORITY_IGNORE_SLASHES:
        built += emit_at("%s/", path, d, emit, user);
        break;
    case URL_PREFIX_AUTHORITY:
        /* §4.4 authority state buffers until `@`, which makes everything before it credentials. */
        built += emit_at("@%s/", path, d, emit, user);
        break;
    case URL_PREFIX_HOST:
        /* The host buffer may be empty (after `@`) or hold the page's own label, which a name under the
           attacker's host extends. */
        built += emit_at("%s/", path, d, emit, user);
        built += emit_at(".%s/", path, d, emit, user);
        break;
    case URL_PREFIX_PATH_OR_AUTHORITY:
    case URL_PREFIX_FILE:
    case URL_PREFIX_FILE_SLASH:
    case URL_PREFIX_FILE_HOST:
        /* A non-special or file scheme: no host it reaches is an HTTP origin a request is sent to. */
        break;
    case URL_PREFIX_FAILED:
    case URL_PREFIX_PORT:
    case URL_PREFIX_PATH_START:
    case URL_PREFIX_PATH:
    case URL_PREFIX_OPAQUE_PATH:
    case URL_PREFIX_QUERY:
    case URL_PREFIX_FRAGMENT:
        break;   /* the prefix decided the host (url_prefix_decides_host) */
    }
    url_record_free(&base);
    free(base_s);
    return built;
}

int solve_url_breakouts(const char *witness, const SolveDelivered *d, SolveUrlEmit emit, void *user)
{
    return url_breakouts(witness, "", d, emit, user);
}

int solve_url_script_breakouts(const char *witness, const SolveDelivered *d, SolveUrlEmit emit, void *user)
{
    return url_breakouts(witness, solve_witness(), d, emit, user);
}

/* emit_one over `head`, the witness, then `tail`. */
static int emit_nav(const char *head, const char *tail, const SolveDelivered *d, SolveUrlEmit emit, void *user)
{
    char out[512];
    int w = snprintf(out, sizeof out, "%s%s%s", head, solve_witness(), tail);

    CHECK(w > 0 && (size_t)w < sizeof out, "solve_url: a navigation breakout did not fit its room");
    return emit_one(out, d, emit, user);
}

/* The breakouts of the attacker's bytes beginning or completing the scheme: `javascript` less the `n` bytes of it
   the buffer holds, then `:` and the witness, alone and with SOLVE_JS_INERT_RESUME, since the page's bytes after
   them join the script source (§7.4.2.3.2 step 2 removes only the scheme). */
static int nav_scheme_breakouts(size_t n, const SolveDelivered *d, SolveUrlEmit emit, void *user)
{
    static const char JS[] = "javascript:";
    return emit_nav(JS + n, "", d, emit, user) + emit_nav(JS + n, SOLVE_JS_INERT_RESUME, d, emit, user);
}

/* A javascript: URL's script breakout, carried into the URL: a byte §4.4 strips (tab, newline) never reaches the
   script source, and a `%` would be percent-decoded with what follows it, so it travels as `%25` (§7.4.2.3.2 step
   3). Every other byte the parser percent-encodes in these states is decoded back to itself. */
typedef struct { const SolveDelivered *d; SolveUrlEmit emit; void *user; int built; } NavScript;
static void nav_script_emit(void *u, const char *breakout)
{
    NavScript *ns = u;
    char *out;
    size_t n = 0;

    if (strpbrk(breakout, "\t\n\r")) return;
    out = reclaim_malloc(strlen(breakout) * 3 + 1);
    CHECK(out, "solve_url: OOM carrying a script breakout into a URL");
    for (const char *c = breakout; *c; c++) {
        if (*c == '%') { memcpy(out + n, "%25", 3); n += 3; }
        else out[n++] = *c;
    }
    out[n] = 0;
    ns->built += emit_one(out, ns->d, ns->emit, ns->user);
    free(out);
}

/* The ECMAScript §12 breakouts of the locator in `input`'s script source, `input` a javascript: URL. */
static int nav_script_breakouts(const char *input, const UrlRecord *base, const SolveDelivered *d, SolveUrlEmit emit,
                                void *user)
{
    UrlRecord u;
    char *ser, *src, *js, *at;
    size_t n = 0, ln = sizeof SOLVE_NAV_LOCATOR - 1, lj = sizeof SOLVE_JS_LOCATOR - 1;
    NavScript ns = { d, emit, user, 0 };

    url_record_init(&u);
    if (!url_parse(&u, input, strlen(input), base)) { url_record_free(&u); return 0; }
    ser = url_serialize(&u, /*exclude_fragment*/ false);
    url_record_free(&u);
    CHECK(ser, "solve_url: OOM serializing a navigation witness");
    src = navigable_javascript_url_source(ser, &n);
    free(ser);
    /* The locator is ASCII alphanumeric, so the parse and the decode leave it whole; each occurrence is renamed
       to solve_js's own locator, which is what that scan finds a hole by. */
    js = reclaim_malloc(n + 1 + (lj > ln ? (n / ln + 1) * (lj - ln) : 0));
    CHECK(js, "solve_url: OOM composing a javascript: URL's script witness");
    {
        const char *p = src;
        char *o = js;

        while ((at = strstr(p, SOLVE_NAV_LOCATOR)) != NULL) {
            memcpy(o, p, (size_t)(at - p)); o += at - p;
            memcpy(o, SOLVE_JS_LOCATOR, lj); o += lj;
            p = at + ln;
        }
        strcpy(o, p);
    }
    free(src);
    (void)solve_js_breakouts(js, d, nav_script_emit, &ns);
    free(js);
    return ns.built;
}

int solve_url_nav_breakouts(const char *witness, const SolveDelivered *d, SolveUrlEmit emit, void *user,
                            const char **why)
{
    char *base_s;
    const char *input, *at;
    UrlRecord base, pre;
    UrlPrefixState st;
    int built = 0;

    *why = NULL;
    witness_split(witness, &base_s, &input);
    at = strstr(input, SOLVE_NAV_LOCATOR);
    if (!at) { free(base_s); return 0; }
    url_record_init(&base);
    CHECKF(url_parse(&base, base_s, strlen(base_s), NULL),
           "solve_url: the document base `%s` a navigation witness carries does not parse — the engine composed "
           "it from a document's base URL, which HTML §2.4.1 makes a URL record", base_s);
    st = url_prefix_record(input, (size_t)(at - input), &base, &pre);
    switch (st) {
    case URL_PREFIX_SCHEME_START:
        built += nav_scheme_breakouts(0, d, emit, user);
        break;
    case URL_PREFIX_SCHEME: {
        /* The scheme buffer, as scheme_breakouts reads it. */
        char buf[16];
        size_t b = 0, n = 0, len = (size_t)(at - input);
        int fits = 1;

        while (b < len && (unsigned char)input[b] <= 0x20) b++;
        for (; b < len && fits; b++) {
            char c = input[b];
            if (c == 0x09 || c == 0x0a || c == 0x0d) continue;
            if (n + 1 >= sizeof buf) fits = 0;
            else buf[n++] = (char)((c >= 'A' && c <= 'Z') ? c + 32 : c);
        }
        if (fits && n <= 10 && !strncmp("javascript", buf, n)) built += nav_scheme_breakouts(n, d, emit, user);
        else *why = "scheme-not-javascript";
        break;
    }
    case URL_PREFIX_OPAQUE_PATH:
    case URL_PREFIX_QUERY:
    case URL_PREFIX_FRAGMENT:
        if (pre.scheme && !strcmp(pre.scheme, "javascript")) {
            built += nav_script_breakouts(input, &base, d, emit, user);
            if (!built) *why = "script-no-escape";
        } else {
            *why = "scheme-decided";
        }
        break;
    case URL_PREFIX_FAILED:
    case URL_PREFIX_NO_SCHEME:
    case URL_PREFIX_SPECIAL_RELATIVE_OR_AUTHORITY:
    case URL_PREFIX_PATH_OR_AUTHORITY:
    case URL_PREFIX_RELATIVE:
    case URL_PREFIX_RELATIVE_SLASH:
    case URL_PREFIX_SPECIAL_AUTHORITY_SLASHES:
    case URL_PREFIX_SPECIAL_AUTHORITY_IGNORE_SLASHES:
    case URL_PREFIX_AUTHORITY:
    case URL_PREFIX_HOST:
    case URL_PREFIX_PORT:
    case URL_PREFIX_FILE:
    case URL_PREFIX_FILE_SLASH:
    case URL_PREFIX_FILE_HOST:
    case URL_PREFIX_PATH_START:
    case URL_PREFIX_PATH:
        *why = "scheme-decided";   /* the URL's scheme is the base's or the page's, and not `javascript` */
        break;
    }
    url_record_free(&pre);
    url_record_free(&base);
    free(base_s);
    return built;
}
