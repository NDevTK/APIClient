/*
 * Copyright (C) 2021-2025 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */


#ifndef LEXBOR_SELECTORS_H
#define LEXBOR_SELECTORS_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/selectors/base.h"
#include "lexbor/dom/dom.h"
#include "lexbor/css/selectors/selectors.h"
#include "lexbor/core/array_obj.h"
#include "lexbor/core/dobject.h"


typedef enum {
    LXB_SELECTORS_OPT_DEFAULT = 0x00,

    /*
     * Includes the passed (root) node in the search.
     *
     * By default, the root node does not participate in selector searches,
     * only its children.
     *
     * This behavior is logical, if you have found a node and then you want to
     * search for other nodes in it, you don't need to check it again.
     *
     * But there are cases when it is necessary for root node to participate
     * in the search.  That's what this option is for.
     */
    LXB_SELECTORS_OPT_MATCH_ROOT = 1 << 1,

    /*
     * Stop searching after the first match with any of the selectors
     * in the list.
     *
     * By default, the callback will be triggered for each selector list.
     * That is, if your node matches different selector lists, it will be
     * returned multiple times in the callback.
     *
     * For example:
     *    HTML: <div id="ok"><span>test</span></div>
     *    Selectors: div, div[id="ok"], div:has(:not(a))
     *
     * The default behavior will cause three callbacks with the same node (div).
     * Because it will be found by every selector in the list.
     *
     * This option allows you to end the element check after the first match on
     * any of the selectors.  That is, the callback will be called only once
     * for example above.  This way we get rid of duplicates in the search.
     */
    LXB_SELECTORS_OPT_MATCH_FIRST = 1 << 2
}
lxb_selectors_opt_t;

typedef struct lxb_selectors lxb_selectors_t;
typedef struct lxb_selectors_entry lxb_selectors_entry_t;
typedef struct lxb_selectors_nested lxb_selectors_nested_t;

typedef lxb_status_t
(*lxb_selectors_cb_f)(lxb_dom_node_t *node,
                      lxb_css_selector_specificity_t spec, void *ctx);

typedef lxb_selectors_entry_t *
(*lxb_selectors_state_cb_f)(lxb_selectors_t *selectors,
                            lxb_selectors_entry_t *entry);

/*
 * WHAT THE HOST HAS TO SAY ABOUT AN ATTRIBUTE'S VALUE, and there are THREE answers because there are three
 * states an embedder can be in. This used to be a bool, and the two answers it could carry -- "the value is
 * THESE bytes" and "I have nothing to add" -- are unchanged and keep their old meanings; what a bool could
 * not say is that the host KNOWS the tree's bytes do not state the value and cannot supply the ones that do.
 * A host with that to say had to pick one of the other two, and both are wrong in the same direction: every
 * operator below is then decided against a placeholder that no operand can equal, so BOTH arms of the test
 * answer false and nothing anywhere says a question was asked.
 */
typedef enum {
    /* "I have nothing to add" -- compare the bytes the tree holds. The old `false`, unchanged, and what
       every embedder that installs no table gets. */
    LXB_SELECTORS_VALUE_TREE         = 0,

    /* "the value is THESE bytes" -- `*out` is filled and is what the comparison reads. The old `true`. */
    LXB_SELECTORS_VALUE_HOST         = 1,

    /* "I cannot state this value" -- there is no byte string this comparison may be decided against, so the
       test has no two-valued answer and the match's answer is UNKNOWN. See lxb_selectors_nested_t::unknown
       for what the matcher then does with it. */
    LXB_SELECTORS_VALUE_UNDETERMINED = 2
}
lxb_selectors_value_t;

