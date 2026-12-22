/* CSP §2.3.1 Source Lists and §6.7 Matching Algorithms: the grammar of a source expression, and what a list of
   them answers. See csp_source_list.c. The grammar and the matching are one component, so that there is one
   reading of the grammar. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_CSP_SOURCE_LIST_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_CSP_SOURCE_LIST_H
#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/frame/csp_directive_list.h"
#include "core/url/url.h"

/* §6.7's two answers, under the spec's names, so that a caller cannot read the polarity backwards. */
typedef enum {
    CSP_DOES_NOT_MATCH = 0,
    CSP_MATCHES = 1,
} CspMatch;

/* §2.3.1's nonce-source. An ABNF literal is case-insensitive (RFC 5234 §2.3), so `'NONCE-abc'` is one. The
   value is compared as a string and never decoded. */
bool csp_source_is_nonce(CspToken expression);

/* A hash-source over content, in the forms Chrome 159 reads (csp_source_list.c). */
bool csp_source_is_hash(CspToken expression);

/* Whether the list holds an expression that is an ASCII case-insensitive match for `keyword`, which includes
   its quotes. */
bool csp_source_list_contains(const CspDirective *directive, const char *keyword);

/* §6.7.3.2 Does a source list allow all inline behavior for type?, true for "Allows". It is §6.7.3.3's first
   step, and reads the list alone. */
bool csp_source_list_allows_all_inline(const CspDirective *directive, CspInlineType type);

/* §6.7.3.1 Is element nonceable?, for an element that has a nonce: whether its nonce counts. NULL is not nonceable. */
bool csp_element_is_nonceable(const lxb_dom_element_t *element);

/* §6.7.3.3 Does element match source list for type and source?, which every directive's inline check ends in.

   `element` is NULL for a `javascript:` navigation. `nonce` is what HTML §2.5.6 answers for the element
   (nonce_attribute_metadata), "" for one with none or for a type that takes none. `source` is the bytes that a
   hash-source is matched against: the child text content of a script or style element, the value of an event handler
   or `style` attribute, and a whole `javascript:` URL, scheme included. Both are UTF-8, borrowed, and need no
   terminator. */
CspMatch csp_element_match_source_list(const CspDirective *directive, const lxb_dom_element_t *element,
                                       CspInlineType type, const char *nonce, size_t nonce_len,
                                       const char *source, size_t source_len);

/* Whether the list admits the compilation of the string `source` (§4.4.1): 'unsafe-eval', which an 'eval-…' hash in
   the list turns off, or the hash of the string itself. */
bool csp_source_list_allows_eval(const CspDirective *directive, const char *source, size_t source_len);

/* Whether the list holds a 'url-…' hash of this script's address. Such a hash anywhere in the list also turns its hosts
   off (csp_source_list_match_url). */
bool csp_source_list_hash_matches_url(const CspDirective *directive, const UrlRecord *url);

/* §6.7.2.3 Does nonce match source list? and §6.7.2.4 Does integrity metadata match source list?, over the
   fields of a Fetch §2.2.5 request. A request with neither has the empty string, its initial value, which
   matches nothing. The bytes are borrowed and need no terminator.

   `directive` is not NULL: a policy with no governing directive says nothing about the request, and the caller
   answers that (§6.8.4). */
CspMatch csp_nonce_match_source_list(const CspDirective *directive, const char *nonce, size_t nonce_len);
CspMatch csp_integrity_match_source_list(const CspDirective *directive, const char *integrity,
                                         size_t integrity_len);

/* §6.7.2.7 Does url match source list in origin with redirect count?, which every fetch directive's pre-request
   check ends in. `directive` is not NULL, as above. `self_origin` is the CSP list's, never the document's
   (CspList). The path of an expression is compared only while `redirect_count` is 0. */
CspMatch csp_source_list_match_url(const CspDirective *directive, const UrlRecord *url,
                                   const Origin *self_origin, int redirect_count);

/* §6.7.2.8 Does url match expression in origin with redirect count?, for one expression. */
CspMatch csp_source_match_url(CspToken expression, const UrlRecord *url, const Origin *self_origin,
                              int redirect_count);

/* Whether the token is a scheme-source or a host-source. Permissions Policy §9.2 stores an expression only when
   it is one (its permissions-source-expression). `'self'`, `'src'` and `'none'` are neither, and storing one
   would let §6.7.2.8 step 4 match `'self'` a second time. */
bool csp_source_is_scheme_or_host_source(CspToken expression);

/* The base64-value of the `i`th nonce-source of the whole list, over every policy and directive in delivery order, in
   `*p` and `*n` (borrowed). False past the last. */
bool csp_list_nonce_source(const CspList *list, size_t i, const char **p, size_t *n);

#endif
