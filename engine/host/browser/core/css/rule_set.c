/* The style rules of one sheet by what their subjects must be: see core/css/rule_set.h. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

#include "check.h"
#include "core/css/rule_set.h"
#include <lexbor/selectors/selectors.h>
#include "core/css/selector_filter.h"

typedef struct {
    RuleKeyKind       kind;
    const lxb_char_t *name;   /* borrowed from the selector, NULL for no key */
    size_t            len;
} RuleKey;

/* The names an element state is filed under. */
static const char *const STATE_NAME[RULE_SET_STATES] = { "focus", "focus-visible", "link", "root" };

typedef struct {
    uint64_t          hash;
    const lxb_char_t *name;
    size_t            len;
    RuleKeyKind       kind;
    uint32_t          from, n;   /* its run in `bucketed`; n 0 is an empty slot */
} RuleBucket;

/* A complex selector whose compounds rs_collect_ancestors has still to walk. */
typedef struct {
    const lxb_css_selector_t *subject;
    bool                      ancestor;   /* its subject is an ancestor of the rule's */
    /* rs_collect_features': the compound its subject compound is a part of, or NULL, and where the rule's subject stands from an
       element that matches that. */
    const lxb_css_selector_t *outer;
    RuleReach                 reach;
    uint32_t                  has;       /* the `:has()` whose argument holds it, its number + 1, or 0 */
} RulePending;

typedef struct { RuleFeature *v; uint32_t n, cap; } RuleFeatures;

struct RuleSet {
    RuleData   *v;
    RuleKey    *key;        /* beside `v` */
    uint32_t    n, cap;
    uint16_t   *hashes;
    uint32_t    hashes_n, hashes_cap;
    RulePending *pending;   /* rs_collect_ancestors' own list */
    uint32_t    pending_cap;
    RuleFeatures feature[RULE_FEATURE_STATES];
    /* Each compound of a `:has()`'s argument, by its last simple selector: whose it is, by number, and whether it asks where an
       element stands among its siblings or whether it has children. */
    struct RuleHasPart { const lxb_css_selector_t *compound; uint32_t has; bool structural; } *has;
    uint32_t    has_n, has_cap;
    /* The places a class or an attribute is named, by the hash of their key, from the first ask of one (rule_set_named). */
    struct RuleNamed { uint64_t hash; RuleFeature f; } *named;
    uint32_t    named_n, named_cap;
    bool        names_held;
    bool        sealed;
    /* Sealed: the table (open addressing, `mask` + 1 slots) and the indices of `v` by bucket and by kind. */
    RuleBucket *table;
    uint32_t    mask;
    uint32_t   *bucketed, *kinded;
    uint32_t    kind_from[RULE_KEY_KINDS + 1];
};

static void *rs_grown(void *p, size_t n, size_t size)
{
    void *grown = lexbor_realloc(p, n * size);

    CHECK(grown != NULL, "rule-set-oom: a sheet's rule set could not be grown");
    return grown;
}

RuleSet *rule_set_create(void)
{
    RuleSet *s = lexbor_calloc(1, sizeof *s);

    CHECK(s != NULL, "rule-set-oom: a sheet's rule set could not be allocated");
    return s;
}

void rule_set_free(RuleSet *s)
{
    if (s == NULL) return;
    lexbor_free(s->v);
    lexbor_free(s->key);
    lexbor_free(s->hashes);
    lexbor_free(s->pending);
    for (RuleFeatureState f = 0; f < RULE_FEATURE_STATES; f++) lexbor_free(s->feature[f].v);
    lexbor_free(s->named);
    lexbor_free(s->has);
    lexbor_free(s->table);
    lexbor_free(s->bucketed);
    lexbor_free(s->kinded);
    lexbor_free(s);
}

static lxb_char_t rs_fold(lxb_char_t c) { return c >= 'A' && c <= 'Z' ? (lxb_char_t)(c + ('a' - 'A')) : c; }

uint64_t rule_key_hash(RuleKeyKind kind, const lxb_char_t *name, size_t len)
{
    uint64_t h = 0xcbf29ce484222325ull ^ (uint64_t)kind;

    for (size_t i = 0; i < len; i++) h = (h ^ rs_fold(name[i])) * 0x100000001b3ull;
    /* The low bits index the table and the ancestor filter, so the high ones are mixed into them. */
    h ^= h >> 32;
    return h * 0x9e3779b97f4a7c15ull ^ h >> 29;
}