/*
 * THE HOST LANGUAGE'S SEAM. A pseudo-class whose answer is NOT a fact about the tree cannot be decided here:
 * Selectors Level 5 §7 "Exposing custom state: the :state() pseudo-class" says outright that "The exact
 * matching behavior of :state() pseudo-class is defined by the host language", and HTML §4.16.3
 * "Pseudo-classes" defines `:defined` by deferring to DOM §4.9 "Interface Element"'s custom element state --
 * which is state the embedder keeps, not a shape this tree has.
 *
 * So those arms ASK, as tree construction asks its embedder (lexbor/html/tree.h's lxb_html_tree_*). An
 * embedder that compiles such a selector and installs no table is a NULL call and not a wrong answer, which is
 * the point: a default of `false` would report every element as un-defined and nothing would say so.
 */
/*
 * WHICH TEST THE VALUE IS ABOUT -- the OPERATOR and the OPERAND, handed to the host beside the attribute.
 *
 * WHY THE ATTRIBUTE IS NOT ENOUGH, AND IT IS NOT A DIAGNOSTIC CONVENIENCE. A host that declines to state a
 * value is reporting that this match has no two-valued answer, and a host that wants to EXPLORE both answers
 * has to name the question it is exploring. `[att=dark]` and `[att=light]` are TWO questions over ONE value,
 * and an embedder that can see only the attribute cannot tell them apart -- so it would file one question,
 * answer it once, and then stand on two arms saying the attribute is both. The operand is what separates
 * them and the operator is what makes `[att=dark]` and `[att^=dark]` two more.
 *
 * `operand` IS NEVER NULL HERE. §6.1's `[att]` reads no value and never asks, so every ask has an operand --
 * see attr_value_read for the three shapes that ask and the ones that are decided by the operand alone.
 *
 * §6.6 "Class selectors" AND §6.7 "ID selectors" SYNTHESISE THEIRS, which is a statement about those two
 * sections rather than an approximation: §6.6 defines `.x` as "equivalent to the ~= notation applied to the
 * local class attribute (i.e. [class~=identifier])", so its operator IS `~=` and its operand IS the
 * identifier; §6.7's is an equality on `id`. Neither carries a §6.3 modifier, so `insensitive` is false for
 * both and the case rule each applies is its own.
 *
 * WHAT IS NOT COVERED: a compound asks once per simple selector that reads a value, so a host collecting
 * these sees N predicates for `[a=x][b=y]` and the CONCLUSION carried on lxb_selectors_nested_t::unknown is
 * one bit for the whole scope -- nothing here says which of the N reached it, and a scope that short-circuits
 * abandons at the first. What the next diff builds: the undetermined predicate recorded ON the scope beside
 * that bit, so the conclusion names its own cause rather than the host keeping the last ask it was handed.
 * HOW ITS ABSENCE WOULD SHOW, as an observation: a host that reports the predicate it last declined on names
 * a test the matcher had already abandoned, for a selector whose undetermined member is a later one.
 */
typedef struct {
    /* WHICH §6.1/§6.2 OPERATOR, or §6.6/§6.7's synthesised one. A closed enumeration, so a host switching
       over it needs no default arm that means "some operator I have not heard of". */
    lxb_css_selector_match_t  match;
    /* THE SELECTOR'S OWN OPERAND, BORROWED for the duration of the call -- it points into the compiled
       selector, which nothing writes after it is built. */
    const lexbor_str_t       *operand;
    /* §6.3 "Case-sensitivity"'s `i`. It belongs to the PREDICATE and not to the value, because it changes
       which values satisfy the test and therefore which question is being asked. */
    bool                      insensitive;
}
lxb_selectors_predicate_t;

