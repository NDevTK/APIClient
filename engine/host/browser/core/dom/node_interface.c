/* See node_interface.h. */
#include <stdlib.h>

#include <lexbor/html/html.h>
#include <lexbor/html/interface.h>
#include <lexbor/dom/interfaces/attr.h>   /* lxb_dom_attr_t — the list elem_release_attrs walks */
#include <lexbor/dom/interfaces/document_type.h>
#include <lexbor/dom/interfaces/element.h>
#include <lexbor/dom/interfaces/shadow_root.h>   /* DOM §4.8's node type is the one lexbor's own dispatch drops */

#include "core/dom/document_name_index.h"
#include "check.h"
#include "core/dom/attr_list.h"     /* dom_attr_destroy — the ONE point an Attr's death converges on */
#include "core/dom/document_type.h"  /* document_type_destroy — §4.6's ids are not in the arena lexbor frees them into */
#include "core/dom/node.h"          /* node_template_content — the ONE spelling of where a template's markup is;
                                       node_wrap_forget / node_agent_runtime — the dying node hands its wrapper back */
#include "core/dom/node_heap.h"
#include "core/dom/shadow_root.h"  /* shadow_root_take_owned_by — the ONE spelling of the OWNING element -> shadow
                                      root edge, which is not §4.9's per-flow association and takes no realm */
#include "core/dom/document.h"      /* document_record_names — the record that names this tree writes through it */
#include "core/html/html_parse.h"   /* the ONE place a Document is parsed — the destroy asserts it was that one */
#include "core/dom/node_interface.h"
#include "solver/attr_shadow.h"     /* …and the taint slots keyed on the dying element go with it */
#include "solver/dom_seal.h"        /* …and the seal's name for the dying node */
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */

/* THE TWO ARMS ARE THE TWO WAYS lexbor's KEY IS NOT AN IDENTITY — see node_interface.h for the measurement of
 * each. The doctype is answered by TYPE, which covers one whatever built it: this engine's createDocumentType,
 * the HTML parser's, or lexbor's own `lxb_dom_document_type_interface_clone`, which copies the same zero. The
 * element arm is written as the CREATE side's own test (`tag < LXB_TAG__LAST_ENTRY && ns >= LXB_NS__LAST_ENTRY`
 * is exactly the branch where `lxb_html_interface_create` falls back to a plain `lxb_dom_element_t`) so the two
 * halves read as one statement.
 *
 * EVERYTHING ELSE IS LEXBOR'S, AND THE DCHECK IS WHAT MAKES THAT A STATEMENT RATHER THAN A HOPE. Five node
 * types reach the table: TEXT, COMMENT, ELEMENT, DOCUMENT and DOCUMENT_TYPE (an Attr, a CDATASection, a
 * ProcessingInstruction and a DocumentFragment each get their own case in lexbor's switch and never index it).
 * Of the three left here, each one's creator DOES write the tag its row expects —
 * `lxb_dom_document_create_text_node` and `_create_comment` pass it to create-interface, `lxb_dom_document_init`
 * assigns LXB_TAG__DOCUMENT — so the assert is the standing check that the next creator to forget crashes with
 * a name instead of running another interface's destructor over these bytes. */
