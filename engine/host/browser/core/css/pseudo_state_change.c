/* What a changing element state reaches: see core/css/pseudo_state_change.h. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

#include "check.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_style_declaration.h"
#include "core/css/pseudo_state_change.h"
#include "core/dom/flat_tree.h"
#include "core/html/html_form.h"
#include "core/layout/layout_job.h"
#include "core/rendering/visual_update.h"

/* The elements whose state changes, each once. */
typedef struct {
    lxb_dom_element_t **v;
    size_t              n, cap;
} PscSet;

static bool psc_has(const PscSet *s, const lxb_dom_node_t *n)
{
    size_t i;

    for (i = 0; i < s->n; i++)
        if (lxb_dom_interface_node(s->v[i]) == n) return true;
    return false;
}

static void psc_add(PscSet *s, lxb_dom_node_t *n)
{
    if (n == NULL || n->type != LXB_DOM_NODE_TYPE_ELEMENT || psc_has(s, n)) return;
    if (s->n == s->cap) {
        s->cap = s->cap ? s->cap * 2 : 32;
        s->v = lexbor_realloc(s->v, s->cap * sizeof *s->v);
        CHECK(s->v != NULL, "pseudo-state-oom: the elements whose state changes could not be listed");
    }
    s->v[s->n++] = lxb_dom_interface_element(n);
}

/* The elements HTML §4.16.3 "Pseudo-classes" designates by `n`: it, its flat tree ancestors, and the labeled control of
   each that is a label, as core/input/mouse_pointer.c's mouse_pointer_designates reads them. */
static void psc_designated(JSContext *docctx, lxb_dom_node_t *n, bool labels, PscSet *out)
{
    for (; n != NULL; n = flat_tree_parent(n)) {
        psc_add(out, n);
        if (labels) psc_add(out, html_form_label_control(docctx, n));
    }
}

/* The elements in one of the two and not in the other, taken into `out`. */
static void psc_difference(const PscSet *a, const PscSet *b, PscSet *out)
{
    size_t i;

    for (i = 0; i < a->n; i++)
        if (!psc_has(b, lxb_dom_interface_node(a->v[i]))) psc_add(out, lxb_dom_interface_node(a->v[i]));
    for (i = 0; i < b->n; i++)
        if (!psc_has(a, lxb_dom_interface_node(b->v[i]))) psc_add(out, lxb_dom_interface_node(b->v[i]));
}

/* `floor`, or more where an author rule the flow's kept styles were resolved under reads `state` on one of `s`, with the elements
   whose rules it moves taken into `reached`. */
static CssomChangeEffect psc_effect(RuleFeatureState state, const PscSet *s, CssomChangeEffect floor, ElementTable *reached)
{
    CssomChangeEffect effect;
    LayoutJob *job;

    if (floor == CSSOM_CHANGE_ANY || s->n == 0) return floor;
    job = layout_job_take();
    layout_job_enter(job);
    effect = cssom_state_change_effect(state, s->v, s->n, reached);
    layout_job_leave(job);
    layout_job_release(job);
    return effect > floor ? effect : floor;
}

/* The write the change is, and the end of `reached`. */
static void psc_write(const lxb_dom_node_t *n, CssomChangeEffect effect, ElementTable *reached)
{
    if (effect == CSSOM_CHANGE_ANY)
        css_cascade_element_state_written(n);
    else if (effect != CSSOM_CHANGE_NONE)
        css_cascade_element_reach_written(n, reached, effect == CSSOM_CHANGE_LAYOUT ? CSS_REACH_LAYOUT : CSS_REACH_INK);
    element_table_release(reached);
}

void pseudo_state_designation_changing(JSContext *docctx, RuleFeatureState state, lxb_dom_node_t *was, lxb_dom_node_t *now)
{
    PscSet from = { 0 }, to = { 0 }, flips = { 0 };
    ElementTable reached = { 0 };

    DCHECK(state == RULE_FEATURE_HOVER || state == RULE_FEATURE_ACTIVE,
           "a designation changed for a state the pointer does not designate");
    DCHECK(was != now, "a designation changed to the element that has it");
    if (!layout_job_kept()) {
        css_cascade_element_state_written(now != NULL ? now : was);
        return;
    }
    psc_designated(docctx, was, true, &from);
    psc_designated(docctx, now, true, &to);
    psc_difference(&from, &to, &flips);
    psc_write(now != NULL ? now : was, psc_effect(state, &flips, CSSOM_CHANGE_NONE, &reached), &reached);
    free(from.v);
    free(to.v);
    free(flips.v);
}

void pseudo_state_focus_changing(JSContext *docctx, lxb_dom_node_t *was, bool was_indicated, lxb_dom_node_t *now,
                                 bool now_indicated)
{
    PscSet from = { 0 }, to = { 0 }, flips = { 0 }, ends = { 0 }, seen = { 0 };
    ElementTable reached = { 0 };
    CssomChangeEffect effect;

    if (!layout_job_kept()) {
        css_cascade_element_state_written(now != NULL ? now : was);
        return;
    }
    if (was != now) {
        psc_add(&ends, was);
        psc_add(&ends, now);
    }
    if (was_indicated && !(was == now && now_indicated)) psc_add(&seen, was);
    if (now_indicated && !(was == now && was_indicated)) psc_add(&seen, now);
    psc_designated(docctx, was, false, &from);
    psc_designated(docctx, now, false, &to);
    psc_difference(&from, &to, &flips);
    /* The UA origin's own readings (core/css/css_style_declaration.c): HTML §15.3's `:focus-visible { outline: auto }`,
       and the colours of a focused select's checked options, which are ink. */
    effect = CSSOM_CHANGE_NONE;
    for (size_t i = 0; i < seen.n; i++) (void)element_table_put(&reached, seen.v[i]);
    if (was != NULL && was->local_name == LXB_TAG_SELECT) (void)element_table_put(&reached, lxb_dom_interface_element(was));
    if (now != NULL && now->local_name == LXB_TAG_SELECT) (void)element_table_put(&reached, lxb_dom_interface_element(now));
    if (reached.n > 0) effect = CSSOM_CHANGE_INK;
    effect = psc_effect(RULE_FEATURE_FOCUS, &ends, effect, &reached);
    effect = psc_effect(RULE_FEATURE_FOCUS_VISIBLE, &seen, effect, &reached);
    effect = psc_effect(RULE_FEATURE_FOCUS_WITHIN, &flips, effect, &reached);
    psc_write(now != NULL ? now : was, effect, &reached);
    free(from.v);
    free(to.v);
    free(flips.v);
    free(ends.v);
    free(seen.v);
}
