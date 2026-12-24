/* css-lists-3 §4's counters, walked as Chrome walks them. See counters_attachment_context.h. */
#include <limits.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>
#include <lexbor/css/css.h>
#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>

#include "check.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_contain.h"
#include "core/css/css_display.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_value_parse.h"
#include "core/dom/flat_tree.h"
#include "core/dom/pseudo_element.h"
#include "core/html/integer_microsyntax.h"
#include "core/layout/box_subject.h"
#include "core/layout/counters_attachment_context.h"
#include "core/layout/generated_content.h"
#include "core/layout/layout_job.h"
#include "core/layout/list_box.h"
#include "core/layout/list_item_ordinal.h"
#include "core/layout/list_marker.h"
#include "core/layout/replaced_element.h"

/* One counter: the box that created it and its value. A NULL creator is a style containment boundary (Blink's
   nullptr entry): css-contain-2 §3.4 "Style Containment" scopes the counters created below it to the subtree. */
typedef struct {
    lxb_dom_element_t *creator;
    int value;
} CaEntry;

/* Blink's CounterStack: one counter name's entries, innermost last. */
typedef struct {
    char *name;
    size_t len;
    CaEntry *e;
    size_t n, cap;
} CaStack;

/* Where in element `e` the walk stands; `entered` is whether `e` generates a box, so its counter properties
   applied when the walk entered it. */
typedef enum { CA_AT_MARKER, CA_AT_BEFORE, CA_AT_CHILDREN, CA_AT_AFTER, CA_AT_EXIT } CaSlot;
typedef struct {
    lxb_dom_element_t *e;
    CaSlot slot;
    lxb_dom_node_t *child;
    bool entered;
    int quote_depth;   /* the walk's quote depth when it reached `e`, which a style containment scope restores */
} CaFrame;

struct CaWalk {
    lxb_dom_element_t *root;
    CaStack *stacks;
    size_t nstacks, stacks_cap;
    CaFrame *frames;
    size_t nframes, frames_cap;
    bool started;
    lxb_dom_element_t *building;   /* the generated box whose text is being built, which §4.7's reads are at */
    int quote_depth;               /* css-content-3 §4.2's, before the next quote item the walk reaches */
    ListItemOrdinals ordinals;
};

/* One counter name's directives on one box, combined as Blink's CounterDirectives combines them: §4.1 honours
   the last `counter-reset` of a name, §4.2 compounds every increment and keeps the last set. */
typedef struct {
    const char *name;
    size_t len;
    bool reset, increment, set;
    long long reset_v, increment_v, set_v;
} CaDirective;

typedef struct {
    CaDirective *d;
    size_t n, cap;
    CssValueParse vp;
} CaDirectives;

static const char CA_LIST_ITEM[] = "list-item";

/* ---- the tree relations Blink's walk asks ------------------------------------------------------------------ */

/* The element `el`'s box hangs from in the flat tree: a pseudo-element's originating element, else the flat-tree
   parent when it is an element (Blink's LayoutTreeBuilderTraversal::ParentElement). */
static lxb_dom_element_t *ca_parent(lxb_dom_element_t *el)
{
    PseudoElement *pe = pseudo_element_from(el);
    lxb_dom_node_t *p;

    if (pe != NULL) return pe->originating;
    p = flat_tree_parent(lxb_dom_interface_node(el));
    return p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT ? lxb_dom_interface_element(p) : NULL;
}

static bool ca_is_ancestor(lxb_dom_element_t *a, lxb_dom_element_t *d)
{
    lxb_dom_element_t *p;

    for (p = ca_parent(d); p != NULL; p = ca_parent(p))
        if (p == a) return true;
    return false;
}

static bool ca_is_contents(lxb_dom_element_t *el)
{
    return css_display_is_box(css_computed_display(el), CSS_KEYWORD_CONTENTS);
}

