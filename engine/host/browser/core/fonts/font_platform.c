/* See font_platform.h. */
#if defined(__EMSCRIPTEN__)
#include <emscripten.h>
#endif
#include <limits.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "core/css/css_code_point.h"
#include "core/fonts/font_platform.h"
#include "core/fonts/installed_font.h"
#include "core/fonts/locale_to_script_mapping.h"
#include "solver/env_record.h"
#include "solver/static_guard.h"

/* ---- the compiled-in fonts ------------------------------------------------------------------------------------ */

/* What fontconfig answers for a name that no compiled-in family has, with those families alone: its own aliases and Skia's
   equivalence classes (IsMetricCompatibleReplacement), and the three names Skia takes any answer for (IsFallbackFontAllowed).
   Named residual. Not covered: `Courier New`, whose metric-compatible Liberation Mono is not compiled in. Next diff builds: that
   face. Absence shows as: a `"Courier New", monospace` run at DejaVu Sans Mono's advances where Chrome measures Liberation
   Mono's. */
static const struct { const char *name; InstalledFont face; } FP_ALIAS[] = {
    { "times new roman", INSTALLED_FONT_LIBERATION_SERIF }, { "times", INSTALLED_FONT_LIBERATION_SERIF },
    { "arial", INSTALLED_FONT_LIBERATION_SANS },            { "helvetica", INSTALLED_FONT_LIBERATION_SANS },
    { "monospace", INSTALLED_FONT_DEJAVU_SANS_MONO },       { "sans", INSTALLED_FONT_DEJAVU_SANS },
    { "serif", INSTALLED_FONT_LIBERATION_SERIF },
};

/* The order character fallback asks the families in, apart from the Noto Sans CJK region: the broadest repertoire first. */
static const InstalledFont FP_FALLBACK_ORDER[] = {
    INSTALLED_FONT_DEJAVU_SANS, INSTALLED_FONT_LIBERATION_SERIF, INSTALLED_FONT_LIBERATION_SANS, INSTALLED_FONT_DEJAVU_SANS_MONO,
};

/* A CSS weight on fontconfig's FC_WEIGHT scale: Skia's fcpattern_from_skfontstyle maps it piecewise-linearly through this table
   in float arithmetic and truncates to int. */
static int fp_fc_weight(double css)
{
    static const struct { float css, fc; } R[] = {
        { 100, 0 },   { 200, 40 },  { 300, 50 },  { 350, 55 },  { 380, 75 },  { 400, 80 },
        { 500, 100 }, { 600, 180 }, { 700, 200 }, { 800, 205 }, { 900, 210 }, { 1000, 215 },
    };
    float v = (float)css;
    size_t i;

    if (v < R[0].css) return (int)R[0].fc;
    for (i = 0; i + 1 < sizeof R / sizeof R[0]; i++)
        if (v < R[i + 1].css)
            return (int)(R[i].fc + (v - R[i].css) * (R[i + 1].fc - R[i].fc) / (R[i + 1].css - R[i].css));
    return (int)R[sizeof R / sizeof R[0] - 1].fc;
}

/* The face of `family`'s family (any of its faces names it) nearest `want`: of those slanted as asked, or of all where the family
   has none, the nearest on fontconfig's scale, the heavier of two equidistant faces. The rule is measured over families of a 400
   and a 700 face, which every compiled-in family is (asserted): Chrome 155.0.8059.84 draws their regular face through weight 549
   and their bold one from 550. None has a condensed or an expanded face. */
