/* CSP §2.2.1's parse and §6.8's directive algorithms. See csp_directive_list.h.

   §2.2.1 splits the whole token, name included, into the value. Taken literally `script-src 'none'` would have
   a value of two strings, and §6.7.2.7 would never read `'none'`. The value here is the text after the name,
   which is also what Chrome takes. */

/* Named residual. Not covered: Chrome's order of the checks on a directive's value. Chrome 159 records a
   directive's name before it looks at the value's characters, so a directive it discards for a byte outside
   ASCII still makes a later one of that name a duplicate; the step here discards the token first. Next diff
   builds: the duplicate test over the names of discarded tokens. Absence shows as: `script-src é; script-src
   'none'` blocks the page's scripts, which run in Chrome. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/frame/csp_directive_list.h"
#include <lexbor/core/base.h>   /* the engine's allocator */

/* Infra's ASCII whitespace. isspace() depends on the locale and takes U+000B. */
static bool csp_ws(char c)
{
    return c == ' ' || c == '\t' || c == '\n' || c == '\f' || c == '\r';
}

bool csp_is_ascii_lowercase(const char *s)
{
    size_t i;

    for (i = 0; s[i]; i++)
        if (s[i] >= 'A' && s[i] <= 'Z') return false;
    return true;
}

bool csp_token_is(CspToken token, const char *ascii_lowercase)
{
    size_t k, i;

    DCHECK(ascii_lowercase != NULL && csp_is_ascii_lowercase(ascii_lowercase),
           "a CSP token was compared against a literal that is not ASCII lowercase — the comparison folds the "
           "TOKEN's case and not the literal's, so a capital here matches nothing while reading as if it must");
    k = strlen(ascii_lowercase);
    if (token.n != k) return false;
    for (i = 0; i < k; i++) {
        char a = token.p[i];
        if (a >= 'A' && a <= 'Z') a = (char)(a - 'A' + 'a');
        if (a != ascii_lowercase[i]) return false;
    }
    return true;
}

/* §2.2.1's containment test over directive names, which it has lowercased. */
static bool csp_tokens_equal_ci(CspToken a, CspToken b)
{
    size_t i;

    if (a.n != b.n) return false;
    for (i = 0; i < a.n; i++) {
        char x = a.p[i], y = b.p[i];
        if (x >= 'A' && x <= 'Z') x = (char)(x - 'A' + 'a');
        if (y >= 'A' && y <= 'Z') y = (char)(y - 'A' + 'a');
        if (x != y) return false;
    }
    return true;
}

/* §2.3's value: Infra's split on ASCII whitespace, which yields no empty strings. */
static void csp_directive_split_value(CspDirective *d)
{
    size_t i = 0;

    while (i < d->value_text.n) {
        size_t s;
        CspToken *grown;

        while (i < d->value_text.n && csp_ws(d->value_text.p[i])) i++;
        s = i;
        while (i < d->value_text.n && !csp_ws(d->value_text.p[i])) i++;
        if (i == s) break;
        grown = lexbor_realloc(d->value, (d->n_value + 1) * sizeof *grown);
        CHECK(grown != NULL, "CSP: OOM splitting a directive value");
        d->value = grown;
        d->value[d->n_value].p = d->value_text.p + s;
        d->value[d->n_value].n = i - s;
        d->n_value++;
    }
}

/* §2.2.1's append of a directive to the policy's directive set. */
static void csp_policy_append(CspPolicy *policy, CspToken name, CspToken value_text)
{
    CspDirective *grown = lexbor_realloc(policy->directives, (policy->n_directives + 1) * sizeof *grown);
    CspDirective *d;

    CHECK(grown != NULL, "CSP: OOM appending a directive to a policy's directive set");
    policy->directives = grown;
    d = &policy->directives[policy->n_directives++];
    d->name = name;
    d->value_text = value_text;
    d->value = NULL;
    d->n_value = 0;
    csp_directive_split_value(d);
}

