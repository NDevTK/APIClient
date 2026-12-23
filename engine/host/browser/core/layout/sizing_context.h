/* The sizing contexts of a layout job, and what an answer read of them.
 *
 * Which scroll bars a container of `overflow: auto` has is the other fact of this kind (core/layout/scroll_bars.h): it is found out
 * by laying the content out with no bar and then with one, so a context also holds the bars a container is tried with. An answer
 * made of them is held with those, and is the answer wherever the container has the same, found or tried.
 *
 * A sizing context is the set of containers whose grid rows or flex lines are being sized. A grid area's block size is what
 * its rows' sizing computes (css-grid-1 §11 "Grid Layout Algorithm"), and a multi-line flex item's stretched cross size is its
 * line's only once the lines are built (css-flexbox-1 §9.8 "Definite and Indefinite Sizes"), so an answer that asks whether a
 * container is being sized differs between the two. An answer is held with the questions its computation asked and what they
 * answered: which containers it found being sized, and which not. It is the same in every context that answers those alike,
 * whatever else that context sizes, and is held once for all of them, as Blink's layout cache keys a box by the constraint
 * space it was laid out in and not by who asked. An answer that asked nothing is the same everywhere.
 *
 * A computation is a frame: a stacked question's body, or a pass whose record outlives its activations (a line box fill, an
 * intrinsic measurement). A question asked in it, and an answer or a recorded fact read in it, is the innermost frame's, and
 * a pass's are its body's too. What a computation finds being sized because it entered that context itself is no question about the one it
 * was asked in. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_SIZING_CONTEXT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_SIZING_CONTEXT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

/* A context's number in its job, 0 outside every one. A number names one set of containers entered in one order. */
typedef uint32_t SizingContext;
/* A set of (question, answer), interned in its job; 0 is none. */
typedef uint32_t SizingReads;

/* What is asked of a context about `of`, an element or, of the window's bars, a document's node: whether it is being sized; whether
   it is tried with some bars; and whether it has the one along its bottom, SIZING_BAR_X, and the one down its side, as the trial
   it was read in has it, or, SIZING_FOUND_X and SIZING_FOUND_Y, as core/layout/scroll_bars.h found it where it was not tried. An
   answer read off a trial holds elsewhere where the container is found to have the same; what finding one took is read with it, so
   an answer read off a found one asks a context for no more than not to try the container otherwise. The innermost trial of a
   container is the one that counts, SIZING_TRIAL and which bars it is made with: bit 0 the bottom one, bit 1 the side's, and bit 2
   where it is to measure the content's height. A context holds those and SIZING_SIZED. */
typedef enum { SIZING_SIZED = 0, SIZING_TRIED, SIZING_BAR_X, SIZING_BAR_Y, SIZING_FOUND_X, SIZING_FOUND_Y, SIZING_TRIAL = 8 } SizingKind;

/* An open computation. `base` is the context it began in; `reads` what it asked of that one, kept at `held` between its
   activations, and `own` the containers it entered itself and asked about. `body` is whether what is read in it stays in it. */
typedef struct SizingFrame {
    struct SizingFrame *outer;
    SizingContext       base;
    SizingReads         reads, own, *held;
    bool                body;
} SizingFrame;

/* The contexts and the sets of one job, owned by it. A zeroed one is empty. */
struct ScContext;
struct ScSet;
typedef struct {
    struct ScContext *ctx;
    uint32_t          nctx, ctx_cap;
    uint32_t         *ctx_tab;     /* `ctx` by parent and container, a power of two long */
    uint32_t          ctx_tab_cap;
    SizingContext     current;
    uint64_t         *item;        /* the sets' members, each set's in order */
    uint32_t          nitem, item_cap;
    struct ScSet     *set;
    uint32_t          nset, set_cap;
    uint32_t         *set_tab;     /* `set` by content */
    uint32_t          set_tab_cap;
    uint64_t         *scratch;
    uint32_t          scratch_cap;
    SizingFrame      *frame;       /* the innermost, on its computation's C frame */
} SizingContexts;
void sizing_contexts_release(SizingContexts *c);

/* Adds `container` to the current context's containers and answers the context that was current, which `leave` returns to; one
   already in it leaves it as it is. They pair in one frame. */
SizingContext sizing_context_enter(const lxb_dom_element_t *container);
void sizing_context_leave(const lxb_dom_element_t *container, SizingContext outer);
/* The containers of context `at` of `from` entered in the current job, outermost first. */
void sizing_context_enter_as(const SizingContexts *from, SizingContext at);

/* Whether `container` is being sized in the current context: a question the computation asks. */
bool sizing_context_has(const lxb_dom_element_t *container);

/* Adds that `of` is tried with bars `x` and `y`, `measured` to tell its content's height, the context around it, which `sizing_context_try_end` goes back to; nothing where
   it is tried with those already. */
SizingContext sizing_context_try(const lxb_dom_node_t *of, bool x, bool y, bool measured);
void sizing_context_try_end(SizingContext outer);
/* Whether `of` is tried in the current context, a question the computation asks, and with which bars where it is, which is not
   one: whoever goes on to use a bar, tried or found, states it with sizing_context_bar_read. */
bool sizing_context_tries(const lxb_dom_node_t *of);
bool sizing_context_tried(const lxb_dom_node_t *of, bool *x, bool *y);
/* The same of a trial that is to measure it. */
bool sizing_context_measures(const lxb_dom_node_t *of, bool *x, bool *y);
void sizing_context_bar_read(const lxb_dom_node_t *of, bool side, bool has);

/* Opens and closes an activation of a computation in the current context, `held` being where what all of them asked is kept.
   `end` gives a pass's to the frame around it. It ends in the frame that began it, or at the unwind of its body's run. */
void sizing_frame_begin(SizingFrame *f, SizingReads *held, bool body);
void sizing_frame_end(SizingFrame *f);

/* An answer with these reads is read: the innermost frame asked them. */
void sizing_reads_read(SizingReads reads);
/* Whether the current context answers `reads` as the one they were asked in did. */
bool sizing_reads_hold(SizingReads reads);
/* Whether they tell of a container's scroll bars, tried or found. */
bool sizing_reads_tell_of_bars(SizingReads reads);
/* What a fact written now is a function of: how the current context answers every question the open computation has asked,
   its passes' included. */
SizingReads sizing_reads_now(void);

#endif
