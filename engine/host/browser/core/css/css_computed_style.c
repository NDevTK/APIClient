/* One element's computed values — see core/css/css_computed_style.h. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_style.h"
#include "core/css/css_property_id.h"
#include "core/layout/layout_job.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* The values are packed in id order, one per id whose bit `held` sets: layout asks an element for the few dozen
   properties it lays out, so a slot per id (css-cascade-5 §4.4 gives every property a computed value) would be
   mostly empty in every record a job holds. `deriving` marks an id asked and not yet answered, which holds no
   value. A value's slot is the count of held ids below its own. */
#define CCS_WORDS (((unsigned)CSS_PROPERTY_COUNT + 63u) / 64u)

/* A custom property's name and computed value, held by every record that inherits it. */
typedef struct {
    unsigned refs;
    bool     valid;       /* false is the guaranteed-invalid value */
    uint64_t hash;        /* of the name */
    size_t   value_at;    /* where in `text` the value begins; the name begins it */
    char     text[];
} CcsCustom;

struct CssComputedStyle {
    CcsCustom        **custom;   /* an open-addressed table of `ncustom` in `custom_cap` slots, a power of two; owned */
    size_t             ncustom, custom_cap;
    lxb_dom_element_t *el;
    uint64_t           held[CCS_WORDS];
    uint64_t           deriving[CCS_WORDS];
    CssComputedValue  *value;   /* `n` values in id order, room for `cap`, owned */
    unsigned           n, cap;
    FontId             first_font;       /* css-fonts-4 §5.2's first available font, where `first_font_held` */
    bool               first_font_held;
    bool               unscaled;         /* css_computed_style_unscaled */
};

STATIC_INSTRUMENT static long long g_asks;
STATIC_INSTRUMENT static long long g_served;
STATIC_INSTRUMENT static long long g_derived;

static bool ccs_bit(const uint64_t *w, unsigned id)
{
    return (w[id >> 6] >> (id & 63u)) & 1u;
}

static unsigned ccs_slot(const CssComputedStyle *s, unsigned id)
{
    unsigned k, r = 0;

    for (k = 0; k < (id >> 6); k++) r += (unsigned)__builtin_popcountll(s->held[k]);
    return r + (unsigned)__builtin_popcountll(s->held[id >> 6] & ((UINT64_C(1) << (id & 63u)) - 1u));
}

CssComputedStyle *css_computed_style_create(lxb_dom_element_t *el)
{
    CssComputedStyle *s;

    DCHECK(el != NULL, "a computed style record was created for no element");
    s = lexbor_calloc(1, sizeof *s);
    CHECK(s != NULL, "css-computed-style-oom: an element's computed style record could not be allocated");
    s->el = el;
    return s;
}

/* Releases what a value of `shape` owns. */
static void ccs_value_release(CssComputedShape shape, CssComputedValue *v)
{
    switch (shape) {
    case CSS_COMPUTED_SHAPE_TEXT:               free(v->text); break;
    case CSS_COMPUTED_SHAPE_GRID_LINE:          css_grid_line_free(&v->grid_line); break;
    case CSS_COMPUTED_SHAPE_TRANSFORM_FUNCTION: free(v->transform_function); break;
    case CSS_COMPUTED_SHAPE_ORIGIN:             free(v->origin); break;
    case CSS_COMPUTED_SHAPE_TRANSFORM_LIST:
        if (v->transform_list != NULL) css_transform_list_free(v->transform_list);
        free(v->transform_list);
        break;
    default:
        break;   /* a value the union holds whole */
    }
}

void css_computed_style_free(CssComputedStyle *s)
{
    unsigned i, k = 0;

    DCHECK(s != NULL, "a computed style record was freed through nothing");
    for (i = 0; i < CSS_PROPERTY_COUNT; i++) {
        DCHECKF(!ccs_bit(s->deriving, i),
                "`%s` was being derived when its element's computed style record was released — the record "
                "goes with its job, and an ask's derivation answers inside the hold that asked it",
                css_property_name((CssPropertyId)i));
        if (!ccs_bit(s->held, i)) continue;
        ccs_value_release(css_property_shape((CssPropertyId)i), &s->value[k]);
        k++;
    }
    DCHECKF(k == s->n, "a computed style record holds %u values against %u held ids", s->n, k);
    for (size_t i2 = 0; i2 < s->custom_cap; i2++)
        if (s->custom[i2] != NULL && --s->custom[i2]->refs == 0) free(s->custom[i2]);
    free(s->custom);
    free(s->value);
    free(s);
}

static uint64_t ccs_hash(const char *name)
{
    uint64_t h = 0xcbf29ce484222325u;

    for (; *name != '\0'; name++) h = (h ^ (unsigned char)*name) * 0x100000001b3u;
    return h;
}