void csp_policy_parse(CspPolicy *out, const char *text, size_t len, CspDisposition disposition)
{
    size_t pos = 0;

    DCHECK(out != NULL, "a CSP policy was parsed into nothing");
    DCHECK(out->directives == NULL && out->n_directives == 0,
           "a CSP policy was parsed over one that already holds directives — csp_policy_free frees exactly "
           "what ONE parse allocated, so the earlier parse's value arrays would be unreachable and unfreed");
    DCHECK(len == 0 || text != NULL, "a CSP policy parse was given a length with no bytes");
    DCHECK(disposition == CSP_DISPOSITION_ENFORCE || disposition == CSP_DISPOSITION_REPORT,
           "a CSP policy was parsed with no §2.2 disposition — §2.2.1 takes one from its caller, \"enforce\" or "
           "\"report\", and a policy without one cannot answer any consumer's per-policy step");
    out->disposition = disposition;
    if (!text || !len) return;
    out->text.p = text;
    out->text.n = len;
    while (out->text.n && csp_ws(out->text.p[0])) { out->text.p++; out->text.n--; }
    while (out->text.n && csp_ws(out->text.p[out->text.n - 1])) out->text.n--;

    /* The tokens of a strict split on U+003B, where an empty one is discarded below. */
    for (;;) {
        size_t s = pos, e;
        size_t k, name_end;
        CspToken name, value_text;
        bool ascii = true, duplicate = false;

        while (pos < len && text[pos] != ';') pos++;
        e = pos;

        while (s < e && csp_ws(text[s])) s++;
        while (e > s && csp_ws(text[e - 1])) e--;
        /* An empty token, or one that is not an ASCII string, is discarded whole. */
        for (k = s; k < e; k++)
            if ((unsigned char)text[k] > 0x7F) { ascii = false; break; }
        if (e > s && ascii) {
            /* The directive's name. */
            name_end = s;
            while (name_end < e && !csp_ws(text[name_end])) name_end++;
            name.p = text + s;
            name.n = name_end - s;
            /* The value, whose leading whitespace is dropped. */
            while (name_end < e && csp_ws(text[name_end])) name_end++;
            value_text.p = text + name_end;
            value_text.n = e - name_end;
            /* The first directive of a name wins. Two comma-delimited policies would both apply. */
            for (k = 0; k < out->n_directives; k++)
                if (csp_tokens_equal_ci(out->directives[k].name, name)) { duplicate = true; break; }
            if (!duplicate)
                csp_policy_append(out, name, value_text);
        }

        if (pos >= len) break;
        pos++;   /* past the U+003B */
    }
}

void csp_list_parse(CspList *out, const char *serialized, size_t len, const Origin *self_origin,
                    CspDisposition disposition)
{
    DCHECK(out != NULL, "a CSP list was parsed into nothing");
    DCHECK(out->policies == NULL && out->n_policies == 0,
           "a CSP list was parsed over one that already holds policies — csp_list_free frees exactly what ONE "
           "parse allocated, so the earlier parse's directive arrays would be unreachable and unfreed");
    /* Set even when no policy follows, since a caller may append to the list. */
    out->self_origin = self_origin;
    csp_list_append(out, serialized, len, disposition);
}

void csp_list_append(CspList *out, const char *serialized, size_t len, CspDisposition disposition)
{
    size_t pos = 0;

    DCHECK(out != NULL, "a CSP list was appended to nothing");
    if (!serialized || !len) {
        DCHECK(len == 0 || serialized != NULL, "a CSP list parse was given a length with no bytes");
        return;
    }
    for (;;) {
        size_t start = pos;
        CspPolicy policy;

        while (pos < len && serialized[pos] != ',') pos++;
        memset(&policy, 0, sizeof policy);
        csp_policy_parse(&policy, serialized + start, pos - start, disposition);
        /* §2.2.2 appends a policy only when its directive set is not empty. A question that asks whether any
           policy requires something would otherwise count it. */
        if (policy.n_directives) {
            CspPolicy *grown = lexbor_realloc(out->policies, (out->n_policies + 1) * sizeof *grown);
            CHECK(grown != NULL, "CSP: OOM appending a policy to a CSP list");
            out->policies = grown;
            out->policies[out->n_policies++] = policy;
        } else {
            DCHECK(policy.directives == NULL,
                   "a policy with an empty directive set still allocated its directive array, so dropping it "
                   "here leaks — the append and the count have disagreed");
        }
        if (pos >= len) break;
        pos++;   /* past the U+002C */
    }
}