static bool rs_same_name(const lxb_char_t *a, size_t an, const lxb_char_t *b, size_t bn)
{
    if (an != bn) return false;
    for (size_t i = 0; i < an; i++)
        if (rs_fold(a[i]) != rs_fold(b[i])) return false;
    return true;
}

/* The one complex selector a `:is()` or `:where()` lists, whose compounds stand as if written where it is, or NULL (Blink's
   IsSingleComplexSelector); CSS Nesting's `&` is a `:is()` of the parent rule's list by now. */
static const lxb_css_selector_t *rs_single(const lxb_css_selector_t *sel)
{
    const lxb_css_selector_list_t *list;

    if (sel->type != LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS_FUNCTION ||
        (sel->u.pseudo.type != LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_IS &&
         sel->u.pseudo.type != LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_WHERE))
        return NULL;
    list = sel->u.pseudo.data;
    return list != NULL && list->next == NULL && list->prev == NULL ? list->last : NULL;
}

/* Which element state a pseudo-class is filed under, or RULE_SET_STATES. */
static RuleSetState rs_state(const lxb_css_selector_t *sel)
{
    if (sel->type != LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS) return RULE_SET_STATES;
    switch (sel->u.pseudo.type) {
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS:         return RULE_SET_STATE_FOCUS;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS_VISIBLE: return RULE_SET_STATE_FOCUS_VISIBLE;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_ANY_LINK:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_LINK:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_VISITED:       return RULE_SET_STATE_LINK;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_ROOT:          return RULE_SET_STATE_ROOT;
    default:                                          return RULE_SET_STATES;
    }
}

/* The kind of a selector for a shadow host, a slotted element or a part, which no element of the sheet's own tree matches, by a
   simple selector of its subject compound; RULE_KEY_KINDS for any other. */
static RuleKeyKind rs_shadow_kind(const lxb_css_selector_t *sel)
{
    if (sel->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_ELEMENT_FUNCTION)
        return sel->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_FUNCTION_PART ? RULE_KEY_PART : RULE_KEY_SLOTTED;
    if (sel->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS && sel->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_CLASS_HOST)
        return RULE_KEY_HOST;
    if (sel->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS_FUNCTION &&
        (sel->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_HOST ||
         sel->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_HOST_CONTEXT))
        return RULE_KEY_HOST;
    return RULE_KEY_KINDS;
}

/* Blink's FindBestBucketAndAdd: the key of the complex selector that ends at `subject`, from its subject compound and the
   compounds of the lists of one in it. The focus states come before a name, which most elements that have it have without
   the focus; then the id, a class, an attribute, the other states and the type. */
static RuleKey rs_key_of(const lxb_css_selector_t *subject)
{
    const lxb_css_selector_t *best[RULE_KEY_KINDS] = { NULL }, *compound = subject;
    RuleSetState state = RULE_SET_STATES;
    RuleKey key = { RULE_KEY_UNIVERSAL, NULL, 0 };

    while (compound != NULL) {
        const lxb_css_selector_t *inner = NULL;

        for (const lxb_css_selector_t *sel = compound; sel != NULL; sel = sel->prev) {
            RuleSetState here = rs_state(sel);
            RuleKeyKind shadow = rs_shadow_kind(sel);

            if (shadow != RULE_KEY_KINDS) return (RuleKey){ shadow, NULL, 0 };
            if (here < state) state = here;
            if (inner == NULL) inner = rs_single(sel);
            if (sel->type == LXB_CSS_SELECTOR_TYPE_ID && best[RULE_KEY_ID] == NULL) best[RULE_KEY_ID] = sel;
            if (sel->type == LXB_CSS_SELECTOR_TYPE_CLASS && best[RULE_KEY_CLASS] == NULL) best[RULE_KEY_CLASS] = sel;
            if (sel->type == LXB_CSS_SELECTOR_TYPE_ATTRIBUTE && best[RULE_KEY_ATTRIBUTE] == NULL)
                best[RULE_KEY_ATTRIBUTE] = sel;
            if (sel->type == LXB_CSS_SELECTOR_TYPE_ELEMENT && best[RULE_KEY_TAG] == NULL) best[RULE_KEY_TAG] = sel;
            if (sel->combinator != LXB_CSS_SELECTOR_COMBINATOR_CLOSE) break;
        }
        compound = inner;
    }
    if (state == RULE_SET_STATE_LINK || state == RULE_SET_STATE_ROOT)
        for (RuleKeyKind k = RULE_KEY_ID; k <= RULE_KEY_ATTRIBUTE; k++)
            if (best[k] != NULL) state = RULE_SET_STATES;
    if (state != RULE_SET_STATES) {
        key.kind = RULE_KEY_PSEUDO_CLASS;
        key.name = (const lxb_char_t *)STATE_NAME[state];
        key.len = strlen(STATE_NAME[state]);
        return key;
    }
    for (RuleKeyKind k = RULE_KEY_ID; k <= RULE_KEY_TAG; k++)
        if (best[k] != NULL && best[k]->name.length != 0) {
            key.kind = k;
            key.name = best[k]->name.data;
            key.len = best[k]->name.length;
            break;
        }
    return key;
}

