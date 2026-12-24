/* CSS Conditional 5 §5's query container selection. See container_selector.h. */
#include <stdbool.h>
#include <stdlib.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/container_selector.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_container.h"
#include "core/css/css_logical.h"
#include "core/css/css_style_declaration.h"   /* cssom_match_ask */
#include "core/dom/element_view.h"
#include "core/layout/containment.h"
#include "core/css/css_cascade_pass.h"
#include "core/layout/layout_cost.h"
#include "core/layout/layout_job.h"
#include "core/layout/used_value.h"

/* The physical axes `c` accepts container size queries on. §5.1: `size` "establishes a query container for
   container size queries on both the inline and block axis" and applies size containment; `inline-size` does
   so "on the container's own inline axis" and applies inline-size containment. Where that containment cannot
   apply to `c`'s principal box, or `c` has no box (§6.1: "If the query container does not have a principal
   box ... the result of evaluating the size feature is unknown"), `c` accepts none. */
static unsigned cs_accepted_axes(lxb_dom_element_t *c)
{
    unsigned type = css_computed_container_type(c);

    if (!(type & (CSS_CONTAINER_TYPE_SIZE | CSS_CONTAINER_TYPE_INLINE_SIZE))) return 0;
    if (!element_view_has_box(lxb_dom_interface_node(c))) return 0;
    if (type & CSS_CONTAINER_TYPE_SIZE)
        return containment_size(c) ? (CONTAINER_AXIS_HORIZONTAL | CONTAINER_AXIS_VERTICAL) : 0;
    if (type & CSS_CONTAINER_TYPE_INLINE_SIZE) {
        if (!containment_inline_size(c)) return 0;
        return container_selector_physical(c, true);
    }
    return 0;
}

unsigned container_selector_physical(lxb_dom_element_t *c, bool inline_axis)
{
    DCHECK(c != NULL, "a container's logical axis was mapped with no container");
    return css_logical_axis_is_vertical(c, inline_axis ? CSS_LOGICAL_AXIS_INLINE : CSS_LOGICAL_AXIS_BLOCK)
               ? CONTAINER_AXIS_VERTICAL : CONTAINER_AXIS_HORIZONTAL;
}

static bool cs_named(lxb_dom_element_t *c, const char *name)
{
    char *names = css_computed_value(c, "container-name");
    bool has;

    DCHECK(names != NULL, "CSS Conditional 5 §5.2's computed `container-name` came back as no value; its row "
                          "derives one always");
    has = css_container_name_has(names, name);
    free(names);
    return has;
}

lxb_dom_element_t *container_selector_find(lxb_dom_element_t *el, unsigned axes, const char *name)
{
    lxb_dom_element_t *c;

    DCHECK(el != NULL, "a query container was selected for no element");
    DCHECKF((axes & ~(CONTAINER_AXIS_HORIZONTAL | CONTAINER_AXIS_VERTICAL | CONTAINER_AXIS_INLINE |
                      CONTAINER_AXIS_BLOCK)) == 0,
            "a query container was selected over axis set %u, which names an axis that is none of the four", axes);
    for (c = css_parent_element(el); c != NULL; c = css_parent_element(c)) {
        unsigned need = axes & (CONTAINER_AXIS_HORIZONTAL | CONTAINER_AXIS_VERTICAL);

        if (axes & CONTAINER_AXIS_INLINE) need |= container_selector_physical(c, true);
        if (axes & CONTAINER_AXIS_BLOCK) need |= container_selector_physical(c, false);
        if ((cs_accepted_axes(c) & need) != need) continue;
        if (name != NULL && !cs_named(c, name)) continue;
        return c;
    }
    return NULL;
}

CssPx container_selector_extent_px(lxb_dom_element_t *c, bool vertical)
{
    CssPx given;

    if (css_cascade_pass_animations_apply()) return used_value_queried_extent_px(c, vertical);
    if (css_cascade_pass_extent(c, vertical, &given)) return given;
    DFAIL("an after-change style read a query container's extent its walk was not asked for. BUILD the ask "
          "(container_selector_extents_ask) before the read");
    return used_value_queried_extent_px(c, vertical);
}

