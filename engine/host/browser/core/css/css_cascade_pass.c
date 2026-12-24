/* A layout job's record of the cascade's per-element answers — see core/css/css_cascade_pass.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_author_sheets.h"
#include "core/css/container_selector.h"   /* CONTAINER_AXIS_* */
#include "core/css/css_cascade_pass.h"
#include "core/css/css_cascaded_style.h"
#include "core/css/css_computed_style.h"
#include "core/css/css_computed_value.h"   /* css_parent_element */
#include "core/css/css_match_result.h"
#include "core/css/css_scope.h"
#include "core/dom/document.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/dom/pseudo_element.h"
#include "core/dom/shadow_root.h"   /* the shadow-including root */
#include "core/layout/layout_cost.h"
#include "core/layout/layout_job.h"   /* the record of the job whose activation holds the thread */
#include "core/rendering/visual_update.h"   /* an element state's write is a visible effect */
#include "core/timing/thread_work.h"   /* a served ask is host work, charged in the engine's unit */
#include "solver/flow.h"               /* the running flow's cascade input generation */
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* One element's answers; each is NULL until its first ask, and owned. */
typedef struct CpElement {
    lxb_dom_element_t        *el;         /* NULL is empty; nothing is ever removed, so there are no tombstones */
    struct CssMatchResult    *match;      /* closed, or open where a resting build parked */
    struct CssCascadedStyle  *cascaded;
    struct CssComputedStyle  *style;
    PseudoElement            *pseudo;     /* this element's pseudo-elements asked about, a list */
    uint32_t                  pseudo_styled;   /* the closed match's css_match_result_pseudo_styled, kept by a shed */
    bool                      match_made, cascaded_made;   /* held closed or held once, whatever a shed released */
    LayoutCostLook            look;
    bool                      priced, paid;   /* `units` stand; the path has paid for them and what is above and under them */
    bool                      matched;        /* …and are of the match since the last restyle */
    uint32_t                  units;
    uint32_t                  sheets_n;       /* how many of the record's sheet sets its match asked: */
    uint32_t                  sheets_first;   /* the first's index */
    uint32_t                 *sheets_more;    /* the others', owned */
    uint8_t                   subtree_boxes;   /* css_cascade_pass_subtree_boxes_hold's answer plus one, 0 for none */
    uint8_t                   containing;      /* css_cascade_pass_containing_block_hold's case plus one, 0 for none, */
    lxb_dom_element_t        *containing_of;   /* and its element */
    uint8_t                   sticky;          /* css_cascade_pass_sticky_hold's answer plus one, 0 for none */
    unsigned                  containers_asked;   /* one more than the sizing context css_cascade_pass_containers_hold
                                                     was last called in, 0 for none */
} CpElement;

/* One axis of a query container an after-change record was given. */
typedef struct CpExtent { const lxb_dom_element_t *el; bool vertical; CssPx px; } CpExtent;

/* The census: lifetime counters of this agent, raised at the question and at its one outcome. */
STATIC_INSTRUMENT static long long g_asks;
STATIC_INSTRUMENT static long long g_served;
STATIC_INSTRUMENT static long long g_resolved;
STATIC_INSTRUMENT static long long g_match_asks;
STATIC_INSTRUMENT static long long g_match_served;
STATIC_INSTRUMENT static long long g_match_built;
STATIC_INSTRUMENT static long long g_match_parked;

/* The initial capacity, which decides only when the table is rebuilt at twice the size and never which
   questions are answered; a document that asks for more gets a bigger table, without limit. */
#define CP_CAP0 ((size_t)256)

/* The validity argument in the header, checked at every ask: the record stamps the running flow and its
   cascade input generation at its first ask, and a later ask under another flow, or after that flow wrote an
   input, is a held answer read over inputs that moved. */
static void cp_valid(CssCascadeRecord *r)
{
    uint64_t writes;
    const void *flow = flow_running_cascade_writes(&writes);

    if (!r->stamped) {
        r->flow = flow;
        r->writes = writes;
        r->stamped = true;
        return;
    }
    DCHECKF(r->flow == flow && r->writes == writes,
            "a layout job's cascade record was asked under %s after %llu cascade input writes against %llu at "
            "its first ask. Its answers are valid only while no input moves, and a job rests only inside its "
            "own flow's member call, so a flow ran code between two activations of its job, or a job was "
            "entered by another flow; whatever let it must shed the record first",
            r->flow == flow ? "its own flow" : "another flow", (unsigned long long)writes,
            (unsigned long long)r->writes);
}

static CssCascadeRecord *cp_held(void)
{
    CssCascadeRecord *r = layout_job_cascade();

    DCHECK(r != NULL, "the cascade record was asked with none held — every ask is made inside an entered layout "
                      "job");
    cp_valid(r);
    return r;
}

/* An element's slot: its address, whose low bits are all alignment, through splitmix64's finalizer, probed
   linearly to the slot holding `el` or the first empty one, for the read and the write alike. */
