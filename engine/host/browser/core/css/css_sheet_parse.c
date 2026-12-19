/* CSS Syntax 3 §5.4.3 "Parse a stylesheet", a quantum at a time — see css_sheet_parse.h.
 *
 * The run owns a parser and a selector record of its own. Lexbor's stylesheet parse refuses a suspendable run
 * whose parser has no selector record (a stack-local one would die with the call that installed it), and a
 * parser shared across runs would hold one run's tokenizer while another's is suspended. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

#include <lexbor/css/css.h>

#include "check.h"
#include "core/css/css_sheet_parse.h"
#include "core/timing/thread_work.h"
#include "solver/rest_unit.h"   /* the bytes a step tokenizes */
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

struct CssSheetParse {
    lxb_css_parser_t     *parser;
    lxb_css_stylesheet_t *sst;     /* BORROWED */
    size_t                len;     /* the text's length; the text itself is the tokenizer's, BORROWED */
    size_t                charged; /* how many of those bytes have been charged as CSS parse work */
    unsigned              charges; /* how many charges its suspensions have made */
    uint64_t              bytes;   /* …and the bytes those charged */
    lxb_status_t          status;  /* the last answer: LXB_STATUS_SUSPENDED until the run ends */
};

/* The parser's yield hook: between two tokens, once a rest unit of bytes has been tokenized since the last
   charge, they are charged and the run suspends. The bytes are the tokenizer's advance plus what a lookahead
   tokenized and dropped (lxb_css_parser_t.lookahead). Charging only there keeps thread_work_charge's per-call
   rounding to one unit per step.
   Named residual. Not covered: lexbor offers the hook between rounds of its run loop only, and one round reads one
   whole token (a data URL, a string, a comment) or one whole at-rule prelude, failed declaration or custom
   property value, whatever its length. Next diff builds: the tokenizer resumable inside a string, URL or comment
   token, asked from the run loop's next-token fetch, then those consumers taking one token per round. Absence
   shows as: rest_unit.c's overrun check fired from this hook's charge. */
static bool css_sheet_parse_yield(lxb_css_parser_t *parser, void *ctx)
{
    CssSheetParse *run = ctx;
    size_t at = (size_t)(parser->tkz->in_p - parser->tkz->in_begin), fresh;

    DCHECK(run->parser == parser, "a sheet parse's yield hook was reached by another run's parser");
    DCHECK(at >= run->charged && at <= run->len, "a sheet's tokenizer stands outside the bytes it was handed");
    fresh = at - run->charged + parser->lookahead;
    if (fresh < rest_unit_items(REST_UNIT_CSS_PARSE_BYTES)) return false;
    thread_work_charge(THREAD_WORK_CSS_PARSE, fresh);
    run->charges++;
    run->bytes += fresh;
    run->charged = at;
    parser->lookahead = 0;
    return true;
}

CssSheetParse *css_sheet_parse_begin(lxb_css_stylesheet_t *sst, const char *text, size_t len)
{
    CssSheetParse *run;

    DCHECK(sst != NULL && (text != NULL || len == 0), "a sheet parse was begun with no sheet or no text");
    run = lexbor_calloc(1, sizeof *run);
    CHECK(run != NULL, "a sheet parse's record could not be allocated");
    run->parser = lxb_css_parser_create();
    CHECK(run->parser != NULL && lxb_css_parser_init(run->parser, NULL) == LXB_STATUS_OK,
          "a sheet parse's CSS parser could not be created");
    CHECK(lxb_css_parser_selectors_init(run->parser) == LXB_STATUS_OK,
          "a sheet parse's selector state could not be allocated");
    run->sst = sst;
    run->len = len;
    run->parser->yield = css_sheet_parse_yield;
    run->parser->yield_ctx = run;
    run->status = lxb_css_stylesheet_parse(sst, run->parser, (const lxb_char_t *)text, len);
    return run;
}

bool css_sheet_parse_ended(const CssSheetParse *run)
{
    DCHECK(run != NULL, "a sheet parse was asked about with no run");
    DCHECK(run->status != LXB_STATUS_SUSPENDED
           || (lxb_css_parser_is_running(run->parser) && run->parser->rules > run->parser->rules_begin),
           "a sheet parse answered suspended with its parser's rule stack empty, so its run had already ended");
    return run->status != LXB_STATUS_SUSPENDED;
}

void css_sheet_parse_step(CssSheetParse *run)
{
    DCHECK(!css_sheet_parse_ended(run), "a sheet parse was stepped after its run ended");
    run->status = lxb_css_stylesheet_parse_resume(run->sst, run->parser);
}

unsigned css_sheet_parse_charges(const CssSheetParse *run, uint64_t *bytes)
{
    DCHECK(run != NULL && bytes != NULL, "a sheet parse's charges were asked of no run or with nowhere to put them");
    *bytes = run->bytes;
    return run->charges;
}

/* CSS Syntax 3 §5.4.3's parse recovers from every error in its input, and lexbor's stylesheet parse answers OK
   for all of them, so a run that ended with any other status stopped short of its text: an allocation the
   refusal edge could not fund failed inside the parser, which lexbor reports as a status rather than as the RAM
   floor it is. Served, the sheet would hold the rules before the failure as if they were the whole of it. */
void css_sheet_parse_finish(CssSheetParse *run, uint64_t *charged)
{
    uint64_t last = run->len - run->charged + run->parser->lookahead;

    DCHECK(css_sheet_parse_ended(run), "a sheet parse was finished while its run was suspended");
    CHECKF(run->status == LXB_STATUS_OK,
           "a style sheet's parse ended with lexbor status %d after tokenizing %zu of its %zu bytes: the parse "
           "recovers from every input error, so it stopped at an allocation the RAM floor refused inside lexbor",
           (int)run->status, (size_t)(run->parser->tkz->in_p - run->parser->tkz->in_begin), run->len);
    thread_work_charge(THREAD_WORK_CSS_PARSE, last);
    if (charged != NULL) *charged = last;
    lxb_css_parser_selectors_destroy(run->parser);
    lxb_css_parser_destroy(run->parser, true);
    free(run);
}

void css_sheet_parse_abort(CssSheetParse *run)
{
    DCHECK(run != NULL && !css_sheet_parse_ended(run), "a sheet parse was aborted with no run or after it ended");
    lxb_css_parser_selectors_destroy(run->parser);
    lxb_css_parser_destroy(run->parser, true);
    free(run);
}
