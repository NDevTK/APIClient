/*
 * CSSOM §2.1 "Common Serializing Idioms". See serialize.h. The walk is over code points: §2.1 states its rules
 * per character, and a multi-byte code point is written through unchanged.
 */

#include <stdio.h>

#include "lexbor/css/serialize.h"

#include "check.h"


/* One code point of the UTF-8 `data` at `i`, with its byte length in `*plen`. A sequence is well-formed or an
   encoded unpaired surrogate (this engine's DOMString binding of CSSOMString); a truncated one is a caller's
   wrong length, which is asserted and passed through a byte at a time. */
static unsigned
lxb_css_serialize_cp(const lxb_char_t *data, size_t length, size_t i, size_t *plen)
{
    size_t k, n;
    unsigned cp;
    lxb_char_t c = data[i];

    if (c < 0x80) {
        *plen = 1;
        return c;
    }

    if (c < 0xE0) {
        n = 2;
        cp = c & 0x1Fu;
    }
    else if (c < 0xF0) {
        n = 3;
        cp = c & 0x0Fu;
    }
    else {
        n = 4;
        cp = c & 0x07u;
    }

    DCHECK(c >= 0xC2 && i + n <= length,
           "a CSS string reached CSSOM §2.1's serializer as a truncated UTF-8 sequence, which is a caller's "
           "length: an unpaired surrogate is well-formed for this binding and passes through");

    if (c < 0xC2 || i + n > length) {
        *plen = 1;
        return c;
    }

    for (k = 1; k < n; k++) {
        cp = (cp << 6) | (data[i + k] & 0x3Fu);
    }

    *plen = n;

    return cp;
}

/* §2.1's "escape a character": `\` and the character. */
static lxb_status_t
lxb_css_serialize_escape(lxb_char_t c, lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_char_t two[2] = {'\\', c};

    return cb(two, 2, ctx);
}

/* §2.1's "escape a character as code point": `\`, the code point in the fewest lowercase hex digits, and a
   space, which ends the escape (`\31 23` is `123`; `\3123` is one code point). */
static lxb_status_t
lxb_css_serialize_escape_cp(unsigned cp, lexbor_serialize_cb_f cb, void *ctx)
{
    int n;
    char out[12];

    n = snprintf(out, sizeof(out), "\\%x ", cp);

    return cb((const lxb_char_t *) out, (size_t) n, ctx);
}

static const lxb_char_t lxb_css_serialize_fffd[3] = {0xEF, 0xBF, 0xBD};

lxb_status_t
lxb_css_serialize_string(const lxb_char_t *data, size_t length, lexbor_serialize_cb_f cb, void *ctx)
{
    size_t i = 0, n;
    unsigned cp;
    lxb_status_t status;

    DCHECK(data != NULL || length == 0, "CSSOM §2.1's serialize a string was given no string");

    status = cb((const lxb_char_t *) "\"", 1, ctx);

    while (status == LXB_STATUS_OK && i < length) {
        cp = lxb_css_serialize_cp(data, length, i, &n);

        if (cp == 0) {
            status = cb(lxb_css_serialize_fffd, 3, ctx);
        }
        else if (cp <= 0x1F || cp == 0x7F) {
            status = lxb_css_serialize_escape_cp(cp, cb, ctx);
        }
        else if (cp == '"' || cp == '\\') {
            status = lxb_css_serialize_escape((lxb_char_t) cp, cb, ctx);
        }
        else {
            status = cb(data + i, n, ctx);
        }

        i += n;
    }

    if (status != LXB_STATUS_OK) {
        return status;
    }

    return cb((const lxb_char_t *) "\"", 1, ctx);
}

lxb_status_t
lxb_css_serialize_identifier(const lxb_char_t *data, size_t length, lexbor_serialize_cb_f cb, void *ctx)
{
    size_t i = 0, n, nth = 0;
    unsigned cp;
    lxb_status_t status = LXB_STATUS_OK;

    DCHECK(data != NULL || length == 0, "CSSOM §2.1's serialize an identifier was given no identifier");

    while (status == LXB_STATUS_OK && i < length) {
        cp = lxb_css_serialize_cp(data, length, i, &n);

        if (cp == 0) {
            status = cb(lxb_css_serialize_fffd, 3, ctx);
        }
        else if (cp <= 0x1F || cp == 0x7F) {
            status = lxb_css_serialize_escape_cp(cp, cb, ctx);
        }
        else if (nth == 0 && cp >= '0' && cp <= '9') {
            status = lxb_css_serialize_escape_cp(cp, cb, ctx);
        }
        else if (nth == 1 && cp >= '0' && cp <= '9' && data[0] == '-') {
            status = lxb_css_serialize_escape_cp(cp, cb, ctx);
        }
        /* "the first character and is a `-`, and there is no second character". */
        else if (nth == 0 && cp == '-' && length == 1) {
            status = lxb_css_serialize_escape('-', cb, ctx);
        }
        else if (cp >= 0x80 || cp == '-' || cp == '_' || (cp >= '0' && cp <= '9')
                 || (cp >= 'A' && cp <= 'Z') || (cp >= 'a' && cp <= 'z'))
        {
            status = cb(data + i, n, ctx);
        }
        else {
            status = lxb_css_serialize_escape((lxb_char_t) cp, cb, ctx);
        }

        i += n;
        nth++;
    }

    return status;
}

lxb_status_t
lxb_css_serialize_url(const lxb_char_t *data, size_t length, lexbor_serialize_cb_f cb, void *ctx)
{
    lxb_status_t status;

    status = cb((const lxb_char_t *) "url(", 4, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    status = lxb_css_serialize_string(data, length, cb, ctx);
    if (status != LXB_STATUS_OK) {
        return status;
    }

    return cb((const lxb_char_t *) ")", 1, ctx);
}

lxb_status_t
lxb_css_serialize_url_token(const lxb_char_t *data, size_t length, lexbor_serialize_cb_f cb, void *ctx)
{
    size_t i = 0, n;
    unsigned cp;
    lxb_status_t status = LXB_STATUS_OK;

    DCHECK(data != NULL || length == 0, "a <url-token>'s value was serialized from no string");

    while (status == LXB_STATUS_OK && i < length) {
        cp = lxb_css_serialize_cp(data, length, i, &n);

        /* §4.3.6: whitespace ends the value, and `"`, `'`, `(` and a non-printable code point make a
           <bad-url-token>; `)` closes it and `\` starts an escape. A space escapes as itself; a newline
           cannot follow `\` in an escape, so the other whitespace escapes as a code point. */
        if (cp == 0) {
            status = cb(lxb_css_serialize_fffd, 3, ctx);
        }
        else if (cp < 0x20 || cp == 0x7F) {
            status = lxb_css_serialize_escape_cp(cp, cb, ctx);
        }
        else if (cp == ' ' || cp == '"' || cp == '\'' || cp == '(' || cp == ')' || cp == '\\') {
            status = lxb_css_serialize_escape((lxb_char_t) cp, cb, ctx);
        }
        else {
            status = cb(data + i, n, ctx);
        }

        i += n;
    }

    return status;
}
