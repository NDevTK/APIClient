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

/* §2.3.1's hash-algorithm and the digest that §6.7.3.3 maps each to. */

/* Named residual. Not covered: what Chrome 159 reads as a hash. It takes `'sha-256-…'` and `'ed25519-…'`,
   ignores a missing "=", and drops a value that does not decode (`'sha256-abcde'`), which then no longer
   overrides 'unsafe-inline'. It also has `'url-sha256-…'`, which disables a script list's hosts, and
   `'eval-sha256-…'`, which disables 'unsafe-eval'. Next diff builds: these in csp_hash_source_parse, compared
   as decoded bytes, and the last two asked by §6.7.1.1's and §4.4.1's callers in policy_container.c. Absence
   shows as: a page whose hash has no "=" loses its inline script, and an `eval` that a policy with an
   `'eval-…'` hash blocks in Chrome runs. */
static const struct { const char *opener; SecureHashAlgorithm alg; } CSP_HASH_ALGORITHMS[] = {
    { "'sha256-", SECURE_HASH_SHA256 },
    { "'sha384-", SECURE_HASH_SHA384 },
    { "'sha512-", SECURE_HASH_SHA512 },
};
#define CSP_HASH_ALGORITHMS_N ((int)(sizeof CSP_HASH_ALGORITHMS / sizeof CSP_HASH_ALGORITHMS[0]))

/* Whether the token is a hash-source, which digest it names, and where its hash-algorithm and base64-value
   parts are. */
/* The hash-algorithm is also given as text, since §6.7.2.4 compares it with the text of Subresource Integrity's
   token. */
static bool csp_hash_source_parse(CspToken expression, SecureHashAlgorithm *palg,
                                  const char **pname, size_t *pname_len,
                                  const char **pvalue, size_t *pvalue_len)
{
    int i;

    for (i = 0; i < CSP_HASH_ALGORITHMS_N; i++) {
        size_t k = strlen(CSP_HASH_ALGORITHMS[i].opener);

        if (!csp_prefix_ci(expression, CSP_HASH_ALGORITHMS[i].opener)) continue;
        if (!csp_quoted_base64_tail(expression, k)) return false;
        if (palg) *palg = CSP_HASH_ALGORITHMS[i].alg;
        /* The opener without its U+0027 and U+002D, from the token, in the author's case. */
        if (pname) *pname = expression.p + 1;
        if (pname_len) *pname_len = k - 2;
        if (pvalue) *pvalue = expression.p + k;
        if (pvalue_len) *pvalue_len = expression.n - k - 1;
        return true;
    }
    return false;
}

bool csp_source_is_hash(CspToken expression)
{
    return csp_hash_source_parse(expression, NULL, NULL, NULL, NULL, NULL);
}

/* §6.7.3.3's comparison of a digest with a base64-value part, where "-" stands for "+" and "_" for "/". Both
   strings must have the same padding. */