static InstalledFont fp_family_face(InstalledFont family, FontPlatformStyle want)
{
    bool slanted = false;
    const char *name = installed_font_family(family);
    InstalledFont best = INSTALLED_FONT_COUNT;
    int asked = fp_fc_weight(want.weight), best_d = INT_MAX, f;

    for (f = 0; want.slant != FONT_SLANT_UPRIGHT && !slanted && f < INSTALLED_FONT_COUNT; f++)
        slanted = installed_font_italic((InstalledFont)f) && strcmp(installed_font_family((InstalledFont)f), name) == 0;
    for (f = 0; f < INSTALLED_FONT_COUNT; f++) {
        unsigned w = installed_font_weight((InstalledFont)f);
        int d;

        if (strcmp(installed_font_family((InstalledFont)f), name) != 0 || installed_font_italic((InstalledFont)f) != slanted)
            continue;
        DCHECKF(w == 400 || w == 700, "installed font %s has weight %u, outside the 400 and 700 faces Chrome's weight selection "
                "was measured over; measure the new face's family before installing it",
                installed_font_full_name((InstalledFont)f), w);
        d = abs(asked - fp_fc_weight(w));
        if (d < best_d || (d == best_d && w > installed_font_weight(best))) { best = (InstalledFont)f; best_d = d; }
    }
    DCHECK(best != INSTALLED_FONT_COUNT, "an installed face's own family holds no face");
    return best;
}

static FontPlatformFace fp_installed(InstalledFont f)
{
    return (FontPlatformFace){ f, { (int)installed_font_weight(f), FONT_WIDTH_NORMAL,
                                    installed_font_italic(f) ? FONT_SLANT_ITALIC : FONT_SLANT_UPRIGHT } };
}

/* Unicode's case folding (CaseFolding.txt, status C and F) for the non-ASCII code points whose folding is ASCII. §5.1 "Localized
   name matching" matches by "Default Caseless Matching" "without normalizing the strings involved", and every compiled-in name is
   ASCII, so these rows and the ASCII letters are all that can match one. */
static const struct { uint32_t cp; const char *fold; } FP_FOLD_TO_ASCII[] = {
    { 0x00DF, "ss" }, { 0x017F, "s" }, { 0x1E9E, "ss" }, { 0x212A, "k" },
    { 0xFB00, "ff" }, { 0xFB01, "fi" }, { 0xFB02, "fl" }, { 0xFB03, "ffi" }, { 0xFB04, "ffl" },
    { 0xFB05, "st" }, { 0xFB06, "st" }, { 0x1DF95, "ss" },
};

/* `name`'s full case folding into `out` (NUL-terminated, `cap` bytes), false for one that is no compiled-in name: a code point
   that does not fold to ASCII, or more than the longest of them. */
static bool fp_fold(const char *name, char *out, size_t cap)
{
    const char *p = name, *end = name + strlen(name);
    size_t n = 0;

    while (p < end) {
        size_t len = 0, i;
        uint32_t cp = css_cp_at(p, end, &len);
        const char *fold = NULL;
        char one[2] = { 0, 0 };

        p += len;
        if (cp < 0x80) {
            one[0] = (char)(cp >= 'A' && cp <= 'Z' ? cp - 'A' + 'a' : cp);
            fold = one;
        } else {
            for (i = 0; i < sizeof(FP_FOLD_TO_ASCII) / sizeof(FP_FOLD_TO_ASCII[0]); i++)
                if (FP_FOLD_TO_ASCII[i].cp == cp) fold = FP_FOLD_TO_ASCII[i].fold;
            if (fold == NULL) return false;
        }
        if (n + strlen(fold) + 1 > cap) return false;
        memcpy(out + n, fold, strlen(fold));
        n += strlen(fold);
    }
    out[n] = '\0';
    return true;
}

/* Whether `folded` is the ASCII name `installed`, folded. */
static bool fp_is_name(const char *installed, const char *folded)
{
    size_t i;

    for (i = 0; installed[i] != '\0'; i++) {
        const char c = installed[i];

        DCHECKF((unsigned char)c < 0x80, "the installed name `%s` is not ASCII, which §5.1's match here assumes", installed);
        if ((c >= 'A' && c <= 'Z' ? c - 'A' + 'a' : c) != folded[i]) return false;
    }
    return folded[i] == '\0';
}

