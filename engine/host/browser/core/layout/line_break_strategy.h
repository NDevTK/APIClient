/* css-text-4 §5.4 "Selecting How to Wrap: the text-wrap-style property"'s `balance` and `pretty` over one inline formatting
 * context's lines: takes the greedy lines of the fill (core/layout/text_run.h) and answers those of the asked style, as
 * Blink's LineBreakStrategy, ScoreLineBreaker and ParagraphLineBreaker choose them in Chrome 159.0.8154.112. The property
 * leaves the lines to the user agent, so the limits below are Chrome's and a page observes them.
 *
 * `balance` evens the lines up to the first forced break where they are at most six, by scoring the positions a line may end at
 * (core/layout/score_line_breaker.h) and, where that has no answer, by the narrowest width that takes no more lines. `pretty`
 * scores the last four lines of each paragraph, and only one whose last line is a short word alone or whose lines
 * before it are both hyphenated. Neither changes how many lines there are, and neither touches lines that overflow. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LINE_BREAK_STRATEGY_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LINE_BREAK_STRATEGY_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/layout/score_line_breaker.h"
#include "core/layout/text_run.h"

#define LINE_BREAK_STRATEGY_LINES_MAX 6

typedef enum {
    LINE_BREAK_STRATEGY_PARAGRAPH = 0,   /* looking for the end of the paragraph that starts at line `from` */
    LINE_BREAK_STRATEGY_CANDIDATES,
    LINE_BREAK_STRATEGY_SCORE,
    LINE_BREAK_STRATEGY_CUT,             /* measuring the chosen lines */
    LINE_BREAK_STRATEGY_BISECT,
    LINE_BREAK_STRATEGY_DONE
} LineBreakStrategyPhase;

typedef struct {
    LineBreakStrategyPhase phase;
    bool balance, justified;
    CssPx available;
    float font_size;
    size_t clamp;                /* the first lines alone show where not zero (core/layout/line_clamp.h) */
    TextRunLine *lines;          /* owned */
    size_t n;
    size_t from, to;             /* the paragraph's lines, as far as they are looked at */
    size_t window;               /* the first of the lines being scored, which end at `to` */
    bool overflows;              /* one of the paragraph's lines overflows or ends at an emergency break */
    bool inside;                 /* its last line has a position to end at before its end */
    TextRunBreakWalk walk;
    LineBreakCandidate *c;       /* owned */
    size_t nc, cap;
    ScoreLineBreaker score;
    size_t cut[LINE_BREAK_STRATEGY_LINES_MAX], k;   /* the chosen ends, and the line of them being measured */
    bool open;                   /* `sum` or `fill` is begun */
    TextRunLineSum sum;
    TextRunFill fill;
    size_t looked;               /* the lines of `fill` already checked */
    int64_t lower, middle, upper;   /* the widths of the bisection, in 1/64 px */
} LineBreakStrategy;

/* Takes the `n` greedy lines at `available`, OWNED. One `step` is one item, line, position or weighing. */
void line_break_strategy_begin(LineBreakStrategy *s, bool balance, bool justified, double font_size, size_t clamp,
                               CssPx available, TextRunLine *lines, size_t n);
bool line_break_strategy_done(const LineBreakStrategy *s);
void line_break_strategy_step(LineBreakStrategy *s, const TextRunMeasure *m);
/* The lines, as many as were taken; the caller owns them. */
TextRunLine *line_break_strategy_end(LineBreakStrategy *s);
void line_break_strategy_release(LineBreakStrategy *s);

#endif