/* The nearest ancestor that generates a box (Blink's LayoutParentElement). */
static lxb_dom_element_t *ca_layout_parent(lxb_dom_element_t *el)
{
    lxb_dom_element_t *p = ca_parent(el);

    while (p != NULL && ca_is_contents(p)) p = ca_parent(p);
    return p;
}

/* ---- the stacks: Blink's CreateCounter, UpdateCounterValue, RemoveStaleCounters and
   RemoveCounterIfAncestorExists --------------------------------------------------------------------------- */

static CaStack *ca_stack(struct CaWalk *w, const char *name, size_t len, bool create)
{
    size_t i;
    CaStack *s;

    for (i = 0; i < w->nstacks; i++)
        if (w->stacks[i].len == len && memcmp(w->stacks[i].name, name, len) == 0) return &w->stacks[i];
    if (!create) return NULL;
    if (w->nstacks == w->stacks_cap) {
        size_t cap = w->stacks_cap ? w->stacks_cap * 2 : 8;
        CaStack *grown = lexbor_realloc(w->stacks, cap * sizeof *grown);

        CHECK(grown != NULL, "counters: OOM growing the counter table");
        w->stacks = grown;
        w->stacks_cap = cap;
    }
    s = &w->stacks[w->nstacks++];
    memset(s, 0, sizeof *s);
    s->name = lexbor_malloc(len + 1);
    CHECK(s->name != NULL, "counters: OOM copying a counter name");
    memcpy(s->name, name, len);
    s->name[len] = '\0';
    s->len = len;
    return s;
}

static void ca_push(CaStack *s, lxb_dom_element_t *creator, int value)
{
    if (s->n == s->cap) {
        size_t cap = s->cap ? s->cap * 2 : 4;
        CaEntry *grown = lexbor_realloc(s->e, cap * sizeof *grown);

        CHECK(grown != NULL, "counters: OOM growing a counter stack");
        s->e = grown;
        s->cap = cap;
    }
    s->e[s->n].creator = creator;
    s->e[s->n].value = value;
    s->n++;
}

/* Blink's RemoveStaleCounters: pops the entries whose creator's box parent is not an ancestor of `obj`, the
   scopes the walk has left (css-lists-3 §4.3 "Nested Counters and Scope": a counter's scope is its creator's
   descendants and following siblings). */
static void ca_remove_stale(struct CaWalk *w, lxb_dom_element_t *obj, const char *name, size_t len)
{
    CaStack *s = ca_stack(w, name, len, false);

    while (s != NULL && s->n > 0 && s->e[s->n - 1].creator != NULL) {
        lxb_dom_element_t *parent = ca_layout_parent(s->e[s->n - 1].creator);

        if (parent == NULL || ca_is_ancestor(parent, obj)) break;
        s->n--;
    }
}

/* Blink's CreateCounter: css-lists-3 §4.4.2 "Instantiating Counters"' "if innermost counter's originating element is element or a previous sibling
   of element, remove innermost counter", read as a shared box parent. */
static void ca_create(struct CaWalk *w, lxb_dom_element_t *obj, const char *name, size_t len, int value)
{
    CaStack *s = ca_stack(w, name, len, true);

    if (s->n > 0 && s->e[s->n - 1].creator != NULL &&
        ca_layout_parent(s->e[s->n - 1].creator) == ca_layout_parent(obj))
        s->n--;
    ca_push(s, obj, value);
}

/* Blink's UpdateCounterValue: §4.2's increment or set of the innermost counter, instantiating one at the value
   it would leave (§4.2: "the element instantiates a new counter ... with a starting value of 0 before setting or
   incrementing its value"). An increment that would leave a 32-bit integer is ignored, as §4 permits. */
static void ca_update(struct CaWalk *w, lxb_dom_element_t *obj, const char *name, size_t len, bool set, int value)
{
    CaStack *s = ca_stack(w, name, len, false);
    long long sum;

    if (s == NULL || s->n == 0 || s->e[s->n - 1].creator == NULL) {
        ca_create(w, obj, name, len, value);
        return;
    }
    if (set) {
        s->e[s->n - 1].value = value;
        return;
    }
    sum = (long long)s->e[s->n - 1].value + value;
    if (sum >= INT_MIN && sum <= INT_MAX) s->e[s->n - 1].value = (int)sum;
}

