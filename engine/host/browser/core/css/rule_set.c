/* The style rules of one sheet by what their subjects must be: see core/css/rule_set.h. */
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

#include "check.h"
#include "core/css/rule_set.h"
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
} RulePending;

struct RuleSet {
    RuleData   *v;
    RuleKey    *key;        /* beside `v` */
    uint32_t    n, cap;
    uint16_t   *hashes;
    uint32_t    hashes_n, hashes_cap;
    RulePending *pending;   /* rs_collect_ancestors' own list */
    uint32_t    pending_cap;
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
    s->pending[(*n)++] = (RulePending){ subject, ancestor };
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
