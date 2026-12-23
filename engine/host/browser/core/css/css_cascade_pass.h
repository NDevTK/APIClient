/* A layout job's record of the cascade's per-element answers, held for the job's lifetime
 * (core/layout/layout_job.h): the author origin's sheet set per root, and per element its match result
 * (core/css/css_match_result.h), its cascaded values (core/css/css_cascaded_style.h) and its computed values
 * (core/css/css_computed_style.h).
 *
 * Every answer is a function of the element and of inputs the validity argument below fixes, and layout asks
 * for each over and over: css-cascade-5 §7.2 "Inheritance" makes a read of an inherited property read the
 * parent, and css-logical-1 §4 "Flow-Relative Box Model Properties" makes `writing-mode`, `direction` and
 * `text-orientation` a prerequisite of cascading every margin, padding, border and inset. Every ask is made
 * while a step machine's entered job holds a record, which css_computed_style_require_record asserts at each
 * computed value's entry. */

/* Validity. The record holds answers about the document the job's flow sees. Its inputs are asserted not to
 * move while it is held: tree and attribute writes at solver/dom_cow.c's write entries; every CSSOM write that
 * reaches the author origin (rules, declarations, a sheet's `disabled` flag, a sheet list, a MediaList) and
 * the custom element state `:defined` matches on, each at its own write through css_cascade_record_is_held().
 * A driven job rests only inside its own flow's member call, where that flow writes nothing and other flows'
 * writes stay in their deltas; the environment a media query reads is the realm's viewport, fixed per job.
 * Each of those writes raises the running flow's cascade input generation (css_cascade_input_written), which
 * the record stamps with the flow at its first ask and asserts unchanged at every later one, so a flow that
 * ran code between two activations of its job trips there. It does not re-derive an answer at a hit, because
 * that is re-running the cascade it exists to skip. An element's animations and their times, which a record that applies
 * animations reads (core/animation/effect_stack.h), move by page code, by the rendering
 * steps' timeline update and by the style change event's walk, whose own record excludes them; none runs while
 * such a record is held. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_CASCADE_PASS_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_CASCADE_PASS_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/css/selectors/pseudo_const.h>
#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/css/css_property_consumer.h"
#include "core/dom/element_table.h"

/* The record's storage, owned by a layout job. `elem` is a power-of-two table keyed by element, NULL with
   `elem_cap` 0 before the first entry; `release` frees everything it holds and leaves it empty. */
struct CpElement;
struct CpExtent;
struct CssAuthorSheets;
struct CssMatchResult;
struct CssCascadedStyle;
struct CssComputedStyle;
struct CpDocument;
typedef struct {
    struct CssAuthorSheets **author;      /* one per root resolved under, open or sealed, owned */
    size_t                   author_n, author_cap;
    struct CpElement        *elem;        /* one slot per element asked about, owned */
    size_t                   elem_cap, elem_used;
    struct CpDocument       *doc;         /* one slot per document whose colour scheme was asked, owned */
    size_t                   doc_n, doc_cap;
    lxb_dom_element_t      **restyled;    /* the elements whose styles were made and let go by a restyle, to be asked again, owned */
    size_t                   restyled_n, restyled_cap;
    struct CssScopeFrames   *scopes;      /* owned: the `@scope` roots of the element matched last (core/css/css_scope.h) */
    const void              *flow;        /* the running flow at the first ask, and its generation then */
    uint64_t                 writes;
    bool                     stamped;
    /* CSS Transitions Level 1 §3's after-change style: the cascade "excluding any styles from CSS Transitions",
       which the style change event's job resolves; every other record adds each element's effect stack. Kept by
       `release`, which empties the answers and not the mode.
       Named residual. Not covered: the after-change style leaves out CSS animations' values too, which §3 keeps. Blink leaves
       out the element's own alone. Next diff builds: a parent's animated value in what its child inherits here. Absence shows
       as: a child with `transition: color` under a parent whose `color` animates starting no transition. */
    bool                     after_change;
    bool                     contained;   /* a query container's extent was asked, which the styles below it may read */
    /* The query containers' content extents an after-change record reads, on the axes given, and the one it waits for: they are
       the flow's own layout's (core/animation/style_change_event.c gives them), as Blink evaluates a query on the box laid out,
       so no layout is made of the after-change styles. A shed keeps them. */
    struct CpExtent         *extents;     /* owned */
    size_t                   extents_n, extents_cap;
    lxb_dom_element_t       *extent_wanted;   /* NULL for none */
    unsigned                 axes_wanted;     /* CONTAINER_AXIS_HORIZONTAL and _VERTICAL */
} CssCascadeRecord;
/* `el`'s style and those below it were written, and layout reads them: lets go of what the record holds of the box tree above `el`
   (css_cascade_record_restyle lets go of the rest). False where a style may have read an answer of layout's. */