static bool fp_installed_match(const char *name, FontPlatformStyle want, FontPlatformFace *out)
{
    char folded[64];
    InstalledFont family = INSTALLED_FONT_COUNT;

    if (!fp_fold(name, folded, sizeof folded)) return false;
    for (int f = 0; f < INSTALLED_FONT_COUNT && family == INSTALLED_FONT_COUNT; f++)
        if (fp_is_name(installed_font_family((InstalledFont)f), folded)) family = (InstalledFont)f;
    for (size_t i = 0; i < sizeof FP_ALIAS / sizeof FP_ALIAS[0] && family == INSTALLED_FONT_COUNT; i++)
        if (strcmp(folded, FP_ALIAS[i].name) == 0) family = FP_ALIAS[i].face;
    if (family == INSTALLED_FONT_COUNT) return false;
    *out = fp_installed(fp_family_face(family, want));
    return true;
}

/* The Noto Sans CJK region of content in `locale`, first for a language of its script and the Japanese one last for any other,
   as Chrome 155.0.8059.84 draws each script under each `lang` with that collection as its only face for them. The Hong Kong
   region is reached by its name alone. */
static bool fp_cjk_region(const char *locale, InstalledFont *out)
{
    switch (locale_to_script_code_for_font_selection(locale, strlen(locale))) {
    case USCRIPT_KATAKANA_OR_HIRAGANA: *out = INSTALLED_FONT_NOTO_SANS_CJK_JP; return true;
    case USCRIPT_HANGUL:               *out = INSTALLED_FONT_NOTO_SANS_CJK_KR; return true;
    case USCRIPT_SIMPLIFIED_HAN:       *out = INSTALLED_FONT_NOTO_SANS_CJK_SC; return true;
    case USCRIPT_TRADITIONAL_HAN:      *out = INSTALLED_FONT_NOTO_SANS_CJK_TC; return true;
    default:                           *out = INSTALLED_FONT_NOTO_SANS_CJK_JP; return false;
    }
}

static bool fp_installed_fallback(uint32_t cp, const char *locale, FontPlatformFace *out)
{
    InstalledFont cjk, f = INSTALLED_FONT_COUNT;
    const bool first = fp_cjk_region(locale, &cjk);

    if (first && open_type_metrics_covers(installed_font_metrics(cjk), cp)) f = cjk;
    for (size_t i = 0; i < sizeof FP_FALLBACK_ORDER / sizeof FP_FALLBACK_ORDER[0] && f == INSTALLED_FONT_COUNT; i++)
        if (open_type_metrics_covers(installed_font_metrics(FP_FALLBACK_ORDER[i]), cp)) f = FP_FALLBACK_ORDER[i];
    if (f == INSTALLED_FONT_COUNT && open_type_metrics_covers(installed_font_metrics(cjk), cp)) f = cjk;
    if (f == INSTALLED_FONT_COUNT) return false;
    *out = fp_installed(f);
    return true;
}

static bool fp_installed_unique(const char *name, FontId *out)
{
    char folded[64];

    if (!fp_fold(name, folded, sizeof folded)) return false;
    for (int f = 0; f < INSTALLED_FONT_COUNT; f++)
        if (fp_is_name(installed_font_full_name((InstalledFont)f), folded)) { *out = (FontId)f; return true; }
    return false;
}

/* ---- the machine's -------------------------------------------------------------------------------------------- */

typedef enum { FP_ASK_FAMILY = 0, FP_ASK_CHARACTER, FP_ASK_UNIQUE } FpAsk;

/* A question: its kind, the style's weight, width and slant, and the character, each four bytes, little end first, and the
   family, the locale or the face's name. */
#define FP_QUESTION_HEAD 20

typedef struct {
    uint8_t *question;
    size_t n;
    bool has;
    FontPlatformFace face;
} FpAnswer;

/* The answers so far, by an open table of their questions. An answer depends on the visit's one table alone, so every world reads
   the same and which asked first shows in nothing; a leak would show as one page's text in two faces. */
STATIC_REGISTRY static FpAnswer *g_answers;
STATIC_REGISTRY static size_t g_answers_n, g_answers_cap;

#if defined(__EMSCRIPTEN__)
/* The shipped engine's store: two imports the native host answers in place (host/engine/src/imports.rs). A JavaScript realm states
   no table, so it is never asked. */
EM_JS(void, font_js_ask, (const uint8_t *q, size_t n, uint8_t *reply), { throw new Error("@E this realm has no fonts to ask"); });
EM_JS(void, font_js_read, (const uint8_t *key, uint8_t *to, size_t len), { throw new Error("@E this realm has no fonts to read"); });