static size_t cp_probe(const CpElement *tab, size_t cap, const lxb_dom_element_t *el)
{
    uint64_t h = (uint64_t)(uintptr_t)el;
    size_t i;

    h ^= h >> 30; h *= 0xbf58476d1ce4e5b9ULL;
    h ^= h >> 27; h *= 0x94d049bb133111ebULL;
    h ^= h >> 31;
    i = (size_t)h & (cap - 1);
    while (tab[i].el != NULL && tab[i].el != el) i = (i + 1) & (cap - 1);
    return i;
}

static void cp_grow(CssCascadeRecord *r)
{
    size_t cap = r->elem_cap ? r->elem_cap * 2 : CP_CAP0, i;
    LayoutJobCommit commit;
    CpElement *tab;

    layout_job_commit_begin(&commit, NULL, NULL);
    tab = lexbor_calloc(cap, sizeof *tab);
    CHECK(tab != NULL, "css-cascade-pass-oom: the record's element table could not be grown");
    for (i = 0; i < r->elem_cap; i++)
        if (r->elem[i].el != NULL) tab[cp_probe(tab, cap, r->elem[i].el)] = r->elem[i];
    free(r->elem);
    r->elem = tab;
    r->elem_cap = cap;
    layout_job_commit_end(&commit);
}

/* `el`'s slot in the held record, claimed empty at its first ask. The slot's address is stable only until
   the next claim, so callers read or write it and let go. */
static CpElement *cp_slot(CssCascadeRecord *r, lxb_dom_element_t *el)
{
    size_t i;

    DCHECK(el != NULL, "the cascade record was asked about no element");
    if (r->elem_used * 2 >= r->elem_cap) cp_grow(r);
    i = cp_probe(r->elem, r->elem_cap, el);
    if (r->elem[i].el == NULL) {
        r->elem[i].el = el;
        r->elem_used++;
    }
    return &r->elem[i];
}

void css_cascade_record_release(CssCascadeRecord *r)
{
    size_t i;

    /* A cascaded style and a match result borrow a held sheet set's layer nodes, so they go first; a cascaded
       style borrows its author declarations from its element's match result, so it goes before that. */
    for (i = 0; i < r->elem_cap; i++) {
        if (r->elem[i].el == NULL) continue;
        if (r->elem[i].cascaded != NULL) css_cascaded_style_free(r->elem[i].cascaded);
        if (r->elem[i].match != NULL) css_match_result_free(r->elem[i].match);
        if (r->elem[i].style != NULL) css_computed_style_free(r->elem[i].style);
    }
    /* A pseudo-element keys its own slot's answers, freed above, so the records go after every answer. */
    for (i = 0; i < r->elem_cap; i++) {
        PseudoElement *pe = r->elem[i].el != NULL ? r->elem[i].pseudo : NULL, *next;

        if (r->elem[i].el != NULL) free(r->elem[i].sheets_more);
        for (; pe != NULL; pe = next) {
            next = pe->next;
            pseudo_element_destroy(pe);
        }
    }
    free(r->elem);
    r->elem = NULL;
    r->elem_cap = 0;
    r->elem_used = 0;
    lexbor_free(r->restyled);
    r->restyled = NULL;
    r->restyled_n = r->restyled_cap = 0;
    free(r->extents);
    r->extents = NULL;
    r->extents_n = r->extents_cap = 0;
    r->extent_wanted = NULL;
    css_scope_frames_free(r->scopes);
    r->scopes = NULL;
    for (i = 0; i < r->author_n; i++) css_author_sheets_free(r->author[i]);
    free(r->author);
    r->author = NULL;
    r->author_n = 0;
    r->author_cap = 0;
    free(r->doc);
    r->doc = NULL;
    r->doc_n = r->doc_cap = 0;
    r->flow = NULL;
    r->writes = 0;
    r->stamped = r->contained = false;
}

/* Releases one element's completed answers. A cascaded style borrows its match result's declarations, so it goes
   first. */
static void cp_element_shed(CpElement *e)
{
    if (e->cascaded != NULL) css_cascaded_style_free(e->cascaded);
    if (e->style != NULL) css_computed_style_free(e->style);
    e->cascaded = NULL;
    e->style = NULL;
    if (e->match != NULL && css_match_result_closed(e->match)) {
        css_match_result_free(e->match);
        e->match = NULL;
    }
}

void css_cascade_record_shed(CssCascadeRecord *r)
{
    size_t i;

    for (i = 0; i < r->elem_cap; i++) {
        if (r->elem[i].el == NULL) continue;
        cp_element_shed(&r->elem[i]);
        /* The containers' extents are the job's answers, which leave with the same shed: a style built again asks them first. */
        r->elem[i].containers_asked = 0;
    }
    css_scope_frames_free(r->scopes);
    r->scopes = NULL;
}