/* The extents of `c` on `axes`, asked. */
static bool cs_extents_ask(lxb_dom_element_t *c, unsigned axes)
{
    unsigned wanted = 0;
    CssPx px;

    if (css_cascade_pass_animations_apply())
        return (!(axes & CONTAINER_AXIS_HORIZONTAL) || used_value_queried_extent_ask(c, false, &px)) &&
               (!(axes & CONTAINER_AXIS_VERTICAL) || used_value_queried_extent_ask(c, true, &px));
    if ((axes & CONTAINER_AXIS_HORIZONTAL) && !css_cascade_pass_extent(c, false, &px)) wanted |= CONTAINER_AXIS_HORIZONTAL;
    if ((axes & CONTAINER_AXIS_VERTICAL) && !css_cascade_pass_extent(c, true, &px)) wanted |= CONTAINER_AXIS_VERTICAL;
    if (wanted != 0) css_cascade_pass_extent_want(c, wanted);
    return wanted == 0;
}

bool container_selector_unit_extent(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    lxb_dom_element_t *c = container_selector_find(el, vertical ? CONTAINER_AXIS_VERTICAL : CONTAINER_AXIS_HORIZONTAL,
                                                   NULL);

    DCHECK(out != NULL, "a container unit's extent was asked for with nowhere to put it");
    if (c == NULL) return false;
    /* §6.1.1 "Width: the width feature" and §6.1.2: the query container's content box, as
       used_value_queried_extent_px has it. */
    layout_cost_open_none();
    *out = container_selector_extent_px(c, vertical);
    layout_cost_close_none();
    return true;
}

/* The extents a style is matched or computed with are read in no answer's scope (core/layout/layout_cost.h), since an
   element's record answers its second reader with no read of them.
   Named residual. Not covered: no path pays for the layout of a query container its styles alone read. Next diff builds: the
   questions the extents were answered by as an account of the container's, paid with its style. Absence shows as units of
   layout computed on a page with `@container` that no path is charged. */
void container_selector_extents(lxb_dom_element_t *el)
{
    lxb_dom_element_t *c;

    DCHECK(el != NULL, "a query container's extents were read for no element");
    layout_cost_open_none();
    for (c = css_parent_element(el); c != NULL; c = css_parent_element(c)) {
        unsigned axes = cs_accepted_axes(c);

        if (axes & CONTAINER_AXIS_HORIZONTAL) (void)container_selector_extent_px(c, false);
        if (axes & CONTAINER_AXIS_VERTICAL) (void)container_selector_extent_px(c, true);
    }
    layout_cost_close_none();
}

/* From the root down, so each ancestor's query containers, the ancestors above it, are asked before its own
   match is: its author match first, since cs_accepted_axes reads its computed values and the `display` of it and
   its ancestors, then its content box on each axis it accepts. The walk up stops at an ancestor the cascade record
   holds as asked, so an element whose siblings were asked asks its parent alone. */
bool container_selector_extents_ask(lxb_dom_element_t *el)
{
    lxb_dom_element_t **chain = NULL, *c;
    size_t n = 0, cap = 0;
    bool ready = true;

    DCHECK(el != NULL, "a query container's extents were asked for no element");
    for (c = css_parent_element(el); c != NULL && !css_cascade_pass_containers_held(c); c = css_parent_element(c)) {
        if (n == cap) chain = layout_job_scratch_realloc(chain, (cap = cap ? cap * 2 : 16) * sizeof *chain);
        chain[n++] = c;
    }
    if (n == 0) return true;
    layout_cost_open_none();
    while (ready && n > 0) {
        unsigned axes;

        c = chain[n - 1];
        ready = cssom_match_ask(c);
        if (!ready) break;
        axes = cs_accepted_axes(c);
        ready = cs_extents_ask(c, axes);
        if (ready) css_cascade_pass_containers_hold(c, axes != 0);
        n--;
        if (n > 0 && layout_job_rests_innermost() && layout_job_allowance_spent()) ready = false;
    }
    layout_cost_close_none();
    layout_job_scratch_free(chain);
    return ready;
}
