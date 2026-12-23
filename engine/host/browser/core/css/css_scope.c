/* CSS Cascade 6 §3.5 scoping roots, limits and proximity — see core/css/css_scope.h. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <lexbor/dom/dom.h>
#include "check.h"
#include "core/css/css_scope.h"
#include "core/dom/selector_match.h"
#include "core/dom/shadow_root.h"
#include "core/layout/layout_job.h"   /* the frames are the record's, taken in a commit */
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT */
#include <lexbor/core/base.h>   /* lexbor_calloc: the allocator the engine gives its refusal edge */

struct CssScope {
    SelectorList   *start;   /* owned; NULL: §3.5.4's implicit root */
    SelectorList   *end;     /* owned; NULL: no scoping limits */
    const CssScope *up;      /* the enclosing `@scope`'s, borrowed; NULL at the outermost */
};

static void scope_list_release(SelectorList *sl)
{
    if (!sl) return;
    DCHECK(sl->refs == 1, "a scope's compiled selector list is shared, and a scope holds the only reference");
    sl->refs--;
    selector_list_destroy(NULL, sl);
}

CssScope *css_scope_new(const char *start, const char *end, const CssScope *up)
{
    CssScope *s = lexbor_calloc(1, sizeof *s);

    CHECK(s != NULL, "cssom: OOM holding an `@scope` rule for the author cascade");
    s->up = up;
    if (start) s->start = selector_list_compile(start);
    if (end) s->end = selector_list_compile(end);
    if ((start && !s->start) || (end && !s->end)) {
        css_scope_free(s);
        return NULL;
    }
    return s;
}

void css_scope_free(CssScope *s)
{
    if (!s) return;
    scope_list_release(s->start);
    scope_list_release(s->end);
    free(s);
}

/* The element whose subtree `n`'s parent continues: its parent element, or the host of the shadow root it is
   the top of, as §3.5.4 lets a shadow tree's scope reach its host. NULL above the tree's top. */
static lxb_dom_element_t *scope_parent(const lxb_dom_node_t *n)
{
    const lxb_dom_node_t *p = n->parent;

    if (p && p->type == LXB_DOM_NODE_TYPE_ELEMENT) return lxb_dom_interface_element(p);
    if (p && shadow_root_is(p)) return shadow_root_host(p);
    return NULL;
}

/* One selector test with `root` as `:scope`; UNDETERMINED leaves `u` holding the predicate. */
static CssScopeMatch scope_test(const lxb_dom_element_t *el, const lxb_dom_node_t *root,
                                const lxb_css_selector_list_t *list, lxb_css_selector_pseudo_element_id_t pseudo,
                                lxb_css_selector_specificity_t *spec, SelectorUndet *u)
{
    bool hit = selector_match_pseudo_element(lxb_dom_interface_node(el), root, list, pseudo, spec, u);

    if (u && u->undetermined && u->forkable) return CSS_SCOPE_UNDETERMINED;
    return hit ? CSS_SCOPE_HIT : CSS_SCOPE_MISS;
}

static CssScopeMatch scope_is_root(const CssScope *s, lxb_dom_element_t *a, const lxb_dom_node_t *implicit,
                                   SelectorUndet *u);

/* §3.5.4: is `el` in the scope rooted at `root` — not an inclusive descendant of a scoping limit. A limit is an
   element from `el` up to `root` that matches `<scope-end>` with `root` as `:scope`. The root itself is tested
   too: §3.5.4 makes the limits the root's descendants, while Chrome 155.0.8059.84 and WPT
   css/css-cascade/scope-nesting.html treat a root its `<scope-end>` matches as a limit (measured: `@scope (.r)
   to (:scope) { :scope { z-index: 2 } }` leaves `.r` at `auto`). */