static void cp_element_restyle(CpElement *e)
{
    DCHECK(e->match == NULL || css_match_result_closed(e->match),
           "a kept layout's styles were let go with an author match parked; a job is kept with no question open");
    cp_element_shed(e);
    e->pseudo_styled = 0;
    e->match_made = e->cascaded_made = e->paid = e->matched = false;
    e->subtree_boxes = 0;
    e->containing = 0;
    e->sticky = 0;
    e->containers_asked = 0;
}

/* `el`'s slot where it has one, claiming none: a slot already found stays where it is. */
static CpElement *cp_slot_of(const CssCascadeRecord *r, const lxb_dom_element_t *el)
{
    CpElement *slot = r->elem_cap != 0 ? &r->elem[cp_probe(r->elem, r->elem_cap, el)] : NULL;

    return slot != NULL && slot->el != NULL ? slot : NULL;
}

bool css_cascade_record_names(const CssCascadeRecord *r, const lxb_dom_element_t *el) { return cp_slot_of(r, el) != NULL; }

/* `el`'s answers and those of its pseudo-elements, a pseudo-element's own among them. */
static void cp_tree_restyle(CssCascadeRecord *r, const lxb_dom_element_t *el)
{
    CpElement *e = cp_slot_of(r, el);

    if (e == NULL) return;
    if (e->match_made && pseudo_element_from(el) == NULL) {
        if (r->restyled_n == r->restyled_cap) {
            r->restyled_cap = r->restyled_cap ? r->restyled_cap * 2 : 32;
            r->restyled = lexbor_realloc(r->restyled, r->restyled_cap * sizeof *r->restyled);
            CHECK(r->restyled != NULL, "css-cascade-pass-oom: the elements to be styled again could not be listed");
        }
        r->restyled[r->restyled_n++] = (lxb_dom_element_t *)el;
    }
    cp_element_restyle(e);
    for (PseudoElement *pe = e->pseudo; pe != NULL; pe = pe->next) cp_tree_restyle(r, lxb_dom_interface_element(&pe->element));
}

void css_cascade_record_restyle(CssCascadeRecord *r, lxb_dom_element_t *el)
{
    lxb_dom_node_t *const root = lxb_dom_interface_node(el);

    for (lxb_dom_node_t *n = root; n != NULL; n = flat_tree_next_in(n, root, false))
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) cp_tree_restyle(r, lxb_dom_interface_element(n));
    css_scope_frames_free(r->scopes);
    r->scopes = NULL;
    r->doc_n = 0;
}

bool css_cascade_record_boxes_written(CssCascadeRecord *r, lxb_dom_element_t *el)
{
    if (r->contained) return false;
    for (el = css_parent_element(el); el != NULL; el = css_parent_element(el)) {
        CpElement *e = cp_slot_of(r, el);

        if (e != NULL) e->subtree_boxes = 0;
    }
    return true;
}

struct CssAuthorSheets *css_cascade_pass_author_at(size_t i)
{
    const CssCascadeRecord *r = cp_held();

    return i < r->author_n ? r->author[i] : NULL;
}

struct CssScopeFrames *css_cascade_pass_scopes(void)
{
    CssCascadeRecord *r = cp_held();
    LayoutJobCommit commit;

    if (r->scopes == NULL) {
        layout_job_commit_begin(&commit, NULL, NULL);
        r->scopes = css_scope_frames_new();
        layout_job_commit_end(&commit);
    }
    return r->scopes;
}

lxb_dom_element_t *css_cascade_pass_let_go(void)
{
    const CssCascadeRecord *r = cp_held();

    return r->restyled_n != 0 ? r->restyled[r->restyled_n - 1] : NULL;
}

void css_cascade_pass_let_go_asked(void)
{
    CssCascadeRecord *r = cp_held();

    DCHECK(r->restyled_n != 0, "a style was asked again that no restyle let go");
    r->restyled_n--;
}

void css_cascade_pass_element_shed(lxb_dom_element_t *el)
{
    CssCascadeRecord *r = cp_held();
    CpElement *e;

    DCHECK(el != NULL, "no element's cascade answers were released");
    if (r->elem_cap == 0) return;
    e = &r->elem[cp_probe(r->elem, r->elem_cap, el)];
    if (e->el != NULL) cp_element_shed(e);
}

bool css_cascade_pass_match_made(const lxb_dom_element_t *el)
{
    const CpElement *slot = cp_slot_of(cp_held(), el);

    return slot != NULL && slot->match_made;
}

bool css_cascade_pass_cascaded_made(const lxb_dom_element_t *el)
{
    const CpElement *slot = cp_slot_of(cp_held(), el);

    return slot != NULL && slot->cascaded_made;
}

void css_cascade_pass_style_price(lxb_dom_element_t *el, uint64_t units)
{
    CpElement *slot = cp_slot(cp_held(), el);

    DCHECK(!slot->matched, "a match was given a second price");
    CHECK(units <= UINT32_MAX, "an element's author match cost more units than its record holds");
    slot->units = (uint32_t)units;
    slot->priced = slot->matched = true;
}

