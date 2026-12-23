/* What an attribute's write reaches: see core/css/attribute_change.h. */
#include <string.h>

#include "check.h"
#include "core/css/attribute_change.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_style_declaration.h"
#include "core/dom/element_table.h"
#include "core/dom/node.h"
#include "core/layout/layout_job.h"
#include "core/rendering/visual_update.h"

bool attribute_change_is_weighed(const char *ns, const char *local)
{
    return (ns == NULL || *ns == '\0') && (strcmp(local, "class") == 0 || strcmp(local, "style") == 0 ||
                                           strncmp(local, "data-", 5) == 0 || strncmp(local, "aria-", 5) == 0);
}

/* What the write reaches; anything where a style of the document cannot be told to stand. */
static CssomChangeEffect ac_effect(lxb_dom_element_t *el, const RuleAttributeChange *change, ElementTable *reached)
{
    CssomChangeEffect effect;
    LayoutJob *job;

    if (!node_is_connected(lxb_dom_interface_node(el))) return CSSOM_CHANGE_NONE;
    /* A block's exact values are not in its text, so a `style` is weighed by its declarations. */
    if (strcmp(change->local, "style") != 0 && change->was != NULL && change->now != NULL && change->was_len == change->now_len &&
        memcmp(change->was, change->now, change->now_len) == 0)
        return CSSOM_CHANGE_NONE;
    job = layout_job_take();
    layout_job_enter(job);
    effect = cssom_attribute_change_effect(el, change, reached);
    layout_job_leave(job);
    layout_job_release(job);
    return effect;
}

void attribute_change_written(lxb_dom_element_t *el, const char *ns, const char *local, const lxb_char_t *was, size_t was_len,
                              const lxb_char_t *now, size_t now_len, bool stated)
{
    const RuleAttributeChange change = { local, was, now, was_len, now_len };
    const bool weighed = attribute_change_is_weighed(ns, local);
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    ElementTable reached = { 0 };
    CssomChangeEffect effect = CSSOM_CHANGE_ANY;

    if (weighed && stated && layout_job_kept()) effect = ac_effect(el, &change, &reached);
    if (effect != CSSOM_CHANGE_ANY) {
        /* A write that reaches nothing is one all the same: a live collection's memo is stamped with them. */
        css_cascade_element_reach_written(n, &reached, effect == CSSOM_CHANGE_LAYOUT ? CSS_REACH_LAYOUT : CSS_REACH_INK);
    } else {
        css_cascade_input_written();
        if (weighed) visual_update_element_changed(el);
    }
    element_table_release(&reached);
}