bool css_cascade_record_boxes_written(CssCascadeRecord *r, lxb_dom_element_t *el);
void css_cascade_record_release(CssCascadeRecord *r);

/* Releases the record's completed answers, which RAM pressure sheds (core/layout/layout_job.h's layout_job_shed):
   every closed match result, cascaded style and computed style. The sheet sets stay, which name bodies every flow
   shares, and so does a parked build, so a resting build goes on where it stopped. What was completed stays made: the
   asks below answer such a one as the hit after re-deriving it in a residency span (core/timing/thread_work.h). */
void css_cascade_record_shed(CssCascadeRecord *r);
/* Lets the answers of `el`, of its pseudo-elements and of everything below it in the flat tree go for good, paid or not, and keeps the sheet sets and the pseudo-elements' records, whose addresses layout's answers
   name: the inputs of those matches moved and the sheets did not. `stamped` is let go with the write (layout_job_inputs_moved). */
/* Whether the record holds anything of `el`. */
bool css_cascade_record_names(const CssCascadeRecord *r, const lxb_dom_element_t *el);
void css_cascade_record_restyle(CssCascadeRecord *r, lxb_dom_element_t *el);
/* An element whose style the held record made and a restyle let go, NULL when each was asked again; and that it was. Layout's
   kept answers were computed from its style, so nothing that reads them asks for it (css_style_declaration.h's
   cssom_restyled_ask). */
lxb_dom_element_t *css_cascade_pass_let_go(void);
void css_cascade_pass_let_go_asked(void);
/* The same release of `el`'s answers alone, in the held record, by a job that has no more questions of `el`. The caller
   holds nothing borrowed from them. */
void css_cascade_pass_element_shed(lxb_dom_element_t *el);
/* The held record's `@scope` frames, which a scoped style rule is matched with. BORROWED until the record's release or shed. */
struct CssScopeFrames *css_cascade_pass_scopes(void);

/* Whether the held record closed `el`'s match result, or held `el`'s cascaded style, whatever a shed has released
   since. */
bool css_cascade_pass_match_made(const lxb_dom_element_t *el);
bool css_cascade_pass_cascaded_made(const lxb_dom_element_t *el);

/* What `el`'s style costs (core/layout/layout_cost.h): the units charged while its author match was built, its ancestors'
   styles, whose values it inherits, and the sheets of the trees that style it. `price` states its own when its match is closed, and
   `priced` whether it was since the last restyle: until then the last ones stand, for an answer of layout's the restyle kept. `owed` answers what of it the running path has not paid for, and holds it as paid; a restyle lets that go. */
void css_cascade_pass_style_price(lxb_dom_element_t *el, uint64_t units);
bool css_cascade_pass_style_priced(const lxb_dom_element_t *el);
uint64_t css_cascade_pass_style_owed(lxb_dom_element_t *el);

/* Whether the current job holds a record. Read by the write chokepoints of every cascade input, which
   assert it is not, and by the asks below, which require it. */
bool css_cascade_record_is_held(void);

/* Whether the held record's cascade adds each element's effect stack: every record's but an after-change one's. */
bool css_cascade_pass_animations_apply(void);

/* A cascade input is being written: raises the running flow's generation (solver/flow.h). Called at every
   chokepoint the validity list above names, beside its assert that no record is held. */
void css_cascade_input_written(void);
/* The same of a write of the child list, the data or an attribute of `n`, before it is made. A tree no document shows, one being
   built or a picture's own document, has no style and no box in any record: its write is counted and moves none. */
void css_cascade_tree_written(const lxb_dom_node_t *n);
/* Whether `n` is in a tree a document shows, whose records hold its styles and boxes. What a fragment parse builds is of that
   document and under another until it is inserted. */
bool css_cascade_tree_is_shown(const lxb_dom_node_t *n);
/* The same of a style sheet, one of its rules or media, or a tree's list of sheets: it also gives the running flow another
   state of its sheets (flow_running_sheets), under which core/css/css_author_sheets.h keeps their emission. */
void css_cascade_sheets_written(void);

/* An element state HTML §4.16.3 "Pseudo-classes" matches on (custom element state, popover visibility state,
   is modal, fullscreen flag) is being written on `n`: asserts no record is held (`file`/`line` name the writer),
   raises the running flow's generation, and marks `n`'s document changed for HTML §8.1.7.3's rendering
   opportunity. The tree version does not move for such a write, so this is the only thing that tells. */
void css_cascade_element_state_written_at(const lxb_dom_node_t *n, const char *file, int line);
#define css_cascade_element_state_written(n) css_cascade_element_state_written_at((n), __FILE__, __LINE__)