/* Blink's RemoveCounterIfAncestorExists, at the end of `obj`'s subtree: the counter `obj` created is dropped
   when the entry below it was created by an ancestor of `obj`, or by a box whose parent is an ancestor of `obj`
   other than `obj`'s own parent. css-lists-3 §4.3 keeps it in the following siblings' scope; Chrome 155 does
   not, measured: in `<div r><p i/><div r><p i/><p i/></div><p i/></div>` the last p's counters(c) reads `2`
   where §4.4.1 "Inheriting Counters" gives `1.3` (css16-chrome/ctr3.html, t4). */
static void ca_remove_if_ancestor_exists(struct CaWalk *w, lxb_dom_element_t *obj, const char *name, size_t len)
{
    CaStack *s = ca_stack(w, name, len, false);
    lxb_dom_element_t *prev, *parent;

    if (s == NULL || s->n < 2 || s->e[s->n - 1].creator != obj) return;
    prev = s->e[s->n - 2].creator;
    if (prev == NULL) return;
    if (ca_is_ancestor(prev, obj)) {
        s->n--;
        return;
    }
    parent = ca_layout_parent(prev);
    if (parent != NULL && ca_is_ancestor(parent, obj) && parent != ca_layout_parent(obj)) s->n--;
}

/* ---- one box's directives ---------------------------------------------------------------------------------- */

static CaDirective *ca_directive(CaDirectives *ds, const lexbor_str_t *name)
{
    size_t i;
    CaDirective *d;

    for (i = 0; i < ds->n; i++)
        if (ds->d[i].len == name->length && memcmp(ds->d[i].name, name->data, name->length) == 0) return &ds->d[i];
    if (ds->n == ds->cap) {
        size_t cap = ds->cap ? ds->cap * 2 : 4;
        CaDirective *grown = lexbor_realloc(ds->d, cap * sizeof *grown);

        CHECK(grown != NULL, "counters: OOM collecting a box's counter directives");
        ds->d = grown;
        ds->cap = cap;
    }
    d = &ds->d[ds->n++];
    memset(d, 0, sizeof *d);
    d->name = (const char *)name->data;
    d->len = name->length;
    return d;
}

/* `obj`'s computed counter-reset, counter-increment and counter-set, by name. The names borrow from `ds`'s parse
   session; ca_directives_end frees both. */
static void ca_directives(lxb_dom_element_t *obj, CaDirectives *ds)
{
    static const struct { const char *name; uintptr_t id; } PROPS[] = {
        { "counter-reset", LXB_CSS_PROPERTY_COUNTER_RESET },
        { "counter-increment", LXB_CSS_PROPERTY_COUNTER_INCREMENT },
        { "counter-set", LXB_CSS_PROPERTY_COUNTER_SET },
    };
    size_t p, i;

    memset(ds, 0, sizeof *ds);
    css_value_parse_begin(&ds->vp);
    for (p = 0; p < COUNTOF(PROPS); p++) {
        char *v = css_computed_value(obj, PROPS[p].name);
        const lxb_css_rule_declaration_t *decl = css_value_parse(&ds->vp, PROPS[p].id, v, strlen(v));
        const lxb_css_property_counter_list_t *list = decl != NULL ? decl->u.user : NULL;

        DCHECKF(list != NULL, "the computed `%s: %s` does not parse back through its own registry row",
                PROPS[p].name, v);
        free(v);
        if (list == NULL || list->type != LXB_CSS_VALUE__LIST) continue;
        for (i = 0; i < list->length; i++) {
            CaDirective *d = ca_directive(ds, &list->items[i].name);
            long long n = list->items[i].value.integer.num;

            DCHECK(list->items[i].value.type == LXB_CSS_VALUE__INTEGER,
                   "a computed counter property holds an item that is not an integer; computed_counter_list "
                   "resolves every math function");
            if (p == 0) { d->reset = true; d->reset_v = n; }
            else if (p == 1) { d->increment = true; d->increment_v += n; }
            else { d->set = true; d->set_v = n; }
        }
    }
}

