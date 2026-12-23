/*
 * Copyright (C) 2021-2025 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#include "lexbor/selectors/selectors.h"

#include <string.h>

#include <math.h>


static lxb_status_t
lxb_selectors_tree(lxb_selectors_t *selectors, lxb_dom_node_t *root);

static lxb_status_t
lxb_selectors_run(lxb_selectors_t *selectors, lxb_dom_node_t *node);

static lxb_selectors_entry_t *
lxb_selectors_state_find(lxb_selectors_t *selectors,
                         lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_state_find_forward(lxb_selectors_t *selectors,
                                 lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_state_found_check(lxb_selectors_t *selectors,
                                lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_state_found_check_forward(lxb_selectors_t *selectors,
                                        lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_state_found(lxb_selectors_t *selectors,
                          lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_state_found_forward(lxb_selectors_t *selectors,
                                  lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_state_not_found(lxb_selectors_t *selectors,
                              lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_state_not_found_forward(lxb_selectors_t *selectors,
                                      lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_next_list(lxb_selectors_t *selectors,
                        lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_next_list_forward(lxb_selectors_t *selectors,
                                lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_make_following(lxb_selectors_t *selectors,
                             lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_make_following_forward(lxb_selectors_t *selectors,
                                     lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_state_after_find(lxb_selectors_t *selectors,
                               lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_state_after_not(lxb_selectors_t *selectors,
                              lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_state_after_nth_child(lxb_selectors_t *selectors,
                                    lxb_selectors_entry_t *entry);

static lxb_selectors_entry_t *
lxb_selectors_state_nth_child_found(lxb_selectors_t *selectors,
                                    lxb_selectors_entry_t *entry);

static bool
lxb_selectors_match(lxb_selectors_t *selectors, lxb_selectors_entry_t *entry,
                    lxb_dom_node_t *node);

static bool
lxb_selectors_match_element(const lxb_css_selector_t *selector,
                            lxb_dom_node_t *node, lxb_selectors_entry_t *entry);

static bool
lxb_selectors_match_id(lxb_selectors_t *selectors,
                       const lxb_css_selector_t *selector, lxb_dom_node_t *node);

static bool
lxb_selectors_match_class(const lexbor_str_t *target, const lexbor_str_t *src,
                          bool quirks);

static bool
lxb_selectors_match_attribute(lxb_selectors_t *selectors,
                              const lxb_css_selector_t *selector,
                              lxb_dom_node_t *node, lxb_selectors_entry_t *entry);

/*
 * THE VALUE THIS MATCH IS DECIDED FROM -- see lxb_selectors_host_cb_t.attr_value_read. It is spelled once,
 * here, because three arms below read an attribute's value and a per-arm copy of the NULL test is three
 * places for the seam to go missing from; an embedder that installed no table at all is a matcher that asks
 * nothing, which is the same deliberate NULL the table's own declaration describes.
 *
 * IT RETURNS THE VALUE TO COMPARE AGAINST, so the substitution happens in ONE place and no arm below can
 * decide against the tree's bytes while another decides against the host's. `value` is what the tree holds
 * and is what comes back whenever the host declines, which is every embedder that installs no table and every
 * attribute the host has nothing to say about. `buf` is scratch the CALLER owns for the length of its own
 * comparison; the bytes the host writes into it are the host's and are neither freed nor written here.
 *
 * AND `NULL` IS THE THIRD ANSWER -- LXB_SELECTORS_VALUE_UNDETERMINED, which is the host saying there is no
 * byte string this comparison may be decided against. NULL is unambiguous HERE and nowhere else in this
 * file: every one of the three callers has already refused an attribute whose value is NULL before it gets
 * this far (`attr_class->value == NULL`, `attr_id->value == NULL`, and the `&lxb_blank_str` substitution),
 * so a NULL coming back can only be this. A caller that forgets the test dereferences it, which is the
 * direction to fail in -- the alternative is an out-parameter whose unchecked arm answers against a
 * placeholder and says nothing.
 *
 * THE BIT IS SET HERE AND NOT AT THE CALLERS so there is ONE statement of the rule. `selectors->current` is
 * the scope being evaluated -- a `:not()`'s own scope inside a `:not()`, the top-level one outside -- which
 * is what keeps an undetermined read inside a nested list from leaking past that list's own answer.
 *
 * NAMED RESIDUAL -- THE AND DIRECTION IS COARSE. What is not covered: an undetermined read behaves as
 * no-match in control flow, so a COMPOUND abandons at the undetermined member and never reaches a later
 * member that would have decided it FALSE -- `.absent[att=x]` is evaluated right-to-left, asks here first,
 * and is reported UNKNOWN where `.absent` makes it false under every value the attribute could hold. That
 * is sound (it keeps an arm that could have been dropped) and it is not tight. What the next diff builds:
 * lxb_selectors_match answering a three-valued lxb_selectors_tri_t rather than a bool, so a compound can
 * carry an undetermined member forward and still short-circuit on a definite false -- which needs the
 * conclusion to distinguish "this attempt was provisional" from "this scope saw an unknown", and so needs a
 * per-attempt flag that the backtracking in lxb_selectors_state_not_found can clear. HOW ITS ABSENCE WOULD
 * SHOW: the agent's matcher reporting an undetermined answer for a selector one of whose simple selectors
 * the element definitely fails.
 */
static const lexbor_str_t *
lxb_selectors_host_attr_value(lxb_selectors_t *selectors, const lxb_dom_node_t *node,
                              const lxb_dom_attr_t *attr,
                              const lxb_selectors_predicate_t *pred, lexbor_str_t *buf,
                              const lexbor_str_t *value)
{
    if (selectors->host != NULL && selectors->host->attr_value_read != NULL) {
        switch (selectors->host->attr_value_read(node, attr, pred, buf,
                                                 selectors->host_ctx))
        {
            case LXB_SELECTORS_VALUE_HOST:
                return buf;

            case LXB_SELECTORS_VALUE_UNDETERMINED:
                selectors->current->unknown = true;
                return NULL;

            case LXB_SELECTORS_VALUE_TREE:
            default:
                break;
        }
    }

    return value;
}

static bool
lxb_selectors_pseudo_class(lxb_selectors_t *selectors,
                           const lxb_css_selector_t *selector,
                           const lxb_dom_node_t *node);

static bool
lxb_selectors_pseudo_class_function(lxb_selectors_t *selectors,
                                    const lxb_css_selector_t *selector,
                                    lxb_dom_node_t *node);

static bool
lxb_selectors_pseudo_element(const lxb_selectors_t *selectors,
                             const lxb_css_selector_t *selector);

static bool
lxb_selectors_subject_names_pseudo_element(const lxb_css_selector_list_t *list);

static bool
lxb_selectors_pseudo_class_first_child(const lxb_dom_node_t *node);

static bool
lxb_selectors_pseudo_class_first_of_type(const lxb_dom_node_t *node);

static bool
lxb_selectors_pseudo_class_last_child(const lxb_dom_node_t *node);

static bool
lxb_selectors_pseudo_class_last_of_type(const lxb_dom_node_t *node);

static bool
lxb_selectors_anb_calc(lxb_css_selector_anb_of_t *anb, size_t index);

static lxb_status_t
lxb_selectors_cb_ok(lxb_dom_node_t *node,
                    lxb_css_selector_specificity_t spec, void *ctx);

static lxb_status_t
lxb_selectors_cb_not(lxb_dom_node_t *node,
                     lxb_css_selector_specificity_t spec, void *ctx);

static lxb_status_t
lxb_selectors_cb_nth_ok(lxb_dom_node_t *node,
                        lxb_css_selector_specificity_t spec, void *ctx);


lxb_selectors_t *
lxb_selectors_create(void)
{
    return lexbor_calloc(1, sizeof(lxb_selectors_t));
}

lxb_status_t
lxb_selectors_init(lxb_selectors_t *selectors)
{
    lxb_status_t status;

    if (selectors == NULL) {
        return LXB_STATUS_ERROR_INCOMPLETE_OBJECT;
    }

    selectors->objs = lexbor_dobject_create();
    status = lexbor_dobject_init(selectors->objs,
                                 128, sizeof(lxb_selectors_entry_t));
    if (status != LXB_STATUS_OK) {
        return status;
    }

    selectors->nested = lexbor_dobject_create();
    status = lexbor_dobject_init(selectors->nested,
                                 64, sizeof(lxb_selectors_nested_t));
    if (status != LXB_STATUS_OK) {
        return status;
    }

    selectors->options = LXB_SELECTORS_OPT_DEFAULT;

    return LXB_STATUS_OK;
}

void
lxb_selectors_clean(lxb_selectors_t *selectors)
{
    lexbor_dobject_clean(selectors->objs);
    lexbor_dobject_clean(selectors->nested);
}

lxb_selectors_t *
lxb_selectors_destroy(lxb_selectors_t *selectors, bool self_destroy)
{
    if (selectors == NULL) {
        return NULL;
    }

    selectors->objs = lexbor_dobject_destroy(selectors->objs, true);
    selectors->nested = lexbor_dobject_destroy(selectors->nested, true);

    if (self_destroy) {
        return lexbor_free(selectors);
    }

    return selectors;
}

static lxb_selectors_entry_t *
lxb_selectors_state_entry_create(lxb_selectors_t *selectors,
                                 const lxb_css_selector_t *selector,
                                 lxb_selectors_entry_t *root,
                                 lxb_dom_node_t *node)
{
    lxb_selectors_entry_t *entry;
    lxb_css_selector_combinator_t combinator;

    combinator = selector->combinator;

    do {
        selector = selector->prev;

        entry = lexbor_dobject_calloc(selectors->objs);
        if (entry == NULL) {
            selectors->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
            return NULL;
        }

        entry->combinator = selector->combinator;
        entry->selector = selector;
        entry->node = node;

        if (root->prev != NULL) {
            root->prev->next = entry;
            entry->prev = root->prev;
        }

        entry->next = root;
        root->prev = entry;
    }
    while (selector->combinator == LXB_CSS_SELECTOR_COMBINATOR_CLOSE
           && selector->prev != NULL);

    entry->combinator = combinator;

    return entry;
}

static lxb_selectors_entry_t *
lxb_selectors_state_entry_create_forward(lxb_selectors_t *selectors,
                                         const lxb_css_selector_t *selector,
                                         lxb_selectors_entry_t *root,
                                         lxb_dom_node_t *node)
{
    lxb_selectors_entry_t *entry;

    selector = selector->next;

    entry = lexbor_dobject_calloc(selectors->objs);
    if (entry == NULL) {
        selectors->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
        return NULL;
    }

    entry->combinator = selector->combinator;
    entry->selector = selector;
    entry->node = node;

    entry->prev = root;
    root->next = entry;

    return entry;
}

