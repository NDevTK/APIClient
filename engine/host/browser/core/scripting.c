/* HTML §8.1.3.4 "Enabling and disabling scripting" — see scripting.h. */
#include "check.h"
#include "core/dom/document.h"
#include "core/frame/sandboxing.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/scripting.h"

bool scripting_disabled_for_settings(JSContext *realm)
{
    DCHECK(realm != NULL, "scripting was asked about an environment settings object with no realm named");
    /* "Either settings's global object is not a Window object, or settings's global object's associated
       Document's active sandboxing flag set does not have its sandboxed scripts browsing context flag set." */
    if (!idl_global_names_are_window(realm_global_names(realm))) return false;
    return (document_active_sandbox_flags(realm) & SANDBOX_SCRIPTS) != 0;
}

bool scripting_disabled_for_node(const lxb_dom_node_t *n)
{
    const lxb_dom_node_t *doc;
    JSContext *bc;

    DCHECK(n != NULL, "scripting was asked about a node with no node named");
    doc = n->type == LXB_DOM_NODE_TYPE_DOCUMENT ? n : lxb_dom_interface_node(n->owner_document);
    /* "The object implements Node, and object's node document's browsing context is null": a Document that is
       not its realm's active document has none (document_active_realm_of). */
    bc = document_active_realm_of(doc);
    if (bc == NULL) return true;
    return scripting_disabled_for_settings(bc);
}

HtmlScriptingMode scripting_parser_mode(const lxb_dom_node_t *document)
{
    DCHECK(document != NULL && document->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "a parser's scripting flag was asked of something that is no Document");
    return scripting_disabled_for_node(document) ? HTML_SCRIPTING_DISABLED : HTML_SCRIPTING_ENABLED;
}
