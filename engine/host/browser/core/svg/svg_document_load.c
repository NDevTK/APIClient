/* See svg_document_load.h. */
#include "core/svg/svg_document_load.h"

#include <stdlib.h>

#include "check.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/dom/node_interface.h"
#include "core/html/html_parse.h"
#include "core/html/html_style_element.h"
#include "core/loader/document_load_decode.h"
#include "core/loader/document_load_type.h"

DocumentLoad *svg_document_load_open(JSContext *ctx, const char *url, const HeaderList *headers, const MimeType *type,
                                     const char *essence, const uint8_t *bytes, size_t n, JSValue *doc)
{
    lxb_html_document_t *dom;
    DocumentLoad *load;
    size_t text_n = 0;
    int encoding;
    char *text;

    DCHECK(url != NULL && doc != NULL && bytes != NULL && n > 0, "an SVG document load was opened over nothing");
    DCHECK(document_load_type_of(type) == DOC_LOAD_XML, "an SVG document's type is not one HTML §7.4.5 sends to §7.5.3");
    /* HTML §13.2.3.2's determination, as every Document built from a response asks it; there is no container document. */
    encoding = document_load_decode(&text, &text_n, headers, bytes, n, -1);
    dom = dom_document_create();
    CHECK(dom != NULL, "svg: OOM creating a document");
    *doc = document_new(ctx, dom, url, DOCUMENT_IFACE_DOCUMENT, document_kind(/*is_xml*/true, essence));
    CHECK(!JS_IsException(*doc), "svg: OOM wrapping a document");
    document_set_drawn(lxb_dom_interface_node(dom));
    load = document_load_begin(dom, DOM_PARSE_ROOT_SHARED, HTML_SCRIPTING_DISABLED, type, encoding, (const lxb_char_t *)text,
                               text_n);
    CHECK(load != NULL, "svg: HTML §7.4.5 refused an SVG document's XML arm");
    free(text);   /* §7.5.3's build takes its own copy at its open */
    return load;
}

void svg_document_load_finish(JSContext *ctx, DocumentLoad *load, JSValueConst doc)
{
    CHECK(document_load_finish(load) == LXB_STATUS_OK, "svg: a document's parse failed to allocate");
    html_style_element_parsed(ctx, node_of(doc), /*popped*/false);
}