static lxb_selectors_entry_t *
lxb_selectors_entry_make_first(lxb_selectors_t *selectors,
                               lxb_css_selector_t *selector)
{
    lxb_selectors_entry_t *entry, *prev;

    prev = NULL;

    do {
        entry = lexbor_dobject_calloc(selectors->objs);
        if (entry == NULL) {
            return NULL;
        }

        entry->selector = selector;
        entry->combinator = LXB_CSS_SELECTOR_COMBINATOR_CLOSE;

        if (prev != NULL) {
            prev->next = entry;
            entry->prev = prev;
        }

        if (selector->combinator != LXB_CSS_SELECTOR_COMBINATOR_CLOSE
            || selector->prev == NULL)
        {
            break;
        }

        prev = entry;
        selector = selector->prev;
    }
    while (true);

    return entry;
}

/* The parent a combinator steps to: none above the root of the tree matched in. */
lxb_inline lxb_dom_node_t *
lxb_selectors_parent(lxb_selectors_t *selectors, const lxb_dom_node_t *node)
{
    lxb_dom_node_t *host;
    lxb_dom_node_t *parent = node == selectors->tree_root ? NULL : node->parent;

    if (parent == NULL || parent->type == LXB_DOM_NODE_TYPE_ELEMENT
        || parent->type == LXB_DOM_NODE_TYPE_DOCUMENT || selectors->current->plain)
    {
        return node == selectors->shadow_host && !selectors->current->plain ? NULL : parent;
    }

    /* css-shadow-1 3.2.2 Selecting Shadow Hosts from within a Shadow Tree: "the shadow host is treated as
       replacing the shadow root node". */
    host = selectors->host != NULL ? selectors->host->shadow_host(parent, selectors->host_ctx) : NULL;
    if (host != NULL) {
        selectors->shadow_host = host;
        return host;
    }

    return parent;
}

/* Whether a combinator does not reach `node`'s siblings: the root of a copied tree, and a shadow host in its own. */
lxb_inline bool
lxb_selectors_is_alone(const lxb_selectors_t *selectors, const lxb_dom_node_t *node)
{
    return node == selectors->tree_root
           || (node == selectors->shadow_host && !selectors->current->plain);
}

lxb_inline lxb_dom_node_t *
lxb_selectors_descendant(lxb_selectors_t *selectors,
                         lxb_selectors_entry_t *entry,
                         lxb_dom_node_t *node)
{
    node = lxb_selectors_parent(selectors, node);

    while (node != NULL) {
        if ((node->type == LXB_DOM_NODE_TYPE_ELEMENT || node == selectors->scope)
            && lxb_selectors_match(selectors, entry, node))
        {
            return node;
        }

        node = lxb_selectors_parent(selectors, node);
    }

    return NULL;
}

lxb_inline lxb_dom_node_t *
lxb_selectors_descendant_forward(lxb_selectors_t *selectors,
                                 lxb_selectors_entry_t *entry,
                                 lxb_dom_node_t *node)
{
    lxb_dom_node_t *root;
    lxb_selectors_nested_t *current = selectors->current;

    if (entry->prev != NULL) {
        root = entry->prev->node;
    }
    else {
        root = current->root;
    }

    do {
        if (node->first_child != NULL) {
            node = node->first_child;
        }
        else {

        next:

            while (node != root && node->next == NULL) {
                node = node->parent;
            }

            if (node == root) {
                break;
            }

            node = node->next;
        }

        if (node->type != LXB_DOM_NODE_TYPE_ELEMENT) {
            goto next;
        }

        if (lxb_selectors_match(selectors, entry, node)) {
            return node;
        }
    }
    while (node != NULL);

    return NULL;
}

lxb_inline lxb_dom_node_t *
lxb_selectors_close(lxb_selectors_t *selectors, lxb_selectors_entry_t *entry,
                    lxb_dom_node_t *node)
{
    if (lxb_selectors_match(selectors, entry, node)) {
        return node;
    }

    return NULL;
}

lxb_inline lxb_dom_node_t *
lxb_selectors_close_forward(lxb_selectors_t *selectors,
                            lxb_selectors_entry_t *entry, lxb_dom_node_t *node)
{
    if (lxb_selectors_match(selectors, entry, node)) {
        return node;
    }

    return NULL;
}

lxb_inline lxb_dom_node_t *
lxb_selectors_child(lxb_selectors_t *selectors, lxb_selectors_entry_t *entry,
                    lxb_dom_node_t *root)
{
    root = lxb_selectors_parent(selectors, root);

    if (root != NULL
        && (root->type == LXB_DOM_NODE_TYPE_ELEMENT || root == selectors->scope)
        && lxb_selectors_match(selectors, entry, root))
    {
        return root;
    }

    return NULL;
}

lxb_inline lxb_dom_node_t *
lxb_selectors_child_forward(lxb_selectors_t *selectors,
                            lxb_selectors_entry_t *entry, lxb_dom_node_t *root)
{
    if (entry->prev != NULL) {
        if (entry->prev->node == root) {
            root = root->first_child;
        }
        else {
            root = root->next;
        }
    }
    else if (selectors->current->root == root) {
        root = root->first_child;
    }
    else {
        root = root->next;
    }

    while (root != NULL) {
        if (root->type == LXB_DOM_NODE_TYPE_ELEMENT
            && lxb_selectors_match(selectors, entry, root))
        {
            return root;
        }

        root = root->next;
    }

    return NULL;
}

lxb_inline lxb_dom_node_t *
lxb_selectors_sibling(lxb_selectors_t *selectors, lxb_selectors_entry_t *entry,
                      lxb_dom_node_t *node)
{
    node = lxb_selectors_is_alone(selectors, node) ? NULL : node->prev;

    while (node != NULL) {
        if (node->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            if (lxb_selectors_match(selectors, entry, node)) {
                return node;
            }

            return NULL;
        }

        node = node->prev;
    }

    return NULL;
}

lxb_inline lxb_dom_node_t *
lxb_selectors_sibling_forward(lxb_selectors_t *selectors,
                              lxb_selectors_entry_t *entry, lxb_dom_node_t *node)
{
    node = node->next;

    while (node != NULL) {
        if (node->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            if (lxb_selectors_match(selectors, entry, node)) {
                return node;
            }

            return NULL;
        }

        node = node->next;
    }

    return NULL;
}

lxb_inline lxb_dom_node_t *
lxb_selectors_following(lxb_selectors_t *selectors, lxb_selectors_entry_t *entry,
                        lxb_dom_node_t *node)
{
    node = lxb_selectors_is_alone(selectors, node) ? NULL : node->prev;

    while (node != NULL) {
        if (node->type == LXB_DOM_NODE_TYPE_ELEMENT &&
            lxb_selectors_match(selectors, entry, node))
        {
            return node;
        }

        node = node->prev;
    }

    return NULL;
}

lxb_inline lxb_dom_node_t *
lxb_selectors_following_forward(lxb_selectors_t *selectors,
                                lxb_selectors_entry_t *entry,
                                lxb_dom_node_t *node)
{
    node = node->next;

    while (node != NULL) {
        if (node->type == LXB_DOM_NODE_TYPE_ELEMENT &&
            lxb_selectors_match(selectors, entry, node))
        {
            return node;
        }

        node = node->next;
    }

    return NULL;
}

lxb_inline void
lxb_selectors_switch_to_found_check(lxb_selectors_t *selectors,
                                    lxb_selectors_nested_t *current)
{
    if (current->forward) {
        selectors->state = lxb_selectors_state_found_check_forward;
    }
    else {
        selectors->state = lxb_selectors_state_found_check;
    }
}

/* Does the entry's combinator find its node by a walk over candidates, so that a candidate failing leaves
   the rest of the walk to try: Selectors 4 §14.1 "Descendant combinator ( )" ("some ancestor element") and
   §14.4 "Subsequent-sibling combinator (~)" in both directions, and the child combinator forward, where
   lxb_selectors_child_forward walks the anchor's children. */
lxb_inline bool
lxb_selectors_combinator_walks(lxb_css_selector_combinator_t combinator,
                               bool forward)
{
    return combinator == LXB_CSS_SELECTOR_COMBINATOR_DESCENDANT
           || combinator == LXB_CSS_SELECTOR_COMBINATOR_FOLLOWING
           || (forward && combinator == LXB_CSS_SELECTOR_COMBINATOR_CHILD);
}

/* A nested scope (`:is()`, `:where()`, `:not()`, `:has()`, `:nth-child(… of S)`) answered no for the
   candidate `current->entry` stands at. A walk stops at the first candidate whose nested scope it enters
   (lxb_selectors_nested_make records that candidate as the entry's node), so when the entry walks, the walk
   resumes past that candidate: `:is(.a) p` matches a `p` whose `.a` is any ancestor, not only its parent.
   Otherwise the entry's node was fixed by the entries to its right, which not_found backtracks into. */
lxb_inline void
lxb_selectors_switch_to_not_found(lxb_selectors_t *selectors,
                                  lxb_selectors_nested_t *current)
{
    if (lxb_selectors_combinator_walks(current->entry->combinator,
                                       current->forward))
    {
        selectors->state = current->forward
                           ? lxb_selectors_state_find_forward
                           : lxb_selectors_state_find;
        return;
    }

    if (current->forward) {
        selectors->state = lxb_selectors_state_not_found_forward;
    }
    else {
        selectors->state = lxb_selectors_state_not_found;
    }
}

static lxb_selectors_entry_t *
lxb_selectors_state_failed(lxb_selectors_t *selectors,
                           lxb_selectors_entry_t *entry)
{
    return NULL;
}

