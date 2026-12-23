/* The author origin's declarations that apply to one element — see core/css/css_match_result.h. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_author_sheets.h"
#include "core/css/css_layer_order.h"
#include "core/css/css_match_result.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

struct CssMatchResult {
    lxb_dom_element_t     *el;
    CssMatchScope         *scopes;   /* owned, `nscopes` long */
    uint32_t               nscopes;
    CssMatchedDeclaration *v;        /* owned, `n` long, in the set's emission order */
    uint32_t               n, cap;
    CssMatchedBlock      **blocks;   /* owned: one name each */
    uint32_t               nblocks, blocks_cap;
    uint32_t               span;
    uint32_t               pseudo_styled;   /* css_match_result_pseudo_styled's bits */
    bool                   finished;
    CssMatchPosition       at;         /* the build's position while open */
};

CssMatchResult *css_match_result_create(lxb_dom_element_t *el, const CssMatchScope *scopes, uint32_t n)
{
    CssMatchResult *m;

    DCHECK(el != NULL && scopes != NULL && n > 0, "a match result was opened for no element or under no sheet set");
    m = lexbor_calloc(1, sizeof *m);
    CHECK(m != NULL, "css-match-result-oom: an element's match result could not be allocated");
    m->el = el;
    m->scopes = lexbor_malloc(n * sizeof *m->scopes);
    CHECK(m->scopes != NULL, "css-match-result-oom: an element's scopes could not be allocated");
    memcpy(m->scopes, scopes, n * sizeof *m->scopes);
    for (uint32_t i = 0; i < n; i++)
        if (scopes[i].in.part_names != NULL) {
            m->scopes[i].in.part_names = reclaim_strdup(scopes[i].in.part_names);
            CHECK(m->scopes[i].in.part_names != NULL, "css-match-result-oom: a part's names could not be copied");
        }
    m->nscopes = n;
    return m;
}

void css_match_result_free(CssMatchResult *m)
{
    uint32_t i;

    DCHECK(m != NULL, "a match result was freed through nothing");
    for (i = 0; i < m->nblocks; i++) css_matched_block_unref(m->blocks[i]);
    lexbor_free(m->blocks);
    for (i = 0; i < m->nscopes; i++) free((char *)m->scopes[i].in.part_names);
    lexbor_free(m->scopes);
    free(m->v);
    free(m);
}

void css_matched_block_unref(CssMatchedBlock *b)
{
    DCHECK(b->refs > 0, "a declaration block was let go by more than named it");
    if (--b->refs == 0) b->destroy(b);
}

void css_match_result_hold(CssMatchResult *m, CssMatchedBlock *b)
{
    DCHECK(m != NULL && !m->finished, "a match result that is closed or absent was given a block to hold");
    if (m->nblocks == m->blocks_cap) {
        uint32_t cap = m->blocks_cap ? m->blocks_cap * 2 : 8;
        CssMatchedBlock **grown = lexbor_realloc(m->blocks, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "css-match-result-oom: an element's matched blocks could not be grown");
        m->blocks = grown;
        m->blocks_cap = cap;
    }
    b->refs++;
    m->blocks[m->nblocks++] = b;
}

void css_match_result_add(CssMatchResult *m, const char *name, const char *value, bool important,
                          const CssLayerNode *layer, uint32_t specificity, uint32_t proximity, uint32_t seq,
                          uint32_t decl_order, const char *base, uint32_t tree)
{
    CssMatchedDeclaration *d;

    DCHECK(m != NULL && !m->finished, "a declaration was added to a match result that is closed or absent");
    DCHECK(name != NULL && value != NULL, "a matched declaration was added with no name or no value");
    DCHECKF(m->n == 0 || m->v[m->n - 1].seq <= seq,
            "a matched declaration's rule position %u precedes the previous one's %u — the builder walks the "
            "set's emission in order, so the result is in css-cascade-5 §6.1's Order of Appearance",
            seq, m->n ? m->v[m->n - 1].seq : 0);
    if (m->n == m->cap) {
        uint32_t cap = m->cap ? m->cap * 2 : 16;
        CssMatchedDeclaration *grown = lexbor_realloc(m->v, (size_t)cap * sizeof *grown);

        CHECK(grown != NULL, "css-match-result-oom: an element's matched declarations could not be grown");
        m->v = grown;
        m->cap = cap;
    }
    d = &m->v[m->n];
    d->name = name;
    d->value = value;
    d->important = important;
    d->layer = layer;
    d->specificity = specificity;
    d->proximity = proximity;
    d->seq = seq;
    d->decl_order = decl_order;
    d->base = base;
    d->tree = tree;
    m->n++;
}

void css_match_result_finish(CssMatchResult *m, uint32_t span)
{
    DCHECK(m != NULL && !m->finished, "a match result was closed twice or through nothing");
    DCHECKF(m->n == 0 || m->v[m->n - 1].seq < span,
            "a match result was closed with span %u below its last rule position %u — the span is how many "
            "rules the set emitted, so every matched rule's position is below it",
            span, m->n ? m->v[m->n - 1].seq : 0);
    m->span = span;
    m->finished = true;
}

void css_match_result_pseudo_styled_add(CssMatchResult *m, lxb_css_selector_pseudo_element_id_t id)
{
    DCHECK(m != NULL && !m->finished && (unsigned)id < 32u,
           "a pseudo-element bit was added to no match result, a closed one, or for an id the mask cannot hold");
    m->pseudo_styled |= 1u << id;
}

uint32_t css_match_result_pseudo_styled(const CssMatchResult *m)
{
    DCHECK(m != NULL && m->finished, "a match result's pseudo-element bits were read before it closed");
    return m->pseudo_styled;
}

bool css_match_result_closed(const CssMatchResult *m)
{
    DCHECK(m != NULL, "a match result's state was read through nothing");
    return m->finished;
}

CssMatchPosition *css_match_result_position(CssMatchResult *m)
{
    DCHECK(m != NULL && !m->finished, "a match result's build position was asked of a closed result");
    return &m->at;
}

lxb_dom_element_t *css_match_result_element(const CssMatchResult *m)
{
    DCHECK(m != NULL, "a match result's element was read through nothing");
    return m->el;
}

const CssAuthorSheets *css_match_result_sheets(const CssMatchResult *m)
{
    DCHECK(m != NULL, "a match result's sheet set was read through nothing");
    return m->scopes[0].sheets;
}

const CssMatchScope *css_match_result_scopes(const CssMatchResult *m, uint32_t *n)
{
    *n = m->nscopes;
    return m->scopes;
}

bool css_match_result_borrows(const CssMatchResult *m, const CssAuthorSheets *sheets)
{
    for (uint32_t i = 0; i < m->nscopes; i++)
        if (m->scopes[i].sheets == sheets) return true;
    return false;
}

uint32_t css_match_result_span(const CssMatchResult *m)
{
    DCHECK(m != NULL && m->finished, "a match result's span was read before the result was closed");
    return m->span;
}

uint32_t css_match_result_count(const CssMatchResult *m)
{
    DCHECK(m != NULL && m->finished, "a match result was read before it was closed");
    return m->n;
}

const CssMatchedDeclaration *css_match_result_at(const CssMatchResult *m, uint32_t i)
{
    DCHECKF(m != NULL && m->finished && i < m->n,
            "matched declaration %u was read from a result of %u that is absent or not closed",
            i, m ? m->n : 0);
    return &m->v[i];
}
