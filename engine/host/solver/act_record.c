/* An act a person or the tool performs, recorded for a recipe. See act_record.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/creation_name.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "solver/act_record.h"
#include "solver/flow.h"

void act_record(struct Flow *f, JSContext *ctx, const char *by, const char *kind, const lxb_dom_element_t *el,
                const char *word, const char *detail)
{
    const lxb_dom_node_t *document = node_of(document_object(ctx));
    char *name = NULL;

    DCHECK(f != NULL && (el == NULL) != (word == NULL) &&
               (!word || !strcmp(word, "document") || !strcmp(word, "window")),
           "an act was recorded with no flow, or with both or neither of an element and a word for its target");
    DCHECK(document != NULL && document->type == LXB_DOM_NODE_TYPE_DOCUMENT &&
               (!el || el->node.owner_document == lxb_dom_interface_document(document)),
           "an act was recorded in a realm whose document is not its target's");
    if (el && (name = element_creation_name(el)) == NULL) {
        DFAIL("an act targets an element made at host time, which no creation names: name the host's elements "
              "a page can reach by the spec step that makes them");
        return;
    }
    flow_recipe_act_push(f, by, kind, document_doc(ctx), name ? name : word, detail, document_readiness_of(document));
    free(name);
}