/* The pseudo-element the subject compound names, as lxb_selectors_match_pseudo_element reads it, or __UNDEF. */
static lxb_css_selector_pseudo_element_id_t rs_pseudo_of(const lxb_css_selector_t *subject)
{
    for (const lxb_css_selector_t *sel = subject; sel != NULL; sel = sel->prev) {
        if (sel->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_ELEMENT) return sel->u.pseudo.type;
        if (sel->combinator != LXB_CSS_SELECTOR_COMBINATOR_CLOSE) break;
    }
    return LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF;
}

static void rs_hash_append(RuleSet *s, RuleKeyKind kind, const lexbor_str_t *name)
{
    if (name->length == 0) return;
    if (s->hashes_n == s->hashes_cap) {
        s->hashes_cap = s->hashes_cap ? s->hashes_cap * 2 : 64;
        s->hashes = rs_grown(s->hashes, s->hashes_cap, sizeof *s->hashes);
    }
    s->hashes[s->hashes_n++] = selector_filter_hash(kind, rule_key_hash(kind, name->data, name->length));
}

static void rs_pend(RuleSet *s, uint32_t *n, const lxb_css_selector_t *subject, bool ancestor)
{
    if (*n == s->pending_cap) {
        s->pending_cap = s->pending_cap ? s->pending_cap * 2 : 8;
        s->pending = rs_grown(s->pending, s->pending_cap, sizeof *s->pending);
    }
    s->pending[(*n)++] = (RulePending){ subject, ancestor, NULL, RULE_REACH_ITSELF };
}

/* Appends the identifiers the ancestors of a match must hold (Blink's CollectDescendantCompoundSelectorIdentifierHashes):
   those of each compound a descendant or child combinator leads to, not through a sibling combinator alone, and of the
   lists of one in it; and what the lists of one in the subject compound ask of its ancestors. */
static void rs_collect_ancestors(RuleSet *s, const lxb_css_selector_t *subject)
{
    uint32_t n = 0;

    rs_pend(s, &n, subject, false);
    while (n > 0) {
        const RulePending p = s->pending[--n];
        bool ancestor = p.ancestor, sibling = false;

        for (const lxb_css_selector_t *sel = p.subject; sel != NULL; sel = sel->prev) {
            const lxb_css_selector_t *inner = sibling ? NULL : rs_single(sel);

            if (inner != NULL) rs_pend(s, &n, inner, ancestor);
            if (ancestor && sel->type == LXB_CSS_SELECTOR_TYPE_ID) rs_hash_append(s, RULE_KEY_ID, &sel->name);
            if (ancestor && sel->type == LXB_CSS_SELECTOR_TYPE_CLASS) rs_hash_append(s, RULE_KEY_CLASS, &sel->name);
            if (ancestor && sel->type == LXB_CSS_SELECTOR_TYPE_ATTRIBUTE)
                rs_hash_append(s, RULE_KEY_ATTRIBUTE, &sel->name);
            if (ancestor && sel->type == LXB_CSS_SELECTOR_TYPE_ELEMENT) rs_hash_append(s, RULE_KEY_TAG, &sel->name);
            if (sel->combinator == LXB_CSS_SELECTOR_COMBINATOR_CLOSE) continue;
            ancestor = sel->combinator == LXB_CSS_SELECTOR_COMBINATOR_DESCENDANT ||
                       sel->combinator == LXB_CSS_SELECTOR_COMBINATOR_CHILD;
            sibling = !ancestor;
        }
    }
}

