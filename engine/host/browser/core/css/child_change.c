/* What a change of a node's children reaches: see core/css/child_change.h. */
#include <string.h>

#include "check.h"
#include "core/css/child_change.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"
#include "core/dom/element_table.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/layout/layout_job.h"
#include "core/rendering/visual_update.h"
#include "solver/engine.h"
#include "solver/flow.h"

/* Whether a component reads the children of `el` for a box or a style of another element: what a select shows of its options, what
   SVG paints of a definition and what a formula is made of, wherever those stand, and the text `dir=auto` is resolved from. */
static bool cc_is_read_elsewhere(lxb_dom_element_t *el)
{
    static const char *const READS[] = { "option", "optgroup", "select", "datalist", "template" };
    const lxb_char_t *name;
    size_t len;

    if (lxb_dom_interface_node(el)->ns != LXB_NS_HTML) return true;
    if (lxb_dom_element_get_attribute(el, (const lxb_char_t *)"dir", 3, &len) != NULL) return true;
    name = lxb_dom_element_local_name(el, &len);
    for (size_t i = 0; i < sizeof READS / sizeof READS[0]; i++)
        if (len == strlen(READS[i]) && memcmp(name, READS[i], len) == 0) return true;
    return false;
}

/* Whether `display: none` on `parent` or above it leaves what is under `parent` without a box, and nothing that has one reads
   it. Asked of a kept layout, whose styles say so.
   Named residual. Not covered: a world that forks, where a style may rest on an unknown and its match is a question that only a
   step machine can fork on. Next diff: the parent's `display` asked by the insert and remove machines before they write. Its
   absence shows as `_layoutJobsKept` standing for a script put into the head between two reads of layout in such a world. */
static bool cc_is_boxless(lxb_dom_node_t *parent)
{
    LayoutJob *job;
    bool none = false;

    if (parent->type != LXB_DOM_NODE_TYPE_ELEMENT || engine_session_forks()) return false;
    for (lxb_dom_node_t *n = parent; n != NULL && n->type != LXB_DOM_NODE_TYPE_DOCUMENT; n = flat_tree_parent(n))
        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || cc_is_read_elsewhere(lxb_dom_interface_element(n))) return false;
    job = layout_job_take();
    layout_job_enter(job);
    for (lxb_dom_node_t *n = parent; !none && n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT; n = flat_tree_parent(n))
        none = css_display_spells(css_computed_display(lxb_dom_interface_element(n)), CSS_KEYWORD_NONE);
    layout_job_leave(job);
    layout_job_release(job);
    return none;
}

/* Whether `n` is an element whose presence alone moves a style or a box of the document, by HTML and not by a selector: the
   colour schemes, the viewport and the base URL a `meta` or a `base` states. A style sheet's owner raises its own change. */
static bool cc_states_document(lxb_dom_node_t *n)
{
    return n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
           (n->ns != LXB_NS_HTML || n->local_name == LXB_TAG_META || n->local_name == LXB_TAG_BASE);
}

/* Whether a change below `parent`, which is boxless, stays there: nothing in `node` moves what a selector, HTML or the kept
   layout says of the rest. */
static bool cc_stays(lxb_dom_node_t *parent, lxb_dom_node_t *node)
{
    ElementTable reached = { 0 };
    CssomChangeEffect effect;
    LayoutJob *job;

    for (lxb_dom_node_t *n = node; n != NULL; n = node_next_in(n, node))
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT &&
            (cc_states_document(n) || layout_job_kept_names(lxb_dom_interface_element(n))))
            return false;
    job = layout_job_take();
    layout_job_enter(job);
    effect = cssom_child_change_effect(lxb_dom_interface_element(parent), node, &reached);
    layout_job_leave(job);
    layout_job_release(job);
    element_table_release(&reached);
    return effect == CSSOM_CHANGE_NONE;
}

void child_change_written(lxb_dom_node_t *parent, lxb_dom_node_t *node)
{
    static const ElementTable NONE = { 0 };

    DCHECK(parent != NULL && node != NULL, "a child came or went with no parent, or none did");
    if (layout_job_kept() && css_cascade_tree_is_shown(parent) && cc_is_boxless(parent)) {
        if (cc_stays(parent, node)) {
            flow_running_cascade_reach_written(&NONE, false);
            return;
        }
        /* The children changed steps ask child_change_is_unseen, which knows of the parent alone. */
        visual_update_document_changed(parent->owner_document);
    }
    css_cascade_tree_written(parent);
}

bool child_change_is_unseen(lxb_dom_node_t *parent)
{
    if (!css_cascade_tree_is_shown(parent)) return true;
    return layout_job_kept() && cc_is_boxless(parent);
}
