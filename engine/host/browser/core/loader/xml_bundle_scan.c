/* See xml_bundle_scan.h. */
#include "core/loader/xml_bundle_scan.h"

#include <stdlib.h>

#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */
#include <lexbor/html/html.h>

#include "check.h"
#include "core/dom/node_interface.h"    /* the one place a Document is made and destroyed */
#include "core/html/html_script.h"      /* HTML §4.12.1's `script` test, the one both parsers' doors ask */
#include "core/loader/document_scripts.h"
#include "core/xml/xml_parse.h"
#include "solver/rest_unit.h"

struct XmlBundleScan {
    lxb_html_document_t *dom;     /* the private Document the parse builds into */
    XmlParse            *parse;   /* NULL once the parse has ended */
    BundleId             id;
};

XmlBundleScan *xml_bundle_scan_begin(const char *xml, size_t len)
{
    XmlBundleScan *s;

    DCHECK(xml != NULL, "an XML bundle scan was begun over no bytes — an empty entity is a zero length");
    s = lexbor_malloc(sizeof *s);
    CHECK(s != NULL, "OOM beginning an XML document's bundle scan");
    s->dom = dom_document_create();
    CHECK(s->dom != NULL, "OOM creating the private Document an XML bundle scan parses into");
    s->parse = xml_parse_begin(lxb_dom_interface_document(s->dom), lxb_dom_interface_node(s->dom),
                               DOM_PARSE_ROOT_PRIVATE, xml, len);
    bundle_id_begin(&s->id);
    return s;
}

/* Whether `el` stands in the scan's Document rather than in a `template` element's contents, which HTML §14.2
   makes a tree of its own with no parent link back. */
static bool xml_bundle_scan_in_document(const XmlBundleScan *s, const lxb_dom_node_t *el)
{
    while (el->parent != NULL) el = el->parent;
    return el == lxb_dom_interface_node(s->dom);
}

void xml_bundle_scan_step(XmlBundleScan *s)
{
    size_t n;
    XmlParseReport report;

    DCHECK(s != NULL && s->parse != NULL, "an XML bundle scan was stepped after it ended");
    n = rest_unit_items(REST_UNIT_XML_CONSTRUCTS);
    rest_unit_begin(REST_UNIT_XML_CONSTRUCTS);
    while (n-- > 0 && !xml_parse_ended(s->parse)) {
        lxb_dom_node_t *closed;
        lxb_dom_element_t *el;
        size_t sl = 0;
        bool has_src;
        const char *name;
        const lxb_char_t *src;

        xml_parse_step(s->parse);
        closed = xml_parse_closed_element(s->parse);
        if (closed == NULL || !html_script_is(closed) || !xml_bundle_scan_in_document(s, closed)) continue;
        el = lxb_dom_interface_element(closed);
        name = script_src_attribute(el);
        has_src = name != NULL;
        src = has_src ? lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), &sl) : NULL;
        bundle_id_script(&s->id, has_src, src, sl, script_block_type(el));
    }
    rest_unit_end();
    if (!xml_parse_ended(s->parse)) return;
    /* An ill-formed entity ends at its fatal error: the scripts closed before it are the ones its load runs. */
    (void)xml_parse_finish(s->parse, &report);
    s->parse = NULL;
}

bool xml_bundle_scan_ended(const XmlBundleScan *s)
{
    DCHECK(s != NULL, "xml_bundle_scan_ended was asked of no scan");
    return s->parse == NULL;
}

unsigned xml_bundle_scan_bundle_id(const XmlBundleScan *s)
{
    DCHECK(s != NULL && s->parse == NULL, "an XML bundle scan's id was read before the scan ended");
    return bundle_id_value(&s->id);
}

void xml_bundle_scan_free(XmlBundleScan *s)
{
    if (s == NULL) return;
    if (s->parse) xml_parse_abort(s->parse);
    dom_document_destroy(s->dom);
    free(s);
}