/* Which changing state a pseudo-class names, or RULE_FEATURE_STATES. */
static RuleFeatureState rs_feature_state(const lxb_css_selector_t *sel)
{
    if (sel->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS_FUNCTION && sel->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_HAS)
        return RULE_FEATURE_HAS;
    if (sel->type != LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS) return RULE_FEATURE_STATES;
    switch (sel->u.pseudo.type) {
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_HOVER:         return RULE_FEATURE_HOVER;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_ACTIVE:        return RULE_FEATURE_ACTIVE;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS:         return RULE_FEATURE_FOCUS;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS_VISIBLE: return RULE_FEATURE_FOCUS_VISIBLE;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FOCUS_WITHIN:  return RULE_FEATURE_FOCUS_WITHIN;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_EMPTY:         return RULE_FEATURE_EMPTY;
    default:                                          return RULE_FEATURE_STATES;
    }
}

/* Whether the compound that ends at `last` is one whose match styles an element of another tree: `::part()` and `::slotted()`,
   which stand below it in the flat tree. */
static bool rs_compound_leaves(const lxb_css_selector_t *last)
{
    for (const lxb_css_selector_t *sel = last; sel != NULL; sel = sel->prev) {
        if (rs_shadow_kind(sel) == RULE_KEY_PART || rs_shadow_kind(sel) == RULE_KEY_SLOTTED) return true;
        if (sel->combinator != LXB_CSS_SELECTOR_COMBINATOR_CLOSE) break;
    }
    return false;
}

/* The selector list a functional pseudo-class or pseudo-element holds, or NULL for one whose argument is none; `*same` is
   whether the element that matches a member's subject is the one its own compound is asked of. */
static const lxb_css_selector_list_t *rs_nested(const lxb_css_selector_t *sel, bool *same)
{
    const lxb_css_selector_anb_of_t *anb;

    *same = false;
    if (sel->u.pseudo.data == NULL) return NULL;
    if (sel->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_ELEMENT_FUNCTION)
        return sel->u.pseudo.type == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_FUNCTION_SLOTTED ? sel->u.pseudo.data : NULL;
    if (sel->type != LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS_FUNCTION) return NULL;
    switch (sel->u.pseudo.type) {
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_IS:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_WHERE:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NOT:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION__WEBKIT_ANY:
        *same = true;
        return sel->u.pseudo.data;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_CURRENT:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_HAS:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_HOST:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_HOST_CONTEXT:
        return sel->u.pseudo.data;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_CHILD:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_LAST_CHILD:
        anb = sel->u.pseudo.data;
        return anb->of;
    default:
        return NULL;
    }
}

/* Whether `sel` asks where an element stands among its siblings, or whether it has children. */
static bool rs_is_structural(const lxb_css_selector_t *sel)
{
    if (sel->combinator == LXB_CSS_SELECTOR_COMBINATOR_SIBLING || sel->combinator == LXB_CSS_SELECTOR_COMBINATOR_FOLLOWING) return true;
    if (sel->type == LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS)
        switch (sel->u.pseudo.type) {
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_EMPTY:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FIRST_CHILD:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_FIRST_OF_TYPE:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_LAST_CHILD:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_LAST_OF_TYPE:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_ONLY_CHILD:
        case LXB_CSS_SELECTOR_PSEUDO_CLASS_ONLY_OF_TYPE:
            return true;
        default:
            return false;
        }
    if (sel->type != LXB_CSS_SELECTOR_TYPE_PSEUDO_CLASS_FUNCTION) return false;
    switch (sel->u.pseudo.type) {
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_CHILD:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_LAST_CHILD:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_LAST_OF_TYPE:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_FUNCTION_NTH_OF_TYPE:
        return true;
    default:
        return false;
    }
}