/* The same of a write on `n`, a state's or an attribute's, that reaches the styles of the `reached` elements and of what is below
   them alone (core/css/pseudo_state_change.h, core/css/attribute_change.h): the running flow keeps every other style, and its
   layout too where `reach` is ink. */
void css_cascade_element_reach_written_at(const lxb_dom_node_t *n, const ElementTable *reached, CssPropertyReach reach,
                                          const char *file, int line);
#define css_cascade_element_reach_written(n, reached, reach) \
    css_cascade_element_reach_written_at((n), (reached), (reach), __FILE__, __LINE__)

/* A value the effect stack (core/animation/effect_stack.h) adds to `el`'s cascade is being written, of a property that reaches
   `reach` (core/css/css_property_consumer.h), and the frame that shows it, where a frame is owed one. A pseudo-element's is its
   originating element's. */
void css_cascade_effect_written(lxb_dom_element_t *el, CssPropertyReach reach);
void css_cascade_effect_shown(lxb_dom_element_t *el, CssPropertyReach reach);

/* The content extent of query container `el` the held record was given, an after-change one: false where it was not. And that
   it waits for it on `axes`, until the record's owner has given it. */
bool css_cascade_pass_extent(lxb_dom_element_t *el, bool vertical, CssPx *out);
void css_cascade_pass_extent_want(lxb_dom_element_t *el, unsigned axes);
bool css_cascade_pass_extent_awaited(void);
void css_cascade_record_extent_give(CssCascadeRecord *r, bool vertical, CssPx px);

/* The author origin's sheet set for `root` (core/css/css_author_sheets.h), borrowed, opened at its first ask: the caller
   builds on one that is not sealed. */
struct CssAuthorSheets *css_cascade_pass_author(lxb_dom_node_t *root);
/* The `i`th set of the record, or NULL past the last. */
struct CssAuthorSheets *css_cascade_pass_author_at(size_t i);

/* The author origin's match result for `el` under `sheets`, the set its root resolves under. `ask` answers
   the held closed result, borrowed, or false; on false `*out` is the open result a resting build parked, now
   the caller's again, or NULL, and the caller builds on and hands the result to `hold` when it is closed or to
   `park` when its drive rests first. A held or parked result borrows a sheet set the record holds. */
bool css_cascade_pass_match_ask(lxb_dom_element_t *el, const struct CssAuthorSheets *sheets,
                                struct CssMatchResult **out);
void css_cascade_pass_match_hold(struct CssMatchResult *m);
/* States that `sheets`, one of the held record's, is among those `el`'s match asked. */
void css_cascade_pass_style_sheets(lxb_dom_element_t *el, const struct CssAuthorSheets *sheets);
void css_cascade_pass_match_park(struct CssMatchResult *m);

/* `el`'s cascaded style, borrowed, or NULL when the record holds none yet; on NULL the caller collects one,
   hands it to `hold` and then resolves it, with no return between. A held style borrows the layer order of
   a sheet set the record holds. */
struct CssCascadedStyle *css_cascade_pass_cascaded_ask(lxb_dom_element_t *el);
void css_cascade_pass_cascaded_hold(struct CssCascadedStyle *s);

/* A document's colour-scheme facts (core/css/css_color_scheme.h), held for the job: `which` 0 is its page color
   scheme, 1 the preferred color scheme. `ask` answers the held value or false; `hold` stores one not yet held. */
bool css_cascade_pass_color_scheme_ask(const lxb_dom_node_t *doc, unsigned which, unsigned *out);
void css_cascade_pass_color_scheme_hold(const lxb_dom_node_t *doc, unsigned which, unsigned value);

/* `originating`'s pseudo-element `id` as a style subject (core/dom/pseudo_element.h): one record per pair, made
   at its first ask and borrowed until the record is released, which a shed does not do. Every answer above
   keyed by it is the pseudo-element's. */
lxb_dom_element_t *css_cascade_pass_pseudo_element(lxb_dom_element_t *originating,
                                                  lxb_css_selector_pseudo_element_id_t id);

/* The part `id` of a scroll bar of `originating` that is in `state` (lxb_selectors_scrollbar_state_t), one record for each state,
   held as those are. */
lxb_dom_element_t *css_cascade_pass_scrollbar_part(lxb_dom_element_t *originating, lxb_css_selector_pseudo_element_id_t id,
                                                   uint32_t state);

/* The instance of `corresponding` under `parent` (core/dom/pseudo_element.h), one record per pair held as those are. */
lxb_dom_element_t *css_cascade_pass_instance(lxb_dom_element_t *corresponding, lxb_dom_element_t *parent);

/* The anonymous cell of `container` whose content opens at the member `first` of kind `kind` (core/dom/pseudo_element.h), one
   record per cell held as those are. */