static lxb_dom_interface_t *dom_node_interface_free(lxb_dom_interface_t *intrfc)
{
    lxb_dom_node_t *node = intrfc;

    if (node == NULL)
        return NULL;
    /* §4.6's destroy is core/dom/document_type.c's and not lexbor's: lexbor allocates a doctype's two ids out
       of the NODE arena and frees them into the TEXT one, which with the agent-wide arenas of node_heap.h makes
       the two caches alias. document_type.h states the whole of it. */
    if (node->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE)
        return document_type_destroy(lxb_dom_interface_document_type(intrfc));
    if (node->type == LXB_DOM_NODE_TYPE_ELEMENT &&
        node->local_name < LXB_TAG__LAST_ENTRY && node->ns >= LXB_NS__LAST_ENTRY)
        return lxb_dom_element_interface_destroy(intrfc);
    /* DOM §4.8 Interface ShadowRoot IS A DocumentFragment, AND LEXBOR AGREES EVERYWHERE BUT IN THE ONE SWITCH
       THAT FREES IT. `lxb_dom_shadow_root_interface_create` callocs the struct out of `mraw` and
       `lxb_dom_shadow_root_interface_destroy` hands it straight back through the fragment's leaf free, so the
       destructor exists and is arena-correct; what does not exist is any route to it.
       `lxb_html_interface_destroy`'s switch names TEXT, COMMENT, ELEMENT, DOCUMENT, DOCUMENT_TYPE, ATTRIBUTE,
       CDATA_SECTION, DOCUMENT_FRAGMENT and PROCESSING_INSTRUCTION, and LXB_DOM_NODE_TYPE_SHADOW_ROOT is not
       among them — it reaches `default: return NULL`, which is the free that frees nothing.
       SO EVERY SHADOW ROOT THIS ENGINE HAS EVER DESTROYED LOST ITS STRUCT, and the loss is invisible from
       either end: `lxb_dom_node_destroy_deep` walks the children, each of which IS in the switch and dies
       correctly, and the caller gets the NULL it expects back. MEASURED through the production ABI, one
       document parsed and torn down with no scheduler step at all: `el.attachShadow()` leaks 1 node and 0 text
       with an EMPTY shadow tree, 1 and 0 with a `<span>` and a text node under it, 1 and 0 with three of each,
       and 2 and 0 for two hosts — invariant in the subtree and linear in the number of ROOTS, which is the
       struct and nothing else. Upstream never sees it for the reason node_interface.h already gives about the
       other defects in this dispatch: upstream frees the whole arena and destroys no node on its own.
       ANSWERED BY TYPE, like §4.6's doctype above, because the type is what the create wrote — lexbor's
       (local name, namespace) table cannot name a shadow root at all, its `local_name` being the zero
       `lexbor_mraw_calloc` left. */
    if (node->type == LXB_DOM_NODE_TYPE_SHADOW_ROOT)
        return lxb_dom_shadow_root_interface_destroy(lxb_dom_interface_shadow_root(intrfc));
    /* AND NOTHING MAY REACH THE FALL-THROUGH THAT IT ANSWERS `default: return NULL` FOR, which is the arm the
       shadow root sat in. A destructor that frees nothing and reports nothing is the worst shape available to
       this dispatcher: the node's wrapper has already gone back to the identity map one frame up, the caller
       is handed the NULL every arm returns, and the only witness is node_heap.c's teardown count — which
       names an arena, not a type, so it can say a struct survived and never which one. The set below is
       `lxb_html_interface_destroy`'s own switch labels, transcribed; CHARACTER_DATA, SHADOW_ROOT, UNDEF and
       §4.7's three historical types (ENTITY_REFERENCE, ENTITY, NOTATION) are the ones it does not name. A
       type added to lexbor's create side and not to its destroy side now ABORTS at the free instead of
       leaking one struct per node for the life of the agent. */
    DCHECK(node->type == LXB_DOM_NODE_TYPE_ELEMENT   || node->type == LXB_DOM_NODE_TYPE_ATTRIBUTE ||
           node->type == LXB_DOM_NODE_TYPE_TEXT      || node->type == LXB_DOM_NODE_TYPE_CDATA_SECTION ||
           node->type == LXB_DOM_NODE_TYPE_COMMENT   || node->type == LXB_DOM_NODE_TYPE_DOCUMENT ||
           node->type == LXB_DOM_NODE_TYPE_DOCUMENT_TYPE ||
           node->type == LXB_DOM_NODE_TYPE_DOCUMENT_FRAGMENT ||
           node->type == LXB_DOM_NODE_TYPE_PROCESSING_INSTRUCTION,
           "a node is about to be freed through a dispatcher whose switch does not name its TYPE — lexbor "
           "answers `default: return NULL` there, so the struct is kept, the caller is told nothing, and the "
           "only report is a node-arena count at agent teardown that cannot say which type survived. Give the "
           "type its own arm above, beside DOM §4.8's shadow root");
    DCHECK((node->type != LXB_DOM_NODE_TYPE_TEXT     || node->local_name == LXB_TAG__TEXT) &&
           (node->type != LXB_DOM_NODE_TYPE_COMMENT  || node->local_name == LXB_TAG__EM_COMMENT) &&
           (node->type != LXB_DOM_NODE_TYPE_DOCUMENT || node->local_name == LXB_TAG__DOCUMENT),
           "a node is about to be destroyed through lexbor's (local name, namespace) table with a local name "
           "its creator never wrote — the table answers with another interface's destructor, which is how a "
           "doctype came to be freed as an element; answer this type by its TYPE, above");
    return lxb_html_interface_destroy(intrfc);
}

