/*
 * CSSOM §2.1 "Common Serializing Idioms": serialize a string, an identifier and a URL. Every writer of one of
 * those in lexbor, and the host's CSSOM, calls these.
 */

#ifndef LXB_CSS_SERIALIZE_H
#define LXB_CSS_SERIALIZE_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/core/serialize.h"


/* §2.1's serialize a string over the UTF-8 bytes `data`: `"`, each character under §2.1's rules (NULL as
   U+FFFD, U+0001 to U+001F and U+007F escaped as code point, `"` and `\` escaped), then `"`. */
LXB_API lxb_status_t
lxb_css_serialize_string(const lxb_char_t *data, size_t length, lexbor_serialize_cb_f cb, void *ctx);

/* §2.1's serialize an identifier, which is also CSSOM §8.1's CSS.escape(). */
LXB_API lxb_status_t
lxb_css_serialize_identifier(const lxb_char_t *data, size_t length, lexbor_serialize_cb_f cb, void *ctx);

/* §2.1's serialize a URL: "url(", the URL serialized as a string, ")". */
LXB_API lxb_status_t
lxb_css_serialize_url(const lxb_char_t *data, size_t length, lexbor_serialize_cb_f cb, void *ctx);

/* `data` as the value of a CSS Syntax 3 <url-token>, between `url(` and `)`, with each code point that §4.3.6
   "Consume a url token" would not read back as itself escaped: a space, `"`, `'`, `(`, `)` and `\` as
   characters, other whitespace and non-printable code points as code points. */
LXB_API lxb_status_t
lxb_css_serialize_url_token(const lxb_char_t *data, size_t length, lexbor_serialize_cb_f cb, void *ctx);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LXB_CSS_SERIALIZE_H */