lxb_status_t
lxb_selectors_find(lxb_selectors_t *selectors, lxb_dom_node_t *root,
                   const lxb_css_selector_list_t *list,
                   lxb_selectors_cb_f cb, void *ctx)
{
    lxb_selectors_entry_t *entry;
    lxb_selectors_nested_t nested;

    entry = lxb_selectors_entry_make_first(selectors, list->last);
    if (entry == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    nested.parent = NULL;
    nested.entry = entry;
    nested.first = entry;
    nested.top = entry;
    nested.cb = cb;
    nested.ctx = ctx;
    nested.forward = false;
    nested.unknown = false;
    nested.plain = false;
    nested.start = NULL;

    selectors->current = &nested;
    selectors->status = LXB_STATUS_OK;
    /* CLEARED AT ENTRY AND NOT BY lxb_selectors_clean, which runs BEFORE this call returns -- a field the
       caller is about to read may not be cleared under it. */
    selectors->unknown = false;
    /* A find over a tree states no scoping root, and finds elements. */
    selectors->scope = NULL;
    selectors->shadow_host = NULL;
    selectors->pseudo_element = LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF;

    return lxb_selectors_tree(selectors, root);
}

lxb_status_t
lxb_selectors_match_node(lxb_selectors_t *selectors, lxb_dom_node_t *node,
                         const lxb_dom_node_t *scope,
                         const lxb_css_selector_list_t *list,
                         lxb_selectors_cb_f cb, void *ctx)
{
    return lxb_selectors_match_pseudo_element(selectors, node, scope, list,
                                              LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF,
                                              cb, ctx);
}

lxb_status_t
lxb_selectors_match_pseudo_element(lxb_selectors_t *selectors, lxb_dom_node_t *node,
                                   const lxb_dom_node_t *scope,
                                   const lxb_css_selector_list_t *list,
                                   lxb_css_selector_pseudo_element_id_t pseudo,
                                   lxb_selectors_cb_f cb, void *ctx)
{
    lxb_status_t status;
    lxb_selectors_entry_t *entry;
    lxb_selectors_nested_t nested;

    if (node->type != LXB_DOM_NODE_TYPE_ELEMENT) {
        return LXB_STATUS_OK;
    }

    entry = lxb_selectors_entry_make_first(selectors, list->last);
    if (entry == NULL) {
        return LXB_STATUS_ERROR_MEMORY_ALLOCATION;
    }

    nested.parent = NULL;
    nested.entry = entry;
    nested.first = entry;
    nested.top = entry;
    nested.cb = cb;
    nested.ctx = ctx;
    nested.forward = false;
    nested.unknown = false;
    nested.plain = false;
    nested.start = NULL;

    selectors->current = &nested;
    selectors->status = LXB_STATUS_OK;
    /* CLEARED AT ENTRY AND NOT BY lxb_selectors_clean, which runs below, BEFORE this call returns. */
    selectors->unknown = false;
    selectors->scope = scope;
    selectors->pseudo_element = pseudo;

    status = lxb_selectors_run(selectors, node);

    lxb_selectors_clean(selectors);
    selectors->scope = NULL;
    selectors->shadow_host = NULL;
    selectors->pseudo_element = LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF;

    return status;
}

lxb_status_t
lxb_selectors_find_reverse(lxb_selectors_t *selectors, lxb_dom_node_t *root,
                           const lxb_css_selector_list_t *list,
                           lxb_selectors_cb_f cb, void *ctx)
{
    return lxb_selectors_find(selectors, root, list, cb, ctx);
}

static lxb_status_t
lxb_selectors_tree(lxb_selectors_t *selectors, lxb_dom_node_t *root)
{
    lxb_status_t status;
    lxb_dom_node_t *node;

    if (selectors->options & LXB_SELECTORS_OPT_MATCH_ROOT) {
        node = root;

        if (node->type == LXB_DOM_NODE_TYPE_DOCUMENT) {
            node = root->first_child;
        }
    }
    else {
        node = root->first_child;
    }

    if (node == NULL) {
        goto out;
    }

    do {
        if (node->type != LXB_DOM_NODE_TYPE_ELEMENT) {
            goto next;
        }

        status = lxb_selectors_run(selectors, node);
        if (status != LXB_STATUS_OK) {
            if (status == LXB_STATUS_STOP) {
                break;
            }

            lxb_selectors_clean(selectors);

            return status;
        }

        if (node->first_child != NULL) {
            node = node->first_child;
        }
        else {

        next:

            while (node != root && node->next == NULL) {
                node = node->parent;
            }

            if (node == root) {
                break;
            }

            node = node->next;
        }
    }
    while (true);

out:
    lxb_selectors_clean(selectors);

    return LXB_STATUS_OK;
}

static lxb_status_t
lxb_selectors_run(lxb_selectors_t *selectors, lxb_dom_node_t *node)
{
    lxb_selectors_entry_t *entry;
    lxb_selectors_nested_t *current = selectors->current;

    entry = current->entry;

    entry->node = node;
    current->root = node;
    selectors->state = lxb_selectors_state_find;

    /* PER NODE. lxb_selectors_find drives this once for every element in the tree over ONE top-level scope
       record, so a bit left standing from the previous element would report this one's answer undetermined
       for a value the match never read. */
    current->unknown = false;

    do {
        entry = selectors->state(selectors, entry);
    }
    while (entry != NULL);

    current->first = current->top;
    current->entry = current->top;

    /* THE ANSWER THE CALLBACK COULD NOT CARRY. A match is reported by CALLING BACK, so "did not match" is the
       absence of a call and a third answer has no channel at all; this is it. Sticky across the nodes of one
       find() by construction -- the caller asked one question about a tree and gets one answer about it,
       which for match_node's single node is that node's own. */
    if (current->unknown) {
        selectors->unknown = true;
    }

    return selectors->status;
}

static lxb_selectors_entry_t *
lxb_selectors_state_find(lxb_selectors_t *selectors,
                         lxb_selectors_entry_t *entry)
{
    lxb_dom_node_t *node;

    selectors->state = lxb_selectors_state_found_check;

    switch (entry->combinator) {
        case LXB_CSS_SELECTOR_COMBINATOR_DESCENDANT:
            node = lxb_selectors_descendant(selectors, entry, entry->node);
            break;

        case LXB_CSS_SELECTOR_COMBINATOR_CLOSE:
            node = lxb_selectors_close(selectors, entry, entry->node);
            break;

        case LXB_CSS_SELECTOR_COMBINATOR_CHILD:
            node = lxb_selectors_child(selectors, entry, entry->node);
            break;

        case LXB_CSS_SELECTOR_COMBINATOR_SIBLING:
            node = lxb_selectors_sibling(selectors, entry, entry->node);
            break;

        case LXB_CSS_SELECTOR_COMBINATOR_FOLLOWING:
            node = lxb_selectors_following(selectors, entry, entry->node);
            break;

        case LXB_CSS_SELECTOR_COMBINATOR_CELL:
        default:
            selectors->status = LXB_STATUS_ERROR;
            return NULL;
    }

    if (node == NULL) {
        selectors->state = lxb_selectors_state_not_found;
    }
    else {
        /* A pseudo that began a scope has made it the current one, and its first compound stands where the pseudo does
           or at the scope's `start`. */
        if (selectors->current->start != NULL) {
            node = selectors->current->start;
            selectors->current->start = NULL;
        }

        selectors->current->entry->node = node;
    }

    return selectors->current->entry;
}

static lxb_selectors_entry_t *
lxb_selectors_state_find_forward(lxb_selectors_t *selectors,
                                 lxb_selectors_entry_t *entry)
{
    lxb_dom_node_t *node;

    selectors->state = lxb_selectors_state_found_check_forward;

    switch (entry->combinator) {
        case LXB_CSS_SELECTOR_COMBINATOR_DESCENDANT:
            node = lxb_selectors_descendant_forward(selectors, entry,
                                                    entry->node);
            break;

        case LXB_CSS_SELECTOR_COMBINATOR_CLOSE:
            node = lxb_selectors_close_forward(selectors, entry,
                                               entry->node);
            break;

        case LXB_CSS_SELECTOR_COMBINATOR_CHILD:
            node = lxb_selectors_child_forward(selectors, entry, entry->node);
            break;

        case LXB_CSS_SELECTOR_COMBINATOR_SIBLING:
            node = lxb_selectors_sibling_forward(selectors, entry, entry->node);
            break;

        case LXB_CSS_SELECTOR_COMBINATOR_FOLLOWING:
            node = lxb_selectors_following_forward(selectors, entry,
                                                   entry->node);
            break;

        case LXB_CSS_SELECTOR_COMBINATOR_CELL:
        default:
            selectors->status = LXB_STATUS_ERROR;
            return NULL;
    }

    if (node == NULL) {
    try_next:

        do {
            if (entry->prev == NULL) {
                return lxb_selectors_next_list_forward(selectors, entry);
            }

            entry = entry->prev;
        }
        while (entry->combinator == LXB_CSS_SELECTOR_COMBINATOR_CLOSE);

        if (entry->combinator == LXB_CSS_SELECTOR_COMBINATOR_SIBLING) {
            goto try_next;
        }

        selectors->current->entry = entry;
        selectors->state = lxb_selectors_state_find_forward;
    }
    else {
        selectors->current->entry->node = node;
    }

    return selectors->current->entry;
}

lxb_inline lxb_selectors_entry_t *
lxb_selectors_done(lxb_selectors_t *selectors)
{
    lxb_selectors_nested_t *current = selectors->current;

    if (current->parent == NULL) {
        return NULL;
    }

    selectors->current = current->parent;

    return selectors->current->entry;
}

lxb_inline lxb_selectors_entry_t *
lxb_selectors_exit(lxb_selectors_t *selectors)
{
    lxb_selectors_nested_t *current = selectors->current;

    if (current->parent == NULL) {
        return NULL;
    }

    selectors->state = current->return_state;

    return current->entry;
}

static lxb_selectors_entry_t *
lxb_selectors_state_found_check(lxb_selectors_t *selectors,
                                lxb_selectors_entry_t *entry)
{
    lxb_selectors_nested_t *current;
    lxb_dom_node_t *node;
    lxb_selectors_entry_t *prev;
    const lxb_css_selector_t *selector;

    current = selectors->current;
    entry = current->entry;
    node = entry->node;

    if (entry->prev == NULL) {
        selector = entry->selector;

        while (selector->combinator == LXB_CSS_SELECTOR_COMBINATOR_CLOSE
               && selector->prev != NULL)
        {
            selector = selector->prev;
        }

        if (selector->prev == NULL) {
            return lxb_selectors_state_found(selectors, entry);
        }

        prev = lxb_selectors_state_entry_create(selectors, selector,
                                                entry, node);
        current->entry = prev;
        selectors->state = lxb_selectors_state_find;

        return prev;
    }

    selectors->state = lxb_selectors_state_find;

    current->entry = entry->prev;
    entry->prev->node = node;

    return entry->prev;
}

static lxb_selectors_entry_t *
lxb_selectors_state_found_check_forward(lxb_selectors_t *selectors,
                                        lxb_selectors_entry_t *entry)
{
    lxb_selectors_nested_t *current;
    lxb_dom_node_t *node;
    lxb_selectors_entry_t *next;
    const lxb_css_selector_t *selector;

    current = selectors->current;
    entry = current->entry;
    node = entry->node;

    if (entry->next == NULL) {
        selector = entry->selector;

        if (selector->next == NULL) {
            return lxb_selectors_state_found_forward(selectors, entry);
        }

        next = lxb_selectors_state_entry_create_forward(selectors, selector,
                                                        entry, node);
        current->entry = next;
        selectors->state = lxb_selectors_state_find_forward;

        return next;
    }

    selectors->state = lxb_selectors_state_find_forward;

    current->entry = entry->next;
    entry->next->node = node;

    return entry->next;
}

static lxb_selectors_entry_t *
lxb_selectors_state_found(lxb_selectors_t *selectors,
                          lxb_selectors_entry_t *entry)
{
    lxb_selectors_nested_t *current;
    const lxb_css_selector_t *selector;

    current = selectors->current;
    selector = current->entry->selector;

    selectors->state = lxb_selectors_state_find;

    /* A request for a pseudo-element's style matches only the complex selectors that name it; the element's
       own selectors matched its originating element, which is not the subject asked about. The arm in
       lxb_selectors_pseudo_element already refused every other pseudo-element. */
    if (current->parent == NULL
        && selectors->pseudo_element != LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF
        && !lxb_selectors_subject_names_pseudo_element(selector->list))
    {
        return lxb_selectors_next_list(selectors, current->first);
    }

    selectors->status = current->cb(current->root,
                                    selector->list->specificity,
                                    current->ctx);

    if ((selectors->options & LXB_SELECTORS_OPT_MATCH_FIRST) == 0
        && current->parent == NULL)
    {
        if (selectors->status == LXB_STATUS_OK) {
            entry = selectors->current->first;
            return lxb_selectors_next_list(selectors, entry);
        }
    }

    return lxb_selectors_done(selectors);
}

static lxb_selectors_entry_t *
lxb_selectors_state_found_forward(lxb_selectors_t *selectors,
                                  lxb_selectors_entry_t *entry)
{
    lxb_selectors_nested_t *current;
    const lxb_css_selector_t *selector;

    current = selectors->current;
    selector = current->entry->selector;

    selectors->state = lxb_selectors_state_find_forward;

    selectors->status = current->cb(current->root,
                                    selector->list->specificity,
                                    current->ctx);

    if ((selectors->options & LXB_SELECTORS_OPT_MATCH_FIRST) == 0
        && current->parent == NULL)
    {
        if (selectors->status == LXB_STATUS_OK) {
            entry = selectors->current->first;
            return lxb_selectors_next_list_forward(selectors, entry);
        }
    }

    return lxb_selectors_done(selectors);
}


static lxb_selectors_entry_t *
lxb_selectors_state_not_found(lxb_selectors_t *selectors,
                              lxb_selectors_entry_t *entry)
{
    lxb_selectors_nested_t *current;

    current = selectors->current;
    entry = current->entry;

try_next:

    if (entry->next == NULL) {
        return lxb_selectors_next_list(selectors, entry);
    }

    entry = entry->next;

    while (entry->combinator == LXB_CSS_SELECTOR_COMBINATOR_CLOSE) {
        if (entry->next == NULL) {
            goto try_next;
        }

        entry = entry->next;
    }

    switch (entry->combinator) {
        case LXB_CSS_SELECTOR_COMBINATOR_SIBLING:
        case LXB_CSS_SELECTOR_COMBINATOR_CHILD:
        case LXB_CSS_SELECTOR_COMBINATOR_CLOSE:
            goto try_next;

        default:
            break;
    }

    current->entry = entry;
    selectors->state = lxb_selectors_state_find;

    return entry;
}

static lxb_selectors_entry_t *
lxb_selectors_state_not_found_forward(lxb_selectors_t *selectors,
                                      lxb_selectors_entry_t *entry)
{
try_next:

    if (entry->prev == NULL) {
        return lxb_selectors_next_list_forward(selectors, entry);
    }

    while (entry->combinator == LXB_CSS_SELECTOR_COMBINATOR_CLOSE) {
        if (entry->prev == NULL) {
            goto try_next;
        }

        entry = entry->prev;
    }

    if (entry->combinator == LXB_CSS_SELECTOR_COMBINATOR_SIBLING) {
        if (entry->prev != NULL) {
            entry = entry->prev;
        }

        goto try_next;
    }

    selectors->current->entry = entry;
    selectors->state = lxb_selectors_state_find_forward;

    return entry;
}

static lxb_selectors_entry_t *
lxb_selectors_next_list(lxb_selectors_t *selectors,
                        lxb_selectors_entry_t *entry)
{
    if (entry->selector->list->next == NULL) {
        return lxb_selectors_exit(selectors);
    }

    selectors->state = lxb_selectors_state_find;

    /*
     * Try the following selectors from the selector list.
     */

    return lxb_selectors_make_following(selectors, entry);
}

static lxb_selectors_entry_t *
lxb_selectors_next_list_forward(lxb_selectors_t *selectors,
                                lxb_selectors_entry_t *entry)
{
    if (entry->selector->list->next == NULL) {
        return lxb_selectors_exit(selectors);
    }

    selectors->state = lxb_selectors_state_find_forward;

    /*
     * Try the following selectors from the selector list.
     */

    return lxb_selectors_make_following_forward(selectors, entry);
}

static lxb_selectors_entry_t *
lxb_selectors_make_following(lxb_selectors_t *selectors,
                             lxb_selectors_entry_t *entry)
{
    lxb_selectors_entry_t *next;
    lxb_selectors_nested_t *current;
    const lxb_css_selector_t *selector;

    selector = entry->selector;
    current = selectors->current;

    if (entry->following != NULL) {
        entry->following->node = current->root;
        current->first = entry->following;
        current->entry = entry->following;

        return entry->following;
    }

    next = lxb_selectors_entry_make_first(selectors,
                                          selector->list->next->last);
    if (next == NULL) {
        selectors->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
        return NULL;
    }

    next->node = current->root;

    entry->following = next;
    current->first = next;
    current->entry = next;

    return next;
}

static lxb_selectors_entry_t *
lxb_selectors_make_following_forward(lxb_selectors_t *selectors,
                                     lxb_selectors_entry_t *entry)
{
    lxb_selectors_entry_t *next;
    lxb_selectors_nested_t *current;
    const lxb_css_selector_t *selector;

    selector = entry->selector;
    current = selectors->current;

    if (entry->following != NULL) {
        entry->following->node = current->root;
        current->first = entry->following;
        current->entry = entry->following;

        return entry->following;
    }

    next = lexbor_dobject_calloc(selectors->objs);
    if (next == NULL) {
        selectors->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
        return NULL;
    }

    next->selector = selector->list->next->first;
    next->node = current->root;
    next->combinator = next->selector->combinator;

    entry->following = next;
    current->first = next;
    current->entry = next;

    return next;
}

/*
 * LEAVING A NESTED SCOPE, CARRYING ITS ANSWER. A `:is()`, `:not()`, `:has()` or `:nth-child(... of ...)`
 * reaches its return state by ONE of two routes and they mean opposite things: the callback fires when the
 * inner list MATCHED, and these states run when it EXHAUSTED WITHOUT MATCHING. So this is the only place an
 * inner scope's `unknown` can be read, and it must be read BEFORE the scope pointer moves.
 *
 * IT IS SPELLED ONCE because the three return states would otherwise each hold a copy of the same rule, and a
 * copy is where the `:not()` arm below drifts back to answering true.
 */
lxb_inline bool
lxb_selectors_leave_nested(lxb_selectors_t *selectors)
{
    bool unknown = selectors->current->unknown;

    selectors->current = selectors->current->parent;

    if (unknown) {
        selectors->current->unknown = true;
    }

    return unknown;
}

static lxb_selectors_entry_t *
lxb_selectors_state_after_find(lxb_selectors_t *selectors,
                               lxb_selectors_entry_t *entry)
{
    /* The inner list did not match. An undetermined read inside it makes that conclusion UNKNOWN rather than
       false, and UNKNOWN takes the same control flow as false here -- `:is(U)` is not a match, and the bit
       the line below hands the parent is what stops the parent calling it one. */
    (void) lxb_selectors_leave_nested(selectors);

    lxb_selectors_switch_to_not_found(selectors, selectors->current);

    return selectors->current->entry;
}

/*
 * `:not()` WHOSE INNER LIST DID NOT MATCH -- and the one line in this file where a careless three-valued rule
 * turns a declined question into an answer. Selectors 4 §5.2 "The Negation Pseudo-class" is the complement of
 * its argument, so the inner list failing to match is `:not()` MATCHING, which is what the untouched arm
 * below does. KLEENE'S NOT MAPS UNKNOWN TO UNKNOWN: an inner list that did not match *because it could not
 * decide* has not established its complement either, and routing that to `found_check` would report a MATCH
 * for a test nothing answered -- the matcher picking an arm instead of declining, for a value the embedder
 * said outright it cannot state. So the undetermined arm takes `not_found` exactly as `:is()` does, with the
 * bit carrying the reason, and `:not(U)` and `U` both come out UNKNOWN as they must.
 *
 * THE MATCHING ROUTE IS lxb_selectors_cb_not AND IS CORRECTLY SILENT ABOUT THE BIT: an inner list that
 * matched matched DEFINITELY (a match comes only from a path of definite answers), so its complement is a
 * definite false and nothing is undetermined about it.
 */
static lxb_selectors_entry_t *
lxb_selectors_state_after_not(lxb_selectors_t *selectors,
                              lxb_selectors_entry_t *entry)
{
    if (lxb_selectors_leave_nested(selectors)) {
        lxb_selectors_switch_to_not_found(selectors, selectors->current);
    }
    else {
        lxb_selectors_switch_to_found_check(selectors, selectors->current);
    }

    return selectors->current->entry;
}

lxb_inline lxb_dom_node_t *
lxb_selectors_state_nth_child_node(const lxb_css_selector_pseudo_t *pseudo,
                                   lxb_dom_node_t *node)
{
    if (pseudo->type == LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_CHILD) {
        node = node->prev;

        while (node != NULL) {
            if (node->type == LXB_DOM_NODE_TYPE_ELEMENT) {
                break;
            }

            node = node->prev;
        }
    }
    else {
        node = node->next;

        while (node != NULL) {
            if (node->type == LXB_DOM_NODE_TYPE_ELEMENT) {
                break;
            }

            node = node->next;
        }
    }

    return node;
}

lxb_inline lxb_selectors_entry_t *
lxb_selectors_state_nth_child_done(lxb_selectors_t *selectors,
                                   const lxb_css_selector_pseudo_t *pseudo,
                                   size_t index)
{
    if (lxb_selectors_anb_calc(pseudo->data, index)) {
        lxb_selectors_switch_to_found_check(selectors, selectors->current);
    }
    else {
        lxb_selectors_switch_to_not_found(selectors, selectors->current);
    }

    return selectors->current->entry;
}

/* The next sibling an `of S` counts, asked every selector of S from the first. */
lxb_inline lxb_selectors_entry_t *
lxb_selectors_nth_sibling(lxb_selectors_nested_t *current, lxb_dom_node_t *node)
{
    current->root = node;
    current->first = current->top;
    current->entry = current->top;
    current->entry->node = node;

    return current->entry;
}

static lxb_selectors_entry_t *
lxb_selectors_state_after_nth_child(lxb_selectors_t *selectors,
                                    lxb_selectors_entry_t *entry)
{
    lxb_dom_node_t *node;
    lxb_selectors_nested_t *current;
    const lxb_css_selector_pseudo_t *pseudo;

    current = selectors->current;

    if (current->index == 0) {
        /* Nothing in the `of` list matched. An undetermined read while counting makes the COUNT undetermined,
           so the An+B answer is too -- coarser than it could be (a value that cannot decide one sibling can
           still leave the tally decided) and in the safe direction. */
        (void) lxb_selectors_leave_nested(selectors);
        lxb_selectors_switch_to_not_found(selectors, selectors->current);

        return selectors->current->entry;
    }

    pseudo = &current->parent->entry->selector->u.pseudo;
    node = lxb_selectors_state_nth_child_node(pseudo, current->root);

    if (node == NULL) {
        (void) lxb_selectors_leave_nested(selectors);

        return lxb_selectors_state_nth_child_done(selectors, pseudo,
                                                  current->index);
    }

    selectors->state = lxb_selectors_state_find;

    return lxb_selectors_nth_sibling(current, node);
}

static lxb_selectors_entry_t *
lxb_selectors_state_nth_child_found(lxb_selectors_t *selectors,
                                    lxb_selectors_entry_t *entry)
{
    lxb_dom_node_t *node;
    lxb_selectors_nested_t *current;
    const lxb_css_selector_pseudo_t *pseudo;

    current = entry->nested;
    pseudo = &entry->selector->u.pseudo;
    node = lxb_selectors_state_nth_child_node(pseudo, current->root);

    if (node == NULL) {
        /* THE THIRD EXIT FROM THE `of` SCOPE, and the one lxb_selectors_leave_nested cannot serve because the
           scope was ALREADY popped -- by lxb_selectors_done, on the path where a sibling MATCHED. That pop is
           right to drop the bit for `:is()` and `:not()`, where a definite inner match is a definite answer
           whatever another branch could not decide; it is WRONG here, because `:nth-child(An+B of S)` does not
           ask whether a sibling matched, it asks WHICH sibling this is. A sibling whose membership in S is
           undetermined leaves the INDEX undetermined even when this one's membership is certain, so the tally
           the An+B test is about to be applied to is undetermined and the answer is too. */
        if (current->unknown) {
            selectors->current->unknown = true;
        }

        return lxb_selectors_state_nth_child_done(selectors, pseudo,
                                                  current->index);
    }

    selectors->current = current;
    selectors->state = lxb_selectors_state_find;

    return lxb_selectors_nth_sibling(current, node);
}

/* Selectors 4 §8.4 "The Reference Element Pseudo-class: :scope"'s element, which CSS Nesting 1 §4's `&` also
   represents outside a nested style rule. DOM's "scope-match a selectors string" makes the context node the
   scoping root, and §8.4 defines a virtual scoping root only as "some object representing the root of a document
   fragment", so a Document scope is unspecified. §8.4's test scope-selector.html and Chrome 155.0.8059.84
   (measured) answer its document element for `:scope` and `&`, with `:scope > body` matching body; the engine
   follows that observable answer, so a Document is never the virtual root lxb_selectors_match admits. */
static bool
lxb_selectors_is_scope(const lxb_selectors_t *selectors,
                       const lxb_dom_node_t *node)
{
    if (selectors->scope != NULL
        && selectors->scope->type != LXB_DOM_NODE_TYPE_DOCUMENT)
    {
        return node == selectors->scope;
    }

    return node->parent != NULL
           && node->parent->type == LXB_DOM_NODE_TYPE_DOCUMENT;
}

static bool
lxb_selectors_match_host(lxb_selectors_t *selectors, const lxb_css_selector_t *selector,
                         lxb_dom_node_t *node);

static bool
lxb_selectors_slotted(lxb_selectors_t *selectors, const lxb_css_selector_t *selector,
                      lxb_dom_node_t *node);

static bool
lxb_selectors_follows_part(const lxb_css_selector_t *selector);

static bool
lxb_selectors_follows_scrollbar(const lxb_selectors_t *selectors, const lxb_css_selector_t *selector);

static bool
lxb_selectors_scrollbar_class(const lxb_selectors_t *selectors, unsigned type);

static bool
lxb_selectors_part(const lexbor_str_t *want, const lxb_char_t *names);

static lxb_selectors_nested_t *
lxb_selectors_nested_make(lxb_selectors_t *selectors, lxb_dom_node_t *node,
                          lxb_css_selector_t *selector, bool forward);

/* Selectors 4 §6.6 "Class selectors" and §6.7 "ID selectors": names are matched ASCII case-insensitively in a
   document in quirks mode and are case-sensitive in any other. */
static bool
lxb_selectors_names_fold(const lxb_dom_node_t *node)
{
    return node->owner_document->compat_mode == LXB_DOM_DOCUMENT_CMODE_QUIRKS;
}

static bool
lxb_selectors_match(lxb_selectors_t *selectors, lxb_selectors_entry_t *entry,
                    lxb_dom_node_t *node)
{
    lxb_dom_element_t *element;
    lexbor_str_t host_value;
    lxb_selectors_predicate_t class_pred;
    const lexbor_str_t *host_trg;
    lxb_dom_node_t *asked = node;
    const lxb_selectors_nested_t *scope = selectors->current;
    bool matched;

    /* Selectors 4 §8.4: "A virtual scoping root is featureless and cannot be the subject of the selector." The
       ancestor walks hand a non-element here only when it is the scoping root, so the only simple selector it
       satisfies is the `:scope` that represents it. */
    if (node->type != LXB_DOM_NODE_TYPE_ELEMENT) {
        return node == selectors->scope
               && node->type != LXB_DOM_NODE_TYPE_DOCUMENT
               && (entry->selector->type == LXB_CSS_SELECTOR_TYPE_NESTING
                   || (entry->selector->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS
                       && entry->selector->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_CLASS_SCOPE));
    }

    if (node == selectors->shadow_host && !selectors->current->plain) {
        return lxb_selectors_match_host(selectors, entry->selector, node);
    }

    if (node == selectors->part_host && lxb_selectors_follows_part(entry->selector)) {
        node = selectors->part;
    }

    switch (entry->selector->type) {
        case LXB_CSS_SELECTOR_TYPE_ANY:
            return entry->selector->ns.data == NULL || entry->selector->ns.length != 0
                   || node->ns == LXB_NS__UNDEF;

        case LXB_CSS_SELECTOR_TYPE_ELEMENT:
            return lxb_selectors_match_element(entry->selector, node, entry);

        case LXB_CSS_SELECTOR_TYPE_ID:
            return lxb_selectors_match_id(selectors, entry->selector, node);

        case LXB_CSS_SELECTOR_TYPE_CLASS:
            element = lxb_dom_interface_element(node);

            if (element->attr_class == NULL 
                || element->attr_class->value == NULL)
            {
                return false;
            }

            /* §6.6 "Class selectors" IS an attribute value test and says so: "in [HTML], [SVG11], and
               [MATHML] membership in a class is given by the class attribute: in these languages it is
               equivalent to the ~= notation applied to the local class attribute (i.e. [class~=identifier])".
               So the value it reads is asked about exactly as `[class~=x]`'s would be -- and answered the
               same way, which is what makes `el.className = <host unknown>` decidable once the host knows
               what it wrote. */
            class_pred.match = LXB_CSS_SELECTOR_MATCH_INCLUDE;
            class_pred.operand = &entry->selector->name;
            class_pred.insensitive = false;
            host_trg = lxb_selectors_host_attr_value(selectors, node,
                                                     element->attr_class, &class_pred,
                                                     &host_value,
                                                     element->attr_class->value);
            if (host_trg == NULL) {
                return false;   /* undetermined: recorded on the scope, no-match in control flow */
            }

            return lxb_selectors_match_class(host_trg, &entry->selector->name,
                                             lxb_selectors_names_fold(node));

        case LXB_CSS_SELECTOR_TYPE_ATTRIBUTE:
            return lxb_selectors_match_attribute(selectors, entry->selector,
                                                 node, entry);

        case LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS:
            return lxb_selectors_pseudo_class(selectors, entry->selector, node);

        case LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS_FUNCTION:
            matched = lxb_selectors_pseudo_class_function(selectors,
                                                          entry->selector, node);

            /* The list is asked of the part, and the rest of the compound, after it, of the host. */
            if (asked != node) {
                entry->node = asked;

                if (selectors->current != scope) {
                    selectors->current->start = node;
                }
            }

            return matched;

        case LXB_CSS_SELECTOR_TYPE_PSEUDO_ELEMENT:
            return lxb_selectors_pseudo_element(selectors, entry->selector);

        case LXB_CSS_SELECTOR_TYPE_PSEUDO_ELEMENT_FUNCTION:
            if (entry->selector->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_FUNCTION_PART) {
                return node == selectors->part_host
                       && lxb_selectors_part(entry->selector->u.pseudo.data, selectors->part_names);
            }

            return lxb_selectors_slotted(selectors, entry->selector, node);

        /* CSS Nesting 1 §4: "When used in any other context, it represents the same elements as :scope in that
           context"; inside a nested style rule the cascade has replaced it by `:is(<parent>)` before matching. */
        case LXB_CSS_SELECTOR_TYPE_NESTING:
            return lxb_selectors_is_scope(selectors, node);

        default:
            break;
    }

    return false;
}

/* Whether `selector` is asked of the scroll bar part the match is for: it stands after that pseudo-element in its compound, or in
   a list of a functional pseudo-class that does. */
static bool
lxb_selectors_follows_scrollbar(const lxb_selectors_t *selectors, const lxb_css_selector_t *selector)
{
    const lxb_selectors_nested_t *scope = selectors->current;

    if (selectors->pseudo_element < LXB_CSS_SELECTOR_PSEUDO_ELEMENT__WEBKIT_RESIZER
        || selectors->pseudo_element > LXB_CSS_SELECTOR_PSEUDO_ELEMENT__WEBKIT_SCROLLBAR_TRACK_PIECE)
    {
        return false;
    }

    for (;;) {
        while (selector->combinator == LXB_CSS_SELECTOR_COMBINATOR_CLOSE && selector->prev != NULL) {
            selector = selector->prev;

            if (selector->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_ELEMENT) {
                return true;
            }
        }

        scope = scope->parent;

        if (scope == NULL) {
            return false;
        }

        selector = scope->entry->selector;
    }
}

/* `:window-inactive` and `:double-button` hold of no part here: the window is active, and no platform's bar has two buttons at an
   end. */
static bool
lxb_selectors_scrollbar_class(const lxb_selectors_t *selectors, unsigned type)
{
    static const struct { unsigned type; uint32_t state; } CLASS[] = {
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_HORIZONTAL,     LXB_SELECTORS_SCROLLBAR_HORIZONTAL },
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_VERTICAL,       LXB_SELECTORS_SCROLLBAR_VERTICAL },
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_DECREMENT,      LXB_SELECTORS_SCROLLBAR_DECREMENT },
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_INCREMENT,      LXB_SELECTORS_SCROLLBAR_INCREMENT },
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_START,          LXB_SELECTORS_SCROLLBAR_START },
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_END,            LXB_SELECTORS_SCROLLBAR_END },
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_SINGLE_BUTTON,  LXB_SELECTORS_SCROLLBAR_SINGLE_BUTTON },
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_CORNER_PRESENT, LXB_SELECTORS_SCROLLBAR_CORNER_PRESENT },
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_ENABLED,        LXB_SELECTORS_SCROLLBAR_ENABLED },
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_DISABLED,       LXB_SELECTORS_SCROLLBAR_DISABLED },
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_HOVER,          LXB_SELECTORS_SCROLLBAR_HOVER },
        { LXB_CSS_SELECTOR_PSEUDO_CLASS_ACTIVE,         LXB_SELECTORS_SCROLLBAR_ACTIVE },
    };
    size_t i;

    for (i = 0; i < sizeof(CLASS) / sizeof(CLASS[0]); i++) {
        if (CLASS[i].type == type) {
            return (selectors->scrollbar_state & CLASS[i].state) != 0;
        }
    }

    return false;
}