/* Files the compound that ends at `last` as part of `:has()` number `has`. */
static void rs_has_add(RuleSet *s, uint32_t has, const lxb_css_selector_t *last)
{
    struct RuleHasPart part = { last, has, false };

    for (const lxb_css_selector_t *sel = last; sel != NULL; sel = sel->prev) {
        part.structural = part.structural || rs_is_structural(sel);
        if (sel->combinator != LXB_CSS_SELECTOR_COMBINATOR_CLOSE) break;
    }
    if (s->has_n == s->has_cap) {
        s->has_cap = s->has_cap ? s->has_cap * 2 : 16;
        s->has = rs_grown(s->has, s->has_cap, sizeof *s->has);
    }
    s->has[s->has_n++] = part;
}

static void rs_feature_add(RuleFeatures *to, const RuleFeature *f)
{
    if (to->n == to->cap) {
        to->cap = to->cap ? to->cap * 2 : 16;
        to->v = rs_grown(to->v, to->cap, sizeof *to->v);
    }
    to->v[to->n++] = *f;
}

/* Files the place `f`, where a class or an attribute is named. */
static void rs_named_add(RuleSet *s, const RuleFeature *f)
{
    const RuleKeyKind kind = f->at->type == LXB_CSS_SELECTOR_TYPE_CLASS ? RULE_KEY_CLASS : RULE_KEY_ATTRIBUTE;

    if (f->at->type != LXB_CSS_SELECTOR_TYPE_CLASS && f->at->type != LXB_CSS_SELECTOR_TYPE_ATTRIBUTE) return;
    if (s->named_n == s->named_cap) {
        s->named_cap = s->named_cap ? s->named_cap * 2 : 256;
        s->named = rs_grown(s->named, s->named_cap, sizeof *s->named);
    }
    s->named[s->named_n].hash = rule_key_hash(kind, f->at->name.data, f->at->name.length);
    s->named[s->named_n++].f = *f;
}

/* Files each place selector `i`, which ends at `subject`, names a changing state, or where `names` a class or an attribute, in
   every list nested in it. */
static void rs_collect_features(RuleSet *s, uint32_t i, const lxb_css_selector_t *subject, bool names)
{
    const uint32_t rule = s->v[i].rule;
    uint32_t n = 0;

    rs_pend(s, &n, subject, false);
    while (n > 0) {
        const RulePending p = s->pending[--n];
        const lxb_css_selector_t *compound = p.subject, *outer = p.outer;
        RuleReach reach = p.reach == RULE_REACH_ITSELF && rs_compound_leaves(compound) ? RULE_REACH_BELOW : p.reach;

        if (p.has != 0 && !names) rs_has_add(s, p.has - 1, compound);
        for (const lxb_css_selector_t *sel = p.subject; sel != NULL; sel = sel->prev) {
            const RuleFeatureState state = rs_feature_state(sel);
            bool same;
            const lxb_css_selector_list_t *l = rs_nested(sel, &same);
            const uint32_t has = state == RULE_FEATURE_HAS ? s->feature[state].n + 1 : p.has;

            {
                const RuleFeature f = { rule, i, sel, compound, outer, subject, reach };

                if (names) rs_named_add(s, &f);
                else if (state != RULE_FEATURE_STATES) rs_feature_add(&s->feature[state], &f);
            }
            for (; l != NULL; l = l->next) {
                if (l->last == NULL) continue;
                rs_pend(s, &n, l->last, false);
                if (same) s->pending[n - 1].outer = compound;
                s->pending[n - 1].reach = same ? reach : RULE_REACH_ANY;
                s->pending[n - 1].has = has;
            }
            if (sel->combinator == LXB_CSS_SELECTOR_COMBINATOR_CLOSE) continue;
            /* What stands after or below an element that is itself below another is below that one. */
            if (reach != RULE_REACH_ANY)
                reach = sel->combinator == LXB_CSS_SELECTOR_COMBINATOR_DESCENDANT ||
                        sel->combinator == LXB_CSS_SELECTOR_COMBINATOR_CHILD ? RULE_REACH_BELOW : RULE_REACH_AFTER;
            compound = sel->prev;
            outer = NULL;
            if (compound != NULL && p.has != 0 && !names) rs_has_add(s, p.has - 1, compound);
        }
    }
}

