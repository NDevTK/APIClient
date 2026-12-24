/* See svg_structure.h. */
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/svg/svg_length.h"
#include "core/svg/svg_geometry.h"
#include "core/svg/svg_structure.h"
#include "core/svg/svg_uri_reference.h"

bool svg_structure_is_element(const lxb_dom_node_t *n)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_SVG;
}

lxb_dom_element_t *svg_structure_use_target(lxb_dom_element_t *use)
{
    char *href = svg_uri_reference_href(use);
    lxb_dom_element_t *found;

    if (href == NULL) return NULL;
    found = svg_uri_reference_target(use, href, strlen(href), SVG_URI_USE);
    free(href);
    if (found == NULL || !svg_structure_is_element(lxb_dom_interface_node(found))) return NULL;
    for (const lxb_dom_node_t *n = lxb_dom_interface_node(use); n != NULL; n = n->parent)
        if (n == lxb_dom_interface_node(found)) return NULL;
    return found;
}

/* SVG 2 §5.6 "Conditional processing": a `switch` renders its first direct child whose conditional processing
   attributes evaluate to true. `requiredExtensions` names no extension this user agent supports unless it is
   empty; `systemLanguage` is true when one of its comma-separated tags is the user's language `en` or begins with
   `en-`, the navigator language this engine reports. */
static bool ss_conditions_true(lxb_dom_element_t *el)
{
    char *ext = svg_attr(el, "requiredExtensions"), *lang = svg_attr(el, "systemLanguage");
    bool ok = true;

    if (ext != NULL) {
        for (const char *p = ext; *p; p++)
            if (!svg_wsp(*p)) ok = false;
        free(ext);
    }
    if (lang != NULL) {
        bool match = false;

        for (char *tok = strtok(lang, ","); tok != NULL; tok = strtok(NULL, ",")) {
            while (svg_wsp(*tok)) tok++;
            if (strncasecmp(tok, "en", 2) == 0 && (tok[2] == '\0' || tok[2] == '-' || svg_wsp(tok[2])))
                match = true;
        }
        ok = ok && match;
        free(lang);
    }
    return ok;
}

lxb_dom_element_t *svg_structure_switch_child(lxb_dom_element_t *sw)
{
    for (lxb_dom_node_t *n = lxb_dom_interface_node(sw)->first_child; n != NULL; n = n->next)
        if (svg_structure_is_element(n) && ss_conditions_true(lxb_dom_interface_element(n)))
            return lxb_dom_interface_element(n);
    return NULL;
}

bool svg_structure_is_in_place(const lxb_dom_element_t *el)
{
    const lxb_dom_node_t *n = &el->node;

    DCHECK(n->ns == LXB_NS_SVG, "where an SVG element is drawn was asked of an element outside the SVG namespace");
    for (; n != NULL && n->ns == LXB_NS_SVG; n = n->parent)
        if (!svg_geometry_renderable(lxb_dom_interface_element(n))) return false;
    return true;
}