/* Whether a ::part() stands before `selector` in its compound, which is then asked of the part. */
static bool
lxb_selectors_follows_part(const lxb_css_selector_t *selector)
{
    while (selector->combinator == LXB_CSS_SELECTOR_COMBINATOR_CLOSE && selector->prev != NULL) {
        selector = selector->prev;

        if (selector->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_ELEMENT_FUNCTION
            && selector->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_FUNCTION_PART)
        {
            return true;
        }
    }

    return false;
}

/* css-shadow-parts-1 3.1 Selecting Parts: whether every name of the argument `want` is one of `names`. */
static bool
lxb_selectors_part(const lexbor_str_t *want, const lxb_char_t *names)
{
    size_t at, from;
    const lxb_char_t *p, *begin;

    if (want == NULL || names == NULL) {
        return false;
    }

    for (at = from = 0; at <= want->length; at++) {
        if (at != want->length && want->data[at] != ' ') {
            continue;
        }

        for (p = begin = names;; p++) {
            if (*p != '\0' && !lexbor_utils_whitespace(*p, ==, ||)) {
                continue;
            }

            if ((size_t) (p - begin) == at - from
                && memcmp(begin, want->data + from, at - from) == 0)
            {
                break;
            }

            if (*p == '\0') {
                return false;
            }

            begin = p + 1;
        }

        from = at + 1;
    }

    return true;
}