const RuleFeature *rule_set_features(const RuleSet *s, RuleFeatureState state, uint32_t *n)
{
    DCHECK(s != NULL && s->sealed && state < RULE_FEATURE_STATES && n != NULL,
           "a rule set's features were asked of no sealed set or no state");
    *n = s->feature[state].n;
    return s->feature[state].v;
}

static int rs_named_order(const void *a, const void *b)
{
    const uint64_t x = ((const struct RuleNamed *)a)->hash, y = ((const struct RuleNamed *)b)->hash;

    return x < y ? -1 : x > y;
}

/* Whether `value`'s ASCII white space separated tokens hold `name`, in any case. */
static bool rs_has_token(const lxb_char_t *value, size_t len, const lexbor_str_t *name)
{
    size_t i = 0, from;

    while (i < len) {
        while (i < len && strchr(" \t\n\f\r", value[i]) != NULL && value[i] != '\0') i++;
        for (from = i; i < len && (value[i] == '\0' || strchr(" \t\n\f\r", value[i]) == NULL); i++) {}
        if (i > from && rs_same_name(value + from, i - from, name->data, name->length)) return true;
    }
    return false;
}

/* Whether `el` may match the compound whose last simple selector is `last`: every id, class, attribute and type it names,
   the names compared in any case, before or after `change` where that is not NULL. A compound that names an element of another
   tree says nothing of `el`. */
static bool rs_compound_admits(const lxb_css_selector_t *last, lxb_dom_element_t *el, const RuleAttributeChange *change)
{
    const bool class_moves = change != NULL && strcmp(change->local, "class") == 0;

    for (const lxb_css_selector_t *sel = last; sel != NULL; sel = sel->prev) {
        if (rs_shadow_kind(sel) != RULE_KEY_KINDS) return true;
        if (sel->combinator != LXB_CSS_SELECTOR_COMBINATOR_CLOSE) break;
    }
    for (const lxb_css_selector_t *sel = last; sel != NULL; sel = sel->prev) {
        const lxb_char_t *v;
        size_t len = 0;

        switch (sel->type) {
        case LXB_CSS_SELECTOR_TYPE_ID:
            v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"id", 2, &len);
            if (v == NULL || !rs_same_name(v, len, sel->name.data, sel->name.length)) return false;
            break;
        case LXB_CSS_SELECTOR_TYPE_CLASS:
            v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"class", 5, &len);
            if ((v == NULL || !rs_has_token(v, len, &sel->name)) &&
                !(class_moves && change->now != NULL && rs_has_token(change->now, change->now_len, &sel->name)))
                return false;
            break;
        case LXB_CSS_SELECTOR_TYPE_ELEMENT:
            v = lxb_dom_element_local_name(el, &len);
            if (!rs_same_name(v, len, sel->name.data, sel->name.length)) return false;
            break;
        case LXB_CSS_SELECTOR_TYPE_ATTRIBUTE: {
            lxb_dom_attr_t *a;
            bool has = change != NULL && rs_same_name((const lxb_char_t *)change->local, strlen(change->local), sel->name.data,
                                                      sel->name.length);

            for (a = el->first_attr; a != NULL && !has; a = a->next) {
                v = lxb_dom_attr_local_name(a, &len);
                has = v != NULL && rs_same_name(v, len, sel->name.data, sel->name.length);
            }
            if (!has) return false;
            break;
        }
        default:
            break;
        }
        if (sel->combinator != LXB_CSS_SELECTOR_COMBINATOR_CLOSE) break;
    }
    return true;
}

bool rule_feature_admits(const RuleFeature *f, lxb_dom_element_t *el)
{
    DCHECK(f != NULL && el != NULL, "a selector's compound was weighed against no element");
    return rs_compound_admits(f->compound, el, NULL) && (f->outer == NULL || rs_compound_admits(f->outer, el, NULL));
}

bool rule_set_has_admits(const RuleSet *s, uint32_t has, lxb_dom_element_t *el)
{
    DCHECKF(s->sealed && has < s->feature[RULE_FEATURE_HAS].n, "`:has()` %u of a rule set was asked what it names", has);
    for (uint32_t i = 0; i < s->has_n; i++)
        if (s->has[i].has == has && rs_compound_admits(s->has[i].compound, el, NULL)) return true;
    return false;
}

