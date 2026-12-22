/* CSP §2.3.1's source expressions and §6.7's matching. See csp_source_list.h. The productions read here:

     nonce-source  = "'nonce-" base64-value "'"
     hash-source   = "'" hash-algorithm "-" base64-value "'"
     hash-algorithm= "sha256" / "sha384" / "sha512"
     base64-value  = 1*( ALPHA / DIGIT / "+" / "/" / "-" / "_" ) *2( "=" )
     scheme-source = scheme-part ":"
     host-source   = [ scheme-part "://" ] host-part [ ":" port-part ] [ path-part ]
     host-part     = "*" / [ "*." ] 1*host-char *( "." 1*host-char ) [ "." ]
     host-char     = ALPHA / DIGIT / "-"
     port-part     = 1*DIGIT / "*" */

/* A token that no production admits is ignored, so `'nonce-'` and `'nonce-{{x}}'` do not override
   'unsafe-inline'. A nonce and a hash are read by one parse each, and a host-source is split once, so that each
   part has one reading. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/crypto/secure_hash.h"
#include "core/fetch/subresource_integrity.h"
#include "core/frame/csp_source_list.h"
#include "core/html/html_script.h"   /* §6.7.3.3 asks whether the element is parser-inserted */

static bool csp_base64_char(char c)
{
    return (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') ||
           c == '+' || c == '/' || c == '-' || c == '_';
}

static bool csp_base64_value(const char *p, size_t n)
{
    size_t i = 0, pad = 0;

    while (i < n && csp_base64_char(p[i])) i++;
    if (i == 0) return false;
    while (i < n && p[i] == '=') { i++; pad++; }
    return i == n && pad <= 2;
}

/* An ASCII case-insensitive prefix test, for the literals that open a nonce- or hash-source. */
static bool csp_prefix_ci(CspToken t, const char *ascii_lowercase_prefix)
{
    size_t k = strlen(ascii_lowercase_prefix), i;

    if (t.n < k) return false;
    for (i = 0; i < k; i++) {
        char a = t.p[i];
        if (a >= 'A' && a <= 'Z') a = (char)(a - 'A' + 'a');
        if (a != ascii_lowercase_prefix[i]) return false;
    }
    return true;
}

/* The token between an opening literal of `k` bytes and its closing U+0027, checked as a base64-value. */
static bool csp_quoted_base64_tail(CspToken t, size_t k)
{
    /* at least one character, and the closing quote */
    if (t.n < k + 2) return false;
    if (t.p[t.n - 1] != '\'') return false;
    return csp_base64_value(t.p + k, t.n - k - 1);
}

/* Whether the token is a nonce-source, and where its base64-value part is. */
static bool csp_nonce_source_parse(CspToken expression, const char **pvalue, size_t *pvalue_len)
{
    static const char PREFIX[] = "'nonce-";
    const size_t k = sizeof PREFIX - 1;

    if (!csp_prefix_ci(expression, PREFIX)) return false;
    if (!csp_quoted_base64_tail(expression, k)) return false;
    if (pvalue) *pvalue = expression.p + k;
    if (pvalue_len) *pvalue_len = expression.n - k - 1;
    return true;
}

bool csp_source_is_nonce(CspToken expression)
{
    return csp_nonce_source_parse(expression, NULL, NULL);
}

bool csp_list_nonce_source(const CspList *list, size_t i, const char **p, size_t *n)
{
    for (size_t k = 0; k < list->n_policies; k++)
        for (size_t d = 0; d < list->policies[k].n_directives; d++)
            for (size_t v = 0; v < list->policies[k].directives[d].n_value; v++)
                if (csp_nonce_source_parse(list->policies[k].directives[d].value[v], p, n) && i-- == 0) return true;
    return false;
}

/* A hash-source as Chrome 159.0.8154.112 reads one. §2.3.1 has three algorithms; Chrome also takes each with a "-"
   after "sha", and "ed25519" for a public key, which is the digest of no content. A value that does not decode is no
   hash-source, so it does not override 'unsafe-inline'. */
typedef struct {
    bool                digests;     /* false for ed25519 */
    SecureHashAlgorithm alg;
    const char         *value;       /* the base64-value part, without its padding */
    size_t              value_len;
} CspHashSource;

/* What a hash-source is over: content, or by its prefix a request's URL ('url-…') or a compiled string ('eval-…'). */
typedef enum { CSP_HASH_OF_CONTENT = 0, CSP_HASH_OF_URL, CSP_HASH_OF_EVAL } CspHashOf;

static bool csp_hash_source_parse(CspToken t, CspHashOf of, CspHashSource *out)
{
    static const char *const OPENERS[] = { "'", "'url-", "'eval-" };
    static const struct { const char *name; bool digests; SecureHashAlgorithm alg; } ALGORITHMS[] = {
        { "sha256-", true, SECURE_HASH_SHA256 },  { "sha384-", true, SECURE_HASH_SHA384 },
        { "sha512-", true, SECURE_HASH_SHA512 },  { "sha-256-", true, SECURE_HASH_SHA256 },
        { "sha-384-", true, SECURE_HASH_SHA384 }, { "sha-512-", true, SECURE_HASH_SHA512 },
        { "ed25519-", false, SECURE_HASH_SHA256 },
    };
    size_t k = strlen(OPENERS[of]), i, n;
    CspToken rest;

    if (!csp_prefix_ci(t, OPENERS[of])) return false;
    rest.p = t.p + k;
    rest.n = t.n - k;
    for (i = 0; i < sizeof ALGORITHMS / sizeof ALGORITHMS[0]; i++) {
        size_t an = strlen(ALGORITHMS[i].name);

        if (!csp_prefix_ci(rest, ALGORITHMS[i].name)) continue;
        if (!csp_quoted_base64_tail(rest, an)) return false;
        n = rest.n - an - 1;
        while (n && rest.p[an + n - 1] == '=') n--;
        if (n % 4 == 1) return false;
        out->digests = ALGORITHMS[i].digests;
        out->alg = ALGORITHMS[i].alg;
        out->value = rest.p + an;
        out->value_len = n;
        return true;
    }
    return false;
}

bool csp_source_is_hash(CspToken expression)
{
    CspHashSource h;

    return csp_hash_source_parse(expression, CSP_HASH_OF_CONTENT, &h);
}

/* Whether the list holds a hash-source over `of`. */
static bool csp_list_has_hash(const CspDirective *directive, CspHashOf of)
{
    CspHashSource h;
    size_t i;

    for (i = 0; i < directive->n_value; i++)
        if (csp_hash_source_parse(directive->value[i], of, &h)) return true;
    return false;
}

/* §6.7.3.3 step 5.2.2's comparison of a base64 text with a hash-source's value, where "-" stands for "+" and "_" for
   "/". Neither side's padding counts. */
static bool csp_hash_value_equal(const char *actual, size_t actual_len, const CspHashSource *h)
{
    size_t i;

    while (actual_len && actual[actual_len - 1] == '=') actual_len--;
    if (actual_len != h->value_len) return false;
    for (i = 0; i < actual_len; i++) {
        char e = h->value[i], a = actual[i];

        if (e == '-') e = '+';
        else if (e == '_') e = '/';
        if (a == '-') a = '+';
        else if (a == '_') a = '/';
        if (a != e) return false;
    }
    return true;
}

/* Whether a hash-source over `of` in the list is the digest of the `n` bytes at `p`. */
static bool csp_list_hash_matches(const CspDirective *directive, CspHashOf of, const char *p, size_t n)
{
    CspHashSource h;
    size_t i;

    for (i = 0; i < directive->n_value; i++) {
        uint8_t digest[SECURE_HASH_MAX_DIGEST];
        char actual[96];   /* the largest digest, 64 bytes, is 88 characters of base64 */
        SecureHash sh;
        size_t an;

        if (!csp_hash_source_parse(directive->value[i], of, &h) || !h.digests) continue;
        secure_hash_init(&sh, h.alg);
        secure_hash_update(&sh, (const uint8_t *)p, n);
        secure_hash_finish(&sh, digest, sizeof digest);
        an = JS_Base64Encode(actual, sizeof actual, digest, secure_hash_digest_size(h.alg));
        CHECK(an > 0, "CSP §6.7.3.3 step 5.2.2's base64 encoding did not fit its buffer");
        if (csp_hash_value_equal(actual, an, &h)) return true;
    }
    return false;
}

bool csp_source_list_allows_eval(const CspDirective *directive, const char *source, size_t source_len)
{
    DCHECK(directive != NULL, "a compilation was asked of a source list that does not exist");
    if (csp_list_hash_matches(directive, CSP_HASH_OF_EVAL, source, source_len)) return true;
    return csp_source_list_contains(directive, "'unsafe-eval'") && !csp_list_has_hash(directive, CSP_HASH_OF_EVAL);
}

bool csp_source_list_contains(const CspDirective *directive, const char *keyword)
{
    size_t i;

    DCHECK(directive != NULL, "a source list was searched for a keyword through a directive that does not "
                              "exist — a policy carrying no governing directive says NOTHING about the check, "
                              "which the caller decides before it gets here");
    for (i = 0; i < directive->n_value; i++)
        if (csp_token_is(directive->value[i], keyword)) return true;
    return false;
}

/* §6.7.2.3. Only the literal of a nonce-source is matched case-insensitively. The value is compared as bytes. */
CspMatch csp_nonce_match_source_list(const CspDirective *directive, const char *nonce, size_t nonce_len)
{
    size_t i;

    DCHECK(directive != NULL, "§6.7.2.3 step 1 asserts its source list is not null, and it was asked about a "
                              "directive that does not exist — a policy carrying no governing directive says "
                              "NOTHING about the check, which §6.8.4 decides at the CALLER and which is not "
                              "the same answer as a list that matches nothing");
    DCHECK(nonce != NULL || nonce_len == 0,
           "§6.7.2.3 was given a length with no nonce bytes — the field it reads is Fetch §2.2.5's "
           "cryptographic nonce metadata of some request, and a caller that has none states a zero length");
    /* Most requests end here: the empty string is the field's initial value. */
    if (nonce_len == 0)
        return CSP_DOES_NOT_MATCH;
    for (i = 0; i < directive->n_value; i++) {
        const char *b64 = NULL;
        size_t b64_len = 0;

        if (!csp_nonce_source_parse(directive->value[i], &b64, &b64_len)) continue;
        if (b64_len == nonce_len && memcmp(b64, nonce, nonce_len) == 0)
            return CSP_MATCHES;
    }
    return CSP_DOES_NOT_MATCH;
}

/* §6.7.2.4 step 6's question for one integrity source. The step wants identical values; Chrome 159.0.8154.112 compares
   the bytes they decode to. */
static bool csp_list_holds_integrity_source(const CspDirective *directive, const SriHashExpression *src)
{
    static const struct { const char *name; SecureHashAlgorithm alg; } NAMES[] = {
        { "sha256", SECURE_HASH_SHA256 }, { "sha384", SECURE_HASH_SHA384 }, { "sha512", SECURE_HASH_SHA512 },
    };
    const CspToken name = { src->alg, src->alg_len };
    CspHashSource h;
    size_t i, k;

    for (k = 0; k < sizeof NAMES / sizeof NAMES[0] && !csp_token_is(name, NAMES[k].name); k++)
        ;
    if (k == sizeof NAMES / sizeof NAMES[0]) return false;
    for (i = 0; i < directive->n_value; i++)
        if (csp_hash_source_parse(directive->value[i], CSP_HASH_OF_CONTENT, &h) && h.digests &&
            h.alg == NAMES[k].alg && csp_hash_value_equal(src->val, src->val_len, &h))
            return true;
    return false;
}

/* §6.7.2.4. Every hash of the request's integrity metadata must be listed: `integrity="sha256-A sha384-B"` does
   not match a policy that holds only `'sha256-A'`. */
CspMatch csp_integrity_match_source_list(const CspDirective *directive, const char *integrity,
                                         size_t integrity_len)
{
    SriMetadataParse parse;
    SriHashExpression src;

    DCHECK(directive != NULL, "§6.7.2.4 step 1 asserts its source list is not null, and it was asked about a "
                              "directive that does not exist — a policy carrying no governing directive says "
                              "NOTHING about the check, which §6.8.4 decides at the CALLER");
    DCHECK(integrity != NULL || integrity_len == 0,
           "§6.7.2.4 was given a length with no integrity bytes — the field it reads is Fetch §2.2.5's "
           "integrity metadata of some request, and a caller that has none states a zero length");
    if (!csp_list_has_hash(directive, CSP_HASH_OF_CONTENT))
        return CSP_DOES_NOT_MATCH;
    sri_parse_metadata(&parse, integrity, integrity_len);
    /* Step 5's empty set. */
    if (!sri_parse_metadata_next(&parse, &src))
        return CSP_DOES_NOT_MATCH;
    do {
        if (!csp_list_holds_integrity_source(directive, &src))
            return CSP_DOES_NOT_MATCH;
    } while (sri_parse_metadata_next(&parse, &src));
    return CSP_MATCHES;
}

bool csp_source_list_allows_all_inline(const CspDirective *directive, CspInlineType type)
{
    bool allow_all_inline = false;
    size_t i;

    DCHECK(directive != NULL, "§6.7.3.2 was asked about a source list that does not exist — a policy with no "
                              "governing directive for this check permits it, and that is the CALLER's answer "
                              "to give, not a list-allows-nothing answer for this one");
    /* §6.7.3.2. A nonce or a hash anywhere in the list overrides 'unsafe-inline', and so does 'strict-dynamic': for
       the script types, and in Chrome 159.0.8154.112 for a style too where the governing directive is
       `default-src`. */
    for (i = 0; i < directive->n_value; i++) {
        CspToken e = directive->value[i];

        if (csp_source_is_nonce(e) || csp_source_is_hash(e))
            return false;
        if ((type == CSP_INLINE_SCRIPT || type == CSP_INLINE_SCRIPT_ATTRIBUTE ||
             type == CSP_INLINE_NAVIGATION || csp_token_is(directive->name, "default-src")) &&
            csp_token_is(e, "'strict-dynamic'"))
            return false;
        if (csp_token_is(e, "'unsafe-inline'"))
            allow_all_inline = true;
    }
    return allow_all_inline;
}

/* ASCII case-insensitive containment. `needle` must be ASCII lowercase. */
static bool csp_bytes_contain_ci(const lxb_char_t *hay, size_t n, const char *needle)
{
    size_t k = strlen(needle), i, j;

    DCHECK(csp_is_ascii_lowercase(needle),
           "§6.7.3.1's substring test was given a literal that is not ASCII lowercase — the fold is applied to "
           "the HAYSTACK only, so a capital here matches nothing while reading as if it must");
    if (n < k) return false;
    for (i = 0; i + k <= n; i++) {
        for (j = 0; j < k; j++) {
            char c = (char)hay[i + j];

            if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
            if (c != needle[j]) break;
        }
        if (j == k) return true;
    }
    return false;
}

/* A `script` element, HTML's or SVG's. */
static bool csp_is_script_element(const lxb_dom_element_t *element)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node((lxb_dom_element_t *)element);
    size_t len = 0;
    const lxb_char_t *name;

    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || (n->ns != LXB_NS_HTML && n->ns != LXB_NS_SVG)) return false;
    name = lxb_dom_element_local_name((lxb_dom_element_t *)element, &len);
    return name && len == 6 && memcmp(name, "script", 6) == 0;
}