/* The slot of `name` in `s`'s table, or the empty one it would take. */
static CcsCustom **ccs_custom_slot(const CssComputedStyle *s, uint64_t hash, const char *name)
{
    size_t i = (size_t)hash & (s->custom_cap - 1);

    while (s->custom[i] != NULL && !(s->custom[i]->hash == hash && strcmp(s->custom[i]->text, name) == 0))
        i = (i + 1) & (s->custom_cap - 1);
    return &s->custom[i];
}

bool css_computed_style_custom(lxb_dom_element_t *el, const char *name, const char **text)
{
    const CssComputedStyle *s = css_cascade_pass_style(el);
    const CcsCustom *c;

    DCHECK(s != NULL, "a custom property was asked outside a computed style hold, so no record could hold it");
    if (s->custom_cap == 0) return false;
    c = *ccs_custom_slot(s, ccs_hash(name), name);
    if (c == NULL) return false;
    *text = c->valid ? c->text + c->value_at : NULL;
    return true;
}

bool css_computed_style_first_font(lxb_dom_element_t *el, FontId *out)
{
    const CssComputedStyle *s = css_cascade_pass_style(el);

    if (s->first_font_held) *out = s->first_font;
    return s->first_font_held;
}

void css_computed_style_first_font_answer(lxb_dom_element_t *el, FontId font)
{
    CssComputedStyle *s = css_cascade_pass_style(el);

    s->first_font = font;
    s->first_font_held = true;
}

bool css_computed_style_unscaled(lxb_dom_element_t *el)
{
    return css_cascade_pass_style(el)->unscaled;
}

void css_computed_style_set_unscaled(lxb_dom_element_t *el, bool on)
{
    CssComputedStyle *s = css_cascade_pass_style(el);

    DCHECK(s->unscaled != on, "an element's unscaled derivation began inside itself, or ended twice");
    s->unscaled = on;
}

void css_computed_value_free(CssPropertyId id, CssComputedValue *v)
{
    ccs_value_release(css_property_shape(id), v);
}

static void ccs_custom_hold(CssComputedStyle *s, CcsCustom *c)
{
    CcsCustom **slot;

    if (2 * (s->ncustom + 1) > s->custom_cap) {
        CcsCustom **old = s->custom;
        size_t cap = s->custom_cap, i;

        s->custom_cap = cap != 0 ? 2 * cap : 8;
        s->custom = lexbor_calloc(s->custom_cap, sizeof *s->custom);
        CHECK(s->custom != NULL, "css-computed-style-oom: an element's custom properties could not grow");
        for (i = 0; i < cap; i++)
            if (old[i] != NULL) *ccs_custom_slot(s, old[i]->hash, old[i]->text) = old[i];
        free(old);
    }
    slot = ccs_custom_slot(s, c->hash, c->text);
    if (*slot != NULL) {
        DCHECKF((*slot)->valid == c->valid && strcmp((*slot)->text + (*slot)->value_at, c->text + c->value_at) == 0,
                "`%s` was computed to two values on one element inside one hold", c->text);
        return;
    }
    *slot = c;
    c->refs++;
    s->ncustom++;
}

void css_computed_style_custom_answer(lxb_dom_element_t *from, lxb_dom_element_t *to, const char *name, const char *text)
{
    size_t n = strlen(name) + 1, len = text != NULL ? strlen(text) + 1 : 1;
    CcsCustom *c;
    LayoutJobCommit commit;
    lxb_dom_element_t *e;

    /* The record keeps the value, whichever layout body asks it first. */
    layout_job_commit_begin(&commit, NULL, NULL);
    c = lexbor_malloc(sizeof *c + n + len);
    CHECK(c != NULL, "css-computed-style-oom: a custom property's computed value could not be allocated");
    *c = (CcsCustom){ .refs = 1, .valid = text != NULL, .hash = ccs_hash(name), .value_at = n };
    memcpy(c->text, name, n);
    memcpy(c->text + n, text != NULL ? text : "", len);
    for (e = from; ; e = css_parent_element(e)) {
        CssComputedStyle *s = e != NULL ? css_cascade_pass_style(e) : NULL;

        CHECK(s != NULL, "a custom property's value was answered for an element and one that is not its ancestor, or outside a "
                         "hold");
        ccs_custom_hold(s, c);
        if (e == to) break;
    }
    if (--c->refs == 0) free(c);
    layout_job_commit_end(&commit);
}

lxb_dom_element_t *css_computed_style_element(const CssComputedStyle *s)
{
    return s->el;
}

