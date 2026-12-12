/* A platform object's name as an operand. See platform_object_name.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/platform_object_name.h"
#include "core/dom/creation_name.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/frame/navigator.h"

static char *name_dup(const char *s)
{
    char *r = strdup(s);

    CHECK(r != NULL, "platform object name: OOM spelling a name");
    return r;
}

char *platform_object_name(JSContext *ctx, JSValueConst v)
{
    lxb_dom_document_t *doc;
    lxb_dom_node_t *node;
    lxb_dom_element_t *el;

    if (!JS_IsObject(v)) return NULL;
    /* HTML §8.10.1 The Navigator object: one per realm, its associated Navigator. */
    if (navigator_is_realms(ctx, v)) return name_dup("%navigator%");
    node = node_of(v);
    if (node == NULL) return NULL;
    doc = document_associated(ctx);
    /* HTML §7.2.2 The Window object: the realm's associated Document, one per realm. */
    if (doc != NULL && node == lxb_dom_interface_node(doc)) return name_dup("%document%");
    if (node->type != LXB_DOM_NODE_TYPE_ELEMENT) return NULL;
    el = lxb_dom_interface_element(node);
    /* A parse ordinal counts one document's parse, so it names an element only of the document whose parse it
       counts; another document's (a frame's, a DOMParser's) would share it.
       Named residual. Not covered: a document parsed again, since HTML §8.4.1 document.open( ) step 16 creates a
       new parser whose ordinals restart. Next diff builds: the ordinal counted per document across its parsers.
       Absence shows as: an element the opened document dropped and one its new parse made, held together after
       document.open( ), answering one constraint key. */
    if (el->creation.kind == LXB_DOM_ELEMENT_CREATION_PARSE &&
        (doc == NULL || node->owner_document != doc))
        return NULL;
    return element_creation_name(el);
}