static void ca_directives_end(CaDirectives *ds)
{
    lexbor_free(ds->d);
    css_value_parse_end(&ds->vp);
}

static int ca_saturate(long long v)
{
    return v > INT_MAX ? INT_MAX : v < INT_MIN ? INT_MIN : (int)v;
}

/* Blink's ProcessCounter over one directive: a reset creates; an increment or a set updates, the value being
   Blink's CombinedValue (a set wins; else the reset's value plus the increments). */
static void ca_process(struct CaWalk *w, lxb_dom_element_t *obj, const CaDirective *d)
{
    int value = d->set ? ca_saturate(d->set_v)
                       : ca_saturate((d->reset ? d->reset_v : 0) + d->increment_v);

    ca_remove_stale(w, obj, d->name, d->len);
    if (d->reset) ca_create(w, obj, d->name, d->len, value);
    else ca_update(w, obj, d->name, d->len, d->set, value);
}

/* The HTML elements Blink's ElementGeneratesListItemCounter names: §4.6's implicit `list-item` counter, as
   HTML §15.3.7 "Lists" maps its list elements and list items onto it. */
static bool ca_html_list_counter(lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    return pseudo_element_from(el) == NULL && n->ns == LXB_NS_HTML &&
           (n->local_name == LXB_TAG_OL || n->local_name == LXB_TAG_UL || n->local_name == LXB_TAG_LI ||
            n->local_name == LXB_TAG_MENU || n->local_name == LXB_TAG_DIR);
}

static bool ca_has_list_item_directive(const CaDirectives *ds)
{
    size_t i;

    for (i = 0; i < ds->n; i++)
        if (ds->d[i].len == sizeof CA_LIST_ITEM - 1 && memcmp(ds->d[i].name, CA_LIST_ITEM, ds->d[i].len) == 0)
            return true;
    return false;
}

/* The `ol` ancestor-list an `li` numbers in when it is reversed (Blink's IsInReversedOrderedList over its
   EnclosingList: the nearest ancestor that is an `ol`, `ul`, `menu` or `dir`). */
static bool ca_in_reversed_ol(lxb_dom_element_t *li)
{
    lxb_dom_element_t *p;

    for (p = ca_parent(li); p != NULL; p = ca_parent(p)) {
        lxb_dom_node_t *n = lxb_dom_interface_node(p);

        if (n->ns != LXB_NS_HTML) continue;
        if (n->local_name == LXB_TAG_OL) return lxb_dom_element_has_attribute(p, (const lxb_char_t *)"reversed", 8);
        if (n->local_name == LXB_TAG_UL || n->local_name == LXB_TAG_MENU || n->local_name == LXB_TAG_DIR)
            return false;
    }
    return false;
}

/* css-lists-3 §4.6 "The Implicit list-item Counter" as Blink's MaybeCreateListItemCounter makes it, with Chrome
   155's state (CSSListCounterAccounting disabled), as a page observes it at the first layout
   (css16-chrome/ctr4.html): a list item adds 1, or -1 in a reversed `ol`; an `ol` creates the counter at
   `start` - 1 (+ 1 when reversed), or at 0; `ul`, `menu` and `dir` create it at 0. Two readings depart from
   HTML's ordinal value (§4.4.8 "The li element"), which the default marker shows: counter(list-item) ignores
   `li[value]` (`<li value=10>` reads 3), and a reversed `ol` with no `start` creates the counter at 1, so its
   items read 0, -1, -2. */
