/* CSP §2.2 Policies, §2.2.1 Parse a serialized CSP, §2.3 Directives and §6.8 Directive Algorithms: the model of a
   policy and its directives. See csp_directive_list.c.

   A directive here is a name and a set of strings. What the strings mean is csp_source_list.h's, since many
   directives hold no source list (`sandbox`, `report-to`, `require-trusted-types-for`). §6.8's algorithms are
   here because they read directive names and a policy's directive set, and never a value.

   The parse copies nothing. Every name and value is a slice of the caller's bytes, which must outlive the list;
   csp_list_free frees only the arrays.

   §2.2.1 lowercases a directive's name. The slice keeps the delivered spelling, and every comparison folds ASCII
   case, which gives the same relation while the key is lowercase. csp_policy_directive asserts that of its key. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_CSP_DIRECTIVE_LIST_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_CSP_DIRECTIVE_LIST_H
#include <stdbool.h>
#include <stddef.h>

#include "core/url/origin.h"

/* A slice of the serialized policy, never NUL-terminated. */
typedef struct {
    const char *p;
    size_t      n;
} CspToken;

/* §2.3's directive: a name that is not empty, and a set of strings that may be. */
typedef struct {
    CspToken  name;
    /* The text after the name, without leading and trailing ASCII whitespace. `value` is its split. The text is
       kept for a directive that another standard parses as a whole: HTML §7.1.5's `sandbox`, whose absence
       differs from an empty value. */
    CspToken  value_text;
    CspToken *value;      /* the split of value_text on ASCII whitespace (owned) */
    size_t    n_value;
} CspDirective;

/* §2.2's disposition. Zero is no disposition, so that csp_policy_is_enforced catches a policy built by memset. */
typedef enum {
    CSP_DISPOSITION_UNPLACED = 0,
    CSP_DISPOSITION_ENFORCE,
    CSP_DISPOSITION_REPORT,
} CspDisposition;

/* §2.2's policy, without its source ("header" or "meta"), which the clone of a container, being text, cannot
   carry. HTML §4.2.5.3 step 4 has already removed the directives that a `<meta>` may not deliver
   (core/html/html_meta_csp.c). HTML §2.5.6's nonce hiding does need the source, and is a residual of
   core/html/nonce_attribute.c. */
typedef struct CspPolicy {
    CspDirective  *directives;    /* in delivery order (owned) */
    size_t         n_directives;
    CspDisposition disposition;
    /* The text it was parsed from without its surrounding whitespace, which Chrome 159.0.8154.112 gives as a violation's
       `originalPolicy`. No bytes once a directive was removed. */
    CspToken       text;
} CspPolicy;

/* §2.2's CSP list. Its policies are enforced independently, so each question states its own quantifier: content
   runs only if every policy permits it, and Trusted Types are required as soon as one policy requires them. */
typedef struct {
    CspPolicy *policies;
    size_t     n_policies;
    /* §2.2's self-origin, which `'self'` is matched against. It is not in the serialized text: §2.2.2 takes it
       from the response's URL, and a clone takes the creator's, so an about:blank child still matches `'self'`
       against the origin its policy came from. Borrowed, since an origin lives for the agent. NULL is a list
       that will match no URL (HTML §7.1.5's CSP-derived sandboxing flags); §6.7.2.8 asserts it is not. */
    const Origin *self_origin;
} CspList;

/* The inline types of CSP §4.2.3 and §4.2.4. */
typedef enum {
    CSP_INLINE_SCRIPT = 0,
    CSP_INLINE_SCRIPT_ATTRIBUTE,
    CSP_INLINE_NAVIGATION,        /* a `javascript:` URL (§4.2.4) */
    CSP_INLINE_STYLE,
    CSP_INLINE_STYLE_ATTRIBUTE,
} CspInlineType;