bool rule_set_has_structure(const RuleSet *s, uint32_t has)
{
    DCHECKF(s->sealed && has < s->feature[RULE_FEATURE_HAS].n, "`:has()` %u of a rule set was asked what it names", has);
    for (uint32_t i = 0; i < s->has_n; i++)
        if (s->has[i].has == has && s->has[i].structural) return true;
    return false;
}

bool rule_feature_subject_admits(const RuleFeature *f, lxb_dom_element_t *el)
{
    DCHECK(f != NULL && el != NULL, "a selector's subject was weighed against no element");
    return rs_compound_admits(f->subject, el, NULL);
}

uint32_t rule_set_named(RuleSet *s, RuleKeyKind kind, uint64_t hash, uint32_t *n)
{
    uint32_t from = 0, to;

    DCHECK(s->sealed && (kind == RULE_KEY_CLASS || kind == RULE_KEY_ATTRIBUTE), "a rule set's names were asked of no sealed set or kind");
    if (!s->names_held) {
        for (uint32_t i = 0; i < s->n; i++) rs_collect_features(s, i, s->v[i].selector->last, true);
        qsort(s->named, s->named_n, sizeof *s->named, rs_named_order);
        s->names_held = true;
    }
    for (to = s->named_n; from < to;) {
        const uint32_t mid = from + (to - from) / 2;

        if (s->named[mid].hash < hash) from = mid + 1;
        else to = mid;
    }
    for (to = from; to < s->named_n && s->named[to].hash == hash; to++) {}
    *n = to - from;
    return from;
}

const RuleFeature *rule_set_named_at(const RuleSet *s, uint32_t i)
{
    DCHECKF(s->names_held && i < s->named_n, "name %u of a rule set was read", i);
    return &s->named[i].f;
}

/* Whether an attribute selector asks for the attribute as it is before the change and not after, or the other way about. */
static bool rs_attribute_moves(const lxb_css_selector_t *at, const RuleAttributeChange *change)
{
    const lexbor_str_t was = { (lxb_char_t *)change->was, change->was_len }, now = { (lxb_char_t *)change->now, change->now_len };

    if (change->was == NULL || change->now == NULL) return true;
    for (int folds = 0; folds < 2; folds++)
        if (lxb_selectors_attribute_value_match(&at->u.attribute, &was, folds) !=
            lxb_selectors_attribute_value_match(&at->u.attribute, &now, folds))
            return true;
    return false;
}

bool rule_feature_moves(const RuleFeature *f, lxb_dom_element_t *el, const RuleAttributeChange *change)
{
    if (f->at->type == LXB_CSS_SELECTOR_TYPE_ATTRIBUTE && !rs_attribute_moves(f->at, change)) return false;
    return rs_compound_admits(f->compound, el, change) && (f->outer == NULL || rs_compound_admits(f->outer, el, change));
}

void rule_set_add(RuleSet *s, uint32_t rule, lxb_css_selector_list_t *list)
{
    lxb_css_selector_list_t *next;

    DCHECK(s != NULL && !s->sealed, "a rule was filed in a rule set that is sealed or absent");
    DCHECKF(s->n == 0 || s->v[s->n - 1].rule < rule, "rule %u was filed after rule %u: a bucket's order is the sheet's",
            rule, s->n ? s->v[s->n - 1].rule : 0);
    for (; list != NULL; list = next) {
        RuleData *d;

        next = list->next;
        list->next = list->prev = NULL;
        if (list->last == NULL) continue;
        if (s->n == s->cap) {
            s->cap = s->cap ? s->cap * 2 : 32;
            s->v = rs_grown(s->v, s->cap, sizeof *s->v);
            s->key = rs_grown(s->key, s->cap, sizeof *s->key);
        }
        d = &s->v[s->n];
        d->rule = rule;
        d->selector = list;
        d->pseudo = rs_pseudo_of(list->last);
        d->hashes_at = s->hashes_n;
        rs_collect_ancestors(s, list->last);
        d->hashes = s->hashes_n - d->hashes_at;
        rs_collect_features(s, s->n, list->last, false);
        s->key[s->n++] = rs_key_of(list->last);
    }
}