static const FontPlatformStore FP_IMPORTS = { font_js_ask, font_js_read };
static const FontPlatformStore *g_store = &FP_IMPORTS;
#else
static const FontPlatformStore *g_store;
#endif

void font_platform_set_store(const FontPlatformStore *store)
{
    g_store = store;
}

/* Whether the environment states a table of the machine's, which the running path then rests on. */
static bool fp_is_machine(void)
{
    if (strcmp(env_record_answer(ENV_FONT_TABLE, 0), ENV_FONT_TABLE_BUILT_IN) == 0) return false;
    env_record_note_read(ENV_FONT_TABLE);
    CHECK(g_store != NULL, "the environment states a font table and the host installed nothing to ask it of");
    return true;
}

static size_t fp_slot(const FpAnswer *v, size_t cap, const uint8_t *q, size_t n)
{
    uint64_t h = 14695981039346656037u;

    for (size_t i = 0; i < n; i++) h = (h ^ q[i]) * 1099511628211u;
    for (size_t i = h & (cap - 1);; i = (i + 1) & (cap - 1))
        if (v[i].question == NULL || (v[i].n == n && memcmp(v[i].question, q, n) == 0)) return i;
}

static void fp_grow(void)
{
    const size_t cap = g_answers_cap ? g_answers_cap * 2 : 64;
    FpAnswer *v = lexbor_calloc(cap, sizeof *v);

    CHECK(v != NULL, "out of memory holding the machine's fonts' answers");
    for (size_t i = 0; i < g_answers_cap; i++)
        if (g_answers[i].question != NULL) v[fp_slot(v, cap, g_answers[i].question, g_answers[i].n)] = g_answers[i];
    lexbor_free(g_answers);
    g_answers = v;
    g_answers_cap = cap;
}

static void fp_put32(uint8_t *p, uint32_t v)
{
    for (int i = 0; i < 4; i++) p[i] = (uint8_t)(v >> (8 * i));
}

static uint32_t fp_get32(const uint8_t *p)
{
    return (uint32_t)p[0] | (uint32_t)p[1] << 8 | (uint32_t)p[2] << 16 | (uint32_t)p[3] << 24;
}

/* The face of a reply that has one: its file's key and length, the face's index in it, and its weight, width and slant.
   The file is read where no reply before named it. */
static bool fp_reply_face(const uint8_t r[FONT_REPLY_BYTES], FontPlatformFace *out)
{
    const uint8_t *p = r + 1 + FONT_KEY_BYTES;
    const uint64_t len = fp_get32(p) | (uint64_t)fp_get32(p + 4) << 32;
    char key[FONT_KEY_BYTES + 1];

    memcpy(key, r + 1, FONT_KEY_BYTES);
    key[FONT_KEY_BYTES] = '\0';
    CHECK(len > 0 && len <= SIZE_MAX, "the machine's fonts named an empty file");
    if (!font_data_file_is_held(key)) {
        uint8_t *sfnt = lexbor_malloc((size_t)len);

        CHECK(sfnt != NULL, "out of memory reading a font of the machine's");
        g_store->read(r + 1, sfnt, (size_t)len);
        font_data_file_hold(key, sfnt, (size_t)len);
    }
    out->id = font_data_file_face(key, fp_get32(p + 8));
    out->style = (FontPlatformStyle){ (int)fp_get32(p + 12), (int)fp_get32(p + 16), (FontSlant)fp_get32(p + 20) };
    CHECK(out->style.weight >= 1 && out->style.weight <= 1000 && out->style.width >= 1 && out->style.width <= 9 &&
              out->style.slant <= FONT_SLANT_OBLIQUE, "the machine's fonts answered with a style that is none");
    /* A file that holds no face text can be laid out with is no answer. */
    return out->id != FONT_ID_NONE;
}