/* HTML §4.12.3'S TEMPLATE CONTENTS ARE REACHED FROM NOWHERE ELSE, AND lexbor FREES THE FRAGMENT WITHOUT THEM.
 * "Each template element has an associated DocumentFragment object that is its template contents", and "The
 * template contents of a template element are not children of the element itself" — DOM §4.7 says the same from
 * its own side, "A DocumentFragment node has an associated host (null or an element in a DIFFERENT node tree)".
 * The OWNERSHIP of that fragment is an inert Document's: §4.12.3 gives "each Document not created by this
 * algorithm … a single Document to act as its proxy for owning the template contents of all its template
 * elements, so that they aren't in a browsing context and thus remain inert (e.g. scripts do not run)"
 * (https://html.spec.whatwg.org/multipage/scripting.html#the-template-element). That Document owns them in the
 * standard's sense and reaches them with nothing: the fragment is not a child of it either, so its own tree
 * stays empty unless a page inserts into it. So in the entire
 * heap the only pointer to a page's template markup is the ELEMENT's `content` field — and
 * `lxb_html_template_element_interface_destroy` destroys that fragment's STRUCT and returns, having freed
 * nothing that was in it. Upstream gets away with it because upstream nukes a per-document arena; this engine
 * has one heap for the agent (core/dom/node_heap.h) and frees node by node, so those nodes are now memory
 * nothing names and node_heap_detach's `ref_count == 0` is what said so.
 *
 * THE OWNER OF THE CONTENTS' LIFETIME IS THE ELEMENT, SO THIS IS WHERE THE FREE GOES — the ONE point every node
 * death converges on, exactly like the interface question above. Putting it in `dom_document_destroy` alone
 * would have covered the smallest of the paths that destroy a template: the per-flow delta's release of a node
 * a flow created (solver/dom_cow.c kind 4) is where `el.innerHTML = '<template>…'` templates die, because
 * `dom_cow_take_private` records every top-level node the fragment parse produced as that flow's creation and
 * the delta destroys it deep when it is discarded. `replaceChildren`, the sanitizer's removal walk and
 * `dom_cow_discard_private` are three more. A destroy that only some callers perform is the shape a leak comes
 * back through.
 *
 * IT IS A WORKLIST AND THE WORKLIST IS THE MODULE'S. `<template><template><template>` is ordinary markup, so
 * template nesting is depth the PAGE chooses; destroying a nested template from inside this function would
 * re-enter it through `lxb_dom_node_destroy_deep` and spend one C frame per level, which is the C stack this
 * engine does not have. So the queue is a module static and only the OUTERMOST entry drains it: a re-entrant
 * call pushes and returns, and the one drain loop below does the work at constant C depth. Nothing is bounded —
 * a queue that cannot grow is a CHECK, never a truncation, because the queue is the only remaining name for
 * those nodes.
 *
 * THE CHILDREN ARE DETACHED BEFORE THEY ARE QUEUED, because lexbor's template destructor frees the fragment
 * struct a few lines later and a queued node whose `parent` still named it would read freed memory at its own
 * `lxb_dom_node_remove`. It is a destroy's unlink and not the removal: §4.2.3's removing steps belong to a DOM
 * operation observed by the page, and no flow's delta restores a fragment that is ceasing to exist.
 *
 * AND THE QUEUE HOLDS TWO KINDS OF SECOND TREE NOW, WHICH IS WHY IT IS NOT NAMED FOR THE TEMPLATE ANY MORE.
 * DOM §4.8's SHADOW ROOT is the other one, and it is the same sentence twice over: not a child of its host, so
 * no walk of `first_child` reaches it; not the element's `content`, so the template arm does not either; and
 * reached from the host and from nowhere in any tree. The nesting argument is identical and it is the PAGE's
 * depth again — a shadow tree may hold a host whose own shadow tree holds another — so the shadow root goes
 * through this same worklist rather than being destroyed inline, and the two kinds share it because they share
 * the reason for it. What differs is one line: a template's contents are queued CHILD BY CHILD because
 * lexbor's template destructor frees the fragment struct itself, and a shadow root is queued WHOLE because
 * nothing else frees it at all — `lxb_dom_node_destroy_deep` on it takes its children and then its own struct
 * through this dispatcher, whose SHADOW_ROOT arm routes to `lxb_dom_shadow_root_interface_destroy`.
 * ITS EDGE IS AN ENGINE FIELD AND NOT A REALM READ, and that is what makes it askable here at all. §4.9's
 * element -> shadow root ASSOCIATION is per flow and lives on the host's JS wrapper, which this function holds
 * no realm to read; the OWNING edge is `lxb_dom_element_t::baseline_shadow_root`, written by
 * core/dom/shadow_root.c only where the attach is BASELINE, and read here through `shadow_root_take_owned_by`,
 * which clears it as it reads so one root cannot be queued twice. A flow's shadow root answers NULL there and
 * is freed by that flow's delta (solver/dom_cow.c kind 4) — one owner each, never both. */
