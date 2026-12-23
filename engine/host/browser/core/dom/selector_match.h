/* Selectors 4 §17.3 "Match a Selector Against an Element", and the compiled selector list it is matched from.
 *
 * ONE PLACE LEXBOR'S SELECTOR ENGINE IS ASKED, so DOM's four §1.3/§4.9 members and CSS 2.1 §6.4 "The cascade"
 * cannot disagree
 * about what a selector means. It exists as its own component for a second reason, which is the one that made
 * it: a selector walk is a STEP MACHINE, and a machine's state is what it holds across a rest point. Neither
 * lexbor object here is that.
 *
 *   - The CSS PARSER is a tokenizer standing at a position, and that is the one lexbor object with no halves to
 *     give a forked arm. It never reaches a rest point because selector_list_compile creates it, uses it and
 *     destroys it inside one uninterruptible call.
 *   - The MATCHING ARENA (lxb_selectors_t) is not state at all: lxb_selectors_match_node ends in
 *     lxb_selectors_clean, which releases the entry and nested pools the match allocated, so nothing about one
 *     match survives into the next. It is the AGENT's, held here, and no machine holds one.
 *
 * What survives a compile is the COMPILED LIST, which nothing writes after it is built — so two forked arms
 * SHARE it by reference (JSStepVisit::shared) rather than each holding a parser to rebuild it from. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_SELECTOR_MATCH_H
#define ENGINE_HOST_BROWSER_CORE_DOM_SELECTOR_MATCH_H
#include <stdbool.h>

#include <lexbor/css/css.h>
#include <lexbor/dom/dom.h>
#include <lexbor/selectors/selectors.h>

#include "quickjs.h"
#include "quickjs-step.h"   /* JSStepVisit: a kept predicate names its values to a machine's consumers */

/* A COMPILED SELECTOR LIST, REFCOUNTED — read-only once built, which is what makes sharing it correct rather
   than a shortcut: the interior pointers a match takes into it stay valid in every arm holding one. */
typedef struct SelectorList {
    int refs;
    lxb_css_selector_list_t *list;
} SelectorList;

/* THE AGENT'S MATCHING ARENA. Eager, beside the other agent-scope DOM inits, because a lazily built one is a
   scratch allocator created inside whichever flow happened to run the first query. */
void selector_match_init(void);
void selector_match_free(void);

/* THE HOST LANGUAGE'S ANSWER TABLE — the pseudo-classes lexbor cannot decide from the tree (`:defined` is HTML
   §4.16.3 "Pseudo-classes" deferring to DOM §4.9 "Interface Element"'s custom element state). It is exposed
   because a second `lxb_selectors_t` anywhere in this engine must answer them IDENTICALLY: this file's own
   contract above is that there is ONE meaning for a selector, and an arena built without this table does not
   give a different answer, it calls through a NULL. Borrowed, static, valid for the process. */
const lxb_selectors_host_cb_t *selector_match_host_cb(void);

/* Selectors 4 §17.1 "Parse A Selector". NULL is the spec's `failure`, which every caller turns into a
   SyntaxError. The returned record is owned by the caller at one reference. */
SelectorList *selector_list_compile(const char *sel);
/* css-conditional-4 §2's support of a selector, `sel` being one <complex-selector>: it parses with nothing unknown or invalid
   in it, an item a forgiving list would leave out included, and names no unknown `-webkit-` pseudo-element. */
bool selector_supported(const char *sel);
/* JSStepVisit::shared's destroy — the signature is that hook's, which is why it takes a JSContext it has no
   use for and a void *. */
void selector_list_destroy(JSContext *ctx, void *p);

