/* The style rules of one sheet, filed by what the subject of each selector must be: Blink's RuleSet. An element asks the
 * buckets of its own id, classes, attributes, local name and states (core/css/element_rule_collector.h) and no other.
 *
 * A bucket decides which selectors are matched and never which declaration wins: a selector is filed under one simple
 * selector its subject has to satisfy, so an element outside the bucket cannot match it, and a candidate is still matched
 * whole. The set is a function of the sheet's text alone, so it is built once with the sheet's parse and shared. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_RULE_SET_H
#define ENGINE_HOST_BROWSER_CORE_CSS_RULE_SET_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/css/css.h>
#include <lexbor/dom/dom.h>

/* What a selector is filed under, and what its ancestor compounds are hashed as. A name's case is folded in every kind, so
   one key serves a document in quirks mode, a no-quirks one and a type selector's two cases (HTML §4.16.2). */
typedef enum {
    RULE_KEY_ID,
    RULE_KEY_CLASS,
    RULE_KEY_ATTRIBUTE,      /* the local name; the value is the match's */
    RULE_KEY_TAG,
    RULE_KEY_PSEUDO_CLASS,   /* RULE_SET_STATE's names */
    RULE_KEY_HOST,           /* no key: what a shadow host is asked of its shadow tree's sheets */
    RULE_KEY_SLOTTED,        /* no key: what an element is asked of the sheets of a slot's tree it is assigned to */
    RULE_KEY_PART,           /* no key: what an element is asked of the sheets of a tree its ::part() names are exposed in */
    RULE_KEY_UNIVERSAL,      /* no key: every element's */
    RULE_KEY_KINDS
} RuleKeyKind;

/* The element states a selector is filed under, each the name of its RULE_KEY_PSEUDO_CLASS key. */
typedef enum { RULE_SET_STATE_FOCUS, RULE_SET_STATE_FOCUS_VISIBLE, RULE_SET_STATE_LINK, RULE_SET_STATE_ROOT, RULE_SET_STATES } RuleSetState;

/* The states a selector may name anywhere in it that change with a person's acts, whose change is weighed before it is
   written (core/css/pseudo_state_change.h). */
typedef enum {
    RULE_FEATURE_HOVER, RULE_FEATURE_ACTIVE, RULE_FEATURE_FOCUS, RULE_FEATURE_FOCUS_VISIBLE, RULE_FEATURE_FOCUS_WITHIN,
    /* What an element's children decide: `:empty`, and `:has()`, which anything below or after it does
       (core/css/child_change.h). */
    RULE_FEATURE_EMPTY, RULE_FEATURE_HAS,
    RULE_FEATURE_STATES
} RuleFeatureState;

/* Which elements a rule can match whose compound another element matches: that element, those below it in the flat tree, those
   below its parent and after it, or any of the document. */
typedef enum { RULE_REACH_ITSELF, RULE_REACH_BELOW, RULE_REACH_AFTER, RULE_REACH_ANY } RuleReach;

/* One place a rule's selector names a state (Blink's RuleFeatureSet): the last simple selector of the compound it stands in,
   and that of the compound a `:is()`, `:where()` or `:not()` holding it is in, which the same element matches, or NULL; and
   the rule's subject compound, by its last too, with where the elements that match it stand from one that matches these. */
typedef struct {
    uint32_t                  rule;
    uint32_t                  selector;  /* the complex selector's number in the set (rule_set_at) */
    const lxb_css_selector_t *at;        /* the simple selector that names it */
    const lxb_css_selector_t *compound, *outer, *subject;
    RuleReach                 reach;
} RuleFeature;

/* An attribute that is being written: its local name, and its value before and after, NULL where there is none. */
typedef struct {
    const char       *local;
    const lxb_char_t *was, *now;
    size_t            was_len, now_len;
} RuleAttributeChange;

/* One complex selector of a style rule. */
typedef struct {
    uint32_t                             rule;       /* the rule's index in its sheet */
    lxb_css_selector_pseudo_element_id_t pseudo;     /* the pseudo-element its subject names, or __UNDEF */
    const lxb_css_selector_list_t       *selector;   /* the complex selector as a list of one, borrowed from the parse */
    uint32_t                             hashes_at;
    uint32_t                             hashes;     /* its ancestors' identifiers (core/css/selector_filter.h) */
} RuleData;

typedef struct RuleSet RuleSet;

RuleSet *rule_set_create(void);
void rule_set_free(RuleSet *s);
/* Files each complex selector of rule `rule`'s `list`, in ascending order of `rule`. The list is taken apart: each of its
   members is a list of one afterwards, as RuleData::selector states, and it outlives the set. */
void rule_set_add(RuleSet *s, uint32_t rule, lxb_css_selector_list_t *list);
/* Ends the adding and indexes the buckets. The readers below need a sealed set. */
void rule_set_seal(RuleSet *s);

/* The selectors in the order they were added, which a bucket's indices ascend in. */
uint32_t rule_set_count(const RuleSet *s);
const RuleData *rule_set_at(const RuleSet *s, uint32_t i);
const uint16_t *rule_set_hashes(const RuleSet *s, const RuleData *d);

/* The places a selector of the set names `state`, borrowed; and whether `el` may match the compounds of one whatever its
   states are, from its id, classes, attributes and local name. */
const RuleFeature *rule_set_features(const RuleSet *s, RuleFeatureState state, uint32_t *n);
bool rule_feature_admits(const RuleFeature *f, lxb_dom_element_t *el);
/* Whether `el` coming or going may decide what `:has()` number `has` of the set's features asks, being what a compound of its
   argument admits; and whether the argument asks where an element stands among its siblings or whether one is empty, which any
   change of children may decide. */
bool rule_set_has_admits(const RuleSet *s, uint32_t has, lxb_dom_element_t *el);
bool rule_set_has_structure(const RuleSet *s, uint32_t has);
/* The places an attribute's name or a class is named, `kind` and `hash` being its key's: `*n` of them from the number answered on,
   each read by it; and whether `el`, whose attribute is being
   written, may match those compounds before or after, and the place's own simple selector only one of the times. */
uint32_t rule_set_named(RuleSet *s, RuleKeyKind kind, uint64_t hash, uint32_t *n);
const RuleFeature *rule_set_named_at(const RuleSet *s, uint32_t i);
bool rule_feature_moves(const RuleFeature *f, lxb_dom_element_t *el, const RuleAttributeChange *change);
/* The same of the rule's subject compound. */
bool rule_feature_subject_admits(const RuleFeature *f, lxb_dom_element_t *el);

/* The hash of a key, equal for two names that differ in ASCII case alone. */
uint64_t rule_key_hash(RuleKeyKind kind, const lxb_char_t *name, size_t len);
/* The bucket of a name whose hash is `hash`, or of a whole kind: ascending indices, `*n` of them, borrowed. */
const uint32_t *rule_set_bucket(const RuleSet *s, RuleKeyKind kind, uint64_t hash, const lxb_char_t *name, size_t len,
                                uint32_t *n);
const uint32_t *rule_set_kind(const RuleSet *s, RuleKeyKind kind, uint32_t *n);
/* The bucket of an element state. */
const uint32_t *rule_set_state(const RuleSet *s, RuleSetState state, uint32_t *n);

#endif /* ENGINE_HOST_BROWSER_CORE_CSS_RULE_SET_H */
