/* The subject of a layout crash; see box_subject.h. This file deliberately does not include `check.h`, so a
   helper a `DFAILF` calls cannot grow an abort. */
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_computed_value.h"
#include "core/layout/box_subject.h"

const char *box_subject_computed(lxb_dom_element_t *el, const char *name, char *buf, size_t cap)
{
    char *v;
    int n;

    if (buf == NULL || cap == 0) return "(nowhere to compose a computed value)";
    if (el == NULL) return "(no element)";
    if (strcmp(name, "display") == 0) return css_display_name(css_computed_display(el), buf, cap);
    v = css_computed_serialize(el, css_property_id_of(name));
    n = snprintf(buf, cap, "%s", v);
    free(v);
    return n < 0 ? "(computed value unavailable)" : buf;
}

const char *box_subject(lxb_dom_element_t *el, char *buf, size_t cap)
{
    char dbuf[64];
    size_t len = 0;
    const lxb_char_t *tag;
    int n;

    if (buf == NULL || cap == 0) return "(nowhere to compose a box name)";
    if (el == NULL) return "(no element)";
    /* core/dom/pseudo_element.h's record, whose header this file cannot include (it asserts). */
    if (el->node.local_name == LXB_TAG__UNDEF) {
        n = snprintf(buf, cap, "(a ::before, ::after or other pseudo-element) (display `%s`)",
                     box_subject_computed(el, "display", dbuf, sizeof dbuf));
        return n < 0 ? "(box name unavailable)" : buf;
    }
    tag = lxb_dom_element_local_name(el, &len);
    if (len > 128) len = 128;
    n = tag == NULL
        ? snprintf(buf, cap, "(no local name) (display `%s`)",
                   box_subject_computed(el, "display", dbuf, sizeof dbuf))
        : snprintf(buf, cap, "<%.*s> (display `%s`)", (int) len, (const char *) tag,
                   box_subject_computed(el, "display", dbuf, sizeof dbuf));
    return n < 0 ? "(box name unavailable)" : buf;
}

const char *box_subject_node(lxb_dom_node_t *n, char *buf, size_t cap)
{
    if (n == NULL) return "(no node)";
    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) return box_subject(lxb_dom_interface_element(n), buf, cap);
    if (n->type == LXB_DOM_NODE_TYPE_TEXT) return "(text node)";
    if (n->type == LXB_DOM_NODE_TYPE_COMMENT) return "(comment node)";
    if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT) return "(the document)";
    if (n->type == LXB_DOM_NODE_TYPE_DOCUMENT_FRAGMENT) return "(a document fragment)";
    return "(non-element node)";
}