/* THE THIRD ANSWER, AND THE QUESTION IT IS ABOUT — Kleene's UNKNOWN carried out of a match together with the
 * §6 PREDICATE that caused it, because a caller that can KEEP the arm has to name what it is keeping.
 *
 * `undetermined` IS THE ANSWER AND EVERYTHING ELSE IS THE QUESTION. Selectors 4 §6 is two-valued, so a test
 * decided from an attribute whose value the host declines to state has no answer a `bool` can hold; the
 * matcher already carries that outward (`lxb_selectors_t::unknown`) and this is where a caller reads it. When
 * it is false every other field is zero and means nothing.
 *
 * `over` is the unknown value the test was decided from and is `step_fork_run`'s `over`. It is borrowed from
 * the attribute's concolic value and is valid until the NEXT match, so a caller that keeps it across a rest point
 * keeps the record as a SelectorPred, which owns it.
 *
 * THE PREDICATE IS THE OTHER HALF OF THE CONSTRAINT KEY AND NOT A DIAGNOSTIC. §Solver-half keys a fork on "the
 * PREDICATE's own identity — operator and both operands", so `[att=dark]` and `[att=light]` over ONE
 * undetermined value are TWO questions: a key composed from anything coarser answers one arm for both and
 * leaves the flow standing on two constraints saying the attribute is two different strings. `attr`, `op`,
 * `operand` and `insensitive` are that key's fields, digested by one speller in selector_match.c.
 *
 * `attr` and `operand` are borrowed spans, like `over`: the attribute's interned local name and the compiled
 * list's operand, valid while that document and that list are, and a keeper copies them (SelectorPred).
 *
 * `forkable` is the record's statement that the value has an identity (`concolic_ident_c`), which is the other
 * half of the constraint key and what the supply recognises a decided predicate's value by, and that the TRUE
 * arm is realisable by handing the matcher the operand's own bytes, which satisfy every §6.1/§6.2 operator and
 * §6.6/§6.7's synthesised ones except §6.1's `~=` with whitespace in its operand ("If "val" contains
 * whitespace, it will never represent anything"). A record that is undetermined and not forkable keeps the
 * abort.
 *
 * `declines` IS HOW MANY ASKS DECLINED and the recorded predicate is the FIRST of them — see the residual at
 * `host_attr_value_read`. */
typedef struct {
    bool                     undetermined;
    bool                     forkable;
    JSValue                  over;
    unsigned                 declines;
    lxb_css_selector_match_t op;
    bool                     insensitive;
    const lxb_char_t        *attr;
    size_t                   attr_len;
    const lxb_char_t        *operand;
    size_t                   operand_len;
} SelectorUndet;

/* The constraint key's width: "Selectors 4 §17.3 over " and the SHA-256 of the predicate's four fields in hex. */
#define SELECTOR_PRED_KEY_MAX (sizeof "Selectors 4 §17.3 over " + 64)

/* A predicate a machine keeps across a rest and a fork: owned copies of the record's value and two strings,
   reached by the machine's visit (selector_pred_visit) so a fork's arm and a snapshot carry them, and the key
   spelled once at the keep. `held` is false and every value undefined when nothing is kept. */
typedef struct {
    bool                     held;
    JSValue                  over, attr, operand;
    lxb_css_selector_match_t op;
    bool                     insensitive;
    char                     key[SELECTOR_PRED_KEY_MAX];   /* step_fork_run's `op` */
} SelectorPred;

/* An empty keeper; the keep (asserting it is empty, and that `u` is an undetermined forkable record) and the
   release that empties it again; and the visit that names its three values to the machine's consumers. */
void selector_pred_init(SelectorPred *p);
void selector_pred_keep(JSContext *ctx, SelectorPred *p, const SelectorUndet *u);
void selector_pred_release(JSContext *ctx, SelectorPred *p);
void selector_pred_visit(JSContext *ctx, SelectorPred *p, JSStepVisit *v);

/* Is `u` the §6 test `p` keeps? The four key fields compared by their bytes, not by the key spelled from them.
   The matcher's own supply and the machine that forked both ask it, so they cannot disagree about a predicate.
   The value is deliberately not in here: it is the other half of the key, compared by the solver. */
bool selector_pred_same(JSContext *ctx, const SelectorPred *p, const SelectorUndet *u);

/* What an answered predicate establishes about the value it tests, filed in the running flow's constraint
   (solver/concolic.h): a holding `=` determines the attribute's string under the value's identity
   (concolic_pin_tostring) and every later test of it, under any operator and in any consumer, runs on those
   bytes; a failing `=` excludes its operand (concolic_exclude) and determines nothing. Asserts `u` is a
   kept record. Called once per arm a consumer takes, the replayed answer included, which both writes allow. */
void selector_pred_settle(JSContext *ctx, const SelectorPred *p, bool holds);

