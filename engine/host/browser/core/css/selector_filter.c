/* An element's ancestors as a Bloom filter: see core/css/selector_filter.h. */
#include <string.h>

#include "check.h"
#include "core/css/rule_set.h"
#include "core/css/selector_filter.h"
#include "core/dom/selector_match.h"

#define SF_BIT_MASK (SELECTOR_FILTER_BITS - 1)
#define SF_KIND_SHIFT 13

_Static_assert(SELECTOR_FILTER_BITS == 1 << SF_KIND_SHIFT && RULE_KEY_PSEUDO_CLASS <= 1 << (16 - SF_KIND_SHIFT),
               "a filter hash holds its bit and its kind in 16 bits");

uint16_t selector_filter_hash(RuleKeyKind kind, uint64_t key_hash)
{
    DCHECK(kind < RULE_KEY_PSEUDO_CLASS, "an ancestor was filtered by something that is no name of its own");
    return (uint16_t)((unsigned)kind << SF_KIND_SHIFT | (key_hash & SF_BIT_MASK));
}

unsigned element_names_each(const lxb_dom_element_t *el, ElementNameFn fn, void *opaque)
{
    const lxb_char_t *v, *end, *from;
    size_t n;
    unsigned unknown = 0;

    v = lxb_dom_element_local_name((lxb_dom_element_t *)el, &n);
    if (v != NULL) fn(opaque, RULE_KEY_TAG, v, n);
    if (el->attr_id != NULL && el->attr_id->value != NULL) {
        if (!selector_attr_value(el->attr_id, &v, &n)) unknown |= 1u << RULE_KEY_ID;
        else if (n != 0) fn(opaque, RULE_KEY_ID, v, n);
    }
    if (el->attr_class != NULL && el->attr_class->value != NULL) {
        if (!selector_attr_value(el->attr_class, &v, &n)) {
            unknown |= 1u << RULE_KEY_CLASS;
        } else {
            for (end = v + n; v < end; v++) {
                for (from = v; v < end && *v != ' ' && *v != '\t' && *v != '\n' && *v != '\f' && *v != '\r'; v++) {}
                if (v != from) fn(opaque, RULE_KEY_CLASS, from, (size_t)(v - from));
            }
        }
    }
    for (const lxb_dom_attr_t *a = el->first_attr; a != NULL; a = a->next) {
        v = lxb_dom_attr_local_name((lxb_dom_attr_t *)a, &n);
        if (v != NULL) fn(opaque, RULE_KEY_ATTRIBUTE, v, n);
    }
    return unknown;
}

static void sf_add(void *opaque, RuleKeyKind kind, const lxb_char_t *name, size_t len)
{
    SelectorFilter *f = opaque;
    uint32_t bit = (uint32_t)rule_key_hash(kind, name, len) & SF_BIT_MASK;

    f->bits[bit / 64] |= 1ull << bit % 64;
}

void selector_filter_init(SelectorFilter *f, const lxb_dom_node_t *node, const lxb_dom_node_t *tree_root)
{
    memset(f, 0, sizeof *f);
    while (node != tree_root && (node = node->parent) != NULL) {
        unsigned unknown;

        if (node->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        unknown = element_names_each(lxb_dom_interface_element((lxb_dom_node_t *)node), sf_add, f);
        f->unknown[RULE_KEY_ID] |= unknown >> RULE_KEY_ID & 1;
        f->unknown[RULE_KEY_CLASS] |= unknown >> RULE_KEY_CLASS & 1;
    }
}

bool selector_filter_rejects(const SelectorFilter *f, const uint16_t *hashes, uint32_t n)
{
    for (uint32_t i = 0; i < n; i++) {
        uint32_t bit = hashes[i] & SF_BIT_MASK;

        if (!(f->bits[bit / 64] >> bit % 64 & 1) && !f->unknown[hashes[i] >> SF_KIND_SHIFT]) return true;
    }
    return false;
}