bool csp_policy_is_enforced(const CspPolicy *policy)
{
    DCHECK(policy != NULL && (policy->disposition == CSP_DISPOSITION_ENFORCE ||
                              policy->disposition == CSP_DISPOSITION_REPORT),
           "a consumer read the §2.2 disposition of a policy that has none — csp_policy_parse places it, so this "
           "is a policy built some other way");
    return policy->disposition == CSP_DISPOSITION_ENFORCE;
}

void csp_list_free(CspList *list)
{
    size_t i, j;

    if (!list) return;
    for (i = 0; i < list->n_policies; i++) {
        for (j = 0; j < list->policies[i].n_directives; j++)
            free(list->policies[i].directives[j].value);
        free(list->policies[i].directives);
    }
    free(list->policies);
    list->policies = NULL;
    list->n_policies = 0;
}

void csp_policy_free(CspPolicy *policy)
{
    size_t i;

    if (!policy) return;
    for (i = 0; i < policy->n_directives; i++)
        free(policy->directives[i].value);
    free(policy->directives);
    policy->directives = NULL;
    policy->n_directives = 0;
}

void csp_policy_remove_directive(CspPolicy *policy, const char *name)
{
    size_t i = 0;

    DCHECK(policy != NULL, "a directive was removed from a policy that does not exist");
    DCHECK(name != NULL && csp_is_ascii_lowercase(name),
           "a directive was removed by a name that is not ASCII lowercase — the comparison is against the "
           "KEY and a capital in it would match nothing, so the directive would silently survive a removal "
           "HTML §4.2.5.3 \"Pragma directives\" performs precisely so that it cannot take effect");
    while (i < policy->n_directives) {
        if (csp_token_is(policy->directives[i].name, name)) {
            free(policy->directives[i].value);
            memmove(&policy->directives[i], &policy->directives[i + 1],
                    (policy->n_directives - i - 1) * sizeof *policy->directives);
            policy->n_directives--;
            policy->text.n = 0;
            continue;   /* `i` now holds the next directive */
        }
        i++;
    }
}

char *csp_policy_serialize(const CspPolicy *policy)
{
    size_t i, len = 0, at = 0;
    char *out;

    DCHECK(policy != NULL, "a policy that does not exist was serialized");
    if (!policy->n_directives) return NULL;
    if (policy->text.n) {
        out = lexbor_malloc(policy->text.n + 1);
        CHECK(out != NULL, "CSP: OOM serializing a policy");
        memcpy(out, policy->text.p, policy->text.n);
        out[policy->text.n] = '\0';
        return out;
    }
    for (i = 0; i < policy->n_directives; i++) {
        DCHECK(policy->directives[i].name.n != 0,
               "a policy holds a directive with an EMPTY name — §2.3 makes a directive name \"a non-empty "
               "string\" and §2.2.1 step 3.3 collects at least one code point, so a zero-length name is a "
               "directive set nothing this file parsed produced, and serializing it would emit a bare "
               "separator that re-parses as a different policy");
        if (i) len += 2;                                     /* "; " */
        len += policy->directives[i].name.n;
        if (policy->directives[i].value_text.n)
            len += 1 + policy->directives[i].value_text.n;    /* " " and the value */
    }
    out = lexbor_malloc(len + 1);
    CHECK(out != NULL, "CSP: OOM serializing a policy");
    for (i = 0; i < policy->n_directives; i++) {
        if (i) { out[at++] = ';'; out[at++] = ' '; }
        memcpy(out + at, policy->directives[i].name.p, policy->directives[i].name.n);
        at += policy->directives[i].name.n;
        if (policy->directives[i].value_text.n) {
            out[at++] = ' ';
            memcpy(out + at, policy->directives[i].value_text.p, policy->directives[i].value_text.n);
            at += policy->directives[i].value_text.n;
        }
    }
    DCHECK(at == len, "a policy serialization wrote a different number of bytes than it measured");
    out[at] = 0;
    return out;
}

const CspDirective *csp_policy_string_compilation_directive(const CspPolicy *policy)
{
    const CspDirective *d = csp_policy_directive(policy, "script-src");

    return d ? d : csp_policy_directive(policy, "default-src");
}