STATIC_ACTIVATION static lxb_dom_node_t **g_second_tree_queue;
STATIC_ACTIVATION static size_t g_second_tree_cap;
STATIC_ACTIVATION static size_t g_second_tree_n;
STATIC_ACTIVATION static int g_second_tree_draining;

static void second_tree_queue_push(lxb_dom_node_t *n)
{
    /* The node document must still hold the agent's heap. §4.12.3's "establish the template contents" gives the
       fragment the inert owner as its node document, a Document whose own tree is usually empty, so its destroy
       never reaches these nodes and `node_heap_detach` NULLs its `mraw`. dom_document_destroy destroys a
       document's inert owner after the document's own nodes; a template freed after that is what this names. */
    DCHECK(n->owner_document != NULL && n->owner_document->mraw != NULL,
           "a second tree is being queued for destruction with its NODE DOCUMENT already detached from the "
           "agent's DOM heap. For a <template>'s contents that is the ordering HTML §4.12.3 creates: it gives "
           "them an inert owner document whose own tree is empty, so that document is destroyed without ever "
           "reaching them — order the inert owner's destroy after every document whose templates it owns. A "
           "DOM §4.8 shadow root's node document is the HOST's, which is being destroyed right now and still "
           "holds its arenas, so this arm firing for one means the host outlived its own document");
    if (g_second_tree_n == g_second_tree_cap) {
        size_t want = g_second_tree_cap ? g_second_tree_cap * 2 : 8;
        /* PLAIN realloc, NOT solver/reclaim.h's: this runs on the FREE path, and selling a flow to fund it
           would re-enter the delta release that is walking the very tree being torn down. */
        lxb_dom_node_t **v = realloc(g_second_tree_queue, sizeof *v * want);

        CHECK(v != NULL, "a second tree could not be queued for destruction — this queue is the only remaining "
                         "name for those nodes (HTML §4.12.3's template contents, or DOM §4.8's shadow root), "
                         "so a failed grow is that whole tree leaked and there is no bound to trade against "
                         "it");
        g_second_tree_queue = v;
        g_second_tree_cap = want;
    }
    g_second_tree_queue[g_second_tree_n++] = n;
}