static void ca_list_item_counter(struct CaWalk *w, lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    CssDisplay d = css_computed_display(el);

    ca_remove_stale(w, el, CA_LIST_ITEM, sizeof CA_LIST_ITEM - 1);
    if (d.kind == CSS_DISPLAY_PAIR && d.list_item) {
        ca_update(w, el, CA_LIST_ITEM, sizeof CA_LIST_ITEM - 1, false, ca_in_reversed_ol(el) ? -1 : 1);
        return;
    }
    if (n->local_name == LXB_TAG_OL) {
        bool reversed = lxb_dom_element_has_attribute(el, (const lxb_char_t *)"reversed", 8);
        size_t len = 0;
        const lxb_char_t *start = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"start", 5, &len);
        HtmlInteger v;
        int value = reversed ? 1 : 0;

        if (start != NULL && html_parse_integer((const char *)start, len, &v) && !v.overflow &&
            v.value >= INT_MIN && v.value <= INT_MAX)
            value = ca_saturate(v.value + (reversed ? 1 : -1));
        ca_create(w, el, CA_LIST_ITEM, sizeof CA_LIST_ITEM - 1, value);
        return;
    }
    if (n->local_name != LXB_TAG_LI) ca_create(w, el, CA_LIST_ITEM, sizeof CA_LIST_ITEM - 1, 0);
}

/* The number of `obj`, where it is a list item, from its directives of `list-item`. */
static void ca_list_item_ordinal(struct CaWalk *w, lxb_dom_element_t *obj, const CaDirectives *ds)
{
    CssDisplay d = css_computed_display(obj);
    const CaDirective *item = NULL;
    int set, increment;
    size_t i;

    if (pseudo_element_from(obj) != NULL || !(d.kind == CSS_DISPLAY_PAIR && d.list_item)) return;
    for (i = 0; i < ds->n; i++)
        if (ds->d[i].len == sizeof CA_LIST_ITEM - 1 && memcmp(ds->d[i].name, CA_LIST_ITEM, ds->d[i].len) == 0)
            item = &ds->d[i];
    set = item != NULL ? ca_saturate(item->set_v) : 0;
    increment = item != NULL ? ca_saturate(item->increment_v) : 0;
    list_item_ordinals_item(&w->ordinals, obj, item != NULL && item->set ? &set : NULL,
                            item != NULL && item->increment ? &increment : NULL);
}

static bool ca_contains_style(lxb_dom_element_t *el)
{
    return (css_computed_contain(el) & CSS_CONTAIN_STYLE) != 0;
}

/* Blink's EnterObject over a box: its directives, then the implicit `list-item` counter, then, for a box with
   style containment, a boundary on every counter's stack (EnterStyleContainmentScope), after the box's own
   counters because "the element itself is not included in the style containment scope". */
static void ca_enter(struct CaWalk *w, lxb_dom_element_t *obj)
{
    CaDirectives ds;
    size_t i;

    ca_directives(obj, &ds);
    ca_list_item_ordinal(w, obj, &ds);
    for (i = 0; i < ds.n; i++) ca_process(w, obj, &ds.d[i]);
    if (ca_html_list_counter(obj) && !ca_has_list_item_directive(&ds)) ca_list_item_counter(w, obj);
    ca_directives_end(&ds);
    if (ca_contains_style(obj))
        for (i = 0; i < w->nstacks; i++) ca_push(&w->stacks[i], NULL, 0);
}

/* Blink's LeaveObject: a style containment scope's counters and its boundary are dropped from every stack
   (LeaveStyleContainmentScope), then the counters `obj` reset are dropped where an ancestor's counter of the name
   is below. */
