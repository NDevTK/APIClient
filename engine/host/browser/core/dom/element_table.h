/* A set of elements by address, for a pass that asks whether it has met one. The elements outlive it: its holder is let go by
 * whatever removes a node (core/layout/layout_job.h's kept layout, a machine's own activation). */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_TABLE_H
#define ENGINE_HOST_BROWSER_CORE_DOM_ELEMENT_TABLE_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

/* `cap` slots, a power of two or 0, NULL where empty: a holder walks them. Zeroed is the empty set. */
typedef struct {
    lxb_dom_element_t **v;
    size_t              n, cap;
} ElementTable;

bool element_table_has(const ElementTable *t, const lxb_dom_element_t *el);
/* False where `el` is in it already. */
bool element_table_put(ElementTable *t, lxb_dom_element_t *el);
void element_table_clear(ElementTable *t);
void element_table_release(ElementTable *t);

#endif
