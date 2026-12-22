/* The faces' data. See font_data.h.
 *
 * A web face is a pure function of its file's bytes and is made once for them, so two worlds that load one font share it
 * and which world made it shows in nothing. Which faces a document has is the document's own state
 * (core/css/css_font_selector.c), a flow's as every other. A face is kept for the process's life, as the reply its bytes
 * came from is. */
#include <string.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "core/fonts/font_data.h"
#include "core/fonts/harfbuzz_shaper.h"
#include "core/fonts/installed_font.h"
#include "solver/static_guard.h"

typedef struct {
    char            key[65];
    uint8_t        *sfnt;
    OpenTypeMetrics metrics;
    hb_font_t      *hb;       /* NULL for a file that holds no usable face */
} WebFace;

/* Interned by their bytes, immutable once made. A leak between worlds would show in the `webfont` document, whose arms
   load different fonts. */
STATIC_REGISTRY static WebFace **g_web;
STATIC_REGISTRY static size_t g_web_n, g_web_cap;

static const WebFace *web_face(FontId f)
{
    DCHECKF(f >= INSTALLED_FONT_COUNT && f - INSTALLED_FONT_COUNT < g_web_n && g_web[f - INSTALLED_FONT_COUNT]->hb != NULL,
            "face %u is no face: neither installed nor a web font's that was made", (unsigned)f);
    return g_web[f - INSTALLED_FONT_COUNT];
}

bool font_data_is_installed(FontId f) { return f < INSTALLED_FONT_COUNT; }

const OpenTypeMetrics *font_data_metrics(FontId f)
{
    return font_data_is_installed(f) ? installed_font_metrics((InstalledFont)f) : &web_face(f)->metrics;
}

hb_font_t *font_data_harfbuzz(FontId f)
{
    return font_data_is_installed(f) ? harfbuzz_shaper_installed_font((InstalledFont)f) : web_face(f)->hb;
}

const char *font_data_name(FontId f)
{
    return font_data_is_installed(f) ? installed_font_family((InstalledFont)f) : web_face(f)->key;
}

static size_t web_index(const char *key)
{
    size_t i = 0;

    while (i < g_web_n && strcmp(g_web[i]->key, key) != 0) i++;
    return i;
}

static FontId web_id(size_t i) { return g_web[i]->hb != NULL ? (FontId)(INSTALLED_FONT_COUNT + i) : FONT_ID_NONE; }

FontId font_data_web(const char *key)
{
    size_t i = web_index(key);

    return i < g_web_n ? web_id(i) : FONT_ID_NONE;
}

FontId font_data_web_add(const char *key, uint8_t *sfnt, size_t len)
{
    size_t i = web_index(key);
    WebFace *w;

    if (i < g_web_n) {
        lexbor_free(sfnt);
        return web_id(i);
    }
    if (g_web_n == g_web_cap) {
        size_t cap = g_web_cap ? 2 * g_web_cap : 8;
        WebFace **grown = lexbor_realloc(g_web, cap * sizeof *grown);

        CHECK(grown != NULL, "out of memory growing the web fonts' table");
        g_web = grown;
        g_web_cap = cap;
    }
    w = lexbor_calloc(1, sizeof *w);
    CHECK(w != NULL && strlen(key) < sizeof w->key, "out of memory holding a web font, or its key is no SHA-256");
    strcpy(w->key, key);
    w->sfnt = sfnt;
    /* Blink's font sanitizer takes a collection's first face too. */
    if (open_type_metrics_read(&w->metrics, sfnt, len, 0)) w->hb = harfbuzz_shaper_font_new(&w->metrics, 0);
    g_web[g_web_n++] = w;
    return web_id(g_web_n - 1);
}
