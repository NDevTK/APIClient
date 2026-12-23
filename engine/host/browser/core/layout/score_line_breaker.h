/* Where the lines of one paragraph end so that they are of even length, by penalties and scores: Blink's ScoreLineBreaker
 * (third_party/blink/renderer/core/layout/inline/score_line_breaker.cc), the shortest path over the positions a line may
 * end at. It is what Chrome 159.0.8154.112 reads css-text-4 §5.4 "Selecting How to Wrap: the text-wrap-style property"'s
 * `balance` and `pretty` as. The arithmetic is Blink's, in `float`, so a tie falls the way it falls there. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_SCORE_LINE_BREAKER_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_SCORE_LINE_BREAKER_H

#include <stdbool.h>
#include <stddef.h>

/* One position a line may end at, in ascending order: where the line's ink ends if it does, with its hyphen, and where the next
   line's begins, both from the paragraph's start. The first of a paragraph is its start, at zero. */
typedef struct {
    size_t at;            /* the caller's own name for the position */
    float end, next;
    bool hyphenated;
} LineBreakCandidate;

typedef struct {
    float first, rest;    /* the first line's available width, less its indent, and every other line's */
    float font_size;
    bool justified;       /* `text-align: justify`, where a short line costs nothing */
    bool balanced;        /* `balance`, which counts the last line's length too */
} LineBreakWidths;

typedef struct {
    float score;
    size_t prev, line;    /* the position the line before ends at, and how many lines end by this one */
} LineBreakScore;

typedef struct {
    const LineBreakCandidate *c;   /* borrowed until the end */
    size_t n;
    LineBreakWidths w;
    float hyphen_penalty, line_penalty;
    size_t orphans;                /* positions from here on but the last end a line that leaves a word alone */
    LineBreakScore *scores;        /* owned */
    size_t end, start, active;     /* the pair of positions the next step looks at, and the first start still in reach */
    float best, best_hope, available, start_edge;
    size_t best_prev, last_line;
} ScoreLineBreaker;

/* `n` is at least 2. One step weighs one line. */
void score_line_breaker_begin(ScoreLineBreaker *s, const LineBreakCandidate *c, size_t n, LineBreakWidths w);
bool score_line_breaker_done(const ScoreLineBreaker *s);
void score_line_breaker_step(ScoreLineBreaker *s);
/* The index of the candidate each of `lines` lines ends at, into `out`; false where the best answer has another count. */
bool score_line_breaker_end(const ScoreLineBreaker *s, size_t *out, size_t lines);
void score_line_breaker_release(ScoreLineBreaker *s);

#endif