typedef struct {
    /* Does `node` match pseudo-class `id`, one of HTML §4.16.3 "Pseudo-classes"' element states: `:defined`
       (DOM §4.9: "An element whose custom element state is "uncustomized" or "custom" is said to be defined"),
       `:popover-open`, `:modal` and `:open`. */
    bool (*element_state)(const lxb_dom_node_t *node, lxb_css_selector_pseudo_class_id_t id, void *ctx);

    /*
     * THE HOST IS ABOUT TO HAVE A MATCH DECIDED FROM THIS ATTRIBUTE'S VALUE BYTES, and this is its one chance
     * to say that those bytes do not STATE the value. Selectors §6 "Attribute selectors" is two-valued -- "an
     * attribute selector must be considered to match an element if that element has an attribute that matches
     * the attribute represented by the attribute selector" -- so a matcher has no third answer to give, and a
     * host whose attribute value is a stand-in for something it does not know would otherwise have BOTH arms
     * decided against it in silence. It is the same seam `defined` is, asked for a VALUE instead of for a
     * state: the byte comparison below cannot tell a real value from a placeholder, and the embedder can.
     *
     * It is CALLED ONLY WHERE THE ANSWER DEPENDS ON THE VALUE. §6.1 "Attribute presence and value selectors"
     * gives `[att]` as "Represents an element with the att attribute, whatever the value of the attribute" --
     * no value is read -- and its `~=` is decided by the operand alone where that operand is empty ("Also if
     * "val" is the empty string, it will never represent anything"), as are §6.2 "Substring matching
     * attribute selectors"' three ("If "val" is the empty string then the selector does not represent
     * anything"). None of those asks. §6.6 "Class selectors" and §6.7 "ID selectors" DO read a value and do
     * ask, because `.x` and `#x` are attribute value tests that happen to have their own syntax -- §6.6 says
     * so outright for the first ("it is equivalent to the ~= notation applied to the local class attribute").
     *
     * IT ANSWERS, AND THE ANSWER IS BYTES OR THE STATEMENT THAT THERE ARE NONE. This used to be VOID, on the
     * reasoning that "there is nothing for the matcher to do with a refusal" -- true of a host that can only
     * REFUSE, and that is not the only thing a host has to say. A host whose attribute value is a stand-in may
     * have SINCE ESTABLISHED what it stands for, and then the honest value of the attribute for this match is
     * those bytes and not what the tree holds; every operator below is then decided by the matcher's own
     * comparison, on a real string, exactly as it would have been had the bytes been there all along. And a
     * host that has established NOTHING has a third thing to say, which is lxb_selectors_value_t's whole
     * subject: see it for what each of the three answers means.
     *
     * `*out` IS BORROWED FOR THE DURATION OF THE MATCH and the matcher neither frees nor writes it, and it is
     * read ONLY for LXB_SELECTORS_VALUE_HOST. `attr` is the attribute the comparison is about and `node` its
     * element.
     */
    lxb_selectors_value_t (*attr_value_read)(const lxb_dom_node_t *node, const lxb_dom_attr_t *attr,
                                             const lxb_selectors_predicate_t *pred, lexbor_str_t *out,
                                             void *ctx);

    /* `:lang(arg)` or `:dir(arg)`, as `id` says: Selectors 4 7.1 and 7.2 leave an element's language and directionality to its
       document language. */
    bool (*element_text)(const lxb_dom_node_t *node, lxb_css_selector_pseudo_class_function_id_t id,
                         const lexbor_str_t *arg, void *ctx);

    /* The shadow host of `root`, a node that is no element and has no parent, or NULL where it is no shadow root. */
    lxb_dom_node_t *(*shadow_host)(const lxb_dom_node_t *root, void *ctx);
}
lxb_selectors_host_cb_t;

struct lxb_selectors_entry {
    uintptr_t                     id;
    lxb_css_selector_combinator_t combinator;
    const lxb_css_selector_t      *selector;
    lxb_dom_node_t                *node;
    lxb_selectors_entry_t         *next;
    lxb_selectors_entry_t         *prev;
    lxb_selectors_entry_t         *following;
    lxb_selectors_nested_t        *nested;
};

struct lxb_selectors_nested {
    lxb_selectors_entry_t    *entry;
    lxb_selectors_state_cb_f return_state;

    lxb_selectors_cb_f       cb;
    void                     *ctx;

    lxb_dom_node_t           *root;
    lxb_selectors_nested_t   *parent;
    lxb_selectors_entry_t    *first;
    lxb_selectors_entry_t    *top;

    size_t                   index;

    bool                     forward;