static void ca_leave(struct CaWalk *w, lxb_dom_element_t *obj)
{
    CaDirectives ds;
    size_t i;

    if (ca_contains_style(obj))
        for (i = 0; i < w->nstacks; i++) {
            CaStack *s = &w->stacks[i];

            while (s->n > 0 && s->e[s->n - 1].creator != NULL) s->n--;
            if (s->n > 0) s->n--;
        }
    ca_directives(obj, &ds);
    for (i = 0; i < ds.n; i++)
        if (ds.d[i].reset) ca_remove_if_ancestor_exists(w, obj, ds.d[i].name, ds.d[i].len);
    if (ca_html_list_counter(obj) && !ca_has_list_item_directive(&ds))
        ca_remove_if_ancestor_exists(w, obj, CA_LIST_ITEM, sizeof CA_LIST_ITEM - 1);
    ca_directives_end(&ds);
}

/* ---- the walk ---------------------------------------------------------------------------------------------- */

static void ca_push_frame(struct CaWalk *w, lxb_dom_element_t *e, bool entered)
{
    if (w->nframes == w->frames_cap) {
        size_t cap = w->frames_cap ? w->frames_cap * 2 : 16;
        CaFrame *grown = lexbor_realloc(w->frames, cap * sizeof *grown);

        CHECK(grown != NULL, "counters: OOM growing the walk's frames");
        w->frames = grown;
        w->frames_cap = cap;
    }
    w->frames[w->nframes].e = e;
    w->frames[w->nframes].slot = entered ? CA_AT_MARKER : CA_AT_BEFORE;
    w->frames[w->nframes].child = NULL;
    w->frames[w->nframes].entered = entered;
    w->frames[w->nframes].quote_depth = w->quote_depth;
    w->nframes++;
}

/* A ::marker, ::before or ::after box: entered, its text built, and left. */
static void ca_visit_pseudo(struct CaWalk *w, lxb_dom_element_t *pe)
{
    ca_enter(w, pe);
    w->building = pe;
    if (!pseudo_element_from(pe)->text_built) generated_content_build_text(pe);
    w->building = NULL;
    ca_leave(w, pe);
}

/* The asks a step reads before it reads them; false at the first that parked. */
static bool ca_ask(lxb_dom_element_t *el, bool ask)
{
    return !ask || (!layout_job_allowance_spent() && cssom_style_ask(el));
}

static void ca_walk_free(struct CaWalk *w)
{
    size_t i;

    for (i = 0; i < w->nstacks; i++) {
        free(w->stacks[i].name);
        free(w->stacks[i].e);
    }
    free(w->stacks);
    free(w->frames);
    list_item_ordinals_free(&w->ordinals);
}

/* A walk abandoned inside a commit, back at its root. */
static void ca_walk_restart(void *held)
{
    struct CaWalk *w = held;
    lxb_dom_element_t *root = w->root;

    ca_walk_free(w);
    memset(w, 0, sizeof *w);
    w->root = root;
}

/* One step's writes to walk `w`, after the step's asks (core/layout/layout_job.h's commit). */
#define CA_COMMIT(w, ...) do {                                \
    LayoutJobCommit commit_;                                  \
                                                              \
    layout_job_commit_begin(&commit_, ca_walk_restart, (w));  \
    __VA_ARGS__;                                              \
    layout_job_commit_end(&commit_);                          \
} while (0)

