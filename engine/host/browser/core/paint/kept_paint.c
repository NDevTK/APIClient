/* See kept_paint.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/dom/element_view.h"
#include "core/paint/kept_paint.h"

static size_t kp_at(const KeptElements *s, const lxb_dom_element_t *el)
{
    size_t i = (size_t)(((uint64_t)(uintptr_t)el * 0x9E3779B97F4A7C15ull) >> 32) & (s->cap - 1);

    while (s->v[i] != NULL && s->v[i] != el) i = (i + 1) & (s->cap - 1);
    return i;
}

static bool kp_has(const KeptElements *s, const lxb_dom_element_t *el)
{
    return s->n != 0 && s->v[kp_at(s, el)] != NULL;
}

/* False where `el` is in `s` already. */
static bool kp_put(KeptElements *s, lxb_dom_element_t *el)
{
    size_t i;

    if (2 * (s->n + 1) > s->cap) {
        KeptElements wide = { NULL, s->n, s->cap ? s->cap * 2 : 16 };

        wide.v = calloc(wide.cap, sizeof *wide.v);
        CHECK(wide.v != NULL, "out of memory keeping what a paint is to lay again");
        for (i = 0; i < s->cap; i++)
            if (s->v[i] != NULL) wide.v[kp_at(&wide, s->v[i])] = s->v[i];
        free(s->v);
        *s = wide;
    }
    i = kp_at(s, el);
    if (s->v[i] != NULL) return false;
    s->v[i] = el;
    s->n++;
    return true;
}

void kept_paint_release(KeptPaint *k)
{
    free(k->v);
    free(k->written.v);
    free(k->above.v);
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
    if (!k->all) (void)kp_put(&k->written, el);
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
        if (k->v[o].step == PAINT_STEP_GROUP_BEGIN && kp_has(&k->written, k->v[o].el)) {
            if (!paint_order_groups(k->v[o].el)) return false;
            grouped++;
        }
    return groups == grouped;
}

void kept_paint_index(KeptPaint *k)
{
    if (k->above.cap != 0) memset(k->above.v, 0, k->above.cap * sizeof *k->above.v);
    k->above.n = 0;
    k->parent = NULL;
    for (size_t i = 0; i < k->written.cap; i++)
        for (lxb_dom_element_t *el = k->written.v[i]; el != NULL && kp_put(&k->above, el); el = css_parent_element(el)) {}
}

bool kept_paint_stands(KeptPaint *k, lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent = css_parent_element(el);

    if (kp_has(&k->above, el)) return false;
    if (parent == NULL) return true;
    if (parent != k->parent) {
        k->parent = parent;
        k->parent_stands = true;
        for (lxb_dom_element_t *on = parent; on != NULL && k->parent_stands; on = css_parent_element(on))
            k->parent_stands = !kp_has(&k->written, on);
    }
    return k->parent_stands;
}
