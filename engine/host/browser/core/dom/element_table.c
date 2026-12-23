/* See element_table.h. */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/element_table.h"

/* The slot that holds `el`, or the empty one it takes. */
static size_t et_at(const ElementTable *t, const lxb_dom_element_t *el)
{
    size_t i = (size_t)(((uint64_t)(uintptr_t)el * 0x9E3779B97F4A7C15ull) >> 32) & (t->cap - 1);

    while (t->v[i] != NULL && t->v[i] != el) i = (i + 1) & (t->cap - 1);
    return i;
}

bool element_table_has(const ElementTable *t, const lxb_dom_element_t *el)
{
    return t->n != 0 && t->v[et_at(t, el)] != NULL;
}

bool element_table_put(ElementTable *t, lxb_dom_element_t *el)
{
    size_t i;

    DCHECK(el != NULL, "no element was put in a table of them");
    if (2 * (t->n + 1) > t->cap) {
        ElementTable wide = { NULL, t->n, t->cap ? t->cap * 2 : 16 };

        wide.v = calloc(wide.cap, sizeof *wide.v);
        CHECK(wide.v != NULL, "out of memory growing a table of elements");
        for (i = 0; i < t->cap; i++)
            if (t->v[i] != NULL) wide.v[et_at(&wide, t->v[i])] = t->v[i];
        free(t->v);
        *t = wide;
    }
    i = et_at(t, el);
    if (t->v[i] != NULL) return false;
    t->v[i] = el;
    t->n++;
    return true;
}

void element_table_clear(ElementTable *t)
{
    if (t->n != 0) memset(t->v, 0, t->cap * sizeof *t->v);
    t->n = 0;
}

void element_table_release(ElementTable *t)
{
    free(t->v);
    memset(t, 0, sizeof *t);
}