bool css_cascade_pass_style_priced(const lxb_dom_element_t *el)
{
    const CpElement *slot = cp_slot_of(cp_held(), el);

    return slot != NULL && slot->matched;
}

uint64_t css_cascade_pass_style_owed(lxb_dom_element_t *el)
{
    CssCascadeRecord *r = cp_held();
    uint64_t owed = 0;

    for (; el != NULL; el = css_parent_element(el)) {
        CpElement *slot = cp_slot_of(r, el);

        DCHECK(slot != NULL && slot->priced,
               "a path pays for a style computed from one whose match was never closed: an element's match is built after its "
               "ancestors' (css_style_declaration.c's cssd_matches_run)");
        if (slot == NULL || slot->paid) break;
        slot->paid = true;
        owed += slot->units;
        for (uint32_t i = 0; i < slot->sheets_n; i++)
            owed += css_author_sheets_owed(r->author[i == 0 ? slot->sheets_first : slot->sheets_more[i - 1]], true);
    }
    return owed;
}

void css_cascade_pass_style_sheets(lxb_dom_element_t *el, const struct CssAuthorSheets *sheets)
{
    CssCascadeRecord *r = cp_held();
    CpElement *slot = cp_slot(r, el);
    uint32_t at = 0, i;

    while (at < r->author_n && r->author[at] != sheets) at++;
    DCHECK(at < r->author_n, "a match states sheets the record does not hold");
    for (i = 0; i < slot->sheets_n; i++)
        if ((i == 0 ? slot->sheets_first : slot->sheets_more[i - 1]) == at) return;
    if (slot->sheets_n == 0) {
        slot->sheets_first = at;
    } else {
        slot->sheets_more = lexbor_realloc(slot->sheets_more, slot->sheets_n * sizeof *slot->sheets_more);
        CHECK(slot->sheets_more != NULL, "css-cascade-pass-oom: an element's sheet sets could not be recorded");
        slot->sheets_more[slot->sheets_n - 1] = at;
    }
    slot->sheets_n++;
}

bool css_cascade_record_is_held(void) { return layout_job_cascade() != NULL; }

bool css_cascade_pass_animations_apply(void) { return !cp_held()->after_change; }

void css_cascade_input_written(void) { flow_running_cascade_written(); }

bool css_cascade_tree_is_shown(const lxb_dom_node_t *n)
{
    const lxb_dom_node_t *doc;

    DCHECK(n != NULL, "a tree was asked of at no node");
    doc = n->type == LXB_DOM_NODE_TYPE_DOCUMENT ? n : lxb_dom_interface_node(n->owner_document);
    return document_active_realm_of(doc) != NULL && shadow_root_shadow_including_root((lxb_dom_node_t *)n) == doc;
}

void css_cascade_tree_written(const lxb_dom_node_t *n)
{
    const ElementTable none = { 0 };

    if (css_cascade_tree_is_shown(n)) css_cascade_input_written();
    else flow_running_cascade_reach_written(&none, false);
}

void css_cascade_sheets_written(void) { flow_running_sheets_written(); }

/* The assert both state writes make of their caller. */
static void cp_state_write_check(const lxb_dom_node_t *n, const char *file, int line)
{
    DCHECK(n != NULL && n->owner_document != NULL, "a pseudo-class's element state was written on no element");
    DCHECKF(!css_cascade_record_is_held(),
            "%s:%d wrote an element state a pseudo-class matches on while a layout job held css-cascade-5 §4.2 "
            "\"Cascaded Values\"' record, so cascaded values already served were sorted over the other answer. "
            "Layout writes no cascade input: take the write out of the job's activation", file, line);
    (void)file;
    (void)line;
}

void css_cascade_element_state_written_at(const lxb_dom_node_t *n, const char *file, int line)
{
    cp_state_write_check(n, file, line);
    css_cascade_input_written();
    visual_update_document_changed(n->owner_document);
}

void css_cascade_element_reach_written_at(const lxb_dom_node_t *n, const ElementTable *reached, CssPropertyReach reach,
                                          const char *file, int line)
{
    cp_state_write_check(n, file, line);
    flow_running_cascade_reach_written(reached, reach);
    if (reach == CSS_REACH_LAYOUT) visual_update_document_ink_changed(n->owner_document);
    for (size_t i = 0; (reach == CSS_REACH_INK || reach == CSS_REACH_PLANE) && i < reached->cap; i++)
        if (reached->v[i] != NULL) visual_update_element_ink_changed(reached->v[i]);
}

void css_cascade_effect_written(lxb_dom_element_t *el, CssPropertyReach reach)
{
    PseudoElement *pe = pseudo_element_from(el);

    DCHECK(!css_cascade_record_is_held() || !css_cascade_pass_animations_apply(),
           "an animated value was written while a layout job held the styles it is part of");
    flow_running_effect_written(pe != NULL ? pe->originating : el, reach);
}