/* §2.2.1 over each comma-delimited policy of a serialized CSP list. `out` must be zeroed. `serialized` is
   borrowed and must outlive `out`. A policy with no directives is not appended (§2.2.2).

   `self_origin` is §2.2.2's origin of the response's URL, or the creator's for a clone, and NULL only for a
   list that will match no URL. `disposition` is given to every policy: §2.2.2 parses `Content-Security-Policy`
   as "enforce" and `Content-Security-Policy-Report-Only` as "report". */
void csp_list_parse(CspList *out, const char *serialized, size_t len, const Origin *self_origin,
                    CspDisposition disposition);

/* §2.2.2's second header: `serialized`'s policies, appended after those of a list that csp_list_parse began. */
void csp_list_append(CspList *list, const char *serialized, size_t len, CspDisposition disposition);

/* Frees the arrays, never the text. */
void csp_list_free(CspList *list);

/* §2.2.1 over one serialized policy, which HTML §4.2.5.3 also runs, on a `<meta>` element's `content`. A comma
   is no delimiter here: it is part of a directive's value. `out` must be zeroed, and `text` is borrowed and
   must outlive it. The caller drops a policy whose directive set is empty. */
void csp_policy_parse(CspPolicy *out, const char *text, size_t len, CspDisposition disposition);

/* Whether the policy's disposition is "enforce". Asserts that it has one. */
bool csp_policy_is_enforced(const CspPolicy *policy);

/* Frees the arrays of one csp_policy_parse, never the text. */
void csp_policy_free(CspPolicy *policy);

/* Removes every directive named `name`, which must be ASCII lowercase, for HTML §4.2.5.3 step 4. */
void csp_policy_remove_directive(CspPolicy *policy, const char *name);

/* The inverse of csp_policy_parse: its text, or after a removal the directives in delivery order, joined by "; ". NULL for a policy with no
   directives, which is no policy. The caller frees the string. */
char *csp_policy_serialize(const CspPolicy *policy);

/* An ASCII case-insensitive compare. The literal must be ASCII lowercase, which is asserted: only the token is
   folded. */
bool csp_token_is(CspToken token, const char *ascii_lowercase);

bool csp_is_ascii_lowercase(const char *s);

/* The policy's directive named `name`, or NULL. `name` must be ASCII lowercase. */
const CspDirective *csp_policy_directive(const CspPolicy *policy, const char *name);

/* §6.8.1 Get the effective directive for request. `destination` is Fetch §2.2.5's string, where "" is a
   `fetch()`'s and an XMLHttpRequest's. NULL is the answer for "report" alone, which no fetch directive governs;
   it is not folded into `connect-src`, the answer for a destination the switch does not name. */
const char *csp_effective_directive_for_request(const char *destination);

/* §6.8.2 Get the effective directive for inline checks. Never NULL for the types above. */
const char *csp_effective_directive_for_inline_checks(CspInlineType type);

/* §6.8.3 Get fetch directive fallback list: the effective directive, then those it falls back to,
   NULL-terminated. The list is empty for a name that §6.8.1 and §6.8.2 never answer, such as `script-src`. */
const char *const *csp_fetch_directive_fallback_list(const char *directive_name);

/* §6.8.4 Should fetch directive execute: whether `directive_name` is the first entry of the effective directive's
   fallback list that the policy holds. This is what makes `script-src` replace `default-src` for scripts. */
bool csp_should_fetch_directive_execute(const char *effective_name, const char *directive_name,
                                        const CspPolicy *policy);

/* The one directive of the policy that §6.8.4 lets run for `effective_name`. NULL when it holds none of them:
   such a policy says nothing about the check, which differs from forbidding it (`img-src 'none'` alone blocks
   no handler). */
const CspDirective *csp_policy_governing_directive(const CspPolicy *policy, const char *effective_name);

/* §4.4.1 EnsureCSPDoesNotBlockStringCompilation's source list: `script-src`, else `default-src`, else NULL. It
   is not §6.8.3's fallback, so `script-src-elem` and `script-src-attr` are never asked about compilation. */
const CspDirective *csp_policy_string_compilation_directive(const CspPolicy *policy);

#endif
