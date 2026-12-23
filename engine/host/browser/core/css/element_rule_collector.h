/* The style rules of a sheet that may match one element: Blink's ElementRuleCollector over a RuleSet. It gathers the
 * element's names once, merges the buckets they name in the sheet's order and leaves out what the ancestor filter rejects.
 *
 * What it reads is the element, its ancestors and the running flow's determinations of their attributes, so a build that
 * rests opens a new one and continues from the rule it stopped at. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_ELEMENT_RULE_COLLECTOR_H
#define ENGINE_HOST_BROWSER_CORE_CSS_ELEMENT_RULE_COLLECTOR_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/css/rule_set.h"
#include "core/css/selector_filter.h"
#include "core/dom/selector_match.h"

typedef struct {
    RuleKeyKind       kind;
    uint64_t          hash;
    const lxb_char_t *name;   /* borrowed from the element, or from the value the running flow determined */
    size_t            len;
} ElementRuleKey;

/* What is left of one bucket: its first index is the next selector of the sheet in it. */
typedef struct {
    const uint32_t *at, *end;
} ElementRuleCursor;

#define ELEMENT_RULE_KEYS_INLINE 24

typedef struct {
    const lxb_dom_node_t *node;
    SelectorTree          in;
    ElementRuleKey       *key;          /* `keys` of them, in `held` until they outgrow it */
    uint32_t              keys, keys_cap;
    unsigned              unknown;      /* element_names_each's answer */
    int8_t                state[RULE_SET_STATES];   /* 1 and 0 for an answer, -1 before it is asked */
    bool                  filtered;     /* `filter` is made: at the first selector that has ancestors to ask about */
    SelectorFilter        filter;
    const RuleSet        *set;          /* the open one */
    ElementRuleCursor    *heap;         /* the buckets with a selector left, the one with the least index first */
    uint32_t              heap_n, heap_cap, last;
    ElementRuleKey        held[ELEMENT_RULE_KEYS_INLINE];
} ElementRuleCollector;

/* A collector for `node`, an element, as `in` puts it to the sheets (core/dom/selector_match.h), or in its own tree for NULL.
   Nothing of the element, its ancestors or the running flow changes before the end. */
void element_rule_collector_begin(ElementRuleCollector *c, const lxb_dom_node_t *node, const SelectorTree *in);
void element_rule_collector_end(ElementRuleCollector *c);

/* Opens `set` at rule index `rule`; `next` then answers each selector of that rule or a later one that may match, once, in
   the sheet's order, and NULL after the last. */
void element_rule_collector_open(ElementRuleCollector *c, const RuleSet *set, uint32_t rule);
const RuleData *element_rule_collector_next(ElementRuleCollector *c);

#endif /* ENGINE_HOST_BROWSER_CORE_CSS_ELEMENT_RULE_COLLECTOR_H */