    /* The scope's selector is matched in its elements' own trees: a shadow host has its features here (css-shadow-1 3.2.3,
       the arguments of :host(), :host-context() and ::slotted()). */
    bool                     plain;

    /* Where the scope's first compound is matched when that is not at the node its pseudo stands at, until it begins. */
    lxb_dom_node_t           *start;

    /*
     * AN UNDETERMINED VALUE WAS READ WHILE THIS SCOPE WAS BEING EVALUATED -- Kleene's third value, carried as
     * a sticky flag rather than as a third return type, because THE STATE MACHINE ALREADY COMPUTES AND AND OR
     * AS CONTROL FLOW and a third value every caller collapsed the same way would be a type nobody branches
     * on. A compound is an AND and stops at a definite false; a selector list, a `:is()` and a combinator's
     * candidate walk are ORs and stop at a definite true. Both already keep going exactly as three-valued
     * evaluation requires. What an undetermined read adds is this bit.
     *
     * AN UNDETERMINED READ BEHAVES AS NO-MATCH IN CONTROL FLOW AND SETS THIS. The flag is then read on ONE
     * path -- where the machine concludes NOT MATCHED -- and it is what makes that conclusion UNKNOWN instead
     * of FALSE. A definite TRUE never consults it, which is Kleene's OR: a match found along a path of
     * definite answers is a match whatever some other candidate could not answer.
     *
     * SO THE ANSWER IS NEVER WRONG AND IS SOMETIMES COARSE. It can never report TRUE where the truth is not
     * true: a true comes only from a path of definite answers reaching the callback. It can never report
     * FALSE where an undetermined value was touched: that is exactly what this bit prevents. It CAN report
     * UNKNOWN where a definite answer was available -- see the residual at lxb_selectors_host_attr_value --
     * and reporting unknown where the truth is decided keeps an arm that could have been dropped, which is
     * the safe direction and the only one a solver may take.
     *
     * `:not()` IS THE ONE PLACE A CARELESS RULE INVERTS IT, and it is one line: Kleene's NOT maps unknown to
     * unknown, so a `:not()` whose inner scope concluded NOT MATCHED **with this bit set** is UNKNOWN and must
     * not become true. lxb_selectors_state_after_not is where that is spelled. A `:not()` that took the bit
     * for a false would answer TRUE for a test it never decided -- the matcher PICKING an arm rather than
     * declining to answer, which is the whole thing this bit exists to make impossible.
     *
     * ONE BIT PER SCOPE, and nested scopes do not share it: an undetermined read inside a `:not()` belongs to
     * the `:not()`'s own answer and reaches the outer scope only through that answer. lxb_selectors_nested_make
     * clears it for every entry into a scope, because the nested record is REUSED across matches.
     */
    bool                     unknown;
};

/* What the pseudo-classes of a part of a scroll bar tell of it. */
typedef enum {
    LXB_SELECTORS_SCROLLBAR_HORIZONTAL     = 1 << 0,
    LXB_SELECTORS_SCROLLBAR_VERTICAL       = 1 << 1,
    LXB_SELECTORS_SCROLLBAR_DECREMENT      = 1 << 2,
    LXB_SELECTORS_SCROLLBAR_INCREMENT      = 1 << 3,
    LXB_SELECTORS_SCROLLBAR_START          = 1 << 4,
    LXB_SELECTORS_SCROLLBAR_END            = 1 << 5,
    LXB_SELECTORS_SCROLLBAR_SINGLE_BUTTON  = 1 << 6,
    LXB_SELECTORS_SCROLLBAR_CORNER_PRESENT = 1 << 7,
    LXB_SELECTORS_SCROLLBAR_ENABLED        = 1 << 8,
    LXB_SELECTORS_SCROLLBAR_DISABLED       = 1 << 9,
    LXB_SELECTORS_SCROLLBAR_HOVER          = 1 << 10,
    LXB_SELECTORS_SCROLLBAR_ACTIVE         = 1 << 11
}
lxb_selectors_scrollbar_state_t;

