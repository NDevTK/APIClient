/* CSS Cascade 6 §3.5 scoping roots, limits and proximity — see core/css/css_scope.h. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <lexbor/dom/dom.h>
#include "check.h"
#include "core/css/css_scope.h"
#include "core/dom/selector_match.h"
#include "core/dom/shadow_root.h"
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

CssScopeMatch css_scope_match(const CssScope *s, lxb_dom_element_t *el, lxb_css_selector_pseudo_element_id_t pseudo,
                              const lxb_dom_node_t *implicit, const lxb_css_selector_list_t *list,
                              lxb_css_selector_specificity_t *spec, uint32_t *proximity, SelectorUndet *u)
{
    lxb_dom_element_t *a;
    uint32_t hops = 0;

    DCHECK(s != NULL && el != NULL && list != NULL && spec != NULL && proximity != NULL,
           "a scoped style rule was matched with no scope, element, selector or out value");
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