bool css_computed_style_find(lxb_dom_element_t *el, CssPropertyId id, CssComputedValue *out)
{
    const CssComputedStyle *s = css_cascade_pass_style(el);

    DCHECK(s != NULL, "a computed value was asked outside a computed style hold, so no record could hold it");
    DCHECKF((unsigned)id < CSS_PROPERTY_COUNT, "a computed value was asked for id %u, which is no row", (unsigned)id);
    if (!ccs_bit(s->held, id)) return false;
    *out = s->value[ccs_slot(s, id)];
    g_asks++;
    g_served++;
    return true;
}

bool css_computed_style_ask(lxb_dom_element_t *el, CssPropertyId id, CssComputedValue *out)
{
    CssComputedStyle *s = css_cascade_pass_style(el);

    DCHECK(s != NULL, "a computed value was asked outside a computed style hold, so no record could hold it");
    DCHECKF((unsigned)id < CSS_PROPERTY_COUNT, "a computed value was asked for id %u, which is no row",
            (unsigned)id);
    DCHECKF(!ccs_bit(s->deriving, id),
            "`%s`'s computed value was asked while it is being derived on the same element: its derivation "
            "depends on itself. css-cascade-5 §7.2's inheritance reads the parent and css-values-4 §6.1.1's "
            "font-relative units inside a font-affecting property read the parent, so a cycle is a rule that "
            "reads this element where the spec says another",
            css_property_name(id));
    g_asks++;
    if (ccs_bit(s->held, id)) {
        *out = s->value[ccs_slot(s, id)];
        g_served++;
        return true;
    }
    s->deriving[id >> 6] |= UINT64_C(1) << (id & 63u);
    return false;
}

void css_computed_style_answer(lxb_dom_element_t *el, CssPropertyId id, const CssComputedValue *v)
{
    CssComputedStyle *s = css_cascade_pass_style(el);
    unsigned at;

    DCHECK(s != NULL && v != NULL, "a computed value was answered outside a hold or as nothing");
    DCHECKF(ccs_bit(s->deriving, id) && !ccs_bit(s->held, id),
            "`%s`'s computed value was answered without an ask that came back empty — its one caller asks "
            "before it derives",
            css_property_name(id));
    if (ccs_bit(s->held, id)) {   /* a derivation that came back to itself answered inside this one, and that answer stands */
        CssComputedValue again = *v;

        ccs_value_release(css_property_shape(id), &again);
        return;
    }
    if (s->n == s->cap) {
        unsigned cap = s->cap != 0 ? s->cap * 2 : 16;
        CssComputedValue *grown = lexbor_realloc(s->value, cap * sizeof *grown);

        CHECK(grown != NULL, "css-computed-style-oom: an element's computed values could not grow");
        s->value = grown;
        s->cap = cap;
    }
    at = ccs_slot(s, id);
    memmove(&s->value[at + 1], &s->value[at], (s->n - at) * sizeof *s->value);
    s->value[at] = *v;
    s->n++;
    s->deriving[id >> 6] &= ~(UINT64_C(1) << (id & 63u));
    s->held[id >> 6] |= UINT64_C(1) << (id & 63u);
    g_derived++;
}

bool css_computed_style_holds(lxb_dom_element_t *el, CssPropertyId id)
{
    CssComputedStyle *s = css_cascade_pass_style(el);

    DCHECK(s != NULL, "a computed value's presence was read outside a computed style hold");
    DCHECKF((unsigned)id < CSS_PROPERTY_COUNT, "a computed value's presence was read for id %u, which is no row",
            (unsigned)id);
    return ccs_bit(s->held, id);
}

bool css_computed_style_deriving(lxb_dom_element_t *el, CssPropertyId id)
{
    const CssComputedStyle *s = css_cascade_pass_style(el);

    DCHECK(s != NULL && (unsigned)id < CSS_PROPERTY_COUNT, "a derivation was looked for outside a hold or by no row's id");
    return ccs_bit(s->deriving, id);
}

CssComputedValue css_computed_style_held(lxb_dom_element_t *el, CssPropertyId id)
{
    CssComputedStyle *s = css_cascade_pass_style(el);

    CHECK(s != NULL && (unsigned)id < CSS_PROPERTY_COUNT && ccs_bit(s->held, id),
          "a held computed value was read off a record that does not hold it — the ask's entry derives the "
          "element's ancestors in tree order before the element, so a parent it reads is held");
    return s->value[ccs_slot(s, id)];
}

void css_computed_style_census(long long *asks, long long *served, long long *derived)
{
    DCHECKF(g_asks == g_served + g_derived,
            "the computed style census does not close: %lld asks against %lld served and %lld derived. Every "
            "ask is answered by its record or derived and answered with no return between, so a gap is an arm "
            "that derived without answering", g_asks, g_served, g_derived);
    *asks = g_asks;
    *served = g_served;
    *derived = g_derived;
}
