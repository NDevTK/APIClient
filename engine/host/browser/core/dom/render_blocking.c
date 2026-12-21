/* HTML §3.1.6 Render-blocking mechanism. See render_blocking.h. */
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/realm.h"
#include "core/dom/abstract_range.h"
#include "core/dom/document.h"
#include "core/dom/element_set.h"
#include "core/dom/node.h"
#include "core/dom/render_blocking.h"

static JSClassID g_set_slot = JS_INVALID_CLASS_ID;

void render_blocking_init(JSContext *ctx)
{
    DCHECK(g_set_slot == JS_INVALID_CLASS_ID,
           "render_blocking_init ran twice — §3.1.6's realm slot is declared once per agent");
    g_set_slot = realm_value_declare(ctx, "HTML §3.1.6 render-blocking element set");
    agent_state_realm_slot("document", &g_set_slot,
                           "the per-realm slot HTML §3.1.6's render-blocking element set lives in");
}

void render_blocking_free(void)
{
    DCHECK(g_set_slot != JS_INVALID_CLASS_ID,
           "§3.1.6's render-blocking element set was released in an agent that never declared it");
    agent_state_reached("document");   /* the slot is reset by document_agent_free's agent_state_undo */
}

/* "Each Document has a render-blocking element set, a set of elements, initially the empty set." Built with the
   realm so it is baseline rather than created inside whichever flow blocks first. */
void render_blocking_install(JSContext *ctx)
{
    realm_value_set(ctx, g_set_slot, element_set_new(ctx));
}

/* "the body element of document is null", read at the parse position: a unit of the parse may have built the
   body element before the parser's act at `at`, so it counts as null while `at` is a node the body element does
   not precede. With no position, or one no longer in the tree, the tree as it stands answers. */
static bool rb_body_null_at(const lxb_dom_node_t *doc, const lxb_dom_node_t *at)
{
    lxb_dom_node_t *body = document_body_of(doc);

    if (body == NULL) return true;
    if (at == NULL || node_root((lxb_dom_node_t *)at) != node_root(body)) return false;
    return boundary_position(body, 0, (lxb_dom_node_t *)at, 0) != BP_BEFORE;
}

bool render_blocking_allows_adding(const lxb_dom_node_t *doc, const lxb_dom_node_t *at)
{
    const char *type;

    DCHECK(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "§3.1.6's allows-adding question was asked of something that is not a Document");
    type = document_content_type_of(lxb_dom_interface_document((lxb_dom_node_t *)doc));
    return strcmp(type, "text/html") == 0 && rb_body_null_at(doc, at);
}

/* Named residual. Not covered: HTML §2.5.8's explicit `blocking=render` token on any element. Next diff builds:
   §2.5.8's blocking tokens set as the one predicate those elements' "potentially render-blocking" read. Absence
   shows as: a rendering opportunity taken while a script-inserted `<link blocking=render>` is still loading. */
bool render_blocking_block(lxb_dom_element_t *el, const lxb_dom_node_t *at)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSContext *realm = document_realm_of(n);   /* step 1: "Let document be el's node document" */
    JSValue set;

    DCHECK(node_is_connected(n),
           "rendering was blocked on an element that is not connected — §3.1.6 unblocks one that becomes "
           "disconnected, so a disconnected member would stay in the set");
    if (realm == NULL) return false;
    if (!render_blocking_allows_adding(lxb_dom_interface_node(n->owner_document), at)) return false;   /* step 2 */
    set = realm_value_get(realm, g_set_slot);
    element_set_append(realm, set, n);
    JS_FreeValue(realm, set);
    return true;
}

void render_blocking_unblock(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    JSContext *realm = document_realm_of(n);   /* step 1 */
    JSValue set;

    if (realm == NULL) return;
    set = realm_value_get(realm, g_set_slot);
    element_set_remove(realm, set, n);   /* step 2 */
    JS_FreeValue(realm, set);
}

/* "A Document document is render-blocked if both of the following are true: document's render-blocking element
   set is non-empty, or document allows adding render-blocking elements; and the current high resolution time
   given document's relevant global object has not exceeded an implementation-defined timeout value."
   This user agent defines no timeout: every member leaves the set through its own completion, a network error
   included, so the second clause never decides. */
bool render_blocking_document_render_blocked(JSContext *ctx)
{
    JSValue set = realm_value_get(ctx, g_set_slot);
    const lxb_dom_node_t *doc = node_of(document_object(ctx));
    uint32_t len = element_set_len(ctx, set), i;

    DCHECK(doc != NULL, "§3.1.6's render-blocked was asked of a realm with no Document");
    for (i = 0; i < len; i++) {
        lxb_dom_node_t *m = element_set_at(ctx, set, i);

        DCHECKF(m->owner_document == lxb_dom_interface_document((lxb_dom_node_t *)doc) &&
                node_is_connected(m),
                "member %u of a render-blocking element set is not a connected element of its document — "
                "§3.1.6 unblocks an element that becomes disconnected, and the removing steps are where that "
                "runs", i);
    }
    JS_FreeValue(ctx, set);
    return len > 0 || render_blocking_allows_adding(doc, NULL);
}