static bool csp_hash_value_equal(const char *actual, size_t actual_len, const char *expected, size_t expected_len)
{
    size_t i;

    if (actual_len != expected_len) return false;
    for (i = 0; i < actual_len; i++) {
        char e = expected[i];

        if (e == '-') e = '+';
        else if (e == '_') e = '/';
        if (actual[i] != e) return false;
    }
    return true;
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

/* §6.7.2.4 step 3's question, which the list answers alone. */
static bool csp_list_has_hash_source(const CspDirective *directive)
{
    size_t i;

    for (i = 0; i < directive->n_value; i++)
        if (csp_source_is_hash(directive->value[i])) return true;
    return false;
}

/* §6.7.2.4 step 6's question for one integrity source. The values must be identical: this step does not map
   base64url onto base64, as §6.7.3.3 does. */
static bool csp_list_holds_integrity_source(const CspDirective *directive, const SriHashExpression *src)
{
    size_t i, k;

    for (i = 0; i < directive->n_value; i++) {
        const char *name = NULL, *b64 = NULL;
        size_t name_len = 0, b64_len = 0;

        if (!csp_hash_source_parse(directive->value[i], NULL, &name, &name_len, &b64, &b64_len)) continue;
        if (name_len != src->alg_len || b64_len != src->val_len) continue;
        for (k = 0; k < name_len; k++) {
            char a = name[k], b = src->alg[k];

            if (a >= 'A' && a <= 'Z') a = (char)(a - 'A' + 'a');
            if (b >= 'A' && b <= 'Z') b = (char)(b - 'A' + 'a');
            if (a != b) break;
        }
        if (k != name_len) continue;
        /* A hash-source's value is never empty, so a bare `sha256` in an `integrity` attribute matches nothing. */
        if (memcmp(b64, src->val, b64_len) == 0) return true;
    }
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
    if (!csp_list_has_hash_source(directive))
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
    /* §6.7.3.2. A nonce or a hash anywhere in the list overrides 'unsafe-inline'. */

    /* Named residual. Not covered: 'strict-dynamic' in a `default-src` that governs an inline style, where
       Chrome 159 lets it override 'unsafe-inline' too. Next diff builds: the governing directive's name read
       here for the style types. Absence shows as: a `<style>` applied under `default-src 'unsafe-inline'
       'strict-dynamic'`, which Chrome blocks. */
    for (i = 0; i < directive->n_value; i++) {
        CspToken e = directive->value[i];

        if (csp_source_is_nonce(e) || csp_source_is_hash(e))
            return false;
        if ((type == CSP_INLINE_SCRIPT || type == CSP_INLINE_SCRIPT_ATTRIBUTE ||
             type == CSP_INLINE_NAVIGATION) &&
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

/* HTML's `script`. */
static bool csp_is_script_element(const lxb_dom_element_t *element)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node((lxb_dom_element_t *)element);
    size_t len = 0;
    const lxb_char_t *name;

    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_HTML) return false;
    name = lxb_dom_element_local_name((lxb_dom_element_t *)element, &len);
    return name && len == 6 && memcmp(name, "script", 6) == 0;
}

bool csp_element_is_nonceable(const lxb_dom_element_t *element)
{
    lxb_dom_element_t *el = (lxb_dom_element_t *)element;
    lxb_dom_attr_t *a;

    /* Step 1 asks for the attribute's presence: `<style nonce="">` is nonceable, and then matches no nonce-source. */

    /* Named residual. Not covered: the element's nonce as Chrome 159 reads it, which is HTML §2.5.6's
       [[CryptographicNonce]] with its white space stripped, and never the attribute. Next diff builds:
       nonce_attribute_current's value here and in §6.7.3.3's nonce arm, with the fork that an unknown nonce
       needs. Absence shows as: `s.nonce = 'abc'` on a created script, with no attribute, runs under
       `'nonce-abc'` in Chrome and is blocked here. */
    if (!el) return false;
    if (!lxb_dom_element_has_attribute(el, (const lxb_char_t *)"nonce", 5)) return false;

    /* Step 2, against a dangling tag that swallows the next element's nonce (§7.2.1 Dangling markup attacks):
       the swallowed text lands in an attribute's name or its value. */

    /* Named residual. Not covered: step 3, a duplicate attribute seen by the tokenizer; an SVG `script`; and
       the request of a `<script src>`, whose metadata solver/engine.c's script_csp_meta takes from the slot
       without this question. Chrome 159 asks all three. Next diff builds: the parse error recorded on the
       element by Lexbor's tokenizer, and this predicate asked before the request's nonce is stated. Absence
       shows as: `<script nonce=abc x="<script" src=…>` or `<script nonce=abc x=1 x=2>` runs under
       `'nonce-abc'`, which Chrome blocks. */
    if (csp_is_script_element(el)) {
        for (a = lxb_dom_element_first_attribute(el); a; a = lxb_dom_element_next_attribute(a)) {
            size_t len = 0;
            const lxb_char_t *s = lxb_dom_attr_qualified_name(a, &len);

            if (s && (csp_bytes_contain_ci(s, len, "<script") || csp_bytes_contain_ci(s, len, "<style")))
                return false;
            len = 0;
            s = lxb_dom_attr_value(a, &len);
            if (s && (csp_bytes_contain_ci(s, len, "<script") || csp_bytes_contain_ci(s, len, "<style")))
                return false;
        }
    }
    return true;
}

CspMatch csp_element_match_source_list(const CspDirective *directive, const lxb_dom_element_t *element,
                                       CspInlineType type, const char *source, size_t source_len)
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
    if ((type == CSP_INLINE_SCRIPT || type == CSP_INLINE_STYLE) && csp_element_is_nonceable(element)) {
        size_t nlen = 0;
        const lxb_char_t *nonce = lxb_dom_element_get_attribute((lxb_dom_element_t *)element,
                                                                (const lxb_char_t *)"nonce", 5, &nlen);

        for (i = 0; i < directive->n_value; i++) {
            const char *b64 = NULL;
            size_t b64_len = 0;

            if (!csp_nonce_source_parse(directive->value[i], &b64, &b64_len)) continue;
            /* The value is compared as bytes. */
            if (nonce && b64_len == nlen && memcmp(b64, nonce, nlen) == 0)
                return CSP_MATCHES;
        }
    }

    /* Steps 3 and 4. 'unsafe-hashes' extends the hash arm to event handlers, `style` attributes and
       `javascript:` URLs. */
    for (i = 0; i < directive->n_value; i++) {
        if (csp_token_is(directive->value[i], "'unsafe-hashes'")) {
            unsafe_hashes = true;
            break;
        }
    }

    /* Step 5. The bytes are already UTF-8. */
    if (type == CSP_INLINE_SCRIPT || type == CSP_INLINE_STYLE || unsafe_hashes) {
        for (i = 0; i < directive->n_value; i++) {
            CspToken e = directive->value[i];

            /* Step 5's 'strict-dynamic' admits an inline script whose element is not parser-inserted. The
               element is asked, since HTML §4.12.1.1 defines the fact on it. */
            if (csp_token_is(e, "'strict-dynamic'")) {
                if (type == CSP_INLINE_SCRIPT && element != NULL &&
                    html_script_parser_metadata(element) != HTML_SCRIPT_PARSER_METADATA_PARSER_INSERTED)
                    return CSP_MATCHES;
                continue;
            }
            /* The digest of the source, base64-encoded (RFC 4648 §4), against the value. */
            {
                SecureHashAlgorithm alg;
                const char *b64 = NULL;
                size_t b64_len = 0;

                if (csp_hash_source_parse(e, &alg, NULL, NULL, &b64, &b64_len)) {
                    uint8_t digest[SECURE_HASH_MAX_DIGEST];
                    /* The largest digest, 64 bytes, is 88 characters of base64. */
                    char actual[96];
                    SecureHash h;
                    size_t n;

                    secure_hash_init(&h, alg);
                    secure_hash_update(&h, (const uint8_t *)source, source_len);
                    secure_hash_finish(&h, digest, sizeof digest);
                    n = JS_Base64Encode(actual, sizeof actual, digest, secure_hash_digest_size(alg));
                    CHECK(n > 0, "§6.7.3.3 step 5.2.2's base64 encoding did not fit the buffer this file sizes "
                                 "for it — the size is RFC 4648 §4's over FIPS 180-4 Figure 1's largest digest, "
                                 "so a refusal here means one of those two changed and the other did not");
                    if (csp_hash_value_equal(actual, n, b64, b64_len))
                        return CSP_MATCHES;
                }
            }
        }
    }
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

/* Named residual. Not covered: a "?" or "#" in the path-part, which the grammar does not admit and Chrome 159
   cuts off with all that follows. Next diff builds: that cut here. Absence shows as: `script-src
   https://h/a.js?v=1` refuses the script at that address, since the path compared below holds no query. */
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
        out->path.p = p + i;
        out->path.n = n - i;
    }
    return true;
}