static CssScopeMatch scope_in_scope(const CssScope *s, lxb_dom_element_t *root, lxb_dom_element_t *el,
                                    SelectorUndet *u)
{
    lxb_dom_element_t *n;

    if (!s->end) return CSS_SCOPE_HIT;
    for (n = el; n != NULL; n = scope_parent(lxb_dom_interface_node(n))) {
        lxb_css_selector_specificity_t ignored = 0;
        CssScopeMatch m = scope_test(n, lxb_dom_interface_node(root), s->end->list,
                                     LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF, &ignored, u);

        if (m != CSS_SCOPE_MISS) return m == CSS_SCOPE_HIT ? CSS_SCOPE_MISS : m;
        if (n == root) return CSS_SCOPE_HIT;
    }
    DCHECK(false, "a scoping root is not an inclusive ancestor of the element tested for being in its scope");
    return CSS_SCOPE_MISS;
}

/* §3.5.5: is `a` in some scope of `s` whose root, as `:scope`, makes `a` match `start` (none: any root). */
static CssScopeMatch scope_holds(const CssScope *s, lxb_dom_element_t *a, const lxb_dom_node_t *implicit,
                                 const SelectorList *start, SelectorUndet *u)
{
    lxb_dom_element_t *o;

    for (o = a; o != NULL; o = scope_parent(lxb_dom_interface_node(o))) {
        lxb_css_selector_specificity_t ignored = 0;
        CssScopeMatch m = scope_is_root(s, o, implicit, u);

        if (m == CSS_SCOPE_HIT) m = scope_in_scope(s, o, a, u);
        if (m == CSS_SCOPE_HIT && start)
            m = scope_test(a, lxb_dom_interface_node(o), start->list, LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF,
                           &ignored, u);
        if (m != CSS_SCOPE_MISS) return m;
    }
    return CSS_SCOPE_MISS;
}

/* §3.5.4 "Finding the scoping root(s)": is `a` a root of `s`. With no `<scope-start>` the root is `implicit`;
   otherwise `a` matches `<scope-start>` with `:scope` "as defined for its outer context": the root of an
   enclosing scope `a` is in (§3.5.5), or no scoping root at the outermost. */
static CssScopeMatch scope_is_root(const CssScope *s, lxb_dom_element_t *a, const lxb_dom_node_t *implicit,
                                   SelectorUndet *u)
{
    if (!s->start) {
        if (lxb_dom_interface_node(a) != implicit) return CSS_SCOPE_MISS;
        return s->up ? scope_holds(s->up, a, implicit, NULL, u) : CSS_SCOPE_HIT;
    }
    if (!s->up) {
        lxb_css_selector_specificity_t ignored = 0;

        return scope_test(a, NULL, s->start->list, LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF, &ignored, u);
    }
    return scope_holds(s->up, a, implicit, s->start, u);
}

/* What one element holds of one scope: the roots it is in scope of, nearest first, as positions in the chain. */
typedef struct {
    const CssScope *s;               /* NULL is empty */
    uint32_t       *root;            /* owned; NULL for none */
    uint32_t        n;
    bool            undetermined;    /* a test the element or an ancestor met was not determined, and `root` is not filled */
} ScopeEntry;

typedef struct {
    lxb_dom_element_t *el;
    ScopeEntry        *tab;          /* owned: `cap` slots, a power of two, at most half full */
    uint32_t           n, cap;
} ScopeFrame;

struct CssScopeFrames {
    ScopeFrame *v;                   /* the top of the tree first */
    uint32_t    n, cap;
};

CssScopeFrames *css_scope_frames_new(void)
{
    CssScopeFrames *f = lexbor_calloc(1, sizeof *f);

    CHECK(f != NULL, "css-scope-oom: the scopes of an element's ancestors could not be held");
    return f;
}

