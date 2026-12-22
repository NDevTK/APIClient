/* A loaded font file's format and decode. See font_container.h. */
#include <stdbool.h>
#include <string.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "core/fonts/font_container.h"
#include "core/fonts/woff2_decoder.h"
#include "core/fonts/woff_decoder.h"

struct FontContainer {
    const uint8_t *v;
    size_t         len;
    WoffDecoder   *woff;
    Woff2Decoder  *woff2;
    bool           bare, taken;
};

static bool fc_is(const uint8_t *v, size_t len, const char *signature)
{
    return len >= 4 && memcmp(v, signature, 4) == 0;
}

FontContainer *font_container_new(const uint8_t *v, size_t len)
{
    FontContainer *c = lexbor_calloc(1, sizeof *c);

    CHECK(c != NULL, "out of memory decoding a font file");
    DCHECK(v != NULL || len == 0, "a font file was decoded from no bytes");
    c->v = v;
    c->len = len;
    if (fc_is(v, len, "wOF2")) c->woff2 = woff2_decoder_new(v, len);
    else if (fc_is(v, len, "wOFF")) c->woff = woff_decoder_new(v, len);
    else c->bare = fc_is(v, len, "\0\1\0\0") || fc_is(v, len, "OTTO") || fc_is(v, len, "true") || fc_is(v, len, "ttcf");
    return c;
}

void font_container_free(FontContainer *c)
{
    if (c == NULL) return;
    woff_decoder_free(c->woff);
    woff2_decoder_free(c->woff2);
    lexbor_free(c);
}

FontContainerStatus font_container_step(FontContainer *c, size_t work)
{
    DCHECK(c != NULL && work > 0, "a font file's decode was stepped with no work to do");
    if (c->woff2 != NULL) return woff2_decoder_step(c->woff2, work);
    if (c->woff != NULL) return woff_decoder_step(c->woff, work);
    return c->bare ? FONT_CONTAINER_DECODED : FONT_CONTAINER_INVALID;
}

uint8_t *font_container_take(FontContainer *c, size_t *len)
{
    uint8_t *v;

    DCHECK(c != NULL && !c->taken, "a font file's OpenType bytes were taken twice");
    c->taken = true;
    if (c->woff2 != NULL) return woff2_decoder_take(c->woff2, len);
    if (c->woff != NULL) return woff_decoder_take(c->woff, len);
    DCHECK(c->bare, "a file that is no font was taken as one");
    v = lexbor_malloc(c->len);
    CHECK(v != NULL, "out of memory holding a font");
    memcpy(v, c->v, c->len);
    *len = c->len;
    return v;
}