bool csp_source_is_scheme_or_host_source(CspToken expression)
{
    CspHostSource hs;

    return csp_host_source_parse(expression, &hs);
}

/* §6.7.2.9. `http:` admits https and `ws:` admits wss, and neither the other way round. `a` is the expression's
   scheme or the self-origin's, `b` the URL's, which is lowercase. */
static CspMatch csp_scheme_part_match(CspToken a, const char *b)
{
    if (csp_token_is(a, b))                                                    return CSP_MATCHES;
    if (csp_token_is(a, "http") && !strcmp(b, "https"))                        return CSP_MATCHES;
    if (csp_token_is(a, "ws") &&
        (!strcmp(b, "wss") || !strcmp(b, "http") || !strcmp(b, "https")))      return CSP_MATCHES;
    if (csp_token_is(a, "wss") && !strcmp(b, "https"))                         return CSP_MATCHES;
    return CSP_DOES_NOT_MATCH;
}

/* §6.7.2.10. */

/* Named residual. Not covered: Chrome 159 matches an IPv4 host-part against that address, as text. Next diff
   builds: the serialized host compared here for an IPv4 host. Absence shows as: `connect-src
   http://127.0.0.1:8080` refuses a request there that Chrome sends. */
static CspMatch csp_host_part_match(CspToken pattern, const UrlHost *host)
{
    size_t i;

    /* Step 1. */
    if (host->kind != URL_HOST_DOMAIN)
        return CSP_DOES_NOT_MATCH;
    DCHECK(host->domain != NULL, "§4.2's DOMAIN host carries no bytes — a record the host parser produced "
                                 "always does, so this one was written by something else");
    if (pattern.n == 1 && pattern.p[0] == '*')
        return CSP_MATCHES;
    if (pattern.n >= 2 && pattern.p[0] == '*' && pattern.p[1] == '.') {
        /* The dot stays in the pattern, so `*.example.com` does not match `notexample.com`. */
        size_t rn = pattern.n - 1, hn = strlen(host->domain);

        if (hn < rn) return CSP_DOES_NOT_MATCH;
        for (i = 0; i < rn; i++) {
            char a = pattern.p[1 + i], b = host->domain[hn - rn + i];
            if (a >= 'A' && a <= 'Z') a = (char)(a - 'A' + 'a');
            if (b >= 'A' && b <= 'Z') b = (char)(b - 'A' + 'a');
            if (a != b) return CSP_DOES_NOT_MATCH;
        }
        return CSP_MATCHES;
    }
    /* Steps 4 and 5. */
    {
        size_t hn = strlen(host->domain);

        if (hn != pattern.n) return CSP_DOES_NOT_MATCH;
        for (i = 0; i < hn; i++) {
            char a = pattern.p[i], b = host->domain[i];
            if (a >= 'A' && a <= 'Z') a = (char)(a - 'A' + 'a');
            if (b >= 'A' && b <= 'Z') b = (char)(b - 'A' + 'a');
            if (a != b) return CSP_DOES_NOT_MATCH;
        }
    }
    return CSP_MATCHES;
}