const CspDirective *csp_policy_directive(const CspPolicy *policy, const char *name)
{
    size_t i;

    DCHECK(policy != NULL, "a directive was looked up in a policy that does not exist");
    DCHECK(name != NULL && csp_is_ascii_lowercase(name),
           "a directive was looked up by a name that is not ASCII lowercase — §2.2.1 stores names lowercased "
           "and this model compares them case-insensitively against the KEY, so a capital never matches");
    for (i = 0; i < policy->n_directives; i++)
        if (csp_token_is(policy->directives[i].name, name))
            return &policy->directives[i];
    return NULL;
}

/* Named residual. Not covered: a resource hint. §6.8.1 step 1 answers `default-src` for a request whose
   initiator is "prefetch" or "prerender", and §6.7.2.1 step 1 hands a "prefetch" request to §6.7.2.2, which
   admits it when any fetch directive of the policy allows its URL. Next diff builds: HTML §4.6.8.19 Link type
   "prefetch"'s request (core/html/html_link.c), with both steps, since no request here has that initiator yet.
   Absence shows as: no request and no violation for `<link rel=prefetch>`, where Chrome 159 sends one that
   `default-src 'none'; img-src <host>` allows and reports `default-src` for one that no directive allows. */
const char *csp_effective_directive_for_request(const char *destination)
{
    /* §6.8.1's switch. The rows are Fetch §2.2.5's destinations, which the algorithms creating requests state,
       so the compare is exact. */
    static const struct { const char *destination, *directive; } ROWS[] = {
        { "",              "connect-src" },       /* fetch(), XMLHttpRequest, EventSource, WebSocket */
        { "manifest",      "manifest-src" },
        { "object",        "object-src" },
        { "embed",         "object-src" },
        { "frame",         "frame-src" },
        { "iframe",        "frame-src" },
        { "audio",         "media-src" },
        { "track",         "media-src" },
        { "video",         "media-src" },
        { "font",          "font-src" },
        { "image",         "img-src" },
        { "style",         "style-src-elem" },
        { "script",        "script-src-elem" },
        { "xslt",          "script-src-elem" },
        { "audioworklet",  "script-src-elem" },
        { "paintworklet",  "script-src-elem" },
        { "serviceworker", "worker-src" },
        { "sharedworker",  "worker-src" },
        { "worker",        "worker-src" },
        { "json",          "connect-src" },
        { "text",          "connect-src" },
        { "webidentity",   "connect-src" },
    };
    size_t i;

    DCHECK(destination != NULL,
           "§6.8.1 was asked for the effective directive of a request with NO destination — Fetch §2.2.5 gives "
           "every request one, and the EMPTY STRING is a destination (it is §6.8.1's first row and the one a "
           "`fetch()` has), never the absence of one");
    /* A violation report's upload, which no fetch directive governs. */
    if (!strcmp(destination, "report"))
        return NULL;
    for (i = 0; i < sizeof ROWS / sizeof *ROWS; i++)
        if (!strcmp(destination, ROWS[i].destination))
            return ROWS[i].directive;
    /* §6.8.1's answer for any other destination. */
    return "connect-src";
}

const char *csp_effective_directive_for_inline_checks(CspInlineType type)
{
    switch (type) {
    /* A `javascript:` URL is governed as a script element is, so `script-src-attr 'none'` does not touch it. */
    case CSP_INLINE_SCRIPT:
    case CSP_INLINE_NAVIGATION:       return "script-src-elem";
    case CSP_INLINE_SCRIPT_ATTRIBUTE: return "script-src-attr";
    case CSP_INLINE_STYLE:            return "style-src-elem";
    case CSP_INLINE_STYLE_ATTRIBUTE:  return "style-src-attr";
    }
    DFAIL("§6.8.2 was asked for the effective directive of an inline-check type the standard does not define — "
          "its trailing 'return null' covers types other specifications add, and a null here would silently "
          "govern nothing at all");
    return NULL;
}