/* One step of the walk from the innermost frame: false ("not yet") where `ask` and a style parked. */
static bool ca_step(struct CaWalk *w, bool ask)
{
    CaFrame *f = &w->frames[w->nframes - 1];
    lxb_dom_element_t *e = f->e, *g;
    lxb_dom_node_t *c;

    if (w->ordinals.count_at != NULL) {
        g = list_item_ordinals_uncounted(&w->ordinals);
        if (g != NULL && !ca_ask(g, ask)) return false;
        CA_COMMIT(w, list_item_ordinals_count(&w->ordinals, g));
        return true;
    }
    switch (f->slot) {
    case CA_AT_MARKER:
        if (ask && !list_marker_box_generated_ask(e)) return false;
        if (list_marker_box_generated(e) && (list_marker_counts(e) ||
                                             css_cascade_pass_pseudo_styled(e, LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER))) {
            g = list_marker_pseudo_element(e);
            if (!ca_ask(g, ask)) return false;
            CA_COMMIT(w, {
                ca_visit_pseudo(w, g);
                f->slot = CA_AT_BEFORE;
            });
        }
        f->slot = CA_AT_BEFORE;
        return true;
    case CA_AT_BEFORE:
    case CA_AT_AFTER: {
        lxb_css_selector_pseudo_element_id_t id = f->slot == CA_AT_BEFORE ? LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE
                                                                          : LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER;

        if (ask && !generated_content_box_ask(e, id)) return false;
        g = generated_content_box(e, id);
        CA_COMMIT(w, {
            if (g != NULL) ca_visit_pseudo(w, g);
            f->slot = f->slot == CA_AT_BEFORE ? CA_AT_CHILDREN : CA_AT_EXIT;
        });
        return true;
    }
    case CA_AT_CHILDREN:
        c = f->child != NULL ? flat_tree_next_sibling(f->child)
            : f->entered && (replaced_element_is(e) || list_box_is_drop_down(e)) ? NULL : flat_tree_first_child(lxb_dom_interface_node(e));
        if (c == NULL) {
            f->slot = CA_AT_AFTER;
            return true;
        }
        if (c->type == LXB_DOM_NODE_TYPE_ELEMENT) {
            lxb_dom_element_t *ce = lxb_dom_interface_element(c);
            CssDisplay d;

            if (!ca_ask(ce, ask)) return false;
            CA_COMMIT(w, {
                f->child = c;
                d = css_computed_display(ce);
                if (css_display_is_box(d, CSS_KEYWORD_CONTENTS)) {
                    list_item_ordinals_enter(&w->ordinals, ce);
                    ca_push_frame(w, ce, false);
                } else if (!css_display_is_box(d, CSS_KEYWORD_NONE)) {
                    ca_enter(w, ce);
                    list_item_ordinals_enter(&w->ordinals, ce);
                    ca_push_frame(w, ce, true);
                }
            });
            return true;
        }
        f->child = c;
        return true;
    case CA_AT_EXIT:
        CA_COMMIT(w, {
            if (f->entered) ca_leave(w, e);
            list_item_ordinals_leave(&w->ordinals, e);
        });
        /* An element with style containment is a scope of Blink's StyleContainmentScopeTree, whose quotes start
           at the depth before it and leave the depth after it as it was, whether or not it generates a box
           (css18-chrome/sc2.html: a display: contents one scopes its quotes, a ::before's own does not). */
        if (ca_contains_style(e)) w->quote_depth = f->quote_depth;
        w->nframes--;
        return true;
    }
    DFAIL("a counters walk frame stands at a slot outside CaSlot");
    return true;
}

static struct CaWalk *ca_walk_of(lxb_dom_element_t *pe, bool create)
{
    CountersAttachmentRecord *r = layout_job_counters();
    lxb_dom_element_t *root;
    struct CaWalk *w;
    size_t i;

    CHECK(r != NULL, "counters were asked with no layout job holding a record");
    root = lxb_dom_document_element(lxb_dom_interface_node(pseudo_element_from(pe)->originating)->owner_document);
    for (i = 0; i < r->n; i++)
        if (r->walks[i].root == root) return &r->walks[i];
    if (!create) return NULL;
    if (r->n == r->cap) {
        size_t cap = r->cap ? r->cap * 2 : 2;
        LayoutJobCommit commit;
        struct CaWalk *grown;

        layout_job_commit_begin(&commit, NULL, NULL);
        grown = lexbor_realloc(r->walks, cap * sizeof *grown);
        layout_job_commit_end(&commit);
        CHECK(grown != NULL, "counters: OOM growing the job's walks");
        r->walks = grown;
        r->cap = cap;
    }
    w = &r->walks[r->n++];
    memset(w, 0, sizeof *w);
    w->root = root;
    return w;
}