/* css-shadow-1 3.2.4 Selecting Slot-Assigned Content: at the slot, whether the element asked about matches the argument
   in its own tree. */
static bool
lxb_selectors_slotted(lxb_selectors_t *selectors, const lxb_css_selector_t *selector,
                      lxb_dom_node_t *node)
{
    lxb_selectors_nested_t *current;
    const lxb_css_selector_list_t *list = selector->u.pseudo.data;

    if (selectors->slotted == NULL || list == NULL) {
        return false;
    }

    current = lxb_selectors_nested_make(selectors, node, list->last, false);
    if (current == NULL) {
        selectors->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
        return false;
    }

    current->plain = true;
    current->start = selectors->slotted;
    current->root = selectors->slotted;
    current->cb = lxb_selectors_cb_ok;
    current->return_state = lxb_selectors_state_after_find;
    selectors->state = lxb_selectors_state_find;

    return true;
}

/* The next element :host-context() asks: the shadow-including ancestor of `node`. */
static lxb_dom_node_t *
lxb_selectors_shadow_including_parent(const lxb_selectors_t *selectors, const lxb_dom_node_t *node)
{
    lxb_dom_node_t *parent = node->parent;

    if (parent == NULL || parent->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        return parent;
    }

    return parent->type == LXB_DOM_NODE_TYPE_DOCUMENT ? NULL
           : selectors->host->shadow_host(parent, selectors->host_ctx);
}