/* A dangling tag that swallows the next element's nonce (§7.2.1 Dangling markup attacks) leaves its text in an
   attribute's name or value. */
static bool csp_dangling_markup(const lxb_char_t *s, size_t n)
{
    return s != NULL && (csp_bytes_contain_ci(s, n, "<script") || csp_bytes_contain_ci(s, n, "<style") ||
                         csp_bytes_contain_ci(s, n, "<link"));
}

/* §6.7.3.1, without its first step: whether the element has a nonce is the nonce's to say (HTML §2.5.6). Chrome
   159.0.8154.112 asks it of an SVG `script` too, and looks for "<link" as well. */
bool csp_element_is_nonceable(const lxb_dom_element_t *element)
{
    lxb_dom_element_t *el = (lxb_dom_element_t *)element;
    lxb_dom_attr_t *a;

    if (!el) return false;
    if (!csp_is_script_element(el)) return true;
    /* Step 3. */
    if (el->duplicate_attribute) return false;
    for (a = lxb_dom_element_first_attribute(el); a; a = lxb_dom_element_next_attribute(a)) {
        size_t len = 0;
        const lxb_char_t *text = lxb_dom_attr_qualified_name(a, &len);

        if (csp_dangling_markup(text, len)) return false;
        len = 0;
        text = lxb_dom_attr_value(a, &len);
        if (csp_dangling_markup(text, len)) return false;
    }
    return true;
}