struct lxb_selectors {
    lxb_selectors_state_cb_f state;
    lexbor_dobject_t         *objs;
    lexbor_dobject_t         *nested;

    lxb_selectors_nested_t   *current;

    /* NULL until lxb_selectors_host_cb_set -- lxb_selectors_create calloc()s, so an embedder that never sets
       one gets NULL rather than a stale table. */
    const lxb_selectors_host_cb_t *host;
    void                     *host_ctx;

    /* The element a combinator does not step out of, to its parent or its siblings, where the match is in a tree that is a
       copy of a part of the document (SVG 2 5.5.1 The use-element shadow tree); NULL for a match in the document. */
    const lxb_dom_node_t     *tree_root;

    /* css-shadow-1 3.2.2: the host of the shadow tree matched in, which stands in it for its shadow root and is
       featureless: set by a caller whose subject it is, and by the step a combinator takes to it; NULL before that. */
    const lxb_dom_node_t     *shadow_host;

    /* The element a ::slotted() is asked about, whose slot is the node matched; NULL for every other match. */
    lxb_dom_node_t           *slotted;

    /* The element a ::part() is asked about, the host the subject compound names it through, which is the node matched, and
       the names it is exposed under in the host's tree, between white space; NULL for every other match. */
    lxb_dom_node_t           *part;
    const lxb_dom_node_t     *part_host;
    const lxb_char_t         *part_names;

    lxb_selectors_opt_t      options;
    lxb_status_t             status;

    /*
     * THE ANSWER THE CALLER CAME FOR THAT THE CALLBACK CANNOT CARRY. lxb_selectors_find and
     * lxb_selectors_match_node report a match by CALLING BACK, so "matched" has a channel and "did not match"
     * is its absence -- and a third answer has neither. This is that channel: true after the call means at
     * least one node's answer in it was UNDETERMINED rather than false, which for lxb_selectors_match_node's
     * one node is exactly that node's answer.
     *
     * IT IS SET AT ENTRY, NOT BY lxb_selectors_clean, because clean runs BEFORE the call returns and a field
     * the caller is about to read may not be cleared under it. Each of find/match_node clears it itself.
     *
     * AN EMBEDDER THAT DOES NOT READ IT GETS THE FALSE ARM OF EVERY UNDETERMINED TEST, silently. That is the
     * old behaviour and is why the seam's own host answers `false` rather than aborting: a matcher cannot make
     * its embedder ask. NAMED RESIDUAL -- WHAT IS NOT COVERED: an arena whose owner never reads this field
     * decides an undetermined test against the tree's placeholder bytes and says nothing. WHAT THE NEXT DIFF
     * BUILDS: the embedder-side read at every arena this engine creates, which is a fact about the embedder
     * and not about this file. HOW ITS ABSENCE WOULD SHOW: a selector answered false for an element whose
     * attribute the host had declined to state, in a walk whose owner never looked here.
     */
    bool                     unknown;

    /* Selectors 4 §8.4's scoping root for the match in progress, NULL when the match has none. Set at the
       entry of lxb_selectors_find and lxb_selectors_match_node and read by `:scope` and by the combinator
       walks, which reach a scoping root that is not an element (a virtual scoping root) only through it. */
    const lxb_dom_node_t     *scope;

    /* The pseudo-element whose style the match asks for, or _UNDEF for the element's own: Blink's
       SelectorCheckingContext::pseudo_id. A complex selector matches a request for P exactly when its subject
       compound names P and the rest of it matches the originating element (Selectors 4 §3.6.1). Set at the
       entry of lxb_selectors_find (to _UNDEF) and of lxb_selectors_match_pseudo_element. */
    lxb_css_selector_pseudo_element_id_t pseudo_element;

    /* Where that is a part of a scroll bar, the lxb_selectors_scrollbar_state_t it has: the pseudo-classes after it in its
       compound are asked of this and of no element, as Blink's SelectorChecker::CheckScrollbarPseudoClass does. Set by the
       caller of lxb_selectors_match_pseudo_element. */
    uint32_t                 scrollbar_state;
};


