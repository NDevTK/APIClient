/* See core/layout/line_break_strategy.h. */
#include <math.h>
#include <stdlib.h>

#include "check.h"
#include "core/layout/line_break_strategy.h"
#include <lexbor/core/base.h>

#define LBS_PRETTY_LINES 4      /* Blink's kMaxLinesForOptimal */
#define LBS_CANDIDATES_MIN 5    /* the paragraph's start and end and three positions between them */
#define LBS_UNITS 64.0

void line_break_strategy_begin(LineBreakStrategy *s, bool balance, bool justified, double font_size, size_t clamp,
                               CssPx available, TextRunLine *lines, size_t n)
{
    DCHECK(s != NULL && lines != NULL && n > 0, "a strategy was begun with no lines to choose again");
    *s = (LineBreakStrategy){ .balance = balance, .justified = justified, .available = available, .font_size = (float)font_size,
                              .clamp = clamp, .lines = lines, .n = n };
}

bool line_break_strategy_done(const LineBreakStrategy *s) { return s->phase == LINE_BREAK_STRATEGY_DONE; }

static bool lbs_overflows(const TextRunLine *l, CssPx available)
{
    return l->emergency || !text_run_fits(l->size, available);
}

/* The width that evens lines a score could not: Blink's ParagraphLineBreaker, from four fifths of the lines' mean width up.
   Named residual. Not covered: a clamped text longer than the lines that show, where Blink bisects over those alone. Next
   diff builds: a fill that stops at the last of them. Absence shows as: `text-wrap: balance` with `-webkit-line-clamp`
   leaving a text with a preserved tab in it greedy. */
static void lbs_bisect_begin(LineBreakStrategy *s)
{
    const bool whole = s->from == 0 && s->to == s->n && !s->lines[s->n - 1].forced;
    int64_t sum = 0;

    s->phase = LINE_BREAK_STRATEGY_DONE;
    if (!whole || s->overflows || s->n < 2 || s->n > LINE_BREAK_STRATEGY_LINES_MAX || s->available.px <= 0.0) return;
    for (size_t i = 0; i < s->n; i++) sum += (int64_t)floor(s->lines[i].size.px * LBS_UNITS + 0.5);
    s->upper = (int64_t)floor(s->available.px * LBS_UNITS);
    s->lower = (int64_t)floorf((float)(sum / (int64_t)s->n) * 0.8f + 0.5f);
    s->phase = LINE_BREAK_STRATEGY_BISECT;
}

static void lbs_paragraph_begin(LineBreakStrategy *s)
{
    s->from = s->to;
    s->overflows = false;
    s->phase = s->to == s->n ? LINE_BREAK_STRATEGY_DONE : LINE_BREAK_STRATEGY_PARAGRAPH;
}

/* The greedy lines of the paragraph stand where nothing scored them. */
static void lbs_unscored(LineBreakStrategy *s)
{
    if (s->balance) lbs_bisect_begin(s);
    else lbs_paragraph_begin(s);
}

static void lbs_candidate_add(LineBreakStrategy *s, LineBreakCandidate c)
{
    if (s->nc == s->cap) {
        size_t cap = s->cap ? 2 * s->cap : 64;
        LineBreakCandidate *grown = lexbor_realloc(s->c, cap * sizeof *grown);

        CHECK(grown != NULL, "out of memory holding the positions a paragraph's lines may end at");
        s->c = grown;
        s->cap = cap;
    }
    s->c[s->nc++] = c;
}

/* Blink's ShouldOptimize before the last line's own positions are known: its last line is under a third of the width, or
   the two before it are both hyphenated. */
static bool lbs_short(const LineBreakStrategy *s)
{
    return s->lines[s->to - 1].size.px < floor(floor(s->available.px * LBS_UNITS) / 3.0) / LBS_UNITS;
}

static bool lbs_hyphens(const LineBreakStrategy *s)
{
    return s->to - s->window >= 3 && s->lines[s->to - 2].hyphenated && s->lines[s->to - 3].hyphenated;
}

static void lbs_paragraph_step(LineBreakStrategy *s, const TextRunMeasure *m)
{
    const TextRunLine *l = &s->lines[s->to++];
    const size_t most = s->balance ? LINE_BREAK_STRATEGY_LINES_MAX : LBS_PRETTY_LINES;
    size_t count;

    s->overflows = s->overflows || lbs_overflows(l, s->available);
    if (!l->forced && s->to < s->n && (s->clamp == 0 || s->to != s->clamp)) return;
    count = s->to - s->from;
    s->window = count > most ? s->to - most : s->from;
    if (count < 2 || s->overflows || text_run_measure_has_tab(m) || (s->balance && count > most) ||
        (!s->balance && !lbs_short(s) && !lbs_hyphens(s))) {
        lbs_unscored(s);
        return;
    }
    s->nc = 0;
    s->inside = false;
    lbs_candidate_add(s, (LineBreakCandidate){ .at = s->lines[s->window].from });
    text_run_breaks_begin(&s->walk, m, s->lines[s->window].from, l->to);
    s->phase = LINE_BREAK_STRATEGY_CANDIDATES;
}

