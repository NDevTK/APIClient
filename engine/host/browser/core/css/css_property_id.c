/* A CSS property as an ID — see core/css/css_property_id.h. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/css/css.h>

#include "check.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_property_id.h"
#include "core/css/css_style_declaration.h"   /* cssom_initial_value */

typedef struct {
    const char      *name;
    uintptr_t        lxb;
    CssComputedShape shape;
    CssValueRange    range;
    CssKeywordSet    keywords;
} CssPropertyRow;

static const CssPropertyRow CSS_PROPERTY_ROWS[CSS_PROPERTY_COUNT] = {
#define CSS_PROPERTY_ROW(id, name, lxb, shape, range, keywords) \
    { name, lxb, CSS_COMPUTED_SHAPE_##shape, CSS_RANGE_##range, CSS_KEYWORDS_##keywords },
    CSS_PROPERTY_LIST(CSS_PROPERTY_ROW)
#undef CSS_PROPERTY_ROW
};

/* The name index: a power-of-two open-addressed table over the rows, at most half full, built from the immutable
   row table by the platform's declare column, which runs once per process before any flow, so no flow writes it.
   A slot holds a row's id plus one, so a zeroed slot is empty. */
#define CSS_PROPERTY_INDEX_CAP 512u
_Static_assert(CSS_PROPERTY_COUNT * 2 <= CSS_PROPERTY_INDEX_CAP,
               "the property name index must stay at most half full; double CSS_PROPERTY_INDEX_CAP");
_Static_assert(CSS_PROPERTY_COUNT < UINT8_MAX, "a name index slot holds a row's id plus one in a byte; widen g_index");
static uint8_t g_index[CSS_PROPERTY_INDEX_CAP];
static bool    g_inherited[CSS_PROPERTY_COUNT];   /* css-cascade-5 §7.2's `Inherited:` line, by id */
static CssKeyword g_initial[CSS_PROPERTY_COUNT];   /* a KEYWORD row's css-cascade-5 §7.1 initial value */
static bool    g_index_built;

static uint32_t css_property_hash(const char *name)
{
    uint32_t h = 0x811c9dc5u;
    const unsigned char *p;

    for (p = (const unsigned char *)name; *p != '\0'; p++) {
        h ^= *p;
        h *= 0x01000193u;
    }
    return h;
}

/* Checks each row against lexbor's registry: a row naming a registry id is that entry under the same name, and
   a row naming none is a property the registry does not carry. */
void css_property_id_init(void)
{
    unsigned i;

    css_keyword_init();
    if (g_index_built) return;   /* a later runtime's declare column: the rows, and so the index, are the same */

    for (i = 0; i < CSS_PROPERTY_COUNT; i++) {
        const CssPropertyRow *row = &CSS_PROPERTY_ROWS[i];
        const lxb_css_entry_data_t *e =
            lxb_css_property_by_name((const lxb_char_t *)row->name, strlen(row->name));
        uint32_t s = css_property_hash(row->name) & (CSS_PROPERTY_INDEX_CAP - 1);

        DCHECKF(row->lxb == LXB_CSS_PROPERTY__UNDEF ? e == NULL : e != NULL && e->unique == row->lxb,
                "`%s`: core/css/css_property_id.h's row disagrees with lexbor's property registry — it names "
                "registry id %u and the registry answers %s (id %u). Correct the row's registry column",
                row->name, (unsigned)row->lxb, e != NULL ? "an entry" : "no entry",
                e != NULL ? (unsigned)e->unique : 0u);
        while (g_index[s] != 0) {
            DCHECKF(strcmp(CSS_PROPERTY_ROWS[g_index[s] - 1].name, row->name) != 0,
                    "`%s`: core/css/css_property_id.h lists the property twice", row->name);
            s = (s + 1) & (CSS_PROPERTY_INDEX_CAP - 1);
        }
        g_index[s] = (uint8_t)(i + 1);
        g_inherited[i] = css_property_inherited(row->name);
        if (row->shape == CSS_COMPUTED_SHAPE_KEYWORD) {
            char *initial = cssom_initial_value(row->name);

            g_initial[i] = initial != NULL ? css_keyword_of(initial, strlen(initial)) : CSS_KEYWORD_INVALID;
            CHECK(css_keyword_set_has(row->keywords, g_initial[i]),
                  "css-property-id: a keyword-shaped row's initial value is not in its keyword set");
            free(initial);
        }
    }
    g_index_built = true;
}

CssPropertyId css_property_id_of(const char *name)
{
    uint32_t s;

    DCHECK(name != NULL, "a property id was asked for no name");
    DCHECK(g_index_built, "a property id was asked for before the platform's declare column built the name index");
    for (s = css_property_hash(name) & (CSS_PROPERTY_INDEX_CAP - 1); g_index[s] != 0;
         s = (s + 1) & (CSS_PROPERTY_INDEX_CAP - 1))
        if (strcmp(CSS_PROPERTY_ROWS[g_index[s] - 1].name, name) == 0) return (CssPropertyId)(g_index[s] - 1);
    return CSS_PROPERTY_INVALID;
}

CssPropertyId css_property_id_asked(const char *name)
{
    CssPropertyId id = css_property_id_of(name);

    CHECKF(id != CSS_PROPERTY_INVALID,
           "`%s`: a computed value was asked for a property this engine does not derive — it has no row in "
           "core/css/css_property_id.h. BUILD THAT PROPERTY'S own `Computed value:` line in "
           "core/css/css_computed_value.c, give it a row, and record the shorthands that can set it in css_shorthand.c",
           name);
    return id;
}

const char *css_property_name(CssPropertyId id)
{
    DCHECKF((unsigned)id < CSS_PROPERTY_COUNT, "a property name was asked for id %u, which is no row", (unsigned)id);
    return CSS_PROPERTY_ROWS[id].name;
}

CssComputedShape css_property_shape(CssPropertyId id)
{
    DCHECKF((unsigned)id < CSS_PROPERTY_COUNT, "a computed shape was asked for id %u, which is no row", (unsigned)id);
    return CSS_PROPERTY_ROWS[id].shape;
}

CssValueRange css_property_range(CssPropertyId id)
{
    DCHECKF((unsigned)id < CSS_PROPERTY_COUNT, "a value range was asked for id %u, which is no row", (unsigned)id);
    return CSS_PROPERTY_ROWS[id].range;
}

CssKeywordSet css_property_keywords(CssPropertyId id)
{
    DCHECKF((unsigned)id < CSS_PROPERTY_COUNT, "a keyword set was asked for id %u, which is no row", (unsigned)id);
    return CSS_PROPERTY_ROWS[id].keywords;
}

bool css_property_id_inherited(CssPropertyId id)
{
    DCHECKF((unsigned)id < CSS_PROPERTY_COUNT, "an `Inherited:` line was asked for id %u, which is no row", (unsigned)id);
    return g_inherited[id];
}

CssKeyword css_property_initial_keyword(CssPropertyId id)
{
    DCHECKF(css_property_shape(id) == CSS_COMPUTED_SHAPE_KEYWORD, "`%s` has no initial keyword: its row is not "
            "KEYWORD-shaped", css_property_name(id));
    return g_initial[id];
}

bool css_property_lexbor_parses(CssPropertyId id)
{
    return css_property_lexbor_id(id) != LXB_CSS_PROPERTY__UNDEF;
}

uintptr_t css_property_lexbor_id(CssPropertyId id)
{
    DCHECKF(id < CSS_PROPERTY_COUNT, "property id %u is no row", (unsigned)id);
    return CSS_PROPERTY_ROWS[id].lxb;
}
