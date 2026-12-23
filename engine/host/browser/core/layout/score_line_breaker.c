/* See core/layout/score_line_breaker.h. */
#include <float.h>
#include <stdlib.h>

#include "check.h"
#include "core/layout/score_line_breaker.h"
#include <lexbor/core/base.h>

static const float SLB_OVERFULL = 1e12f, SLB_ORPHANS_PENALTY = 10000.0f, SLB_LAST_LINE_PENALTY = 4.0f;

static float slb_penalty(const ScoreLineBreaker *s, size_t i)
{
    return (s->c[i].hyphenated ? s->hyphen_penalty : 0.0f) + (i >= s->orphans && i + 1 < s->n ? SLB_ORPHANS_PENALTY : 0.0f);
}

/* The width of the line after `lines` lines, with the 1/64 px a line may be over its width by (text_run.h). */
static float slb_available(const ScoreLineBreaker *s, size_t lines)
{
    const float w = lines == 0 ? s->w.first : s->w.rest;

    return (w > 0.0f ? w : 0.0f) + 1.0f / 64.0f;
}

static void slb_open(ScoreLineBreaker *s)
{
    s->start = s->active;
    s->best = FLT_MAX;
    s->best_prev = 0;
    s->last_line = s->scores[s->active].line;
    s->available = slb_available(s, s->last_line);
    s->start_edge = s->c[s->end].end - s->available;
    s->best_hope = 0.0f;
}

void score_line_breaker_begin(ScoreLineBreaker *s, const LineBreakCandidate *c, size_t n, LineBreakWidths w)
{
    const float size = (w.rest > 0.0f ? w.rest : 0.0f) * w.font_size;

    DCHECK(s != NULL && c != NULL && n >= 2, "a paragraph was scored without its start and its end");
    *s = (ScoreLineBreaker){ .c = c, .n = n, .w = w, .hyphen_penalty = w.justified ? size / 2.0f : size * 2.0f };
    s->line_penalty = w.justified ? 0.0f : s->hyphen_penalty * 2.0f;
    for (s->orphans = n - 2; s->orphans > 0 && c[s->orphans].hyphenated; s->orphans--) {}
    s->scores = lexbor_malloc(n * sizeof *s->scores);
    CHECK(s->scores != NULL, "out of memory scoring where the lines of a paragraph end");
    s->scores[0] = (LineBreakScore){ 0.0f, 0, 0 };
    s->end = 1;
    slb_open(s);
}

bool score_line_breaker_done(const ScoreLineBreaker *s) { return s->end == s->n; }

/* The line from position `start` to position `end`. */
static void slb_weigh(ScoreLineBreaker *s)
{
    const LineBreakScore *from = &s->scores[s->start];
    const bool last = s->end == s->n - 1;
    float delta, width = 0.0f, penalty = 0.0f, score;

    if (from->line != s->last_line) {
        const float available = slb_available(s, from->line);

        s->last_line = from->line;
        if (available != s->available) {
            s->available = available;
            s->start_edge = s->c[s->end].end - available;
            s->best_hope = 0.0f;
        }
    }
    if (from->score + s->best_hope >= s->best) return;
    delta = s->c[s->start].next - s->start_edge;
    if ((last || !s->w.justified) && delta < 0.0f) width = SLB_OVERFULL;
    else if (last && !s->w.balanced) penalty = SLB_LAST_LINE_PENALTY * slb_penalty(s, s->start);
    else if (delta < 0.0f) width = SLB_OVERFULL;
    else width = delta * delta;
    if (delta < 0.0f) s->active = s->start + 1;
    else s->best_hope = width;
    score = from->score + width + penalty;
    if (score <= s->best) {
        s->best = score;
        s->best_prev = s->start;
    }
}

void score_line_breaker_step(ScoreLineBreaker *s)
{
    DCHECK(!score_line_breaker_done(s), "a paragraph's lines were weighed past its end");
    slb_weigh(s);
    if (++s->start < s->end) return;
    s->scores[s->end] = (LineBreakScore){ s->best + slb_penalty(s, s->end) + s->line_penalty, s->best_prev,
                                          s->scores[s->best_prev].line + 1 };
    if (++s->end < s->n) slb_open(s);
}

bool score_line_breaker_end(const ScoreLineBreaker *s, size_t *out, size_t lines)
{
    size_t i = s->n - 1, k = lines;

    DCHECK(score_line_breaker_done(s), "a paragraph's lines were read before every position was scored");
    if (s->scores[i].line != lines) return false;
    for (; i > 0; i = s->scores[i].prev) {
        DCHECK(k > 0, "a scored line leads back over more lines than it counted");
        out[--k] = i;
    }
    DCHECK(k == 0, "a scored line leads back over fewer lines than it counted");
    return true;
}

void score_line_breaker_release(ScoreLineBreaker *s)
{
    free(s->scores);
    s->scores = NULL;
}