void css_cascade_effect_shown(lxb_dom_element_t *el, CssPropertyReach reach)
{
    PseudoElement *pe = pseudo_element_from(el);

    if (pe != NULL) el = pe->originating;
    if (reach == CSS_REACH_LAYOUT) visual_update_element_box_changed(el);
    else if (reach != CSS_REACH_NOTHING) visual_update_element_ink_changed(el);
}

struct CssAuthorSheets *css_cascade_pass_author(lxb_dom_node_t *root)
{
    CssCascadeRecord *r = cp_held();
    LayoutJobCommit commit;
    size_t i;

    DCHECK(root != NULL, "an author sheet set was asked for no root");
    for (i = 0; i < r->author_n; i++)
        if (css_author_sheets_root(r->author[i]) == root) return r->author[i];
    layout_job_commit_begin(&commit, NULL, NULL);
    if (r->author_n == r->author_cap) {
        r->author_cap = r->author_cap ? r->author_cap * 2 : 4;
        r->author = lexbor_realloc(r->author, r->author_cap * sizeof *r->author);
        CHECK(r->author != NULL, "css-cascade-pass-oom: the record's author sheet sets could not be grown");
    }
    r->author[r->author_n++] = css_author_sheets_open(root);
    layout_job_commit_end(&commit);
    return r->author[r->author_n - 1];
}

static bool cp_sheets_held(const CssCascadeRecord *r, const struct CssAuthorSheets *sheets);

/* Whether the record holds every sheet set `m` borrows. */
static bool cp_match_held(const CssCascadeRecord *r, const struct CssMatchResult *m)
{
    uint32_t n;
    const CssMatchScope *scopes = css_match_result_scopes(m, &n);

    for (uint32_t i = 0; i < n; i++)
        if (!cp_sheets_held(r, scopes[i].sheets)) return false;
    return true;
}

static bool cp_sheets_held(const CssCascadeRecord *r, const struct CssAuthorSheets *sheets)
{
    size_t i;

    for (i = 0; i < r->author_n; i++)
        if (r->author[i] == sheets) return true;
    return false;
}

bool css_cascade_pass_match_ask(lxb_dom_element_t *el, const struct CssAuthorSheets *sheets,
                                struct CssMatchResult **out)
{
    CpElement *slot = cp_slot(cp_held(), el);

    DCHECK(sheets != NULL && out != NULL, "a match result was asked of the record under no sheet set or with "
                                          "nowhere to put it");
    g_match_asks++;
    *out = NULL;
    if (slot->match == NULL) return false;
    if (!css_match_result_closed(slot->match)) {
        DCHECK(css_match_result_sheets(slot->match) == sheets,
               "the record handed back a parked match result opened under a different sheet set than the one "
               "its root now resolves under — the set it borrows was replaced while the record was held");
        *out = slot->match;
        slot->match = NULL;
        return false;
    }
    /* The record holds one sheet set per root and no tree write moves an element between roots while it is
       held, so the set this result was matched under is the one its root resolves under now. */
    DCHECK(css_match_result_sheets(slot->match) == sheets,
           "the record served an element's match result built under a different sheet set than the one its "
           "root now resolves under — the set a held result borrows was replaced or the element changed roots "
           "while the record was held");
    *out = slot->match;
    g_match_served++;
    return true;
}

void css_cascade_pass_match_hold(struct CssMatchResult *m)
{
    CssCascadeRecord *r = cp_held();
    CpElement *slot;

    DCHECK(m != NULL && css_match_result_closed(m), "a match result was offered to the record as nothing or open");
    DCHECK(cp_match_held(r, m),
           "a match result was offered to the record under a sheet set the record does not hold — its layer "
           "nodes would be freed with that set while the result is served on");
    slot = cp_slot(r, css_match_result_element(m));
    DCHECK(slot->match == NULL, "a second match result was offered for an element the record already holds one "
                                "for — its one caller asks before it builds");
    DCHECK(slot->match_made == thread_work_residency_open(),
           "a match result was closed for an element whose closed result the record had released outside a "
           "residency span, or for an unpaid element inside one; a span re-derives only what the path paid for");
    slot->match = m;
    DCHECK(slot->priced, "a match was held before its build stated its price");
    slot->match_made = true;
    slot->pseudo_styled = css_match_result_pseudo_styled(m);
    g_match_built++;
}

bool css_cascade_pass_pseudo_styled(const lxb_dom_element_t *el, lxb_css_selector_pseudo_element_id_t id)
{
    CpElement *slot = cp_slot(cp_held(), (lxb_dom_element_t *)el);

    DCHECK(slot->match_made && (unsigned)id < 32u,
           "an element's pseudo-element bits were read before its author match closed in this job; read its style "
           "first, which builds the match");
    return (slot->pseudo_styled >> id) & 1u;
}