/* DOM §4.9'S ATTRIBUTES ARE THE SECOND STRUCTURE REACHED FROM A NODE THAT NO WALK OF CHILDREN SEES, AND FOR AN
 * HTML ELEMENT NOTHING IN LEXBOR'S TABLE FREES THEM. "An element has an attribute list, which is a list of
 * zero or more attributes" (https://dom.spec.whatwg.org/#concept-element-attribute), and an attribute is a NODE
 * whose parent is always null — solver/dom_cow.c says the same thing from §4.5's side, "an element's attributes
 * are not its descendants" — so `first_child` has never reached one, exactly as it has never reached a
 * template's contents.
 *
 * WHICH DESTRUCTOR RUNS IS WHAT DECIDES IT, and only one of them does the walk.
 * `lxb_dom_element_interface_destroy` iterates `first_attr` and destroys every Attr; it is reached for an
 * element lexbor built as a plain `lxb_dom_element_t` — the foreign-namespace arm of dom_node_interface_free
 * above, and lexbor's own unknown-tag-outside-HTML case. EVERY other element goes to
 * `lxb_html_interface_res_destructor[local_name][ns]` or `lxb_html_unknown_element_interface_destroy`, and
 * every one of those is the same single line, `lxb_dom_node_interface_destroy(node)`, which frees the element's
 * own struct and follows nothing. So on a page of HTML every attribute of every element was memory nothing
 * named: per attribute with a value, the Attr struct and the `lexbor_str_t` header out of the NODE arena and
 * its bytes out of the TEXT arena — three allocations in a 2:1 ratio, which is what node_heap.c's teardown
 * assert was counting when it reported 14 nodes against 7 text for a document holding seven attributes.
 * Upstream never sees it for the reason node_interface.h already gives about the other two defects in this
 * dispatch: upstream frees the whole arena and destroys no node on its own.
 *
 * SO THE LIST IS RELEASED HERE, at the one point every node death converges on, and the element is left holding
 * none — the arm that does reach `lxb_dom_element_interface_destroy` then walks an empty list, which is what
 * keeps this ONE statement rather than two that would have to agree about which elements each covers.
 * NO QUEUE, unlike the template contents: an Attr has no children, and `lxb_dom_attr_interface_destroy` is
 * lexbor's leaf free rather than a dispatch through `doc->destroy_interface`, so this cannot re-enter and costs
 * one C frame however long the list is.
 *
 * THE FREE IS `dom_attr_destroy` AND NOT LEXBOR'S, because an Attr is the ONE node kind whose death does not
 * reach this dispatcher, and attr_list.c is the point that plays this function's role for it: it hands the
 * attribute's wrapper back to the identity map and its slots back to the taint shadow before the struct goes.
 * Calling lexbor's leaf destructor here instead would be a SECOND place an Attr dies — and it was, which is
 * exactly how those two maps came to be left naming an address lexbor then handed out again. §4.9's `element`
 * is cleared for the whole list at once rather than per attribute through "remove an attribute": the list is
 * ceasing to exist along with the element that owns it, so there is no list left to unlink from and no removal
 * for the page to observe (the same reading that makes the template drain above `_wo_events`). It is unlinked
 * from the element BEFORE any struct is freed, so nothing can reach a freed attribute through it in between.
 *
 * AND THE ELEMENT'S OWN TAINT SLOTS GO WITH IT. The shadow (solver/attr_shadow.h) is keyed on an ELEMENT or on
 * an Attr, and an element's key covers both a content attribute's provenance and a DOM property's
 * (`textContent`, an input's value/checked/selected-files), so the element's death is what releases them. The
 * key is an ADDRESS out of the agent's node heap, so an entry left behind is inherited by whatever lexbor
 * allocates there next — a fresh element reading a destroyed one's taint, which is a wrong @S answer with
 * nothing to say so. */
static void elem_release_attrs(lxb_dom_node_t *node)
{
    lxb_dom_element_t *el;
    lxb_dom_attr_t *a, *next;

    if (node->type != LXB_DOM_NODE_TYPE_ELEMENT)
        return;
    el = lxb_dom_interface_element(node);
    a = el->first_attr;
    el->first_attr = el->last_attr = NULL;
    el->attr_id = el->attr_class = NULL;
    for (; a != NULL; a = next) {
        next = a->next;
        DCHECK(a->owner == el,
               "an attribute in this element's list names a different element as its owner — §4.9's list and "
               "the attribute's `element` are two spellings of ONE edge (attr_list.c writes both in each of "
               "attach/detach/replace), so a disagreement here means the free below takes an attribute out of "
               "a list that is still holding it");
        a->owner = NULL;
        dom_attr_destroy(a);
    }
    attr_shadow_forget(node_agent_runtime(), el);
}

