/* CSSOM §2.1 "Common Serializing Idioms" as owned C strings for the host's CSSOM. The idioms themselves are
 * lexbor's (lexbor/css/serialize.h), the one copy every writer of a string, identifier or URL calls, so lexbor's
 * own value serializers and the host's rule serializers cannot disagree.
 *
 * This engine binds CSSOM §3's CSSOMString as DOMString (every CSSOM member's argument is IDL_DOMSTRING):
 * §8.1's tests assert `CSS.escape('\uD834')` returns the lone surrogate unchanged. quickjs encodes such a
 * surrogate as `ED A0 B4`, and lexbor's walk passes it through byte-identical, since §2.1 escapes nothing at or
 * above U+0080; its DCHECK is about a truncated sequence, a caller's wrong length, not a surrogate. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_SERIALIZE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_SERIALIZE_H

#include <stddef.h>

/* §2.1's SERIALIZE A STRING: `"`, then each character under §2.1's four rules, then `"`. NULL becomes U+FFFD,
   a C0 control or U+007F is escaped as a code point, `"` and `\` are escaped as characters, and `'` is NOT
   escaped — "because strings are always serialized with U+0022". OWNED: the caller frees. */
char *css_serialize_string(const char *s, size_t len);

/* §2.1's SERIALIZE AN IDENTIFIER, which is also §8.1's `CSS.escape()`. OWNED. */
char *css_serialize_identifier(const char *s, size_t len);

/* §2.1's SERIALIZE A URL: `url(`, the URL serialized AS A STRING, `)`. It is never the bare `url(x)` form a
   page may have written — every engine round-trips `@import url(a.css)` as `@import url("a.css");` — because
   the spec names serialize-a-string here and gives no unquoted arm at all. OWNED. */
char *css_serialize_url(const char *s, size_t len);

#endif
