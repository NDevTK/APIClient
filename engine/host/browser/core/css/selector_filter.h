/* What the ancestors of one element are named, as a Bloom filter: Blink's SelectorFilter. A selector whose ancestor
 * compounds name an id, class, attribute or type that no ancestor has cannot match, and is told from its hashes alone. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_SELECTOR_FILTER_H
#define ENGINE_HOST_BROWSER_CORE_CSS_SELECTOR_FILTER_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/css/rule_set.h"

#define SELECTOR_FILTER_BITS 8192   /* Blink's kFilterSize */

typedef struct {
    uint64_t bits[SELECTOR_FILTER_BITS / 64];
    bool     unknown[RULE_KEY_KINDS];   /* an ancestor's names of this kind are not determined, so none is absent */
} SelectorFilter;

/* An identifier's hash as a rule set keeps it: its filter bit, under its kind. */
uint16_t selector_filter_hash(RuleKeyKind kind, uint64_t key_hash);

/* `f` for the ancestors of `node`, in the tree whose root is `tree_root` where it is one (selector_match_instance's). */
void selector_filter_init(SelectorFilter *f, const lxb_dom_node_t *node, const lxb_dom_node_t *tree_root);
/* Whether one of the `n` identifiers is no ancestor's: false is no answer about the selector. */
bool selector_filter_rejects(const SelectorFilter *f, const uint16_t *hashes, uint32_t n);

/* Calls `fn` with each name of `el` a selector asks by, an id's and the classes' where their attribute's value is determined
   in the running flow; the bit of RULE_KEY_ID or RULE_KEY_CLASS is set in the answer where it is not. */
typedef void (*ElementNameFn)(void *opaque, RuleKeyKind kind, const lxb_char_t *name, size_t len);
unsigned element_names_each(const lxb_dom_element_t *el, ElementNameFn fn, void *opaque);

#endif /* ENGINE_HOST_BROWSER_CORE_CSS_SELECTOR_FILTER_H */