/*
 * Create lxb_selectors_t object.
 *
 * @return lxb_selectors_t * if successful, otherwise NULL.
 */
LXB_API lxb_selectors_t *
lxb_selectors_create(void);

/*
 * Initialization of lxb_selectors_t object.
 *
 * Caches are initialized in this function.
 *
 * @param[in] lxb_selectors_t *
 *
 * @return LXB_STATUS_OK if successful, otherwise an error status value.
 */
LXB_API lxb_status_t
lxb_selectors_init(lxb_selectors_t *selectors);

/*
 * Clears the object. Returns object to states as after initialization.
 *
 * After each call to lxb_selectors_find() and lxb_selectors_find_for_node(),
 * the lxb_selectors_t object is cleared. That is, you don't need to call this
 * function every time after searching by a selector.
 *
 * @param[in] lxb_selectors_t *
 */
LXB_API void
lxb_selectors_clean(lxb_selectors_t *selectors);

/*
 * Destroy lxb_selectors_t object.
 *
 * Destroying all caches.
 *
 * @param[in] lxb_selectors_t *. Can be NULL.
 * @param[in] if false: only destroys internal caches.
 * if true: destroys the lxb_selectors_t object and all internal caches.
 *
 * @return lxb_selectors_t * if self_destroy = false, otherwise NULL.
 */
LXB_API lxb_selectors_t *
lxb_selectors_destroy(lxb_selectors_t *selectors, bool self_destroy);

/*
 * Search for nodes by selector list.
 *
 * Default Behavior:
 *    1. The root node does not participate in the search, only its child nodes.
 *    2. If a node matches multiple selector lists, a callback with that node
 *       will be called on each list.
 *       For example:
 *           HTML: <div id="ok"><span></span></div>
 *           Selectors: div, div[id="ok"], div:has(:not(a))
 *       For each selector list, a callback with a "div" node will be called.
 *
 * To change the search behavior, see lxb_selectors_opt_set().
 *
 * @param[in] lxb_selectors_t *.
 * @param[in] lxb_dom_node_t *.  The node from which the search will begin.
 * @param[in] const lxb_css_selector_list_t *.  Selectors List.
 * @param[in] lxb_selectors_cb_f.  Callback for a found node.
 * @param[in] void *.  Context for the callback.
 * if true: destroys the lxb_selectors_t object and all internal caches.
 *
 * @return LXB_STATUS_OK if successful, otherwise an error status value.
 */
LXB_API lxb_status_t
lxb_selectors_find(lxb_selectors_t *selectors, lxb_dom_node_t *root,
                   const lxb_css_selector_list_t *list,
                   lxb_selectors_cb_f cb, void *ctx);

/*
 * Match a node to a Selectors List.
 *
 * In other words, the function checks which selector lists will find the
 * specified node.
 *
 * Default Behavior:
 *    1. If a node matches multiple selector lists, a callback with that node
 *       will be called on each list.
 *       For example:
 *           HTML: <div id="ok"><span></span></div>
 *           Node: div
 *           Selectors: div, div[id="ok"], div:has(:not(a))
 *       For each selector list, a callback with a "div" node will be called.
 *
 * To change the search behavior, see lxb_selectors_opt_set().
 *
 * @param[in] lxb_selectors_t *.
 * @param[in] lxb_dom_node_t *.  The node from which the search will begin.
 * @param[in] const lxb_css_selector_list_t *.  Selectors List.
 * @param[in] lxb_selectors_cb_f.  Callback for a found node.
 * @param[in] void *.  Context for the callback.
 * if true: destroys the lxb_selectors_t object and all internal caches.
 *
 * @return LXB_STATUS_OK if successful, otherwise an error status value.
 */
LXB_API lxb_status_t
lxb_selectors_match_node(lxb_selectors_t *selectors, lxb_dom_node_t *node,
                         const lxb_dom_node_t *scope,   /* Selectors 4 §8.4's scoping root, or NULL */
                         const lxb_css_selector_list_t *list,
                         lxb_selectors_cb_f cb, void *ctx);