const char *const *csp_fetch_directive_fallback_list(const char *directive_name)
{
    /* §6.8.3's switch, each row ending in NULL. */
    static const char *const SCRIPT_ELEM[] = { "script-src-elem", "script-src", "default-src", NULL };
    static const char *const SCRIPT_ATTR[] = { "script-src-attr", "script-src", "default-src", NULL };
    static const char *const STYLE_ELEM[]  = { "style-src-elem", "style-src", "default-src", NULL };
    static const char *const STYLE_ATTR[]  = { "style-src-attr", "style-src", "default-src", NULL };
    static const char *const WORKER[]      = { "worker-src", "child-src", "script-src", "default-src", NULL };
    static const char *const CONNECT[]     = { "connect-src", "default-src", NULL };
    static const char *const MANIFEST[]    = { "manifest-src", "default-src", NULL };
    static const char *const OBJECT[]      = { "object-src", "default-src", NULL };
    static const char *const FRAME[]       = { "frame-src", "child-src", "default-src", NULL };
    static const char *const MEDIA[]       = { "media-src", "default-src", NULL };
    static const char *const FONT[]        = { "font-src", "default-src", NULL };
    static const char *const IMG[]         = { "img-src", "default-src", NULL };
    /* A name that §6.8.1 and §6.8.2 never answer: `script-src`, `style-src`, `child-src` and `default-src` are
       entries of other names' lists only. */
    static const char *const NONE[]        = { NULL };

    DCHECK(directive_name != NULL && csp_is_ascii_lowercase(directive_name),
           "§6.8.3 was asked for the fallback list of a name that is not ASCII lowercase");
    if (!strcmp(directive_name, "script-src-elem")) return SCRIPT_ELEM;
    if (!strcmp(directive_name, "script-src-attr")) return SCRIPT_ATTR;
    if (!strcmp(directive_name, "style-src-elem"))  return STYLE_ELEM;
    if (!strcmp(directive_name, "style-src-attr"))  return STYLE_ATTR;
    if (!strcmp(directive_name, "worker-src"))      return WORKER;
    if (!strcmp(directive_name, "connect-src"))     return CONNECT;
    if (!strcmp(directive_name, "manifest-src"))    return MANIFEST;
    if (!strcmp(directive_name, "object-src"))      return OBJECT;
    if (!strcmp(directive_name, "frame-src"))       return FRAME;
    if (!strcmp(directive_name, "media-src"))       return MEDIA;
    if (!strcmp(directive_name, "font-src"))        return FONT;
    if (!strcmp(directive_name, "img-src"))         return IMG;
    return NONE;
}

bool csp_should_fetch_directive_execute(const char *effective_name, const char *directive_name,
                                        const CspPolicy *policy)
{
    const char *const *fallback = csp_fetch_directive_fallback_list(effective_name);
    size_t i;

    DCHECK(policy != NULL, "§6.8.4 was asked about a policy that does not exist");
    DCHECK(directive_name != NULL, "§6.8.4 was asked about a directive with no name");
    DCHECK(fallback[0] != NULL,
           "§6.8.4 was asked about an EFFECTIVE directive that §6.8.3 gives no fallback list — every answer is "
           "then No, so no directive governs the check and the policy reads as if it said nothing. §6.8.3's "
           "lists exist for exactly the names §6.8.1 and §6.8.2 can RETURN; a name outside that set means the "
           "caller asked with a fallback ENTRY (`script-src`, `default-src`) in place of an effective one");
    for (i = 0; fallback[i]; i++) {
        if (!strcmp(directive_name, fallback[i])) return true;
        if (csp_policy_directive(policy, fallback[i])) return false;
    }
    return false;
}

const CspDirective *csp_policy_governing_directive(const CspPolicy *policy, const char *effective_name)
{
    const char *const *fallback = csp_fetch_directive_fallback_list(effective_name);
    size_t i;

    DCHECK(policy != NULL, "the governing directive was asked of a policy that does not exist");
    for (i = 0; fallback[i]; i++) {
        const CspDirective *d = csp_policy_directive(policy, fallback[i]);
        if (d) {
            DCHECK(csp_should_fetch_directive_execute(effective_name, fallback[i], policy),
                   "the FIRST directive of §6.8.3's fallback list that this policy carries is not the one "
                   "§6.8.4 says executes — the two readings of one list have diverged, and the check would "
                   "then be decided by a directive the standard says defers");
            return d;
        }
    }
    /* The policy says nothing about this check. */
    return NULL;
}
