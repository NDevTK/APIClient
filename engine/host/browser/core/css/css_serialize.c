/* CSSOM §2.1's common serializing idioms as owned C strings, over lexbor's (lexbor/css/serialize.h). */
#include <stddef.h>
#include <string.h>

#include "check.h"
#include "core/css/css_serialize.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include <lexbor/css/serialize.h>

typedef struct { char *s; size_t len, cap; } SBuf;

static lxb_status_t sbuf_cb(const lxb_char_t *data, size_t n, void *ctx)
{
    SBuf *b = ctx;

    if (b->len + n + 1 > b->cap) {
        size_t cap = b->cap ? b->cap * 2 : 32;
        char *grown;

        while (cap < b->len + n + 1) cap *= 2;
        grown = lexbor_realloc(b->s, cap);
        CHECK(grown != NULL, "cssom: OOM serializing a CSS string, identifier or URL");
        b->s = grown;
        b->cap = cap;
    }
    memcpy(b->s + b->len, data, n);
    b->len += n;
    b->s[b->len] = '\0';
    return LXB_STATUS_OK;
}

typedef lxb_status_t (*CssSerializeFn)(const lxb_char_t *, size_t, lexbor_serialize_cb_f, void *);

static char *css_serialize_with(CssSerializeFn fn, const char *s, size_t len)
{
    SBuf b = { NULL, 0, 0 };

    DCHECK(s != NULL, "CSSOM §2.1's serializer was given no string — an empty one is a value, an absent one "
                      "is a caller that has not decided what it is serializing");
    CHECK(fn((const lxb_char_t *)s, len, sbuf_cb, &b) == LXB_STATUS_OK,
          "cssom: lexbor's §2.1 serializer failed with a writer that cannot");
    /* The empty identifier serializes to the empty string, for which the writer was never called. */
    if (b.s == NULL) (void)sbuf_cb((const lxb_char_t *)"", 0, &b);
    return b.s;
}

char *css_serialize_string(const char *s, size_t len)
{
    return css_serialize_with(lxb_css_serialize_string, s, len);
}

char *css_serialize_identifier(const char *s, size_t len)
{
    return css_serialize_with(lxb_css_serialize_identifier, s, len);
}

char *css_serialize_url(const char *s, size_t len)
{
    return css_serialize_with(lxb_css_serialize_url, s, len);
}