static void lbs_candidates_step(LineBreakStrategy *s, const TextRunMeasure *m)
{
    const double indent = text_run_measure_indent(m, s->lines[s->window].from).px;
    TextRunBreak b;

    if (text_run_breaks_step(&s->walk, m, &b)) {
        lbs_candidate_add(s, (LineBreakCandidate){ b.at, (float)b.end, (float)b.next, b.hyphenated });
        s->inside = s->inside || (b.at > s->lines[s->to - 1].from && b.at < s->lines[s->to - 1].to);
    }
    if (!s->walk.complete) return;
    if (s->walk.uneven || s->nc < LBS_CANDIDATES_MIN || (!s->balance && s->inside && !lbs_hyphens(s))) {
        lbs_unscored(s);
        return;
    }
    score_line_breaker_begin(&s->score, s->c, s->nc,
                             (LineBreakWidths){ (float)(s->available.px - indent), (float)s->available.px, s->font_size,
                                                s->justified, s->balance });
    s->phase = LINE_BREAK_STRATEGY_SCORE;
}

static void lbs_score_step(LineBreakStrategy *s)
{
    bool found;

    score_line_breaker_step(&s->score);
    if (!score_line_breaker_done(&s->score)) return;
    found = score_line_breaker_end(&s->score, s->cut, s->to - s->window);
    score_line_breaker_release(&s->score);
    if (!found) {
        lbs_unscored(s);
        return;
    }
    s->k = 0;
    s->open = false;
    s->phase = LINE_BREAK_STRATEGY_CUT;
}

/* The chosen lines in the greedy ones' place. The last of them ends where that did. */
static void lbs_cut_step(LineBreakStrategy *s, const TextRunMeasure *m)
{
    TextRunLine *l = &s->lines[s->window + s->k];

    if (!s->open) {
        l->to = s->c[s->cut[s->k]].at;
        if (s->k > 0) l->from = l[-1].to;
        text_run_line_begin(&s->sum, m, l);
        s->open = true;
    }
    if (!text_run_line_step(&s->sum, m, l)) return;
    s->open = false;
    if (s->window + ++s->k < s->to) return;
    if (s->balance) s->phase = LINE_BREAK_STRATEGY_DONE;
    else lbs_paragraph_begin(s);
}

/* One trial fill at the middle width at a time: it holds where it takes no more lines and none overflows. */
static void lbs_bisect_step(LineBreakStrategy *s, const TextRunMeasure *m)
{
    const TextRunLine *lines;
    size_t n;
    bool holds = true;

    if (!s->open) {
        if (s->lower + (int64_t)LBS_UNITS >= s->upper) {
            s->phase = LINE_BREAK_STRATEGY_DONE;
            return;
        }
        s->middle = (s->upper + s->lower) / 2;
        s->looked = 0;
        text_run_fill_begin(&s->fill, m, css_px((double)s->middle / LBS_UNITS));
        s->open = true;
        return;
    }
    text_run_fill_step(&s->fill, m);
    n = text_run_fill_lines(&s->fill, &lines);
    for (; s->looked < n; s->looked++) holds = holds && !lbs_overflows(&lines[s->looked], css_px((double)s->middle / LBS_UNITS));
    holds = holds && n <= s->n && (n < s->n || text_run_fill_done(&s->fill));
    if (holds && !text_run_fill_done(&s->fill)) return;
    if (holds) {
        TextRunLine *even;

        DCHECK(n == s->n, "a narrower width took fewer lines than the block's own");
        (void)text_run_fill_end(&s->fill, m, &even);
        free(s->lines);
        s->lines = even;
        s->upper = s->middle;
    } else {
        text_run_fill_release(&s->fill);
        s->lower = s->middle;
    }
    s->open = false;
}

void line_break_strategy_step(LineBreakStrategy *s, const TextRunMeasure *m)
{
    switch (s->phase) {
    case LINE_BREAK_STRATEGY_PARAGRAPH: lbs_paragraph_step(s, m); return;
    case LINE_BREAK_STRATEGY_CANDIDATES: lbs_candidates_step(s, m); return;
    case LINE_BREAK_STRATEGY_SCORE: lbs_score_step(s); return;
    case LINE_BREAK_STRATEGY_CUT: lbs_cut_step(s, m); return;
    case LINE_BREAK_STRATEGY_BISECT: lbs_bisect_step(s, m); return;
    case LINE_BREAK_STRATEGY_DONE: break;
    }
    DFAIL("a strategy was stepped after its lines were chosen");
}

TextRunLine *line_break_strategy_end(LineBreakStrategy *s)
{
    TextRunLine *lines = s->lines;

    DCHECK(line_break_strategy_done(s), "a strategy's lines were taken before they were chosen");
#if APICLIENT_DEV
    for (size_t i = 1; i < s->n; i++) DCHECK(lines[i].from == lines[i - 1].to, "two chosen lines leave items between them");
#endif
    s->lines = NULL;
    return lines;
}

void line_break_strategy_release(LineBreakStrategy *s)
{
    if (s->phase == LINE_BREAK_STRATEGY_SCORE) score_line_breaker_release(&s->score);
    if (s->phase == LINE_BREAK_STRATEGY_BISECT && s->open) text_run_fill_release(&s->fill);
    free(s->c);
    free(s->lines);
}