CspMatch csp_element_match_source_list(const CspDirective *directive, const lxb_dom_element_t *element,
                                       CspInlineType type, const char *nonce, size_t nonce_len,
                                       const char *source, size_t source_len)
{
    bool unsafe_hashes = false;
    size_t i;

    DCHECK(directive != NULL, "§6.7.3.3 was asked about a source list that does not exist — a policy with no "
                              "governing directive says NOTHING about this check, which is the CALLER's answer "
                              "to give (§6.8.4 decides it) and is not a list that matches nothing");
    DCHECK(source != NULL || source_len == 0,
           "§6.7.3.3 was given a length with no source bytes — its step 5 hashes exactly these bytes, so a "
           "caller that has no source has an empty one and states that with a zero length");

    if (csp_source_list_allows_all_inline(directive, type))
        return CSP_MATCHES;

    /* Step 2. A nonce applies to an inline script or style element only. */
    if ((type == CSP_INLINE_SCRIPT || type == CSP_INLINE_STYLE) &&
        csp_nonce_match_source_list(directive, nonce, nonce_len) == CSP_MATCHES)
        return CSP_MATCHES;

    /* Steps 3 and 4. 'unsafe-hashes' extends the hash arm to event handlers, `style` attributes and
       `javascript:` URLs. */
    for (i = 0; i < directive->n_value; i++) {
        if (csp_token_is(directive->value[i], "'unsafe-hashes'")) {
            unsafe_hashes = true;
            break;
        }
    }

    /* Step 5. The bytes are already UTF-8. Its 'strict-dynamic' admits an inline script whose element is not
       parser-inserted; the element is asked, since HTML §4.12.1.1 defines the fact on it. */
    if (type == CSP_INLINE_SCRIPT && element != NULL &&
        lxb_dom_interface_node((lxb_dom_element_t *)element)->ns == LXB_NS_HTML &&   /* not SVG's, as in Chrome */
        csp_source_list_contains(directive, "'strict-dynamic'") &&
        html_script_parser_metadata(element) != HTML_SCRIPT_PARSER_METADATA_PARSER_INSERTED)
        return CSP_MATCHES;
    if ((type == CSP_INLINE_SCRIPT || type == CSP_INLINE_STYLE || unsafe_hashes) &&
        csp_list_hash_matches(directive, CSP_HASH_OF_CONTENT, source, source_len))
        return CSP_MATCHES;
    return CSP_DOES_NOT_MATCH;
}

