/* The rules of a sheet that may match an element: see core/css/element_rule_collector.h. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

#include "check.h"
#include "core/css/element_rule_collector.h"
#include "core/dom/selector_match.h"

static void erc_key(void *opaque, RuleKeyKind kind, const lxb_char_t *name, size_t len)
{
    ElementRuleCollector *c = opaque;

    if (c->keys == c->keys_cap) {
        ElementRuleKey *grown = lexbor_realloc(c->key == c->held ? NULL : c->key, (size_t)c->keys_cap * 2 * sizeof *grown);

        CHECK(grown != NULL, "element-rule-collector-oom: an element's names could not be grown");
        if (c->key == c->held) memcpy(grown, c->held, sizeof c->held);
        c->key = grown;
        c->keys_cap *= 2;
    }
    c->key[c->keys++] = (ElementRuleKey){ kind, rule_key_hash(kind, name, len), name, len };
}

void element_rule_collector_begin(ElementRuleCollector *c, const lxb_dom_node_t *node, const SelectorTree *in)
{
    DCHECK(node->type == LXB_DOM_NODE_TYPE_ELEMENT, "style rules were collected for a node that is no element");
    c->node = node;
    c->in = in != NULL ? *in : (SelectorTree){ 0 };
    c->key = c->held;
    c->keys = 0;
    c->keys_cap = ELEMENT_RULE_KEYS_INLINE;
    memset(c->state, -1, sizeof c->state);
    c->filtered = false;
    c->set = NULL;
    c->heap = NULL;
    c->heap_n = c->heap_cap = 0;
    c->unknown = 0;
    if (!c->in.as_host && c->in.slotted == NULL && c->in.part == NULL)
        c->unknown = element_names_each(lxb_dom_interface_element((lxb_dom_node_t *)node), erc_key, c);
}

void element_rule_collector_end(ElementRuleCollector *c)
{
    if (c->key != c->held) lexbor_free(c->key);
    lexbor_free(c->heap);
    c->key = NULL;
    c->heap = NULL;
    c->set = NULL;
}

/* Restores the heap's order below `i`. */
static void erc_sink(ElementRuleCollector *c, uint32_t i)
{
    for (;;) {
        uint32_t least = i, child = 2 * i + 1;
        ElementRuleCursor held;

        if (child < c->heap_n && *c->heap[child].at < *c->heap[least].at) least = child;
        if (child + 1 < c->heap_n && *c->heap[child + 1].at < *c->heap[least].at) least = child + 1;
        if (least == i) return;
        held = c->heap[i];
        c->heap[i] = c->heap[least];
        c->heap[least] = held;
        i = least;
    }
}

/* Adds what bucket `at`, of `n` indices, holds from rule `rule` on. */
static void erc_bucket(ElementRuleCollector *c, const uint32_t *at, uint32_t n, uint32_t rule)
{
    uint32_t lo = 0, hi = n;

    while (lo < hi) {
        uint32_t mid = lo + (hi - lo) / 2;

        if (rule_set_at(c->set, at[mid])->rule < rule) lo = mid + 1;
        else hi = mid;
    }
    if (lo == n) return;
    if (c->heap_n == c->heap_cap) {
        uint32_t cap = c->heap_cap ? c->heap_cap * 2 : 16;
        ElementRuleCursor *grown = lexbor_realloc(c->heap, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "element-rule-collector-oom: an element's buckets could not be grown");
        c->heap = grown;
        c->heap_cap = cap;
    }
    c->heap[c->heap_n++] = (ElementRuleCursor){ at + lo, at + n };
}

/* Whether the element is in `state`, a superset of what the pseudo-class matches; asked once. */
static bool erc_state(ElementRuleCollector *c, RuleSetState state)
{
    if (c->state[state] < 0) {
        bool is = false;

        switch (state) {
        case RULE_SET_STATE_FOCUS:
            is = selector_match_element_state(c->node, LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS);
            break;
        case RULE_SET_STATE_FOCUS_VISIBLE:
            is = selector_match_element_state(c->node, LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS_VISIBLE);
            break;
        case RULE_SET_STATE_LINK:
            is = c->node->ns == LXB_NS_HTML && (c->node->local_name == LXB_TAG_A || c->node->local_name == LXB_TAG_AREA);
            break;
        case RULE_SET_STATE_ROOT:
            is = lxb_dom_document_root(c->node->owner_document) == c->node;
            break;
        case RULE_SET_STATES:
            DFAIL("a rule set's state bucket was asked under no state");
        }
        c->state[state] = is;
    }
    return c->state[state] != 0;
}

void element_rule_collector_open(ElementRuleCollector *c, const RuleSet *set, uint32_t rule)
{
    const uint32_t *at;
    uint32_t n;

    c->set = set;
    c->heap_n = 0;
    c->last = UINT32_MAX;
    if (c->in.slotted != NULL || c->in.part != NULL || c->in.as_host) {
        /* A host may match a selector filed under no key too, as `:is(:host, .a)` is; nothing else can name one. */
        at = rule_set_kind(set, c->in.slotted != NULL ? RULE_KEY_SLOTTED : c->in.part != NULL ? RULE_KEY_PART : RULE_KEY_HOST,
                           &n);
        erc_bucket(c, at, n, rule);
        at = rule_set_kind(set, RULE_KEY_UNIVERSAL, &n);
        if (c->in.as_host) erc_bucket(c, at, n, rule);
        erc_sink(c, 0);
        return;
    }
    for (uint32_t i = 0; i < c->keys; i++) {
        at = rule_set_bucket(set, c->key[i].kind, c->key[i].hash, c->key[i].name, c->key[i].len, &n);
        if (n != 0) erc_bucket(c, at, n, rule);
    }
    /* An id or a class list the flow has not determined may be any, and the match forks on it. */
    for (RuleKeyKind k = RULE_KEY_ID; k <= RULE_KEY_CLASS; k++)
        if (c->unknown >> k & 1) {
            at = rule_set_kind(set, k, &n);
            erc_bucket(c, at, n, rule);
        }
    for (RuleSetState s = 0; s < RULE_SET_STATES; s++) {
        at = rule_set_state(set, s, &n);
        if (n != 0 && erc_state(c, s)) erc_bucket(c, at, n, rule);
    }
    at = rule_set_kind(set, RULE_KEY_UNIVERSAL, &n);
    erc_bucket(c, at, n, rule);
    for (uint32_t i = c->heap_n / 2; i-- > 0;) erc_sink(c, i);
}

const RuleData *element_rule_collector_next(ElementRuleCollector *c)
{
    DCHECK(c->set != NULL, "a collector's next selector was asked with no rule set open");
    while (c->heap_n > 0) {
        uint32_t i = *c->heap[0].at++;
        const RuleData *d;

        if (c->heap[0].at == c->heap[0].end) c->heap[0] = c->heap[--c->heap_n];
        erc_sink(c, 0);
        /* A class named twice opens one bucket twice. */
        if (i == c->last) continue;
        c->last = i;
        d = rule_set_at(c->set, i);
        if (d->hashes != 0) {
            if (!c->filtered) selector_filter_init(&c->filter, c->node, c->in.tree_root);
            c->filtered = true;
            if (selector_filter_rejects(&c->filter, rule_set_hashes(c->set, d), d->hashes)) continue;
        }
        return d;
    }
    return NULL;
}
