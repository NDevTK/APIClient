/* CSS Syntax 3 §5.4.3 "Parse a stylesheet", a work quantum at a time: a run owns its own lexbor parser and
 * selector state, so between two steps all of the parse's state is this record and the sheet it fills, and a
 * driver may return to the scheduler there. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_SHEET_PARSE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_SHEET_PARSE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/css/css.h>

typedef struct CssSheetParse CssSheetParse;

/* Starts the parse of `text` into `sst`, whose arena receives the rules, and runs it to its first suspension
   or its end. `text` and `sst` are BORROWED until finish or abort: the tokenizer keeps pointers into the text.
   The run suspends after each rest_unit_items(REST_UNIT_CSS_PARSE_BYTES) bytes tokenized (solver/rest_unit.h),
   and those bytes are charged as CSS parse work at the suspension that ends them. */
CssSheetParse *css_sheet_parse_begin(lxb_css_stylesheet_t *sst, const char *text, size_t len);
/* The parse has consumed every byte or failed. Stepping past it is a DCHECK. */
bool css_sheet_parse_ended(const CssSheetParse *run);
/* One more quantum of the parse. */
void css_sheet_parse_step(CssSheetParse *run);
/* How many charges of CSS parse work the run's suspensions have made so far, and in `*bytes` what they charged. */
unsigned css_sheet_parse_charges(const CssSheetParse *run, uint64_t *bytes);
/* Charges the bytes not yet charged and frees the run, whose `sst` then holds the parsed rules: a run that ended
   short of its text is a CHECK. `*charged`, when asked, is the byte count of that last charge. */
void css_sheet_parse_finish(CssSheetParse *run, uint64_t *charged);
/* Frees a run that has not ended, leaving `sst` partly filled for its owner to destroy. */
void css_sheet_parse_abort(CssSheetParse *run);

#endif