/* RFC 3986 §3.1's scheme. */
static bool csp_scheme_first(char c) { return (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z'); }
static bool csp_scheme_char(char c)
{
    return csp_scheme_first(c) || (c >= '0' && c <= '9') || c == '+' || c == '-' || c == '.';
}

static bool csp_host_char(char c)
{
    return (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || (c >= '0' && c <= '9') || c == '-';
}

/* host-part. A label may not be empty, except after a trailing dot. */
static bool csp_host_part_valid(const char *p, size_t n)
{
    size_t i = 0;

    if (!n) return false;
    if (n == 1 && p[0] == '*') return true;
    if (n >= 2 && p[0] == '*' && p[1] == '.') i = 2;
    for (;;) {
        size_t s = i;

        while (i < n && csp_host_char(p[i])) i++;
        if (i == s) return false;
        if (i == n) return true;
        if (p[i] != '.') return false;
        i++;
        if (i == n) return true;       /* the trailing dot */
    }
}

static bool csp_port_part_valid(const char *p, size_t n)
{
    size_t i;

    if (!n) return false;
    if (n == 1 && p[0] == '*') return true;
    for (i = 0; i < n; i++)
        if (p[i] < '0' || p[i] > '9') return false;
    return true;
}

/* A scheme-source or host-source, split. A part that is absent has the length 0. */
typedef struct {
    CspToken scheme;      /* without its ":" or "://" */
    CspToken host;        /* empty for a scheme-source */
    CspToken port;        /* without its ":" */
    CspToken path;        /* with its leading "/" */
    bool     scheme_source;   /* the token is a scheme-part and ":" alone */
} CspHostSource;

/* Splits a scheme-source or a host-source. False for any other token. */

static bool csp_host_source_parse(CspToken e, CspHostSource *out)
{
    const char *p = e.p;
    size_t n = e.n, i = 0, rest;

    memset(out, 0, sizeof *out);
    if (!n) return false;
    /* A scheme-part ends in "://", or is a whole scheme-source. In `example.com:8080` the ":" opens a port-part. */
    if (csp_scheme_first(p[0])) {
        while (i < n && csp_scheme_char(p[i])) i++;
        if (i < n && p[i] == ':') {
            if (i + 1 == n) {                       /* `https:` */
                out->scheme.p = p;
                out->scheme.n = i;
                out->scheme_source = true;
                return true;
            }
            if (i + 2 < n && p[i + 1] == '/' && p[i + 2] == '/') {
                out->scheme.p = p;
                out->scheme.n = i;
                i += 3;
            } else {
                i = 0;                              /* the ":" is a port-part's */
            }
        } else {
            i = 0;
        }
    }
    rest = i;
    while (i < n && p[i] != ':' && p[i] != '/') i++;
    if (!csp_host_part_valid(p + rest, i - rest)) return false;
    out->host.p = p + rest;
    out->host.n = i - rest;
    if (i < n && p[i] == ':') {
        i++;
        rest = i;
        while (i < n && p[i] != '/') i++;
        if (!csp_port_part_valid(p + rest, i - rest)) return false;
        out->port.p = p + rest;
        out->port.n = i - rest;
    }
    if (i < n) {
        /* The two scans stop only at a ":", consumed above, or a "/". */
        DCHECK(p[i] == '/', "§2.3.1's host-source scan stopped at a byte that is neither a port nor a path — "
                            "the two scans above end only at ':' or '/', so this is a third exit nobody wrote");
        /* Chrome cuts a query and a fragment from an expression, which §2.3.1's grammar does not admit. */
        out->path.p = p + i;
        while (i < n && p[i] != '?' && p[i] != '#') i++;
        out->path.n = (size_t)(p + i - out->path.p);
    }
    return true;
}

bool csp_source_is_scheme_or_host_source(CspToken expression)
{
    CspHostSource hs;

    return csp_host_source_parse(expression, &hs);
}

/* How one part of a URL meets one part of an expression. An upgrade is a match through https or wss, and a scheme and
   a port may not be upgraded apart: `http://x.test:81` does not match `https://x.test:81`. */
typedef enum { CSP_PART_NO = 0, CSP_PART_EXACT, CSP_PART_UPGRADE, CSP_PART_WILDCARD } CspPart;

/* §6.7.2.9. `a` is the expression's scheme or the self-origin's, `b` the URL's, which is lowercase. The section lets
   `ws:` admit http and `wss:` https, since a socket's request has an http URL; Chrome 159.0.8154.112 asks a socket by
   its own URL (core/websockets/web_socket.c), and neither admits the other there. */
static CspPart csp_scheme_part_match(CspToken a, const char *b)
{
    if (csp_token_is(a, b)) return CSP_PART_EXACT;
    if ((csp_token_is(a, "http") && !strcmp(b, "https")) || (csp_token_is(a, "ws") && !strcmp(b, "wss")))
        return CSP_PART_UPGRADE;
    return CSP_PART_NO;
}

/* The URL's host as §6.7.2.10 compares it. The section matches a domain only; Chrome compares an IPv4 address too, as
   text, so `*.0.0.1` matches 127.0.0.1. A URL with no host has "". Owned. */
static char *csp_url_host_text(const UrlHost *host)
{
    char *out = host->kind == URL_HOST_NULL ? lexbor_calloc(1, 1) : url_serialize_host(host);

    CHECK(out != NULL, "CSP §6.7.2.10: OOM serializing a URL's host");
    return out;
}

/* §6.7.2.10. */
static bool csp_host_part_match(CspToken pattern, const char *host)
{
    size_t hn = strlen(host), i, n = pattern.n;
    const char *p = pattern.p;

    if (n == 1 && p[0] == '*') return true;
    if (n >= 2 && p[0] == '*' && p[1] == '.') {
        /* The dot stays in the pattern, so `*.example.com` does not match `notexample.com`. */
        p++;
        n--;
        if (hn < n) return false;
        host += hn - n;
        hn = n;
    }
    if (hn != n) return false;
    for (i = 0; i < n; i++) {
        char a = p[i], b = host[i];

        if (a >= 'A' && a <= 'Z') a = (char)(a - 'A' + 'a');
        if (b >= 'A' && b <= 'Z') b = (char)(b - 'A' + 'a');
        if (a != b) return false;
    }
    return true;
}

/* An expression's port-part: -1 for none, -2 for one no URL has. */
static int csp_port_part(CspToken t)
{
    long v = 0;
    size_t i;

    if (t.n == 0) return -1;
    for (i = 0; i < t.n; i++) {
        v = v * 10 + (t.p[i] - '0');
        if (v > 65535) return -2;
    }
    return (int)v;
}

/* §6.7.2.11, with Chrome's upgrade, by which `http://x.test:80` matches `https://x.test/`. `scheme` is the
   expression's, or the self-origin's for one with none. */
static CspPart csp_port_part_match(CspToken input, CspToken scheme, const UrlRecord *url)
{
    int port, def = url_default_port(url->scheme);
    bool from_http = csp_token_is(scheme, "http");

    if (input.n == 1 && input.p[0] == '*') return CSP_PART_WILDCARD;
    port = csp_port_part(input);
    if (port == url->port) return port == -1 ? CSP_PART_WILDCARD : CSP_PART_EXACT;
    if ((port == 80 || ((port == -1 || port == 443) && from_http)) &&
        (url->port == 443 || (url->port == -1 && def == 443)))
        return CSP_PART_UPGRADE;
    if (url->port == -1 && port == def) return CSP_PART_EXACT;
    return CSP_PART_NO;
}

/* §6.7.2.12, where `a` is the expression's path-part and `b` the URL's path: `/a/` matches `/a/b`, and `/a` only
   itself. The section splits both on "/" and decodes the pieces; Chrome decodes both whole, so `/a%2Fb` matches
   `/a/b`. */
static bool csp_path_part_match(CspToken a, const char *b, size_t bn)
{
    char *da, *db;
    size_t an = 0, dn = 0;
    bool same;

    if (!a.n || (a.n == 1 && !bn)) return true;
    da = url_percent_decode(a.p, a.n, &an);
    db = url_percent_decode(b, bn, &dn);
    CHECK(da != NULL && db != NULL, "CSP §6.7.2.12: OOM percent-decoding a path");
    same = (da[an - 1] == '/' ? dn >= an : dn == an) && !memcmp(da, db, an);
    free(da);
    free(db);
    return same;
}

/* Fetch §2.1's HTTP(S) scheme, or a socket's. */
static bool csp_network_scheme(const char *scheme)
{
    return !strcmp(scheme, "http") || !strcmp(scheme, "https") || !strcmp(scheme, "ws") || !strcmp(scheme, "wss");
}

/* Whether the port is the scheme's default one. The URL parser stores a default port as null. */
static bool csp_port_is_default_for(int port, const char *scheme)
{
    return port == -1 || port == url_default_port(scheme);
}

static CspMatch csp_host_source_match_url(const CspHostSource *hs, const UrlRecord *url, const Origin *self_origin,
                                          int redirect_count)
{
    CspToken scheme = hs->scheme;
    CspPart schemes, ports;
    char *host, *path;
    bool matches;

    if (!scheme.n) {
        /* An opaque origin has no scheme to measure the expression against. */
        if (origin_is_opaque(self_origin)) return CSP_DOES_NOT_MATCH;
        scheme.p = origin_scheme(self_origin);
        scheme.n = strlen(scheme.p);
    }
    schemes = csp_scheme_part_match(scheme, url->scheme);
    if (schemes == CSP_PART_NO) return CSP_DOES_NOT_MATCH;
    if (hs->scheme_source) return CSP_MATCHES;
    ports = csp_port_part_match(hs->port, scheme, url);
    if (ports == CSP_PART_NO) return CSP_DOES_NOT_MATCH;
    if (schemes == CSP_PART_UPGRADE && ports == CSP_PART_EXACT) return CSP_DOES_NOT_MATCH;
    if (ports == CSP_PART_UPGRADE && schemes == CSP_PART_EXACT) return CSP_DOES_NOT_MATCH;
    host = csp_url_host_text(&url->host);
    matches = csp_host_part_match(hs->host, host);
    free(host);
    if (!matches) return CSP_DOES_NOT_MATCH;
    /* A redirect's target is asked without the path, which would tell the page where it led. */
    if (hs->path.n && redirect_count == 0) {
        path = url_serialize_path(url);
        CHECK(path != NULL, "CSP: OOM serializing a URL's path for §6.7.2.8");
        matches = csp_path_part_match(hs->path, path, strlen(path));
        free(path);
    }
    return matches ? CSP_MATCHES : CSP_DOES_NOT_MATCH;
}

CspMatch csp_source_match_url(CspToken expression, const UrlRecord *url, const Origin *self_origin,
                              int redirect_count)
{
    CspHostSource hs;

    DCHECK(url != NULL && url->scheme != NULL, "CSP §6.7.2.8 was asked about a URL with no scheme");
    DCHECK(self_origin != NULL, "CSP §6.7.2.8 was asked with no self-origin, which every CSP list has");
    DCHECK(redirect_count >= 0, "CSP §6.7.2.8 was given a negative redirect count");

    /* Step 1. `*` matches a network scheme and the self-origin's, so it does not admit `data:` or `blob:`. */
    if (expression.n == 1 && expression.p[0] == '*') {
        if (csp_network_scheme(url->scheme))
            return CSP_MATCHES;
        if (!origin_is_opaque(self_origin) && !strcmp(origin_scheme(self_origin), url->scheme))
            return CSP_MATCHES;
        return CSP_DOES_NOT_MATCH;
    }
    if (csp_host_source_parse(expression, &hs))
        return csp_host_source_match_url(&hs, url, self_origin, redirect_count);

    /* `'self'`: the same origin, or a secure upgrade of it on the same or the default port. */
    if (csp_token_is(expression, "'self'")) {
        if (origin_same_as_url(self_origin, url))
            return CSP_MATCHES;
        if (!origin_is_opaque(self_origin)) {
            const char *os = origin_scheme(self_origin);
            int op = origin_port(self_origin);

            if (url_host_equal(origin_host(self_origin), &url->host) &&
                (op == url->port || (csp_port_is_default_for(op, os) &&
                                     csp_port_is_default_for(url->port, url->scheme)))) {
                if (!strcmp(url->scheme, "https") || !strcmp(url->scheme, "wss"))
                    return CSP_MATCHES;
                if (!strcmp(os, "http") && (!strcmp(url->scheme, "http") || !strcmp(url->scheme, "ws")))
                    return CSP_MATCHES;
            }
        }
    }
    /* A keyword, a nonce or a hash names no URL. */
    return CSP_DOES_NOT_MATCH;
}

CspMatch csp_source_list_match_url(const CspDirective *directive, const UrlRecord *url,
                                   const Origin *self_origin, int redirect_count)
{
    size_t i;

    DCHECK(directive != NULL,
           "§6.7.2.7's assert: source list is not null. A policy that carries no governing directive says "
           "NOTHING about this request, which §6.8.4 decides and the CALLER answers — it is not a source list "
           "that matches nothing");
    if (!directive->n_value)
        return CSP_DOES_NOT_MATCH;
    if (directive->n_value == 1 && csp_token_is(directive->value[0], "'none'"))
        return CSP_DOES_NOT_MATCH;
    /* The hash of a URL in the list takes the place of its hosts (csp_source_list_hash_matches_url). */
    if (csp_list_has_hash(directive, CSP_HASH_OF_URL))
        return CSP_DOES_NOT_MATCH;
    for (i = 0; i < directive->n_value; i++)
        if (csp_source_match_url(directive->value[i], url, self_origin, redirect_count) == CSP_MATCHES)
            return CSP_MATCHES;
    return CSP_DOES_NOT_MATCH;
}

/* Named residual. Not covered: the hash of a same-origin script's address relative to the document's, with and without
   a leading "/", which Chrome 159 takes too. Next diff builds: those two texts, from the document's URL. Absence shows
   as: a script refused whose policy hashes `app.js` and not the whole address. */
bool csp_source_list_hash_matches_url(const CspDirective *directive, const UrlRecord *url)
{
    char *text;
    bool matches;

    if (!csp_list_has_hash(directive, CSP_HASH_OF_URL)) return false;
    text = url_serialize(url, /*exclude_fragment*/ true);
    CHECK(text != NULL, "CSP: OOM serializing a URL for its hash");
    matches = csp_list_hash_matches(directive, CSP_HASH_OF_URL, text, strlen(text));
    free(text);
    return matches;
}