/*
 * lxb_selectors_match_node for the pseudo-element `pseudo` of `node` (Selectors 4 §3.6.1 "Syntax": a
 * pseudo-element's originating element is the element the compound before it represents). Only the complex
 * selectors whose subject compound names `pseudo` match, and `node` stands for its originating element;
 * LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF is lxb_selectors_match_node itself.
 */
LXB_API lxb_status_t
lxb_selectors_match_pseudo_element(lxb_selectors_t *selectors, lxb_dom_node_t *node,
                                   const lxb_dom_node_t *scope,
                                   const lxb_css_selector_list_t *list,
                                   lxb_css_selector_pseudo_element_id_t pseudo,
                                   lxb_selectors_cb_f cb, void *ctx);

/*
 * Whether some complex selector of `list` names `pseudo` as the last pseudo-element of its subject compound, the
 * one lxb_selectors_match_pseudo_element compares with its request; a selector list that does not can match no
 * request for `pseudo`, which lets a caller skip asking.
 */
LXB_API bool
lxb_selectors_list_names_pseudo_element(const lxb_css_selector_list_t *list,
                                        lxb_css_selector_pseudo_element_id_t pseudo);

/*
 * Deprecated!
 * This function does exactly the same thing as lxb_selectors_match_node().
 */
LXB_API LXB_DEPRECATED(lxb_status_t
lxb_selectors_find_reverse(lxb_selectors_t *selectors, lxb_dom_node_t *root,
                           const lxb_css_selector_list_t *list,
                           lxb_selectors_cb_f cb, void *ctx));

/*
 * Inline functions.
 */

/*
 * The function sets the node search options.
 *
 * For more information, see lxb_selectors_opt_t.
 *
 * @param[in] lxb_selectors_t *.
 * @param[in] lxb_selectors_opt_t.
 */
lxb_inline void
lxb_selectors_opt_set(lxb_selectors_t *selectors, lxb_selectors_opt_t opt)
{
    selectors->options = opt;
}

/*
 * Install the host language's answer table -- see lxb_selectors_host_cb_t.
 *
 * `cb` is BORROWED and must outlive `selectors`; a static table is the shape intended. `ctx` is handed back to
 * every callback unchanged.
 */
lxb_inline void
lxb_selectors_host_cb_set(lxb_selectors_t *selectors,
                          const lxb_selectors_host_cb_t *cb, void *ctx)
{
    selectors->host = cb;
    selectors->host_ctx = ctx;
}

/*
 * Get the current selector.
 *
 * Function to get the selector by which the node was found.
 * Use context (void *ctx) to pass the lxb_selectors_t object to the callback.
 *
 * @param[in] const lxb_selectors_t *.
 *
 * @return const lxb_css_selector_list_t *.
 */
lxb_inline const lxb_css_selector_list_t *
lxb_selectors_selector(const lxb_selectors_t *selectors)
{
    return selectors->current->entry->selector->list;
}

/*
 * Not inline for inline.
 */

/*
 * Same as lxb_selectors_opt_set() function, but not inline.
 */
LXB_API void
lxb_selectors_opt_set_noi(lxb_selectors_t *selectors, lxb_selectors_opt_t opt);

/*
 * Same as lxb_selectors_selector() function, but not inline.
 */
LXB_API const lxb_css_selector_list_t *
lxb_selectors_selector_noi(const lxb_selectors_t *selectors);


/*
 * Whether an attribute whose value is `value` is one an attribute selector asks for, by its operator and operand
 * (Selectors 4 Section 6 "Attribute selectors"), the two compared in any ASCII case where `insensitive`.
 */
LXB_API bool
lxb_selectors_attribute_value_match(const lxb_css_selector_attribute_t *attr,
                                    const lexbor_str_t *value, bool insensitive);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LEXBOR_SELECTORS_H */