lxb_dom_element_t *css_cascade_pass_anonymous_cell(lxb_dom_element_t *container, lxb_dom_node_t *first, int kind);
/* The anonymous box of `el` that declares nothing (core/dom/pseudo_element.h), held as those are: its computed value of a
   property that is not inherited is the property's initial value computed (css-cascade-5 §7.1 "Initial Values"), Blink's
   ComputedStyle::GetInitialStyle. No rule is matched for it, so its style is charged to no path. */
lxb_dom_element_t *css_cascade_pass_initial_box(lxb_dom_element_t *el);
/* `subject`'s style with no running animation or transition and the `n` / 2 declarations of `declared` (name, value ...) at the
   animation origin (core/dom/pseudo_element.h's restyled record), as a style subject held as those are, one record per
   `ordinal`. Its answers borrow `subject`'s match, so the caller sheds them (css_cascade_pass_element_shed) when it has read
   them. */
lxb_dom_element_t *css_cascade_pass_restyled(lxb_dom_element_t *subject, uint32_t ordinal, const char *const *declared, size_t n);

/* The held cell of `container` whose first or last found member (core/dom/pseudo_element.h's `cell_seen`) is `member`, or
   NULL. */
struct PseudoElement *css_cascade_pass_anonymous_cell_known(lxb_dom_element_t *container, const lxb_dom_node_t *member, int kind);

/* Whether a rule whose subject names `originating`'s pseudo-element `id`, or `originating` where that is one of its own `id`,
   may apply to it, from its closed author
   match (core/css/css_match_result.h's pseudo_styled bits, which also carry the UA origin's pseudo-element
   rules); its match is closed in this job (asserted). */
bool css_cascade_pass_pseudo_styled(const lxb_dom_element_t *originating, lxb_css_selector_pseudo_element_id_t id);

/* Whether `el`'s and its ancestors' author matches, and the content box of each of them that is a size query
   container, were asked in the job's current sizing context (core/css/container_selector.h's ask, which holds it
   here), so a read of the style of `el`'s child meets no unanswered layout question. */
bool css_cascade_pass_containers_held(lxb_dom_element_t *el);
void css_cascade_pass_containers_hold(lxb_dom_element_t *el, bool contains);

/* Whether boxes are generated anywhere in `el`'s subtree, as core/dom/element_view.h's element_view_subtree_has_boxes
   derived it from the computed `display` of `el` and every ancestor, a drop-down list box and replaced content above it.
   `held` answers false where the record holds none yet. */
bool css_cascade_pass_subtree_boxes_held(lxb_dom_element_t *el, bool *out);
void css_cascade_pass_subtree_boxes_hold(lxb_dom_element_t *el, bool has);

/* The same for CSS 2.1 §10.1's containing block of `el` (core/layout/used_value.c's case and its element, NULL where it has
   none), a function of the styles of the element and its ancestors and of the tree. */
bool css_cascade_pass_containing_block_held(lxb_dom_element_t *el, unsigned *which, lxb_dom_element_t **of);
void css_cascade_pass_containing_block_hold(lxb_dom_element_t *el, unsigned which, lxb_dom_element_t *of);

/* The same for whether `el` generates a sticky box or is moved by one (core/layout/sticky_position.c), a function of the same. */
bool css_cascade_pass_sticky_held(lxb_dom_element_t *el, bool *out);
void css_cascade_pass_sticky_hold(lxb_dom_element_t *el, bool moved);

/* The held computed style record of `el` (core/css/css_computed_style.h), created empty at its first ask and
   borrowed until the record is released; NULL when no record is held. Asking for it is reading `el`'s style
   (core/layout/layout_cost.h's layout_cost_read_style), once its match is closed. */
struct CssComputedStyle *css_cascade_pass_style(lxb_dom_element_t *el);

/* The census, in solver/result.c's vocabulary. Every field is a lifetime counter of this agent and says so
   in its name. `asks_life` counts cascaded values asked for, `served_life` those an element's held cascaded
   style answered and `resolved_life` those that resolved the element's cascaded style first;
   `asks_life == served_life + resolved_life` is asserted. The `computed_*` rows are
   core/css/css_computed_style.h's asks, served and derived, over every shape. The match result's asks, served
   built and parked close the same way and are asserted here; they are not rows yet. */
typedef struct {
    long long asks_life;
    long long served_life;
    long long resolved_life;
    long long computed_asks_life;
    long long computed_served_life;
    long long computed_resolved_life;
} CssCascadePassCensus;
void css_cascade_pass_census(CssCascadePassCensus *out);

#endif /* ENGINE_HOST_BROWSER_CORE_CSS_CSS_CASCADE_PASS_H */