static lxb_selectors_entry_t *
lxb_selectors_state_after_host_context(lxb_selectors_t *selectors,
                                       lxb_selectors_entry_t *entry)
{
    lxb_selectors_nested_t *current = selectors->current;
    lxb_dom_node_t *node = lxb_selectors_shadow_including_parent(selectors, current->root);

    if (node == NULL) {
        return lxb_selectors_state_after_find(selectors, entry);
    }

    current->root = node;
    current->entry = current->top;
    current->first = current->top;
    current->entry->node = node;
    selectors->state = lxb_selectors_state_find;

    return current->entry;
}

/* css-shadow-1 3.2.2: `node` is the host of the shadow tree matched in, and there "Only the :host, :host(), and
   :host-context() pseudo-classes are allowed to match it", alone, in an :is() or :where(), or before a pseudo-element. */
static bool
lxb_selectors_match_host(lxb_selectors_t *selectors, const lxb_css_selector_t *selector,
                         lxb_dom_node_t *node)
{
    lxb_selectors_nested_t *current;
    const lxb_css_selector_list_t *list;

    switch (selector->type) {
        case LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS:
            if (selector->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_CLASS_HOST) {
                return true;
            }

            /* Selectors 4 8.4: with no scoping root `:scope` is "equivalent to :host in a shadow tree". */
            return selector->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_CLASS_SCOPE
                   && (selectors->scope == NULL || selectors->scope == node);

        case LXB_CSS_SELECTOR_TYPE_NESTING:
            return selectors->scope == NULL || selectors->scope == node;

        case LXB_CSS_SELECTOR_TYPE_PSEUDO_ELEMENT:
            return lxb_selectors_pseudo_element(selectors, selector);

        case LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS_FUNCTION:
            break;

        default:
            return false;
    }

    switch (selector->u.pseudo.type) {
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_IS:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_WHERE:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION__WEBKIT_ANY:
            return lxb_selectors_pseudo_class_function(selectors, selector, node);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_HOST:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_HOST_CONTEXT:
            break;

        default:
            return false;
    }

    list = selector->u.pseudo.data;
    current = list != NULL ? lxb_selectors_nested_make(selectors, node, list->last, false) : NULL;
    if (current == NULL) {
        return false;
    }

    current->plain = true;
    current->cb = lxb_selectors_cb_ok;
    current->return_state = selector->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_HOST
                            ? lxb_selectors_state_after_find
                            : lxb_selectors_state_after_host_context;
    selectors->state = lxb_selectors_state_find;

    return true;
}

static bool
lxb_selectors_match_element(const lxb_css_selector_t *selector,
                            lxb_dom_node_t *node, lxb_selectors_entry_t *entry)
{
    lxb_tag_id_t tag_id;
    const lxb_char_t *local;
    size_t len;

    /* `|name`, of no namespace. */
    if (selector->ns.data != NULL && selector->ns.length == 0
        && node->ns != LXB_NS__UNDEF)
    {
        return false;
    }

    /* HTML §4.16.2 "Case-sensitivity of selectors" lowercases the name for an HTML element in an HTML document, which the tag
       id below is, and has any other element's compared as it is. Chrome 159.0.8154.112 folds the case of both sides there, so
       `lineargradient` and `LINEARGRADIENT` match a linearGradient. */
    if (node->ns != LXB_NS_HTML
        || node->owner_document->type != LXB_DOM_DOCUMENT_DTYPE_HTML)
    {
        local = lxb_tag_name_by_id(node->local_name, &len);

        return local != NULL && len == selector->name.length
               && lexbor_str_data_ncasecmp(local, selector->name.data, len);
    }

    if (entry->id == 0) {
        tag_id = lxb_tag_id_by_name(node->owner_document->tags,
                                    selector->name.data, selector->name.length);
        if (tag_id == LXB_TAG__UNDEF) {
            return false;
        }

        entry->id = tag_id;
    }

    return node->local_name == entry->id;
}

static bool
lxb_selectors_match_id(lxb_selectors_t *selectors,
                       const lxb_css_selector_t *selector, lxb_dom_node_t *node)
{
    const lexbor_str_t *trg, *src;
    lxb_dom_element_t *element;
    lexbor_str_t host_value;
    lxb_selectors_predicate_t id_pred;

    element = lxb_dom_interface_element(node);

    if (element->attr_id == NULL || element->attr_id->value == NULL) {
        return false;
    }

    /* §6.7 "ID selectors" IS an attribute value test: "An ID selector represents an element instance that
       has an identifier that matches the identifier in the ID selector", and "In HTML all ID attributes are
       named id" -- so the value it reads is asked about like any other attribute's, and answered like one. */
    /* §6.7's operator is an equality on the `id` attribute and its operand is the selector's own identifier;
       it carries no §6.3 modifier, and the case rule it applies is its own below. */
    id_pred.match = LXB_CSS_SELECTOR_MATCH_EQUAL;
    id_pred.operand = &selector->name;
    id_pred.insensitive = false;
    trg = lxb_selectors_host_attr_value(selectors, node, element->attr_id, &id_pred,
                                        &host_value, element->attr_id->value);
    if (trg == NULL) {
        return false;   /* undetermined: recorded on the scope, no-match in control flow */
    }

    src = &selector->name;

    if (trg->length != src->length) {
        return false;
    }

    return lxb_selectors_names_fold(node)
           ? lexbor_str_data_ncasecmp(trg->data, src->data, src->length)
           : lexbor_str_data_ncmp(trg->data, src->data, src->length);
}

static bool
lxb_selectors_match_class(const lexbor_str_t *target, const lexbor_str_t *src,
                          bool quirks)
{
    lxb_char_t chr;

    if (target->length < src->length) {
        return false;
    }

    bool is_it = false;

    const lxb_char_t *data = target->data;
    const lxb_char_t *pos = data;
    const lxb_char_t *end = data + target->length;

    for (; data < end; data++) {
        chr = *data;

        if (lexbor_utils_whitespace(chr, ==, ||)) {

            if ((size_t) (data - pos) == src->length) {
                if (quirks) {
                    is_it = lexbor_str_data_ncasecmp(pos, src->data, src->length);
                }
                else {
                    is_it = lexbor_str_data_ncmp(pos, src->data, src->length);
                }

                if (is_it) {
                    return true;
                }
            }

            if ((size_t) (end - data) < src->length) {
                return false;
            }

            pos = data + 1;
        }
    }

    if ((size_t) (end - pos) == src->length && src->length != 0) {
        if (quirks) {
            is_it = lexbor_str_data_ncasecmp(pos, src->data, src->length);
        }
        else {
            is_it = lexbor_str_data_ncmp(pos, src->data, src->length);
        }
    }

    return is_it;
}

/* HTML §4.16.2 "Case-sensitivity of selectors": on an HTML element, the values of the attributes it lists are matched with no
   regard to ASCII case. */