/* Selectors 4 §17.3 — does `node` match `list`? `out_spec` receives the highest specificity that matched (a
   list matches through whichever of its selectors did, and CSS 2.1 §6.4's cascade weighs that one), or is
   NULL for a caller that only asks. A non-element never matches. `scope` is Selectors 4 §8.4's scoping root
   (DOM §1.3 scope-match passes the node a query runs on, §4.9 matches and closest the element), or NULL where
   the match has none, as the cascade's does.
   `out_undet` is the caller's declaration that it can carry Kleene's third value; a caller that passes NULL, or
   whose answer is undetermined in a shape no fork can realise (`SelectorUndet::forkable`), aborts in dev.
   document.c's walk is a step machine and forks itself; the cascade's resting build hands the record to its
   layout job, whose step machine forks (layout_job_decline); the cascade's build with no resting drive has no
   resume point and passes NULL.
   A predicate a fork already answered in the running flow is not asked again: the value seam reads the settled
   completion from the flow's constraint (solver_outcome_settled under the predicate's key), so a park, a
   resume and a consumer with no resume point all see the flow's answer. */
bool selector_match_node(lxb_dom_node_t *node, const lxb_dom_node_t *scope, const lxb_css_selector_list_t *list,
                         lxb_css_selector_specificity_t *out_spec, SelectorUndet *out_undet);

/* The tree a sheet's selectors are put to an element in, where that is not the element's own.
   `tree_root`: `node` stands for its instance in a use element's shadow tree whose root copies `tree_root`, an inclusive
   ancestor of `node` (SVG 2 §5.5.1), and no combinator reaches above or beside it, as Chrome 159 has it.
   `as_host`: `node` is the shadow host of the tree, featureless there but for :host, :host() and :host-context()
   (css-shadow-1 §3.2.2).
   `slotted`: `node` is a slot of the tree, and the element asked about is this one, which ::slotted() of it stands for
   (css-shadow-1 §3.2.4).
   `part`: `node` is a shadow host of the tree, and the element asked about is this one, inside it, which ::part() of the
   host names by one of `part_names`, a white-space-separated list (css-shadow-parts-1 §3.1). At most one is given.
   Named residual. Not covered: a structural pseudo-class of an instance's root itself, which reads its siblings in the
   document. Next diff: those tests asked of the tree's root. Absence shows as `:first-child` missing on a referenced element
   that is not one. */
typedef struct {
    const lxb_dom_node_t *tree_root;
    bool                  as_host;
    lxb_dom_node_t       *slotted;
    lxb_dom_node_t       *part;
    const char           *part_names;
} SelectorTree;
bool selector_match_in(lxb_dom_node_t *node, const SelectorTree *in, const lxb_css_selector_list_t *list,
                       lxb_css_selector_pseudo_element_id_t pseudo, lxb_css_selector_specificity_t *out_spec,
                       SelectorUndet *out_undet);

/* The pseudo-classes that hold of the scroll bar part the matches up to the next call are for (lxb_selectors_scrollbar_state_t), 0
   for any other subject. */
void selector_match_scrollbar_state(uint32_t state);

/* The bytes a class or id selector is compared with on `attr`: false where the running flow has not determined them, so a
   match against them can be undetermined. `*v` is borrowed until the flow's constraint next changes. */
bool selector_attr_value(const lxb_dom_attr_t *attr, const lxb_char_t **v, size_t *n);

/* Whether the element-state pseudo-class `id` (`:focus-visible`, `:checked`, ...) matches element `node`: the
   predicate a selector's compound asks, for a reader that asks it without a selector (a UA rule written in C). */
bool selector_match_element_state(const lxb_dom_node_t *node, lxb_css_selector_pseudo_class_id_t id);

/* The same question for `node`'s pseudo-element `pseudo` (Selectors 4 §3.6.1): only the selectors whose subject
   compound names `pseudo` match, with `node` as their originating element. `pseudo` _UNDEF is
   selector_match_node. */
bool selector_match_pseudo_element(lxb_dom_node_t *node, const lxb_dom_node_t *scope,
                                   const lxb_css_selector_list_t *list, lxb_css_selector_pseudo_element_id_t pseudo,
                                   lxb_css_selector_specificity_t *out_spec, SelectorUndet *out_undet);

#endif