static lxb_dom_interface_t *dom_node_interface_destroy(lxb_dom_interface_t *intrfc)
{
    lxb_dom_node_t *node = intrfc, *content, *child, *shadow;
    lxb_dom_interface_t *r;

    if (node == NULL)
        return NULL;
    /* DOM §4.8's SHADOW ROOT — the second kind of second tree, queued WHOLE. Before the template arm only
       because the two are independent and one of them has to be first; a node cannot be both, since a
       `<template>` is not a valid shadow host name and §4.9 step 2 refuses it. */
    shadow = shadow_root_take_owned_by(node);
    if (shadow != NULL)
        second_tree_queue_push(shadow);
    content = node_template_content(node);
    if (content != NULL) {
        while ((child = content->first_child) != NULL) {
            lxb_dom_node_destroy_unlink(child);
            second_tree_queue_push(child);
        }
        /* THE FRAGMENT ITSELF DIES HERE AND NOWHERE ELSE, so its wrapper goes back here. Its CHILDREN are
           queued above and each reaches this function on its own; the fragment does not. lexbor's template
           destructor frees its struct through `lxb_dom_document_fragment_interface_destroy`, a leaf free that
           never passes through `doc->destroy_interface` — and `t.content` is precisely the node a page holds a
           wrapper for. */
        node_wrap_forget(content);
    }
    elem_release_attrs(node);
    /* THE NODE HANDS ITS WRAPPER BACK BEFORE ITS BYTES GO, and this is the whole of where that happens.
     *
     * A NODE'S DEATH IS ONE EVENT AND IT IS THIS ONE. The map used to be swept by a walk in solver/dom_cow.c
     * that ran BEFORE four of the calls that destroy a subtree — and the sentence that stood here said so, as
     * if "the four paths" were a closed set. It never was: `dom_document_destroy` below, and every caller of
     * it in solve_html.c, solve.c, main.c and test_forced.c, destroyed a whole document's nodes with no sweep
     * anywhere near them. That was survivable while the arenas were a document's own, because the addresses
     * died with the document; since core/dom/node_heap.h made them the AGENT's, an address freed by one
     * document's destroy is handed straight back out to the live page document's next allocation, and a
     * surviving entry is then a wrapper whose opaque names another node's bytes.
     * A LIST OF CALLERS THAT MUST REMEMBER IS HOW THE FIFTH CALLER CAME TO EXIST, so there is no list: the
     * dispatcher is what lexbor reaches for every `lxb_dom_node_destroy` and every `_destroy_deep`, whoever
     * calls them, and the forget is one line inside it. Nothing has to be added anywhere for a new caller to
     * be covered, which is the only property that makes this statement true rather than currently true. */
    node_wrap_forget(node);
    dom_seal_forget(node);
    document_name_index_node_destroying(node);
    r = dom_node_interface_free(intrfc);
    if (!g_second_tree_draining) {
        g_second_tree_draining = 1;
        /* Every entry is an independent DETACHED subtree, so the order among them is free; LIFO keeps the queue
           shallow, and each `destroy_deep` re-enters the function above, which pushes rather than descends. */
        while (g_second_tree_n > 0)
            lxb_dom_node_destroy_deep(g_second_tree_queue[--g_second_tree_n]);
        g_second_tree_draining = 0;
        /* The buffer goes back with the work: a queue kept between destroys is an allocation the agent's own
           teardown has nobody to name. */
        free(g_second_tree_queue);
        g_second_tree_queue = NULL;
        g_second_tree_cap = 0;
    }
    return r;
}

/* An INHERITED document (§13.4's fragment parser, element.c's `own_context` document) is built by
   `lxb_dom_document_init` with a non-NULL owner, which points its document node at the OWNER; every node
   `lxb_dom_node_interface_create` then makes is stamped with `lxb_dom_document_owner(document)`. So the field
   the destroy reads belongs to the owner, and installing on the inherited struct would write the one pointer
   nothing reads. `lxb_dom_document_owner` answers the document itself when it is original, so this is one
   resolution and not a branch. */
static lxb_dom_document_t *dom_document_of_nodes(lxb_dom_document_t *doc)
{
    DCHECK(doc != NULL, "the owner of no document was asked for");
    return lxb_dom_document_owner(doc);
}