static bool
lxb_selectors_html_value_folds(const lexbor_str_t *name)
{
    static const char *const folds[] = {
        "accept", "accept-charset", "align", "alink", "axis", "bgcolor", "charset", "checked", "clear", "codetype", "color",
        "compact", "declare", "defer", "dir", "direction", "disabled", "enctype", "face", "frame", "hreflang", "http-equiv",
        "lang", "language", "link", "media", "method", "multiple", "nohref", "noresize", "noshade", "nowrap", "readonly",
        "rel", "rev", "rules", "scope", "scrolling", "selected", "shape", "target", "text", "type", "valign", "valuetype",
        "vlink"
    };

    for (size_t i = 0; i < sizeof(folds) / sizeof(folds[0]); i++) {
        if (strlen(folds[i]) == name->length
            && lexbor_str_data_ncasecmp((const lxb_char_t *) folds[i], name->data, name->length))
        {
            return true;
        }
    }

    return false;
}

/* The element's attribute the selector names: of no namespace, or of any for `*|name`. An HTML element's names are in
   lowercase; any other element's are compared with their case folded, as its type is. */
static lxb_dom_attr_t *
lxb_selectors_attribute(const lxb_css_selector_t *selector,
                        lxb_dom_element_t *element, lxb_selectors_entry_t *entry)
{
    size_t length;
    const lxb_char_t *name;
    const lxb_dom_attr_data_t *data;
    bool any = selector->ns.data != NULL && selector->ns.length != 0;
    bool html = element->node.ns == LXB_NS_HTML;

    if (html && entry->id == 0) {
        data = lxb_dom_attr_data_by_local_name(element->node.owner_document->attrs,
                                               selector->name.data, selector->name.length);
        if (data == NULL) {
            return NULL;
        }

        entry->id = data->attr_id;
    }

    for (lxb_dom_attr_t *attr = element->first_attr; attr != NULL; attr = attr->next) {
        if (!any && attr->node.ns != LXB_NS__UNDEF) {
            continue;
        }

        if (html) {
            if (attr->node.local_name == entry->id) {
                return attr;
            }

            continue;
        }

        name = lxb_dom_attr_local_name(attr, &length);
        if (name != NULL && length == selector->name.length
            && lexbor_str_data_ncasecmp(name, selector->name.data, length))
        {
            return attr;
        }
    }

    return NULL;
}

bool
lxb_selectors_attribute_value_match(const lxb_css_selector_attribute_t *attr,
                                    const lexbor_str_t *trg, bool ins)
{
    const lexbor_str_t *src = &attr->value;
    bool res;

    if (src->data == NULL) {
        return true;
    }

    switch (attr->match) {
        case LXB_CSS_SELECTOR_MATCH_EQUAL:      /*  = */
            if (trg->length == src->length) {
                if (ins) {
                    return lexbor_str_data_ncasecmp(trg->data, src->data,
                                                    src->length);
                }

                return lexbor_str_data_ncmp(trg->data, src->data,
                                            src->length);
            }

            return false;

        case LXB_CSS_SELECTOR_MATCH_INCLUDE:    /* ~= */
            return lxb_selectors_match_class(trg, src, ins);

        case LXB_CSS_SELECTOR_MATCH_DASH:       /* |= */
            if (trg->length == src->length) {
                if (ins) {
                    return lexbor_str_data_ncasecmp(trg->data, src->data,
                                                    src->length);
                }

                return lexbor_str_data_ncmp(trg->data, src->data,
                                            src->length);
            }

            if (trg->length > src->length) {
                if (ins) {
                    res = lexbor_str_data_ncasecmp(trg->data,
                                                   src->data, src->length);
                }
                else {
                    res = lexbor_str_data_ncmp(trg->data,
                                               src->data, src->length);
                }

                if (res && trg->data[src->length] == '-') {
                    return true;
                }
            }

            return false;

        case LXB_CSS_SELECTOR_MATCH_PREFIX:     /* ^= */
            if (src->length != 0 && trg->length >= src->length) {
                if (ins) {
                    return lexbor_str_data_ncasecmp(trg->data, src->data,
                                                    src->length);
                }

                return lexbor_str_data_ncmp(trg->data, src->data,
                                            src->length);
            }

            return false;

        case LXB_CSS_SELECTOR_MATCH_SUFFIX:     /* $= */
            if (src->length != 0 && trg->length >= src->length) {
                size_t dif = trg->length - src->length;

                if (ins) {
                    return lexbor_str_data_ncasecmp(trg->data + dif,
                                                    src->data, src->length);
                }

                return lexbor_str_data_ncmp(trg->data + dif, src->data,
                                            src->length);
            }

            return false;

        case LXB_CSS_SELECTOR_MATCH_SUBSTRING:  /* *= */
            if (src->length == 0) {
                return false;
            }

            if (ins) {
                return lexbor_str_data_ncasecmp_contain(trg->data, trg->length,
                                                        src->data, src->length);
            }

            return lexbor_str_data_ncmp_contain(trg->data, trg->length,
                                                src->data, src->length);
        default:
            break;
    }

    return false;
}

static bool
lxb_selectors_match_attribute(lxb_selectors_t *selectors,
                              const lxb_css_selector_t *selector,
                              lxb_dom_node_t *node, lxb_selectors_entry_t *entry)
{
    bool ins;
    lxb_dom_attr_t *dom_attr;
    lxb_dom_element_t *element;
    const lexbor_str_t *trg, *src;
    lexbor_str_t host_value;
    lxb_selectors_predicate_t attr_pred;
    const lxb_css_selector_attribute_t *attr;

    static const lexbor_str_t lxb_blank_str = {
        .data = (lxb_char_t *) "",
        .length = 0
    };

    element = lxb_dom_interface_element(node);
    attr = &selector->u.attribute;

    dom_attr = lxb_selectors_attribute(selector, element, entry);
    if (dom_attr == NULL) {
        return false;
    }

    trg = dom_attr->value;
    src = &attr->value;
    ins = attr->modifier == LXB_CSS_SELECTOR_MODIFIER_I
          || (node->ns == LXB_NS_HTML
              && node->owner_document->type == LXB_DOM_DOCUMENT_DTYPE_HTML
              && dom_attr->node.ns == LXB_NS__UNDEF
              && lxb_selectors_html_value_folds(&selector->name));

    /* §6.1's `[att]` -- "Represents an element with the att attribute, whatever the value of the attribute."
       The value is never read, so the host is never asked: the answer is a fact about the tree. */
    if (src->data == NULL) {
        return true;
    }

    if (trg == NULL) {
        trg = &lxb_blank_str;
    }

    /* DECIDED BY THE OPERAND ALONE, so no value is read and the host is not asked -- asking there would
       refuse a match that is false under every value the attribute could hold. §6.1's `~=`: "Also if "val"
       is the empty string, it will never represent anything." §6.2's three, in its own separate wording:
       "If "val" is the empty string then the selector does not represent anything." `=` and `|=` with an
       empty operand DO read it: both match an attribute whose value is the empty string. */
    if (src->length != 0
        || attr->match == LXB_CSS_SELECTOR_MATCH_EQUAL
        || attr->match == LXB_CSS_SELECTOR_MATCH_DASH)
    {
        attr_pred.match = attr->match;
        attr_pred.operand = src;
        attr_pred.insensitive = ins;
        trg = lxb_selectors_host_attr_value(selectors, node, dom_attr, &attr_pred,
                                            &host_value, trg);
        if (trg == NULL) {
            return false;   /* undetermined: recorded on the scope, no-match in control flow */
        }
    }

    return lxb_selectors_attribute_value_match(attr, trg, ins);
}

static bool
lxb_selectors_pseudo_class(lxb_selectors_t *selectors,
                           const lxb_css_selector_t *selector,
                           const lxb_dom_node_t *node)
{
    lxb_dom_attr_t *attr;
    const lxb_dom_node_t *root;
    const lxb_css_selector_pseudo_t *pseudo = &selector->u.pseudo;

    if (lxb_selectors_follows_scrollbar(selectors, selector)) {
        return lxb_selectors_scrollbar_class(selectors, pseudo->type);
    }

    switch (pseudo->type) {
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_ANY_LINK:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS__WEBKIT_ANY_LINK:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_LINK:
            /* HTML §4.16.3 Pseudo-classes: "All a elements that have an href attribute, and all area elements
               that have an href attribute, must match one of :link and :visited"; Selectors 4 §8.1's :any-link
               is either. Nothing here is visited, so the two are one set. */
            if (node->ns == LXB_NS_HTML
                && (node->local_name == LXB_TAG_A || node->local_name == LXB_TAG_AREA))
            {
                attr = lxb_dom_element_attr_by_id(lxb_dom_interface_element(node),
                                                  LXB_DOM_ATTR_HREF);
                return attr != NULL;
            }

            return false;

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_ACTIVE:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_CHECKED:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS_VISIBLE:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS_WITHIN:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_HOVER:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_INDETERMINATE:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_DEFINED:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_POPOVER_OPEN:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_MODAL:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_OPEN:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_DISABLED:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_ENABLED:
            /* HTML §4.16.3 "Pseudo-classes" defines each over a state no shape of this tree carries (DOM §4.9's
               custom element state, HTML §6.12's popover visibility state, §4.11.4's is modal, a picker being
               open, §4.15's actually disabled over a form-associated custom element, checkedness and selectedness,
               §6.6's focus, the pointing device's designation), so the host answers. An embedder that let one
               compile and installed no table is a NULL call here, deliberately: a `false` would be a wrong
               answer no test tells from an unbuilt one. */
            return selectors->host->element_state(node, (lxb_css_selector_pseudo_class_id_t) pseudo->type,
                                                  selectors->host_ctx);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_EMPTY:
            root = node;
            node = node->first_child;

            while (node != NULL) {
                if (node->local_name != LXB_TAG__EM_COMMENT) {
                    return false;
                }

                if (node->first_child != NULL) {
                    node = node->first_child;
                }
                else {
                    while (node != root && node->next == NULL) {
                        node = node->parent;
                    }

                    if (node == root) {
                        break;
                    }

                    node = node->next;
                }
            }

            return true;

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FIRST_CHILD:
            return lxb_selectors_pseudo_class_first_child(node);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FIRST_OF_TYPE:
            return lxb_selectors_pseudo_class_first_of_type(node);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_LAST_CHILD:
            return lxb_selectors_pseudo_class_last_child(node);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_LAST_OF_TYPE:
            return lxb_selectors_pseudo_class_last_of_type(node);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_ONLY_CHILD:
            return lxb_selectors_pseudo_class_first_child(node)
            && lxb_selectors_pseudo_class_last_child(node);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_ONLY_OF_TYPE:
            return lxb_selectors_pseudo_class_first_of_type(node)
            && lxb_selectors_pseudo_class_last_of_type(node);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_ROOT:
            return lxb_dom_document_root(node->owner_document) == node;

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_SCOPE:
            /* Selectors 4 §8.4: ":scope represents this scoping root"; "If there is no scoping root then :scope
               represents the root of the tree the element is in (equivalent to :host in a shadow tree, or
               :root otherwise)". A shadow tree's host is outside the tree, so no element of it is that root. */
            return lxb_selectors_is_scope(selectors, node);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_VISITED:
            /* Every link matches :link above, and Selectors 4 §8.2 The Link History Pseudo-classes says "The two
               states are mutually exclusive", so no element is :visited. */
            return false;

        default:
            /* A state of the host's, or one nothing here has. */
            return selectors->host->element_state(node, (lxb_css_selector_pseudo_class_id_t) pseudo->type,
                                                  selectors->host_ctx);
    }

    return false;
}

