/* The faces' data. See font_data.h.
 *
 * A loaded face, a web font's or one of the machine's, is a pure function of its file's bytes and is made once for them, so two worlds that load one font share it
 * and which world made it shows in nothing. Which faces a document has is the document's own state
 * (core/css/css_font_selector.c), a flow's as every other. A face is kept for the process's life, as the reply its bytes
 * came from is. */
#include <math.h>
#include <string.h>

#include <harfbuzz/hb-ot.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "core/fonts/font_data.h"
#include "core/fonts/harfbuzz_shaper.h"
#include "core/fonts/installed_font.h"
#include "core/layout/layout_job.h"
#include "solver/static_guard.h"

typedef struct {
    char            key[65];
    OpenTypeMetrics metrics;
    hb_font_t      *hb;       /* NULL for a file that holds no usable face */
    unsigned        index;    /* the face's place in its file */
    size_t          base;     /* an instance's face in the table; its own place for a file's face, which alone has a `key` */
    int            *coords;   /* an instance's normalized position, one for each axis of the face */
    unsigned        ncoords;
    bool            pictures; /* asked once, since HarfBuzz keeps the tables it reads for it */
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

const uint8_t *font_data_pictures(FontId f, size_t *len, unsigned *index)
{
    const WebFace *w = font_data_is_installed(f) ? NULL : g_web[web_face(f)->base];

    if (w == NULL || !w->pictures) return NULL;
    *len = w->metrics.len;
    *index = w->index;
    return w->metrics.sfnt;
}

const char *font_data_name(FontId f)
{
    return font_data_is_installed(f) ? installed_font_family((InstalledFont)f) : g_web[web_face(f)->base]->key;
}

/* The place of the face `index` of the file `key`, or g_web_n. */
static size_t web_index(const char *key, unsigned index)
{
    size_t i = 0;

    while (i < g_web_n && (strcmp(g_web[i]->key, key) != 0 || g_web[i]->index != index)) i++;
    return i;
}

static FontId web_id(size_t i) { return g_web[i]->hb != NULL ? (FontId)(INSTALLED_FONT_COUNT + i) : FONT_ID_NONE; }

FontId font_data_web(const char *key)
{
    size_t i = web_index(key, 0);

    return i < g_web_n ? web_id(i) : FONT_ID_NONE;
}

/* A new face at the table's end, zeroed. */
static WebFace *web_push(void)
{
    WebFace *w;

    if (g_web_n == g_web_cap) {
        size_t cap = g_web_cap ? 2 * g_web_cap : 8;
        WebFace **grown = lexbor_realloc(g_web, cap * sizeof *grown);

        CHECK(grown != NULL, "out of memory growing the web fonts' table");
        g_web = grown;
        g_web_cap = cap;
    }
    w = lexbor_calloc(1, sizeof *w);
    CHECK(w != NULL, "out of memory holding a web font");
    w->base = g_web_n;
    return g_web[g_web_n++] = w;
}

/* The face `index` of the file `key`, whose bytes `sfnt[0, len)` stay for the process's life, not in the table yet. */
static FontId web_face_new(const char *key, unsigned index, const uint8_t *sfnt, size_t len)
{
    WebFace *w = web_push();

    CHECK(strlen(key) == sizeof w->key - 1, "a font file's key is no SHA-256");
    strcpy(w->key, key);
    w->index = index;
    if (open_type_metrics_read(&w->metrics, sfnt, len, index)) w->hb = harfbuzz_shaper_font_new(&w->metrics, index);
    w->pictures = w->hb != NULL && hb_ot_color_has_png(hb_font_get_face(w->hb));
    return web_id(g_web_n - 1);
}

FontId font_data_web_add(const char *key, uint8_t *sfnt, size_t len)
{
    size_t i = web_index(key, 0);

    /* Blink's font sanitizer takes a collection's first face too. */
    if (i == g_web_n) return web_face_new(key, 0, sfnt, len);
    lexbor_free(sfnt);
    return web_id(i);
}

/* The machine's font files read so far, whose faces the table holds. */
typedef struct {
    char key[65];
    const uint8_t *sfnt;
    size_t len;
} FontFile;
STATIC_REGISTRY static FontFile *g_files;
STATIC_REGISTRY static size_t g_files_n, g_files_cap;

static const FontFile *file_of(const char *key)
{
    for (size_t i = 0; i < g_files_n; i++)
        if (strcmp(g_files[i].key, key) == 0) return &g_files[i];
    return NULL;
}

bool font_data_file_is_held(const char *key) { return file_of(key) != NULL; }

void font_data_file_hold(const char *key, uint8_t *sfnt, size_t len)
{
    FontFile *f;

    DCHECK(file_of(key) == NULL, "a font file of the machine's was read twice");
    CHECK(strlen(key) == sizeof f->key - 1, "a font file's key is no SHA-256");
    if (g_files_n == g_files_cap) {
        g_files_cap = g_files_cap ? 2 * g_files_cap : 8;
        g_files = lexbor_realloc(g_files, g_files_cap * sizeof *g_files);
        CHECK(g_files != NULL, "out of memory listing the machine's font files");
    }
    f = &g_files[g_files_n++];
    strcpy(f->key, key);
    f->sfnt = sfnt;
    f->len = len;
}

FontId font_data_file_face(const char *key, uint32_t index)
{
    const FontFile *file = file_of(key);
    const unsigned face = index & 0xffff, named = index >> 16;
    size_t i = web_index(key, face);
    hb_variation_t *v;
    FontId f, out;
    hb_face_t *hb;
    unsigned axes;
    float *at;

    DCHECK(file != NULL, "a face was asked of a font file that was not read");
    f = i < g_web_n ? web_id(i) : web_face_new(key, face, file->sfnt, file->len);
    if (f == FONT_ID_NONE || named == 0) return f;
    hb = hb_font_get_face(font_data_harfbuzz(f));
    axes = hb_ot_var_get_axis_count(hb);
    if (named > hb_ot_var_get_named_instance_count(hb) || axes == 0) return f;
    at = lexbor_malloc(axes * sizeof *at);
    v = lexbor_malloc(axes * sizeof *v);
    CHECK(at != NULL && v != NULL, "out of memory placing a named instance");
    hb_ot_var_named_instance_get_design_coords(hb, named - 1, &axes, at);
    for (unsigned k = 0; k < axes; k++) {
        hb_ot_var_axis_info_t axis;
        unsigned one = 1;

        hb_ot_var_get_axis_infos(hb, k, &one, &axis);
        v[k] = (hb_variation_t){ axis.tag, at[k] };
    }
    out = font_data_instance(f, v, axes);
    lexbor_free(at);
    lexbor_free(v);
    return out;
}

/* 'MVAR''s change of a metric at `hb`'s position, which FreeType adds to the face's own. */
static int16_t web_metric(hb_font_t *hb, hb_ot_metrics_tag_t tag, int16_t v)
{
    return (int16_t)(v + (int)lrintf(hb_ot_metrics_get_variation(hb, tag)));
}

FontId font_data_instance(FontId f, const hb_variation_t *v, unsigned n)
{
    const WebFace *face;
    hb_face_t *hb;
    WebFace *w;
    unsigned axes, k;
    size_t base, i;
    int *at;
    bool moved = false;

    if (font_data_is_installed(f)) return f;
    face = web_face(f);
    base = f - INSTALLED_FONT_COUNT;
    DCHECK(face->coords == NULL, "an instance of a variable face was asked for its own instance");
    hb = hb_font_get_face(face->hb);
    axes = hb_ot_var_get_axis_count(hb);
    if (axes == 0) return f;
    at = lexbor_malloc(axes * sizeof *at);
    CHECK(at != NULL, "out of memory placing a variable font's instance");
    hb_ot_var_normalize_variations(hb, v, n, at, axes);
    for (k = 0; k < axes; k++) moved |= at[k] != 0;
    for (i = base + 1; moved && i < g_web_n; i++)
        if (g_web[i]->base == base && memcmp(g_web[i]->coords, at, axes * sizeof *at) == 0) break;
    if (!moved || i < g_web_n) {
        lexbor_free(at);
        return moved ? web_id(i) : f;
    }
    w = web_push();
    face = g_web[base];
    w->base = base;
    w->coords = at;
    w->ncoords = axes;
    w->metrics = face->metrics;
    w->hb = hb_font_create(hb);
    hb_font_set_var_coords_normalized(w->hb, at, axes);
    hb_font_make_immutable(w->hb);
    w->metrics.hhea_ascender = web_metric(w->hb, HB_OT_METRICS_TAG_HORIZONTAL_ASCENDER, face->metrics.hhea_ascender);
    w->metrics.hhea_descender = web_metric(w->hb, HB_OT_METRICS_TAG_HORIZONTAL_DESCENDER, face->metrics.hhea_descender);
    w->metrics.hhea_line_gap = web_metric(w->hb, HB_OT_METRICS_TAG_HORIZONTAL_LINE_GAP, face->metrics.hhea_line_gap);
    w->metrics.os2_typo_ascender = web_metric(w->hb, HB_OT_METRICS_TAG_HORIZONTAL_ASCENDER, face->metrics.os2_typo_ascender);
    w->metrics.os2_typo_descender = web_metric(w->hb, HB_OT_METRICS_TAG_HORIZONTAL_DESCENDER, face->metrics.os2_typo_descender);
    w->metrics.os2_typo_line_gap = web_metric(w->hb, HB_OT_METRICS_TAG_HORIZONTAL_LINE_GAP, face->metrics.os2_typo_line_gap);
    return web_id(g_web_n - 1);
}

unsigned font_data_advance_width(FontId f, uint16_t glyph)
{
    hb_position_t units;
    LayoutJobCommit commit;

    if (font_data_is_installed(f) || web_face(f)->coords == NULL)
        return open_type_metrics_advance_width(font_data_metrics(f), glyph);
    /* HarfBuzz keeps a face's tables as it first reads them, which outlive a layout job. */
    layout_job_commit_begin(&commit, NULL, NULL);
    units = hb_font_get_glyph_h_advance(web_face(f)->hb, glyph);
    layout_job_commit_end(&commit);
    return units > 0 ? (unsigned)units : 0;
}