int dom_document_owns_node_interfaces(lxb_dom_document_t *doc)
{
    return doc != NULL && dom_document_of_nodes(doc)->destroy_interface == dom_node_interface_destroy;
}

/* IT DOES NOT DECIDE THE FAILURE POLICY, deliberately: an allocation failure is returned exactly as lexbor
   returned it, so each caller keeps the sentence it already had. `core/frame/navigable.c`'s is the reason —
   its OOM message is not about the document at all, it is the heap-diagnosis note telling the reader to check
   `@HEAP`'s `childRealms` before believing a Document is what filled the heap, and a constructor shared by
   seventeen callers is the wrong place for one caller's measurement. */
lxb_html_document_t *dom_document_create(void)
{
    lxb_html_document_t *dom;
    lxb_dom_document_t *doc;

    document_name_index_install();   /* before the first node of any document is linked */
    /* Before the first template exists: lexbor's template constructor asks HTML §4.12.3's owner through it. Set
       once, by the first document, which boot creates before any flow runs. */
    if (lxb_html_template_contents_owner_get() != document_template_contents_owner)
        lxb_html_template_contents_owner_set(document_template_contents_owner);
    dom = lxb_html_document_create();

    if (dom == NULL)
        return NULL;
    doc = dom_document_of_nodes(lxb_dom_interface_document(dom));
    /* EVERY document in this engine is an lxb_html_document_t, so the only thing this may replace is lexbor's
       HTML dispatcher. A third one means a document was built by something this file has never seen, and
       installing over it would silently drop whatever that dispatcher knew. */
    DCHECK(doc->destroy_interface == lxb_html_interface_destroy,
           "a freshly created document already destroys its nodes through a dispatcher that is not lexbor's "
           "HTML one — name the third one here before it is overwritten");
    doc->destroy_interface = dom_node_interface_destroy;
    /* AND ITS PARSES' TOKEN ATTRIBUTE VALUES HAVE AN OWNER — see core/html/html_parse.h. It goes on the same
       resolved document as the dispatcher above and for the identical reason: `lxb_dom_element_attr_append`
       reads `attr_mutation` off `lxb_dom_interface_node(element)->owner_document`, so the field the DOM reads
       is the owner's and installing on an inherited struct would write the one pointer nothing reads. That is
       also what covers §13.4's fragment parse, whose temporary document stamps every element and Attr it makes
       with this one while carrying lexbor's own HTML attribute steps in its own field —
       `lxb_html_document_mutation_init` installs those on every HTML document at creation, which is also what
       this install composes over rather than replaces. */
    html_parse_own_token_values(doc);
    /* AND THE ARENAS ARE THE AGENT'S, from here rather than from the first adopt — see core/dom/node_heap.h.
       Here, because it is the only moment the document has none of its own bytes yet, and because a document
       that reached its first node with private arenas can never be given the agent's afterwards. */
    node_heap_attach(doc);
    return dom;
}