/* §6.7.2.11. `has_input` false is the algorithm's null input, which matches a URL with no port or its scheme's
   default one. */

/* Named residual. Not covered: Chrome 159's upgrade of the port, where `http://h:80` admits `https://h/`. Next
   diff builds: port 80 matched with an https URL on port 443 when the scheme matched as an upgrade. Absence
   shows as: that request refused. */
static CspMatch csp_port_part_match(CspToken input, bool has_input, const UrlRecord *url)
{
    long normalized = -1;   /* null */
    size_t i;

    DCHECK(!has_input || csp_port_part_valid(input.p, input.n),
           "§6.7.2.11's assert: its input is null, \"*\", or a sequence of ASCII digits — anything else is an "
           "expression csp_host_source_parse should have refused to call a host-source");
    if (has_input && input.n == 1 && input.p[0] == '*')
        return CSP_MATCHES;
    if (has_input) {
        normalized = 0;
        for (i = 0; i < input.n; i++) {
            normalized = normalized * 10 + (input.p[i] - '0');
            /* No URL has a larger port. */
            if (normalized > 65535) return CSP_DOES_NOT_MATCH;
        }
    }
    if (normalized == url->port)
        return CSP_MATCHES;
    if (url->port == -1) {
        int def = url_default_port(url->scheme);
        if (def >= 0 && normalized == def) return CSP_MATCHES;
    }
    return CSP_DOES_NOT_MATCH;
}

