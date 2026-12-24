/* See kept_paint.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_transform_matrix.h"
#include "core/dom/element_view.h"
#include "core/paint/kept_paint.h"

void kept_paint_release(KeptPaint *k)
{
    free(k->v);
    element_table_release(&k->written);
    element_table_release(&k->above);
    memset(k, 0, sizeof *k);
}

void kept_paint_add(KeptPaint *k, const KeptOffer *offer)
{
    if (k->n == k->cap) {
        k->cap = k->cap ? k->cap * 2 : 256;
        k->v = realloc(k->v, k->cap * sizeof *k->v);
        CHECK(k->v != NULL, "out of memory keeping a paint's offers");
    }
    k->v[k->n++] = *offer;
}

void kept_paint_written(KeptPaint *k, lxb_dom_element_t *el, uint64_t writes)
{
    if (k->serial == 0) return;
    /* A step that held the layout kept it from a write. */
    k->all = k->all || el == NULL || writes != k->writes + 1;
    k->writes = writes;
    if (!k->all) (void)element_table_put(&k->written, el);
}

bool kept_paint_order_stands(const KeptPaint *k, uint64_t writes)
{
    size_t groups = 0, grouped = 0;

    if (k->serial == 0 || k->all || k->writes != writes) return false;
    for (size_t i = 0; i < k->written.cap; i++) {
        lxb_dom_element_t *el = k->written.v[i];

        if (el != NULL && element_view_has_box(lxb_dom_interface_node(el)) && paint_order_groups(el)) groups++;
    }
    /* One that a member's blending made a group reads as one that stopped, and is painted whole. */
    for (size_t o = 0; o < k->n; o++)
        if (k->v[o].step == PAINT_STEP_GROUP_BEGIN && element_table_has(&k->written, k->v[o].el)) {
            if (!paint_order_groups(k->v[o].el)) return false;
            grouped++;
        }
    return groups == grouped;
}

bool kept_paint_written_on_plane(const KeptPaint *k)
{
    for (size_t i = 0; i < k->written.cap; i++) {
        if (k->written.v[i] == NULL) continue;
        for (lxb_dom_element_t *el = css_parent_element(k->written.v[i]); el != NULL; el = css_parent_element(el))
            if (css_transform_paints_apart(el) && !element_table_has(&k->written, el)) return true;
    }
    return false;
}

void kept_paint_index(KeptPaint *k)
{
    element_table_clear(&k->above);
    k->parent = NULL;
    for (size_t i = 0; i < k->written.cap; i++)
        for (lxb_dom_element_t *el = k->written.v[i]; el != NULL && element_table_put(&k->above, el); el = css_parent_element(el)) {}
}

bool kept_paint_stands(KeptPaint *k, lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent = css_parent_element(el);

    if (element_table_has(&k->above, el)) return false;
    if (parent == NULL) return true;
    if (parent != k->parent) {
        k->parent = parent;
        k->parent_stands = true;
        for (lxb_dom_element_t *on = parent; on != NULL && k->parent_stands; on = css_parent_element(on))
            k->parent_stands = !element_table_has(&k->written, on);
    }
    return k->parent_stands;
}