void dom_document_destroy(lxb_html_document_t *dom)
{
    lxb_dom_document_t *doc;
    lxb_dom_node_t *child;

    DCHECK(dom != NULL, "no document was destroyed");
    doc = lxb_dom_interface_document(dom);
    DCHECK(dom_document_owns_node_interfaces(doc),
           "a document is being destroyed that does not destroy its nodes through this engine's dispatcher — "
           "it was not built by dom_document_create, so it never took the agent's heap and this entry would "
           "hand back arenas it does not hold");
    /* AND ITS PARSE WENT THROUGH core/html/html_parse.h, asked here because this is the one line every
       document reaches and because a list of parse call sites that must remember is how the next one comes to
       be forgotten. `lxb_html_document_parse` CREATES the parser it uses, so a document that reached lexbor's
       entry directly is holding a tokenizer this engine never took ownership of — and every attribute value
       that parse read and tree construction did not adopt is left in the agent's text arena with nothing
       naming it, which node_heap_detach then reports as a count with no cause. */
    DCHECK(html_parse_owns_tokens_of(doc),
           "a document is being destroyed whose parse did not go through core/html/html_parse.h — it holds an "
           "HTML parser this engine did not build, so its tokens' attribute values had no owner and every "
           "duplicate attribute, every re-attributed `<html>`/`<body>` attribute and every doctype id in that "
           "markup is one text allocation the agent's heap can never give back");
    /* AND NO `Document` RECORD STILL NAMES IT, which is the one ORDER a document's death has and the one this
       entry could not previously state. A record holds an UNCOUNTED raw pointer to this tree and CLEARS that
       tree's back pointer as it is released (core/dom/document.c's doc_rec_release), so a record that outlives
       its tree turns its own release into a use-after-free WRITE into the arenas this function is about to
       hand back.
       IT IS SILENT, WHICH IS WHY IT IS AN ASSERT AND NOT A COMMENT: the write lands in a recycled chunk, the
       allocator notices at the NEXT unrelated free it walks past, and what a reader is handed is an abort
       inside whatever object happened to be adjacent — a plausible diagnosis naming a component that did
       nothing wrong. Measured: the write clobbered a chunk the JS heap later reused, and the process died in
       `free_object` running a class finalizer for a record that was entirely correct.
       BOTH CORRECT PATHS ALREADY HOLD THE ORDER AND EACH SAYS SO. solver/dom_cow.c's destroy releases the
       record and then calls this — "THE RECORD NAMES THE TREE, so it cannot outlive it" — and core/dom's own
       realm teardown releases the record before it destroys the trees that record owns. A caller reaching here
       with a record live is a THIRD path, and the remedy is the order rather than a guard: release the record
       first (document_record_release), or move the destroy to where the record's release has already run. */
    DCHECK(!document_record_names(dom),
           "a document is being destroyed while a `Document` record still names it — the record holds a raw "
           "pointer to this tree and WRITES through it when it is released, so that release becomes a "
           "use-after-free write into memory this line is about to free, and the corruption surfaces at an "
           "unrelated allocation with nothing naming the cause. Release the record first, or destroy the tree "
           "after the release that clears it");
    /* `lxb_dom_node_destroy_deep` DETACHES each node before it frees it, so the document's child list drains
       as the loop runs; it is iterative, so the depth of the page's markup costs no C stack. */
    html_parse_document_destroying(doc);
    while ((child = doc->node.first_child) != NULL)
        lxb_dom_node_destroy_deep(child);
    /* HTML §4.12.3's inert template document is this document's: the contents it owns died with the templates
       above, and it borrows this document's name tables, which the destroy below frees. */
    if (doc->template_contents_owner != NULL) {
        DCHECK(doc->template_contents_owner->inert_template &&
               doc->template_contents_owner->template_contents_owner == NULL,
               "a document's template contents owner is not an inert template document, or has one of its own; "
               "§4.12.3 makes an inert document its own owner");
        dom_document_destroy(lxb_html_interface_document(doc->template_contents_owner));
        doc->template_contents_owner = NULL;
    }
    /* THE DOCUMENT'S OWN NODE IS THE ONE NODE THIS FUNCTION FREES WITHOUT THE DISPATCHER, so it is the one
       node whose wrapper this function has to hand back itself. `lxb_html_document_destroy` frees the struct
       directly, and `document` is a node a page wraps on its very first statement. */
    node_wrap_forget(&doc->node);
    node_heap_detach(doc);
    lxb_html_document_destroy(dom);
}

lxb_dom_interface_t *dom_element_interface_create(lxb_dom_document_t *doc, lxb_tag_id_t tag, lxb_ns_id_t ns)
{
    DCHECK(doc != NULL, "an element interface was created in no document");
    /* THE PROPERTY IS ASSERTED HERE, NOT ESTABLISHED HERE — see node_interface.h on why an on-demand install
       is the wrong shape. A document reaching this line without the dispatcher was built by something that
       bypassed dom_document_create, and every node it ever destroys is destroyed by whatever lexbor's table
       happens to hold at the key it re-derives. */
    DCHECK(dom_document_owns_node_interfaces(doc),
           "an element is being created in a document that still destroys its nodes through lexbor's "
           "dispatcher — it was not built by dom_document_create, which is the only place a Document is made");
    return lxb_dom_document_create_interface(doc, tag, ns);
}