/* The length of Infra's strict split on U+002F, which keeps empty strings. */
static size_t csp_path_seg_count(const char *s, size_t n)
{
    size_t i, c = 1;

    for (i = 0; i < n; i++)
        if (s[i] == '/') c++;
    return c;
}

/* The k-th string of that split. */
static void csp_path_seg(const char *s, size_t n, size_t k, const char **out, size_t *out_n)
{
    size_t i = 0, start = 0, seen = 0;

    for (i = 0; i <= n; i++) {
        if (i == n || s[i] == '/') {
            if (seen == k) { *out = s + start; *out_n = i - start; return; }
            seen++;
            start = i + 1;
        }
    }
    DFAIL("a path segment past the end of a strict split was asked for — the caller counted the segments with "
          "csp_path_seg_count and then indexed past that count");
    *out = s;
    *out_n = 0;
}

/* §6.7.2.12, where `a` is the expression's path-part and `b` the URL's path. `/a/` matches `/a/b`, and not the
   other way round. Pieces are compared percent-decoded. */

/* Named residual. Not covered: Chrome 159 decodes both paths whole and compares them as prefixes, so `/a%2Fb`
   matches `/a/b`. Next diff builds: that comparison in place of the split. Absence shows as: a request refused
   whose path escapes a solidus that the policy spells out, or the reverse. */
static CspMatch csp_path_part_match(CspToken a, const char *b, size_t bn)
{
    size_t na, nb, i;
    bool exact;

    if (!a.n)
        return CSP_MATCHES;
    if (a.n == 1 && a.p[0] == '/' && !bn)
        return CSP_MATCHES;
    exact = a.p[a.n - 1] != '/';
    na = csp_path_seg_count(a.p, a.n);
    nb = csp_path_seg_count(b, bn);
    if (na > nb)
        return CSP_DOES_NOT_MATCH;
    if (exact && na != nb)
        return CSP_DOES_NOT_MATCH;
    if (!exact) {
        const char *last;
        size_t last_n;

        csp_path_seg(a.p, a.n, na - 1, &last, &last_n);
        DCHECK(last_n == 0, "§6.7.2.12 step 7's assert: a path-part that does not end in a solidus was about "
                            "to have a NON-empty final segment removed — the split and the exact-match test "
                            "have disagreed about which character the path ends with");
        na--;
    }
    for (i = 0; i < na; i++) {
        const char *pa, *pb;
        size_t pan, pbn, da_n = 0, db_n = 0;
        char *da, *db;
        bool same;

        csp_path_seg(a.p, a.n, i, &pa, &pan);
        csp_path_seg(b, bn, i, &pb, &pbn);
        da = url_percent_decode(pa, pan, &da_n);
        db = url_percent_decode(pb, pbn, &db_n);
        CHECK(da != NULL && db != NULL, "CSP: OOM percent-decoding a path segment for §6.7.2.12");
        same = da_n == db_n && !memcmp(da, db, da_n);
        free(da);
        free(db);
        if (!same) return CSP_DOES_NOT_MATCH;
    }
    return CSP_MATCHES;
}