static lxb_selectors_nested_t *
lxb_selectors_nested_make(lxb_selectors_t *selectors, lxb_dom_node_t *node,
                          lxb_css_selector_t *selector, bool forward)
{
    lxb_selectors_entry_t *next;
    lxb_selectors_entry_t *entry;

    entry = selectors->current->entry;
    entry->node = node;

    if (entry->nested == NULL) {
        if (!forward) {
            next = lxb_selectors_entry_make_first(selectors, selector);
            if (next == NULL) {
                selectors->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
                return NULL;
            }
        }
        else {
            next = lexbor_dobject_calloc(selectors->objs);
            if (next == NULL) {
                selectors->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
                return NULL;
            }

            next->combinator = selector->combinator;
            next->selector = selector;
        }

        entry->nested = lexbor_dobject_calloc(selectors->nested);
        if (entry->nested == NULL) {
            selectors->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;
            return NULL;
        }

        entry->nested->top = next;
        entry->nested->parent = selectors->current;
        entry->nested->forward = forward;
    }

    entry->nested->plain = selectors->current->plain;
    entry->nested->start = NULL;
    selectors->current = entry->nested;
    entry->nested->entry = entry->nested->top;
    entry->nested->first = entry->nested->top;
    /* PER ENTRY INTO THE SCOPE, not per allocation: the record above is created once for an entry and reused
       for every node the entry is matched against, so a bit left standing from an earlier element would make
       a later `:not()` undetermined for a value it never read. */
    entry->nested->unknown = false;

    selectors->current->root = node;
    selectors->current->ctx = selectors;

    return selectors->current;
}

static bool
lxb_selectors_pseudo_class_function(lxb_selectors_t *selectors,
                                    const lxb_css_selector_t *selector,
                                    lxb_dom_node_t *node)
{
    size_t index;
    lxb_dom_node_t *base;
    lxb_selectors_nested_t *current;
    const lxb_css_selector_list_t *list;
    const lxb_css_selector_anb_of_t *anb;
    const lxb_css_selector_pseudo_t *pseudo;

    pseudo = &selector->u.pseudo;

    switch (pseudo->type) {
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_HAS:
            list = (lxb_css_selector_list_t *) pseudo->data;

            current = lxb_selectors_nested_make(selectors, node,
                                                list->first, true);
            if (current == NULL) {
                goto failed;
            }

            current->cb = lxb_selectors_cb_ok;
            current->return_state = lxb_selectors_state_after_find;
            selectors->state = lxb_selectors_state_find_forward;

            break;

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_CURRENT:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_IS:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_WHERE:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION__WEBKIT_ANY:
            list = (lxb_css_selector_list_t *) pseudo->data;

            /* Selectors 4 §16.1: a forgiving list whose every item was removed is empty and matches
               nothing. */
            if (list == NULL) {
                return false;
            }

            current = lxb_selectors_nested_make(selectors, node, list->last,
                                                false);
            if (current == NULL) {
                goto failed;
            }

            current->cb = lxb_selectors_cb_ok;
            current->return_state = lxb_selectors_state_after_find;
            selectors->state = lxb_selectors_state_find;

            break;

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NOT:
            list = (lxb_css_selector_list_t *) pseudo->data;

            current = lxb_selectors_nested_make(selectors, node, list->last,
                                                false);
            if (current == NULL) {
                goto failed;
            }

            current->cb = lxb_selectors_cb_not;
            current->return_state = lxb_selectors_state_after_not;
            selectors->state = lxb_selectors_state_find;

            break;

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_CHILD:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_LAST_CHILD:
            anb = pseudo->data;

            if (anb->of != NULL) {
                current = lxb_selectors_nested_make(selectors, node,
                                                    anb->of->last, false);
                if (current == NULL) {
                    goto failed;
                }

                current->return_state = lxb_selectors_state_after_nth_child;
                current->cb = lxb_selectors_cb_nth_ok;
                current->index = 0;
                selectors->state = lxb_selectors_state_find;

                return true;
            }

            index = 0;

            if (pseudo->type == LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_CHILD) {
                while (node != NULL) {
                    if (node->type == LXB_DOM_NODE_TYPE_ELEMENT) {
                        index++;
                    }

                    node = node->prev;
                }
            }
            else {
                while (node != NULL) {
                    if (node->type == LXB_DOM_NODE_TYPE_ELEMENT) {
                        index++;
                    }

                    node = node->next;
                }
            }

            return lxb_selectors_anb_calc(pseudo->data, index);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_OF_TYPE:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_LAST_OF_TYPE:
            index = 0;
            base = node;

            if (pseudo->type == LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_OF_TYPE) {
                while (node != NULL) {
                    if(node->local_name == base->local_name
                       && node->ns == base->ns)
                    {
                        index++;
                    }

                    node = node->prev;
                }
            }
            else {
                while (node != NULL) {
                    if(node->local_name == base->local_name
                       && node->ns == base->ns)
                    {
                        index++;
                    }

                    node = node->next;
                }
            }

            return lxb_selectors_anb_calc(pseudo->data, index);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_DIR:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_LANG:
            return selectors->host->element_text(node, (lxb_css_selector_pseudo_class_function_id_t) pseudo->type,
                                                 pseudo->data, selectors->host_ctx);

        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_COL:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_LAST_COL:
        default:
            return false;
    }

    return true;

failed:

    selectors->state = lxb_selectors_state_failed;
    selectors->status = LXB_STATUS_ERROR_MEMORY_ALLOCATION;

    return true;
}

/* Selectors 4 §3.6.2 "Binding to the Document Tree": a compound holding a pseudo-element represents the
   pseudo-element, which is no element, so no element matches it. */
/* Selectors 4 §3.6.1: a pseudo-element names no element, so it matches only the request for it, which the
   match makes on its originating element. A pseudo-element appears only in a subject compound (the parser
   refuses one in any function's argument and after a combinator), so this is that compound's test. */
static bool
lxb_selectors_pseudo_element(const lxb_selectors_t *selectors,
                             const lxb_css_selector_t *selector)
{
    return selectors->pseudo_element != LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF
           && selector->u.pseudo.type == selectors->pseudo_element;
}

/* Does the complex selector `list` name a pseudo-element in its subject compound: the simple selectors from its
   last back across the compound's own (CLOSE) joins. */
static bool
lxb_selectors_subject_names_pseudo_element(const lxb_css_selector_list_t *list)
{
    const lxb_css_selector_t *s;

    for (s = list->last; s != NULL; s = s->prev) {
        if (s->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_ELEMENT) {
            return true;
        }

        if (s->combinator != LXB_CSS_SELECTOR_COMBINATOR_CLOSE) {
            break;
        }
    }

    return false;
}

bool
lxb_selectors_list_names_pseudo_element(const lxb_css_selector_list_t *list,
                                        lxb_css_selector_pseudo_element_id_t pseudo)
{
    const lxb_css_selector_t *s;

    for (; list != NULL; list = list->next) {
        for (s = list->last; s != NULL; s = s->prev) {
            if (s->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_ELEMENT) {
                if (s->u.pseudo.type == pseudo) {
                    return true;
                }

                break;
            }

            if (s->combinator != LXB_CSS_SELECTOR_COMBINATOR_CLOSE) {
                break;
            }
        }
    }

    return false;
}

static bool
lxb_selectors_pseudo_class_first_child(const lxb_dom_node_t *node)
{
    node = node->prev;

    while (node != NULL) {
        if (node->local_name != LXB_TAG__TEXT
            && node->local_name != LXB_TAG__EM_COMMENT)
        {
            return false;
        }

        node = node->prev;
    }

    return true;
}

static bool
lxb_selectors_pseudo_class_first_of_type(const lxb_dom_node_t *node)
{
    const lxb_dom_node_t *root = node;
    node = node->prev;

    while (node) {
        if (node->local_name == root->local_name
            && node->ns == root->ns)
        {
            return false;
        }

        node = node->prev;
    }

    return true;
}

static bool
lxb_selectors_pseudo_class_last_child(const lxb_dom_node_t *node)
{
    node = node->next;

    while (node != NULL) {
        if (node->local_name != LXB_TAG__TEXT
            && node->local_name != LXB_TAG__EM_COMMENT)
        {
            return false;
        }

        node = node->next;
    }

    return true;
}

static bool
lxb_selectors_pseudo_class_last_of_type(const lxb_dom_node_t *node)
{
    const lxb_dom_node_t *root = node;
    node = node->next;

    while (node) {
        if (node->local_name == root->local_name
            && node->ns == root->ns)
        {
            return false;
        }

        node = node->next;
    }

    return true;
}

static bool
lxb_selectors_anb_calc(lxb_css_selector_anb_of_t *anb, size_t index)
{
    double num;

    if (anb->anb.a == 0) {
        if (anb->anb.b >= 0 && (size_t) anb->anb.b == index) {
            return true;
        }
    }
    else {
        num = ((double) index - (double) anb->anb.b) / (double) anb->anb.a;

        if (num >= 0.0f && (num - trunc(num)) == 0.0f) {
            return true;
        }
    }

    return false;
}

static lxb_status_t
lxb_selectors_cb_ok(lxb_dom_node_t *node,
                    lxb_css_selector_specificity_t spec, void *ctx)
{
    lxb_selectors_t *selectors = ctx;

    lxb_selectors_switch_to_found_check(selectors, selectors->current->parent);

    return LXB_STATUS_OK;
}

static lxb_status_t
lxb_selectors_cb_not(lxb_dom_node_t *node,
                     lxb_css_selector_specificity_t spec, void *ctx)
{
    lxb_selectors_t *selectors = ctx;

    lxb_selectors_switch_to_not_found(selectors, selectors->current->parent);

    return LXB_STATUS_OK;
}

static lxb_status_t
lxb_selectors_cb_nth_ok(lxb_dom_node_t *node,
                        lxb_css_selector_specificity_t spec, void *ctx)
{
    lxb_selectors_t *selectors = ctx;

    selectors->current->index += 1;
    selectors->state = lxb_selectors_state_nth_child_found;

    return LXB_STATUS_OK;
}

void
lxb_selectors_opt_set_noi(lxb_selectors_t *selectors, lxb_selectors_opt_t opt)
{
    lxb_selectors_opt_set(selectors, opt);
}

const lxb_css_selector_list_t *
lxb_selectors_selector_noi(const lxb_selectors_t *selectors)
{
    return lxb_selectors_selector(selectors);
}
