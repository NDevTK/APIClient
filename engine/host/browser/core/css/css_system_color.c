/* The UA colour theme — CSS Color 4 §6.2's `<system-color>` keywords per used colour scheme. See
 * css_system_color.h for where the values come from. */
#include "check.h"
#include "core/css/css_color_scheme.h"
#include "core/css/css_system_color.h"

/* Packed 0xAARRGGBB, one row per scheme, indexed by CssSystemColorId: Chrome 155's computed values. */
static const unsigned CSS_SYSTEM_COLOR_THEME[2][CSS_SYSTEM_COLOR__COUNT] = {
    [CSS_COLOR_SCHEME_LIGHT] = {
        0xff0075ff, 0xffffffff, 0xffff0000, 0xff000000, 0xffefefef, 0xff000000, 0xffffffff, 0xff000000,
        0xffffffff, 0xff000000, 0xff808080, 0xcc0041c6, 0xffffffff, 0xff0000ee, 0xffffff00, 0xff000000,
        0xff1967d2, 0xffffffff, 0xff551a8b,
    },
    [CSS_COLOR_SCHEME_DARK] = {
        0xff0075ff, 0xffffffff, 0xffff0000, 0xffffffff, 0xff6b6b6b, 0xffffffff, 0xff121212, 0xffffffff,
        0xff3b3b3b, 0xffffffff, 0xff808080, 0xcc0041c6, 0xffffffff, 0xff9e9eff, 0xffffff00, 0xff000000,
        0xff99c8ff, 0xff3b3b3b, 0xffd0adf0,
    },
};

CssColor css_system_color(CssSystemColorId id, CssColorScheme scheme)
{
    CssColor c;
    unsigned argb;

    DCHECK((unsigned)id < (unsigned)CSS_SYSTEM_COLOR__COUNT,
           "a <system-color> id outside the nineteen CSS Color 4 §6.2 defines reached the UA colour theme");
    DCHECK(scheme == CSS_COLOR_SCHEME_LIGHT || scheme == CSS_COLOR_SCHEME_DARK,
           "a system colour was asked in a colour scheme this UA does not support");
    argb = CSS_SYSTEM_COLOR_THEME[scheme][id];
    c.space = CSS_COLOR_SPACE_SRGB;
    c.c[0] = ((argb >> 16) & 0xffu) / 255.0;
    c.c[1] = ((argb >> 8) & 0xffu) / 255.0;
    c.c[2] = (argb & 0xffu) / 255.0;
    c.a = ((argb >> 24) & 0xffu) / 255.0;
    c.missing = 0u;
    c.legacy_srgb = true;
    return c;
}

CssColor css_canvas_surface_color(lxb_dom_element_t *root)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node(root);

    DCHECK(n->parent != NULL && n->parent->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "the canvas surface colour was asked of an element that is not its document's root");
    return css_system_color(CSS_SYSTEM_COLOR_CANVAS, css_element_color_scheme(root));
}