void css_cascade_pass_match_park(struct CssMatchResult *m)
{
    CssCascadeRecord *r = cp_held();
    CpElement *slot;

    DCHECK(m != NULL && !css_match_result_closed(m), "a match result was parked as nothing or closed");
    DCHECK(cp_match_held(r, m),
           "a match result was parked under a sheet set the record does not hold — its layer nodes would be "
           "freed with that set while the build is parked");
    slot = cp_slot(r, css_match_result_element(m));
    DCHECK(slot->match == NULL, "a match result was parked for an element whose slot holds one — the ask that "
                                "missed handed the parked one back to its builder");
    slot->match = m;
    g_match_parked++;
}

struct CssCascadedStyle *css_cascade_pass_cascaded_ask(lxb_dom_element_t *el)
{
    CpElement *slot = cp_slot(cp_held(), el);

    g_asks++;
    if (slot->cascaded == NULL) return NULL;
    g_served++;
    return slot->cascaded;
}

void css_cascade_pass_cascaded_hold(struct CssCascadedStyle *s)
{
    CpElement *slot;

    DCHECK(s != NULL, "a cascaded style was offered to the record as nothing");
    slot = cp_slot(cp_held(), css_cascaded_style_element(s));
    DCHECK(slot->cascaded == NULL, "a second cascaded style was offered for an element the record already holds "
                                   "one for — its one caller asks before it collects");
    DCHECK(!slot->cascaded_made || thread_work_residency_open(),
           "a cascaded style the record had released was collected again outside a residency span; a shed's "
           "paid style is re-derived in one");
    slot->cascaded = s;
    slot->cascaded_made = true;
    g_resolved++;
}

/* A document and the colour-scheme facts the job derived for it; `held` has bit `which` set for each. */
struct CpDocument {
    const lxb_dom_node_t *doc;
    unsigned              value[2];
    unsigned              held;
};

static struct CpDocument *cp_document(CssCascadeRecord *r, const lxb_dom_node_t *doc, bool add)
{
    LayoutJobCommit commit;
    size_t i;

    for (i = 0; i < r->doc_n; i++)
        if (r->doc[i].doc == doc) return &r->doc[i];
    if (!add) return NULL;
    if (r->doc_n == r->doc_cap) {
        r->doc_cap = r->doc_cap ? 2 * r->doc_cap : 4;
        layout_job_commit_begin(&commit, NULL, NULL);
        r->doc = lexbor_realloc(r->doc, r->doc_cap * sizeof *r->doc);
        layout_job_commit_end(&commit);
        CHECK(r->doc != NULL, "css: OOM growing the cascade record's documents");
    }
    r->doc[r->doc_n].doc = doc;
    r->doc[r->doc_n].held = 0;
    return &r->doc[r->doc_n++];
}

bool css_cascade_pass_color_scheme_ask(const lxb_dom_node_t *doc, unsigned which, unsigned *out)
{
    struct CpDocument *d;

    DCHECK(doc != NULL && which < 2 && out != NULL, "a colour-scheme fact was asked of no document or no fact");
    d = cp_document(cp_held(), doc, false);
    if (d == NULL || !(d->held & (1u << which))) return false;
    *out = d->value[which];
    return true;
}

void css_cascade_pass_color_scheme_hold(const lxb_dom_node_t *doc, unsigned which, unsigned value)
{
    struct CpDocument *d;

    DCHECK(doc != NULL && which < 2, "a colour-scheme fact was held for no document or no fact");
    d = cp_document(cp_held(), doc, true);
    DCHECK(!(d->held & (1u << which)), "a document's colour-scheme fact was derived twice in one job");
    d->value[which] = value;
    d->held |= 1u << which;
}

lxb_dom_element_t *css_cascade_pass_scrollbar_part(lxb_dom_element_t *originating, lxb_css_selector_pseudo_element_id_t id,
                                                   uint32_t state)
{
    CssCascadeRecord *r = cp_held();
    CpElement *slot = cp_slot(r, originating);
    LayoutJobCommit commit;
    PseudoElement *pe;

    for (pe = slot->pseudo; pe != NULL; pe = pe->next)
        if (pe->corresponding == NULL && pe->cell_first == NULL && pe->id == id && pe->scrollbar_state == state)
            return lxb_dom_interface_element(&pe->element);
    layout_job_commit_begin(&commit, NULL, NULL);
    pe = pseudo_element_create(originating, id);
    layout_job_commit_end(&commit);
    pe->scrollbar_state = state;
    pe->next = slot->pseudo;
    slot->pseudo = pe;
    return lxb_dom_interface_element(&pe->element);
}

lxb_dom_element_t *css_cascade_pass_pseudo_element(lxb_dom_element_t *originating, lxb_css_selector_pseudo_element_id_t id)
{
    return css_cascade_pass_scrollbar_part(originating, id, 0);
}

lxb_dom_element_t *css_cascade_pass_instance(lxb_dom_element_t *corresponding, lxb_dom_element_t *parent)
{
    CpElement *slot = cp_slot(cp_held(), corresponding);
    LayoutJobCommit commit;
    PseudoElement *pe;

    for (pe = slot->pseudo; pe != NULL; pe = pe->next)
        if (pe->corresponding != NULL && pe->originating == parent) return lxb_dom_interface_element(&pe->element);
    layout_job_commit_begin(&commit, NULL, NULL);
    pe = pseudo_element_create_instance(corresponding, parent);
    layout_job_commit_end(&commit);
    pe->next = slot->pseudo;
    slot->pseudo = pe;
    return lxb_dom_interface_element(&pe->element);
}