/* Empties the frames from `n` on; each keeps its table for the element that takes it next. */
static void scope_frames_cut(CssScopeFrames *f, uint32_t n)
{
    while (f->n > n) {
        ScopeFrame *fr = &f->v[--f->n];

        if (fr->n == 0) continue;
        for (uint32_t i = 0; i < fr->cap; i++) lexbor_free(fr->tab[i].root);
        memset(fr->tab, 0, fr->cap * sizeof *fr->tab);
        fr->n = 0;
    }
}

void css_scope_frames_free(CssScopeFrames *f)
{
    if (f == NULL) return;
    scope_frames_cut(f, 0);
    for (uint32_t i = 0; i < f->cap; i++) lexbor_free(f->v[i].tab);
    lexbor_free(f->v);
    lexbor_free(f);
}

/* Makes the chain `el`'s inclusive ancestors, keeping the frames of those it shares with the element asked before. */
static void scope_frames_enter(CssScopeFrames *f, lxb_dom_element_t *el)
{
    lxb_dom_element_t *a;
    uint32_t n = 0, shared;

    if (f->n > 0 && f->v[f->n - 1].el == el) return;
    for (a = el; a != NULL; a = scope_parent(lxb_dom_interface_node(a))) n++;
    if (n > f->cap) {
        uint32_t cap = f->cap ? f->cap : 16;
        ScopeFrame *grown;

        while (cap < n) cap *= 2;
        grown = lexbor_realloc(f->v, cap * sizeof *grown);
        CHECK(grown != NULL, "css-scope-oom: the scopes of an element's ancestors could not be grown");
        memset(grown + f->cap, 0, (cap - f->cap) * sizeof *grown);
        f->v = grown;
        f->cap = cap;
    }
    for (a = el, shared = n; a != NULL; a = scope_parent(lxb_dom_interface_node(a)), shared--)
        if (shared <= f->n && f->v[shared - 1].el == a) break;
    scope_frames_cut(f, shared);
    for (a = el, f->n = n; n > shared; a = scope_parent(lxb_dom_interface_node(a))) f->v[--n].el = a;
}

/* The slot of `s` in the table, or the empty one it would take. */
static ScopeEntry *scope_slot(ScopeEntry *tab, uint32_t cap, const CssScope *s)
{
    uint64_t h = (uint64_t)(uintptr_t)s * 0x9e3779b97f4a7c15ull;
    uint32_t i = (uint32_t)(h >> 40) & (cap - 1);

    while (tab[i].s != NULL && tab[i].s != s) i = (i + 1) & (cap - 1);
    return &tab[i];
}

/* The frame's entry for `s`, or NULL before its first ask. */
static ScopeEntry *scope_entry(const ScopeFrame *fr, const CssScope *s)
{
    ScopeEntry *e = fr->cap != 0 ? scope_slot(fr->tab, fr->cap, s) : NULL;

    return e != NULL && e->s != NULL ? e : NULL;
}

static ScopeEntry *scope_entry_add(ScopeFrame *fr, const CssScope *s)
{
    ScopeEntry *e;

    if (fr->n * 2 >= fr->cap) {
        uint32_t cap = fr->cap ? fr->cap * 2 : 16;
        ScopeEntry *tab = lexbor_calloc(cap, sizeof *tab);

        CHECK(tab != NULL, "css-scope-oom: an element's scopes could not be grown");
        for (uint32_t i = 0; i < fr->cap; i++)
            if (fr->tab[i].s != NULL) *scope_slot(tab, cap, fr->tab[i].s) = fr->tab[i];
        lexbor_free(fr->tab);
        fr->tab = tab;
        fr->cap = cap;
    }
    e = scope_slot(fr->tab, fr->cap, s);
    DCHECK(e->s == NULL, "an element's scope was worked out twice in one frame");
    e->s = s;
    fr->n++;
    return e;
}

/* Fills `s`'s entry of frame `at`, whose parent holds one for `s` and which holds one for the enclosing scope: the element
   itself where it is a root (scope_is_root), then its parent's roots, less those it is a limit of (scope_in_scope). */