/* The answer of the machine's fonts to the `n` bytes of question `q`, or, where the zone has lost them, of the compiled-in ones. */
static bool fp_answer(const uint8_t *q, size_t n, FpAsk kind, FontPlatformStyle style, uint32_t cp, const char *name,
                      FontPlatformFace *out)
{
    uint8_t reply[FONT_REPLY_BYTES];

    g_store->ask(q, n, reply);
    switch ((FontReply)reply[0]) {
    case FONT_REPLY_NONE: return false;
    case FONT_REPLY_FACE: return fp_reply_face(reply, out);
    case FONT_REPLY_GONE:
        if (env_record_latest(ENV_FONT_TABLE) == 0) env_record_adopt("font-table", 1, ENV_FONT_TABLE_BUILT_IN);
        switch (kind) {
        case FP_ASK_FAMILY: return fp_installed_match(name, style, out);
        case FP_ASK_CHARACTER: return fp_installed_fallback(cp, name, out);
        case FP_ASK_UNIQUE: return fp_installed_unique(name, &out->id);
        }
    }
    CHECK_FAIL("the machine's fonts answered with no reply there is");
}

static bool fp_machine_ask(FpAsk kind, FontPlatformStyle style, uint32_t cp, const char *name, FontPlatformFace *out)
{
    const size_t n = FP_QUESTION_HEAD + strlen(name);
    uint8_t *q = lexbor_malloc(n);
    FpAnswer *a;

    CHECK(q != NULL, "out of memory asking the machine for a font");
    fp_put32(q, kind);
    fp_put32(q + 4, (uint32_t)style.weight);
    fp_put32(q + 8, (uint32_t)style.width);
    fp_put32(q + 12, style.slant);
    fp_put32(q + 16, cp);
    memcpy(q + FP_QUESTION_HEAD, name, strlen(name));
    if (2 * (g_answers_n + 1) > g_answers_cap) fp_grow();
    a = &g_answers[fp_slot(g_answers, g_answers_cap, q, n)];
    if (a->question != NULL) {
        lexbor_free(q);
    } else {
        FontPlatformFace face = { FONT_ID_NONE, { 0, 0, FONT_SLANT_UPRIGHT } };
        const bool has = fp_answer(q, n, kind, style, cp, name, &face);

        *a = (FpAnswer){ q, n, has, face };
        g_answers_n++;
    }
    if (a->has) *out = a->face;
    return a->has;
}

/* ---- the three questions -------------------------------------------------------------------------------------- */

bool font_platform_match(const char *name, FontPlatformStyle want, FontPlatformFace *out)
{
    DCHECK(name != NULL && out != NULL, "a family was asked of the platform by no name");
    DCHECKF(want.weight >= 1 && want.weight <= 1000 && want.width >= 1 && want.width <= 9,
            "a family was asked of the platform at a weight of %d and a width of %d", want.weight, want.width);
    return fp_is_machine() ? fp_machine_ask(FP_ASK_FAMILY, want, 0, name, out) : fp_installed_match(name, want, out);
}

bool font_platform_fallback(uint32_t cp, const char *locale, FontPlatformFace *out)
{
    static const FontPlatformStyle ANY = { 400, FONT_WIDTH_NORMAL, FONT_SLANT_UPRIGHT };

    DCHECK(locale != NULL && out != NULL, "a character's font was asked of the platform for no locale");
    return fp_is_machine() ? fp_machine_ask(FP_ASK_CHARACTER, ANY, cp, locale, out) : fp_installed_fallback(cp, locale, out);
}

bool font_platform_unique(const char *name, FontId *out)
{
    static const FontPlatformStyle ANY = { 400, FONT_WIDTH_NORMAL, FONT_SLANT_UPRIGHT };
    FontPlatformFace face;

    DCHECK(name != NULL && out != NULL, "a face was asked of the platform by no name");
    if (!fp_is_machine()) return fp_installed_unique(name, out);
    if (!fp_machine_ask(FP_ASK_UNIQUE, ANY, 0, name, &face)) return false;
    *out = face.id;
    return true;
}

/* Named residual. Not covered: the desktop's own choice (GTK's `gtk-font-name`, KDE's), which Chrome reads. Next diff builds: it
   as a line of the environment. Absence shows as: `system-ui` in DejaVu Sans on a desktop set to Cantarell. */
const char *font_platform_system_family(void) { return "sans"; }
