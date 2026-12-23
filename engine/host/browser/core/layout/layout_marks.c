/* What the writes a layout job was kept over reached — see layout_marks.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"   /* css_parent_element */
#include "core/dom/pseudo_element.h"
#include "core/layout/layout_job.h"
#include "core/layout/layout_marks.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* `below` is the last write under the element and `on` the last on it. The others are found from its ancestors and hold where
   `found` is the job's last write: `over` is the last on it or on one of them, `parent` the one it is a child of, 0 for none,
   `depth` how many it has, and `jump` one of them as far up as makes any be reached in steps logarithmic in the depth (Myers, "An
   applicative random-access stack"), 0 for the one with none. */
struct LmMark {
    const lxb_dom_element_t *el;
    uint32_t                 below, on, found, over, depth;
    LayoutMarkOf             parent, jump;
};

/* `found` before the first time, which no write's number is. */
#define LM_NEVER UINT32_MAX

void layout_marks_release(LayoutMarks *m)
{
    free(m->mark);
    free(m->tab);
    free(m->walk);
    memset(m, 0, sizeof *m);
}

static uint32_t lm_slot(const lxb_dom_element_t *el, uint32_t cap)
{
    uint64_t h = (uint64_t)(uintptr_t)el * 0x9E3779B97F4A7C15ull;

    return (uint32_t)(h ^ h >> 32) & (cap - 1);
}

/* The table at `v` with room for one past `n`; what it leaves live is the job's. */
static void *lm_reserve(void *v, uint32_t n, uint32_t *cap, size_t size)
{
    LayoutJobCommit commit;

    if (n < *cap) return v;
    CHECK(*cap <= UINT32_MAX / 4, "a layout job's marks ran out of names");
    *cap = *cap != 0 ? *cap * 2 : 64;
    layout_job_commit_begin(&commit, NULL, NULL);
    v = lexbor_realloc(v, *cap * size);
    layout_job_commit_end(&commit);
    CHECK(v != NULL, "a layout job's marks could not grow");
    return v;
}

static void lm_table_grow(LayoutMarks *m)
{
    LayoutJobCommit commit;

    layout_job_commit_begin(&commit, NULL, NULL);
    m->tab_cap = m->tab_cap != 0 ? m->tab_cap * 2 : 128;
    free(m->tab);
    m->tab = lexbor_calloc(m->tab_cap, sizeof *m->tab);
    layout_job_commit_end(&commit);
    CHECK(m->tab != NULL, "a layout job's marks could not grow");
    for (uint32_t i = 0; i < m->n; i++) {
        uint32_t at = lm_slot(m->mark[i].el, m->tab_cap);

        while (m->tab[at] != 0) at = (at + 1) & (m->tab_cap - 1);
        m->tab[at] = i + 1;
    }
}

static LayoutMarkOf lm_of(LayoutMarks *m, const lxb_dom_element_t *el)
{
    const PseudoElement *pe;
    uint32_t at;

    while ((pe = pseudo_element_from(el)) != NULL) el = pe->originating;
    el = pseudo_element_restyled_of(el);
    if (m->n * 2 >= m->tab_cap) lm_table_grow(m);
    for (at = lm_slot(el, m->tab_cap); m->tab[at] != 0; at = (at + 1) & (m->tab_cap - 1))
        if (m->mark[m->tab[at] - 1].el == el) return m->tab[at];
    m->mark = lm_reserve(m->mark, m->n, &m->cap, sizeof *m->mark);
    m->mark[m->n] = (struct LmMark){ .el = el, .found = LM_NEVER };
    return m->tab[at] = ++m->n;
}

bool layout_marks_name(const LayoutMarks *m, const lxb_dom_element_t *el)
{
    if (m->tab_cap == 0) return false;
    for (uint32_t at = lm_slot(el, m->tab_cap); m->tab[at] != 0; at = (at + 1) & (m->tab_cap - 1))
        if (m->mark[m->tab[at] - 1].el == el) return true;
    return false;
}

static struct LmMark *lm_at(LayoutMarks *m, LayoutMarkOf x)
{
    DCHECKF(x != 0 && x <= m->n, "a layout mark names element %u of %u", (unsigned)x, (unsigned)m->n);
    return &m->mark[x - 1];
}

void layout_marks_write(LayoutMarks *m, lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "a write that reaches layout was marked on no element");
    if (m->asked) {
        /* What was found of an element's ancestors holds until a write, and LM_NEVER is no write's. */
        CHECK(m->writes < LM_NEVER - 1, "a layout job was kept over more writes than it can count");
        m->writes++;
        m->asked = false;
    }
    lm_at(m, lm_of(m, el))->on = m->writes;
    for (el = css_parent_element(el); el != NULL; el = css_parent_element(el)) {
        struct LmMark *up = lm_at(m, lm_of(m, el));

        if (up->below == m->writes) break;
        up->below = m->writes;
    }
}

static LayoutMarks *lm_held(void)
{
    LayoutMarks *m = layout_job_marks();

    CHECK(m != NULL, "a layout mark was asked for with no layout job entered");
    m->asked = true;
    return m;
}

LayoutMarkOf layout_mark_of(const lxb_dom_element_t *el) { return lm_of(lm_held(), el); }

uint32_t layout_marks_now(void) { return lm_held()->writes; }

/* `x`'s mark, with what is found from its ancestors. */
static const struct LmMark *lm_found(LayoutMarks *m, LayoutMarkOf x)
{
    uint32_t n = 0;

    for (LayoutMarkOf y = x; y != 0 && lm_at(m, y)->found != m->writes;) {
        lxb_dom_element_t *up = css_parent_element((lxb_dom_element_t *)lm_at(m, y)->el);
        LayoutMarkOf p = up != NULL ? lm_of(m, up) : 0;

        lm_at(m, y)->parent = p;
        m->walk = lm_reserve(m->walk, n, &m->walk_cap, sizeof *m->walk);
        m->walk[n++] = y;
        y = p;
    }
    while (n > 0) {
        struct LmMark *v = lm_at(m, m->walk[--n]);
        const struct LmMark *p = v->parent != 0 ? lm_at(m, v->parent) : NULL;

        v->over = p != NULL && p->over > v->on ? p->over : v->on;
        v->depth = p != NULL ? p->depth + 1 : 0;
        v->jump = v->parent;
        if (p != NULL && p->jump != 0) {
            const struct LmMark *j = lm_at(m, p->jump);

            if (j->jump != 0 && p->depth - j->depth == j->depth - lm_at(m, j->jump)->depth) v->jump = j->jump;
        }
        v->found = m->writes;
    }
    return lm_at(m, x);
}

uint32_t layout_mark_written(LayoutMarkOf x)
{
    const struct LmMark *v = lm_found(lm_held(), x);

    return v->below > v->over ? v->below : v->over;
}

bool layout_mark_holds(LayoutMarkOf x, LayoutMarkOf y)
{
    LayoutMarks *m = lm_held();
    uint32_t depth;

    if (x == y) return true;
    (void)lm_found(m, x);
    (void)lm_found(m, y);
    depth = lm_at(m, x)->depth;
    while (lm_at(m, y)->depth > depth) {
        const struct LmMark *v = lm_at(m, y);

        y = lm_at(m, v->jump)->depth >= depth ? v->jump : v->parent;
    }
    return x == y;
}