lxb_dom_element_t *css_cascade_pass_anonymous_cell(lxb_dom_element_t *container, lxb_dom_node_t *first, int kind)
{
    CpElement *slot = cp_slot(cp_held(), container);
    LayoutJobCommit commit;
    PseudoElement *pe;

    for (pe = slot->pseudo; pe != NULL; pe = pe->next)
        if (pe->cell_first == first && pe->cell_kind == kind) return lxb_dom_interface_element(&pe->element);
    layout_job_commit_begin(&commit, NULL, NULL);
    pe = pseudo_element_create_anonymous_cell(container, first, kind);
    layout_job_commit_end(&commit);
    pe->next = slot->pseudo;
    slot->pseudo = pe;
    return lxb_dom_interface_element(&pe->element);
}

lxb_dom_element_t *css_cascade_pass_initial_box(lxb_dom_element_t *el)
{
    CssCascadeRecord *r = cp_held();
    CpElement *slot = cp_slot(r, el);
    LayoutJobCommit commit;
    PseudoElement *pe;

    for (pe = slot->pseudo; pe != NULL; pe = pe->next)
        if (pe->cell_first == NULL && pseudo_element_anonymous(lxb_dom_interface_element(&pe->element)) != NULL)
            return lxb_dom_interface_element(&pe->element);
    layout_job_commit_begin(&commit, NULL, NULL);
    pe = pseudo_element_create_anonymous_box(el);
    pe->next = slot->pseudo;
    slot->pseudo = pe;
    slot = cp_slot(r, lxb_dom_interface_element(&pe->element));
    slot->match_made = slot->cascaded_made = slot->priced = slot->paid = true;
    layout_job_commit_end(&commit);
    return lxb_dom_interface_element(&pe->element);
}

lxb_dom_element_t *css_cascade_pass_restyled(lxb_dom_element_t *subject, uint32_t ordinal, const char *const *declared, size_t n)
{
    CssCascadeRecord *r = cp_held();
    CpElement *slot = cp_slot(r, subject);
    LayoutJobCommit commit;
    PseudoElement *pe;
    bool same;
    size_t i;

    DCHECK(slot->match_made, "a subject was restyled before its rules were matched");
    for (pe = slot->pseudo; pe != NULL; pe = pe->next) {
        if (pe->restyled == NULL || pe->ordinal != ordinal) continue;
        same = pe->declared_n == n;
        for (i = 0; same && i < n; i++) same = strcmp(pe->declared[i], declared[i]) == 0;
        if (!same) {
            layout_job_commit_begin(&commit, NULL, NULL);
            pseudo_element_redeclare(pe, declared, n);
            layout_job_commit_end(&commit);
            slot = cp_slot(r, lxb_dom_interface_element(&pe->element));
            cp_element_shed(slot);
            slot->cascaded_made = false;
        }
        return lxb_dom_interface_element(&pe->element);
    }
    layout_job_commit_begin(&commit, NULL, NULL);
    pe = pseudo_element_create_restyled(subject, ordinal);
    pseudo_element_redeclare(pe, declared, n);
    pe->next = slot->pseudo;
    slot->pseudo = pe;
    /* It has `subject`'s match, whose price is `subject`'s. */
    slot = cp_slot(r, lxb_dom_interface_element(&pe->element));
    slot->match_made = slot->priced = slot->paid = true;
    layout_job_commit_end(&commit);
    return lxb_dom_interface_element(&pe->element);
}

PseudoElement *css_cascade_pass_anonymous_cell_known(lxb_dom_element_t *container, const lxb_dom_node_t *member, int kind)
{
    PseudoElement *pe;

    for (pe = cp_slot(cp_held(), container)->pseudo; pe != NULL; pe = pe->next)
        if (pe->cell_first != NULL && ((pe->cell_first == member && pe->cell_kind == kind) ||
                                       (pe->cell_seen == member && pe->cell_seen_kind == kind)))
            return pe;
    return NULL;
}

struct CssComputedStyle *css_cascade_pass_style(lxb_dom_element_t *el)
{
    CssCascadeRecord *r = layout_job_cascade();
    CpElement *slot;

    if (r == NULL) return NULL;
    cp_valid(r);
    slot = cp_slot(r, el);
    layout_cost_look(el, &slot->look);
    if (slot->match_made && !slot->paid) layout_cost_read_style(el);
    if (slot->style == NULL) {
        LayoutJobCommit commit;

        layout_job_commit_begin(&commit, NULL, NULL);
        slot->style = css_computed_style_create(el);
        layout_job_commit_end(&commit);
    }
    return slot->style;
}