/* The slot of a key: its bucket's, or the empty one it would take. */
static RuleBucket *rs_slot(const RuleSet *s, RuleKeyKind kind, uint64_t hash, const lxb_char_t *name, size_t len)
{
    for (uint32_t i = (uint32_t)hash & s->mask;; i = (i + 1) & s->mask) {
        RuleBucket *b = &s->table[i];

        if (b->n == 0 || (b->hash == hash && b->kind == kind && rs_same_name(b->name, b->len, name, len))) return b;
    }
}

void rule_set_seal(RuleSet *s)
{
    uint32_t slots = 4, at = 0, fill[RULE_KEY_KINDS];

    DCHECK(s != NULL && !s->sealed, "a rule set was sealed twice or through nothing");
    s->sealed = true;
    while (slots < s->n * 2) slots *= 2;
    s->mask = slots - 1;
    s->table = lexbor_calloc(slots, sizeof *s->table);
    CHECK(s->table != NULL, "rule-set-oom: a sheet's bucket table could not be allocated");
    s->bucketed = rs_grown(NULL, s->n + 1, sizeof *s->bucketed);
    s->kinded = rs_grown(NULL, s->n + 1, sizeof *s->kinded);
    memset(s->kind_from, 0, sizeof s->kind_from);
    for (uint32_t i = 0; i < s->n; i++) {
        const RuleKey *k = &s->key[i];
        uint64_t hash = rule_key_hash(k->kind, k->name, k->len);
        RuleBucket *b = rs_slot(s, k->kind, hash, k->name, k->len);

        *b = (RuleBucket){ hash, k->name, k->len, k->kind, 0, b->n + 1 };
        s->kind_from[k->kind + 1]++;
    }
    for (int k = 0; k < RULE_KEY_KINDS; k++) {
        s->kind_from[k + 1] += s->kind_from[k];
        fill[k] = s->kind_from[k];
    }
    /* Each bucket's run ends where the next begins: `from` is moved back from its end as the indices go in, last first. */
    for (uint32_t i = 0; i < slots; i++) {
        at += s->table[i].n;
        s->table[i].from = at;
    }
    for (uint32_t i = s->n; i-- > 0;) {
        const RuleKey *k = &s->key[i];

        s->bucketed[--rs_slot(s, k->kind, rule_key_hash(k->kind, k->name, k->len), k->name, k->len)->from] = i;
    }
    for (uint32_t i = 0; i < s->n; i++) s->kinded[fill[s->key[i].kind]++] = i;
}

uint32_t rule_set_count(const RuleSet *s) { return s->n; }

const RuleData *rule_set_at(const RuleSet *s, uint32_t i)
{
    DCHECKF(i < s->n, "selector %u was asked of a rule set of %u", i, s->n);
    return &s->v[i];
}

const uint16_t *rule_set_hashes(const RuleSet *s, const RuleData *d) { return s->hashes + d->hashes_at; }

const uint32_t *rule_set_bucket(const RuleSet *s, RuleKeyKind kind, uint64_t hash, const lxb_char_t *name, size_t len,
                                uint32_t *n)
{
    const RuleBucket *b;

    DCHECK(s->sealed, "a bucket was asked of a rule set that is still being filed");
    b = rs_slot(s, kind, hash, name, len);
    *n = b->n;
    return s->bucketed + b->from;
}

const uint32_t *rule_set_kind(const RuleSet *s, RuleKeyKind kind, uint32_t *n)
{
    DCHECK(s->sealed, "a kind of bucket was asked of a rule set that is still being filed");
    *n = s->kind_from[kind + 1] - s->kind_from[kind];
    return s->kinded + s->kind_from[kind];
}

const uint32_t *rule_set_state(const RuleSet *s, RuleSetState state, uint32_t *n)
{
    const lxb_char_t *name = (const lxb_char_t *)STATE_NAME[state];
    size_t len = strlen(STATE_NAME[state]);

    return rule_set_bucket(s, RULE_KEY_PSEUDO_CLASS, rule_key_hash(RULE_KEY_PSEUDO_CLASS, name, len), name, len, n);
}