static void scope_frame_fill(CssScopeFrames *f, uint32_t at, const CssScope *s, const lxb_dom_node_t *implicit)
{
    lxb_dom_element_t *el = f->v[at].el;
    const ScopeEntry *above = at > 0 ? scope_entry(&f->v[at - 1], s) : NULL;
    const ScopeEntry *outer = s->up != NULL ? scope_entry(&f->v[at], s->up) : NULL;
    lxb_css_selector_specificity_t ignored = 0;
    CssScopeMatch m = CSS_SCOPE_MISS;
    ScopeEntry e = { .s = s }, *slot;
    SelectorUndet u = { 0 };

    DCHECK((at == 0 || above != NULL) && (s->up == NULL || outer != NULL),
           "an element's scope was worked out before its parent's or the enclosing one");
    if ((above != NULL && above->undetermined) || (outer != NULL && outer->undetermined)) {
        m = CSS_SCOPE_UNDETERMINED;
    } else if (s->start == NULL) {
        if (lxb_dom_interface_node(el) == implicit && (outer == NULL || outer->n > 0)) m = CSS_SCOPE_HIT;
    } else if (outer == NULL) {
        m = scope_test(el, NULL, s->start->list, LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF, &ignored, &u);
    } else {
        for (uint32_t i = 0; i < outer->n && m == CSS_SCOPE_MISS; i++)
            m = scope_test(el, lxb_dom_interface_node(f->v[outer->root[i]].el), s->start->list,
                           LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF, &ignored, &u);
    }
    if (m != CSS_SCOPE_UNDETERMINED && (m == CSS_SCOPE_HIT || (above != NULL && above->n > 0))) {
        const uint32_t held = above != NULL ? above->n : 0;

        e.root = lexbor_malloc((held + 1) * sizeof *e.root);
        CHECK(e.root != NULL, "css-scope-oom: an element's scoping roots could not be held");
        if (m == CSS_SCOPE_HIT) e.root[e.n++] = at;
        for (uint32_t i = 0; i < held; i++) e.root[e.n++] = above->root[i];
        for (uint32_t i = 0, n = e.n; s->end != NULL && i < n; i++) {
            if (i == 0) e.n = 0;
            m = scope_test(el, lxb_dom_interface_node(f->v[e.root[i]].el), s->end->list,
                           LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF, &ignored, &u);
            if (m == CSS_SCOPE_UNDETERMINED) break;
            if (m == CSS_SCOPE_MISS) e.root[e.n++] = e.root[i];
        }
    }
    e.undetermined = m == CSS_SCOPE_UNDETERMINED;
    if (e.undetermined || e.n == 0) {
        lexbor_free(e.root);
        e.root = NULL;
        e.n = 0;
    }
    slot = scope_entry_add(&f->v[at], s);
    *slot = e;
}

/* The entry of `el` for `s`, after those of its ancestors and of the enclosing scopes. BORROWED until the next ask. */
static const ScopeEntry *scope_roots(CssScopeFrames *f, const CssScope *s, lxb_dom_element_t *el,
                                     const lxb_dom_node_t *implicit)
{
    uint32_t levels = 0;

    scope_frames_enter(f, el);
    if (scope_entry(&f->v[f->n - 1], s) == NULL) {
        for (const CssScope *o = s; o != NULL; o = o->up) levels++;
        for (; levels > 0; levels--) {
            const CssScope *o = s;
            uint32_t at = f->n;

            for (uint32_t i = 1; i < levels; i++) o = o->up;
            while (at > 0 && scope_entry(&f->v[at - 1], o) == NULL) at--;
            for (; at < f->n; at++) scope_frame_fill(f, at, o, implicit);
        }
    }
    return scope_entry(&f->v[f->n - 1], s);
}

/* css_scope_match by a walk of its own, which stops at the first root that decides: an undetermined test above it is not
   asked, so the caller forks on no predicate its answer does not need. */