bool css_cascade_pass_subtree_boxes_held(lxb_dom_element_t *el, bool *out)
{
    const CpElement *slot = cp_slot(cp_held(), el);

    *out = slot->subtree_boxes == 2;
    return slot->subtree_boxes != 0;
}

void css_cascade_pass_subtree_boxes_hold(lxb_dom_element_t *el, bool has)
{
    cp_slot(cp_held(), el)->subtree_boxes = has ? 2 : 1;
}

bool css_cascade_pass_containing_block_held(lxb_dom_element_t *el, unsigned *which, lxb_dom_element_t **of)
{
    const CpElement *slot = cp_slot(cp_held(), el);

    if (slot->containing == 0) return false;
    *which = slot->containing - 1u;
    *of = slot->containing_of;
    return true;
}

void css_cascade_pass_containing_block_hold(lxb_dom_element_t *el, unsigned which, lxb_dom_element_t *of)
{
    CpElement *slot = cp_slot(cp_held(), el);

    DCHECK(which < UINT8_MAX, "a containing block's case does not fit its record");
    slot->containing = (uint8_t)(which + 1u);
    slot->containing_of = of;
}

bool css_cascade_pass_sticky_held(lxb_dom_element_t *el, bool *out)
{
    const CpElement *slot = cp_slot(cp_held(), el);

    *out = slot->sticky == 2;
    return slot->sticky != 0;
}

void css_cascade_pass_sticky_hold(lxb_dom_element_t *el, bool moved)
{
    cp_slot(cp_held(), el)->sticky = moved ? 2 : 1;
}

bool css_cascade_pass_containers_held(lxb_dom_element_t *el)
{
    return cp_slot(cp_held(), el)->containers_asked == layout_job_sizing_contexts()->current + 1u;
}

void css_cascade_pass_containers_hold(lxb_dom_element_t *el, bool contains)
{
    if (contains) cp_held()->contained = true;
    cp_slot(cp_held(), el)->containers_asked = layout_job_sizing_contexts()->current + 1u;
}

bool css_cascade_pass_extent(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    const CssCascadeRecord *r = cp_held();

    for (size_t i = 0; i < r->extents_n; i++) {
        if (r->extents[i].el != el || r->extents[i].vertical != vertical) continue;
        *out = r->extents[i].px;
        return true;
    }
    return false;
}

void css_cascade_pass_extent_want(lxb_dom_element_t *el, unsigned axes)
{
    CssCascadeRecord *r = cp_held();

    DCHECK(r->after_change && axes != 0, "a container's extent was awaited by a record that computes its own, or on no axis");
    r->extent_wanted = el;
    r->axes_wanted = axes;
}

bool css_cascade_pass_extent_awaited(void) { return cp_held()->extent_wanted != NULL; }

void css_cascade_record_extent_give(CssCascadeRecord *r, bool vertical, CssPx px)
{
    const unsigned axis = vertical ? CONTAINER_AXIS_VERTICAL : CONTAINER_AXIS_HORIZONTAL;

    DCHECK(r->extent_wanted != NULL && (r->axes_wanted & axis) != 0, "a record was given an extent it does not wait for");
    if (r->extents_n == r->extents_cap) {
        r->extents_cap = r->extents_cap ? r->extents_cap * 2 : 4;
        r->extents = lexbor_realloc(r->extents, r->extents_cap * sizeof *r->extents);
        CHECK(r->extents != NULL, "css-cascade-pass-oom: a record's container extents could not be grown");
    }
    r->extents[r->extents_n++] = (CpExtent){ r->extent_wanted, vertical, px };
    r->axes_wanted &= ~axis;
    if (r->axes_wanted == 0) r->extent_wanted = NULL;
}

void css_cascade_pass_census(CssCascadePassCensus *out)
{
    DCHECK(out != NULL, "css-cascade-5 §4.2's cascaded-value census was asked for with nowhere to write it");
    /* Every ask has exactly one outcome — the element's held cascaded style answered it, or its one caller
       collected and resolved one first with no return between the two — so the counts close. */
    DCHECKF(g_asks == g_served + g_resolved,
            "css-cascade-5 §4.2's cascaded-value census does not close: %lld asks against %lld served and "
            "%lld resolved. A gap is an arm that took an answer without saying which outcome it was, and "
            "every share a reader divides out of these rows is over a denominator that is not the population",
            g_asks, g_served, g_resolved);
    DCHECKF(g_match_asks == g_match_served + g_match_built + g_match_parked,
            "the match-result census does not close: %lld asks against %lld served, %lld built and %lld "
            "parked. Every miss builds on and either offers the closed result or parks the open one with no "
            "return between, so a gap is an arm that matched without saying which outcome it was",
            g_match_asks, g_match_served, g_match_built, g_match_parked);
    out->asks_life = g_asks;
    out->served_life = g_served;
    out->resolved_life = g_resolved;
    css_computed_style_census(&out->computed_asks_life, &out->computed_served_life,
                              &out->computed_resolved_life);
}