/* Fetch §2.1's HTTP(S) scheme. */
static bool csp_http_scheme(const char *scheme)
{
    return !strcmp(scheme, "http") || !strcmp(scheme, "https");
}

/* Whether the port is the scheme's default one. The URL parser stores a default port as null. */
static bool csp_port_is_default_for(int port, const char *scheme)
{
    return port == -1 || port == url_default_port(scheme);
}

CspMatch csp_source_match_url(CspToken expression, const UrlRecord *url, const Origin *self_origin,
                              int redirect_count)
{
    CspHostSource hs;

    DCHECK(url != NULL && url->scheme != NULL,
           "§6.7.2.8 was asked about a URL with no scheme — every arm of it reads one, and a record without "
           "one came from a parse that FAILED and whose failure the caller read as success");
    DCHECK(self_origin != NULL,
           "§6.7.2.8 was asked with NO self-origin. §2.2 puts one on every CSP list and §2.2.2 states it from "
           "the response's URL; without it the `'self'` keyword — which is in nearly every policy on the web — "
           "would match nothing, and a page's own scripts would report as CSP-blocked");
    DCHECK(redirect_count >= 0, "§6.7.2.8 was given a negative redirect count — Fetch's request holds a count "
                                "of redirects followed, which begins at zero");

    /* Step 1. `*` matches an HTTP(S) URL and one of the self-origin's scheme, so it does not admit `data:` or
       `blob:`. */
    if (expression.n == 1 && expression.p[0] == '*') {
        if (csp_http_scheme(url->scheme))
            return CSP_MATCHES;
        if (!origin_is_opaque(self_origin) && !strcmp(origin_scheme(self_origin), url->scheme))
            return CSP_MATCHES;
        return CSP_DOES_NOT_MATCH;
    }

    if (csp_host_source_parse(expression, &hs)) {
        if (hs.scheme.n && csp_scheme_part_match(hs.scheme, url->scheme) == CSP_DOES_NOT_MATCH)
            return CSP_DOES_NOT_MATCH;
        if (hs.scheme_source)
            return CSP_MATCHES;

        if (url->host.kind == URL_HOST_NULL)
            return CSP_DOES_NOT_MATCH;
        /* An expression with no scheme-part is measured against the self-origin's scheme. An opaque origin has
           none. */
        if (!hs.scheme.n) {
            CspToken os;

            if (origin_is_opaque(self_origin))
                return CSP_DOES_NOT_MATCH;
            os.p = origin_scheme(self_origin);
            os.n = strlen(os.p);
            if (csp_scheme_part_match(os, url->scheme) == CSP_DOES_NOT_MATCH)
                return CSP_DOES_NOT_MATCH;
        }
        if (csp_host_part_match(hs.host, &url->host) == CSP_DOES_NOT_MATCH)
            return CSP_DOES_NOT_MATCH;
        if (csp_port_part_match(hs.port, hs.port.n != 0, url) == CSP_DOES_NOT_MATCH)
            return CSP_DOES_NOT_MATCH;
        if (hs.path.n && redirect_count == 0) {
            char *path = url_serialize_path(url);
            CspMatch m;

            CHECK(path != NULL, "CSP: OOM serializing a URL's path for §6.7.2.8");
            m = csp_path_part_match(hs.path, path, strlen(path));
            free(path);
            if (m == CSP_DOES_NOT_MATCH)
                return CSP_DOES_NOT_MATCH;
        }
        return CSP_MATCHES;
    }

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
    for (i = 0; i < directive->n_value; i++)
        if (csp_source_match_url(directive->value[i], url, self_origin, redirect_count) == CSP_MATCHES)
            return CSP_MATCHES;
    return CSP_DOES_NOT_MATCH;
}