static CssScopeMatch scope_match_walk(const CssScope *s, lxb_dom_element_t *el, lxb_css_selector_pseudo_element_id_t pseudo,
                                      const lxb_dom_node_t *implicit, const lxb_css_selector_list_t *list,
                                      lxb_css_selector_specificity_t *spec, uint32_t *proximity, SelectorUndet *u)
{
    lxb_dom_element_t *a;
    uint32_t hops = 0;

    /* The nearest root under which the rule matches gives the fewest hops (Chrome 155.0.8059.84 measured: of
       two nested roots the rule's selector matches under only the outer, the outer's distance is the one
       sorted). */
    for (a = el; a != NULL; a = scope_parent(lxb_dom_interface_node(a)), hops++) {
        CssScopeMatch m = scope_is_root(s, a, implicit, u);

        if (m == CSS_SCOPE_MISS) continue;
        if (m == CSS_SCOPE_HIT) m = scope_in_scope(s, a, el, u);
        if (m == CSS_SCOPE_MISS) continue;
        if (m == CSS_SCOPE_HIT) m = scope_test(el, lxb_dom_interface_node(a), list, pseudo, spec, u);
        if (m == CSS_SCOPE_HIT) *proximity = hops;
        if (m != CSS_SCOPE_MISS) return m;
    }
    return CSS_SCOPE_MISS;
}

#if APICLIENT_DEV
/* Whether the frames answer the roots the walk finds. Asked of each doubling count of the scoped matches. */
static void scope_roots_check(const CssScopeFrames *f, const ScopeEntry *e, const CssScope *s, lxb_dom_element_t *el,
                              const lxb_dom_node_t *implicit)
{
    STATIC_INSTRUMENT static uint64_t g_checked;
    uint32_t at = f->n, k = 0;

    g_checked++;
    if ((g_checked & (g_checked - 1)) != 0) return;
    for (lxb_dom_element_t *a = el; a != NULL; a = scope_parent(lxb_dom_interface_node(a))) {
        SelectorUndet u = { 0 };
        bool in = scope_is_root(s, a, implicit, &u) == CSS_SCOPE_HIT && scope_in_scope(s, a, el, &u) == CSS_SCOPE_HIT;

        at--;
        DCHECKF(f->v[at].el == a && in == (k < e->n && e->root[k] == at),
                "the frames and a walk of the tree differ on ancestor %u of %u as a scoping root", at, f->n);
        k += in;
    }
}
#endif

CssScopeMatch css_scope_match(CssScopeFrames *f, const CssScope *s, lxb_dom_element_t *el,
                              lxb_css_selector_pseudo_element_id_t pseudo, const lxb_dom_node_t *implicit,
                              const lxb_css_selector_list_t *list, lxb_css_selector_specificity_t *spec,
                              uint32_t *proximity, SelectorUndet *u)
{
    const ScopeEntry *e;
    LayoutJobCommit commit;

    DCHECK(f != NULL && s != NULL && el != NULL && list != NULL && spec != NULL && proximity != NULL,
           "a scoped style rule was matched with no frames, scope, element, selector or out value");
    layout_job_commit_begin(&commit, NULL, NULL);
    e = scope_roots(f, s, el, implicit);
    layout_job_commit_end(&commit);
    if (e->undetermined) return scope_match_walk(s, el, pseudo, implicit, list, spec, proximity, u);
#if APICLIENT_DEV
    scope_roots_check(f, e, s, el, implicit);
#endif
    for (uint32_t i = 0; i < e->n; i++) {
        CssScopeMatch m = scope_test(el, lxb_dom_interface_node(f->v[e->root[i]].el), list, pseudo, spec, u);

        if (m == CSS_SCOPE_HIT) *proximity = f->n - 1 - e->root[i];
        if (m != CSS_SCOPE_MISS) return m;
    }
    return CSS_SCOPE_MISS;
}