bool counters_attachment_walk_to(lxb_dom_element_t *pe, bool ask)
{
    PseudoElement *rec = pseudo_element_from(pe);
    struct CaWalk *w;
    char bbuf[200];

    DCHECK(rec != NULL && (rec->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE ||
                           rec->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER ||
                           rec->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_MARKER),
           "the counters walk was asked to reach something other than a ::marker, ::before or ::after record");
    if (rec->text_built) return true;
    w = ca_walk_of(pe, true);
    if (!w->started) {
        CssDisplay d;

        DCHECK(w->root != NULL, "a generated box's document has no document element to walk from");
        if (!ca_ask(w->root, ask)) return false;
        d = css_computed_display(w->root);
        DCHECK(!css_display_is_box(d, CSS_KEYWORD_NONE),
               "a generated box was asked of a document whose root generates no box");
        CA_COMMIT(w, {
            ca_enter(w, w->root);
            ca_push_frame(w, w->root, true);
            w->started = true;
        });
    }
    while (!rec->text_built && w->nframes > 0)
        if (!ca_step(w, ask)) return false;
    DCHECKF(rec->text_built, "the counters walk left %s's document without reaching its generated box, which "
            "core/layout/box_tree.h generates; the two walks disagree about which boxes exist",
            box_subject(rec->originating, bbuf, sizeof bbuf));
    (void)bbuf;
    if (!rec->text_built) generated_content_build_text(pe);
    return true;
}

int *counters_attachment_values(lxb_dom_element_t *pe, const char *name, size_t len, bool only_last, size_t *n)
{
    struct CaWalk *w = ca_walk_of(pe, false);
    CaStack *s;
    int *out;
    size_t i, k = 0;

    DCHECK(w != NULL && w->building == pe,
           "a counter value was read at a generated box the counters walk is not building, so the value would be "
           "some other place's: §4.7 reads the counters in scope where the box is");
    if (w != NULL) ca_remove_stale(w, pe, name, len);
    s = w != NULL ? ca_stack(w, name, len, false) : NULL;
    out = lexbor_malloc((s != NULL && s->n > 0 ? s->n : 1) * sizeof *out);
    CHECK(out != NULL, "counters: OOM reading a counter's values");
    if (s == NULL || s->n == 0) {
        out[0] = 0;
        *n = 1;
        return out;
    }
    /* Blink's GetCounterValues: "counter() and counters() can cross style containment boundaries". */
    for (i = s->n; i > 0 && !(only_last && k == 1); i--)
        if (s->e[i - 1].creator != NULL) out[k++] = s->e[i - 1].value;
    if (k == 0) out[k++] = 0;
    for (i = 0; i < k / 2; i++) {
        int t = out[i];

        out[i] = out[k - 1 - i];
        out[k - 1 - i] = t;
    }
    *n = k;
    return out;
}

int counters_attachment_quote_depth(lxb_dom_element_t *pe, bool open)
{
    struct CaWalk *w = ca_walk_of(pe, false);
    int depth;

    DCHECK(w != NULL && w->building == pe,
           "a quote item was read at a generated box the counters walk is not building, so its depth would be "
           "some other place's: §4.2 counts the quotes in all generated text before it");
    if (w == NULL || w->building != pe) return 0;
    depth = w->quote_depth;
    w->quote_depth = open ? depth + 1 : depth > 0 ? depth - 1 : 0;
    return depth;
}

int counters_attachment_list_item_number(lxb_dom_element_t *pe)
{
    struct CaWalk *w = ca_walk_of(pe, false);

    DCHECK(w != NULL && w->building == pe && w->ordinals.item == pseudo_element_from(pe)->originating,
           "a list item's number was read at a ::marker the counters walk is not building");
    return w != NULL ? w->ordinals.value : 0;
}

void counters_attachment_record_release(CountersAttachmentRecord *r)
{
    size_t i;

    for (i = 0; i < r->n; i++) ca_walk_free(&r->walks[i]);
    lexbor_free(r->walks);
    memset(r, 0, sizeof *r);
}
