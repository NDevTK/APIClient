/* Where a sequence of characters may break: [UAX14] Unicode Line Breaking Algorithm §6 "Line Breaking
 * Algorithm", rules LB1 through LB31, over the Line_Break property core/layout/line_break_class.h carries.
 *
 * css-text-3 §5 "Line Breaking and Word Boundaries" makes the soft wrap opportunity a property of the content
 * with [UAX14] as the baseline, and §5.5 "Line Breaking Details" makes parts of it mandatory for a CSS UA (BK
 * and NL break "regardless of the white-space value"; WJ, ZW, GL, ZWJ, CM and SG "must be honored"). It is a
 * component so it can be checked on its own against the UCD's LineBreakTest.txt.
 *
 * It takes the whole sequence because the rules look forward past the boundary they decide (LB25 reads three
 * characters right, LB15c and LB28a two) and LB9 lets an unbounded run of combining marks sit in between, so no
 * fixed-depth streaming decider is correct (Blink likewise breaks an inline formatting context's collected text).
 *
 * It holds no CSS. A caller that tailors (UAX14 §8 "Customization") hands in the classes it resolved and changes the
 * actions after (core/layout/line_break_tailoring.h). */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LINE_BREAK_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LINE_BREAK_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/layout/line_break_class.h"

/* UAX14 §6's three outcomes at a position. `!` is mandatory (LB3, LB4, LB5): css-text-3's forced line break,
   not a soft wrap opportunity. `÷` is a soft wrap opportunity. `×` is prohibited, always by some rule's
   positive statement, since LB31 "Break everywhere else" makes every unprohibited position an opportunity.
   EMERGENCY is no answer of the annex: css-text-4 §5.5's `overflow-wrap` break, written by core/layout/text_run.c at
   a prohibited position a line may break at when it has no other opportunity. */
typedef enum {
    LINE_BREAK_PROHIBITED = 0,
    LINE_BREAK_OPPORTUNITY = 1,
    LINE_BREAK_MANDATORY = 2,
    LINE_BREAK_EMERGENCY = 3,
} LineBreakAction;

/* [UAX14] LB1's resolved Line_Break class of one code point. Exported so a caller's asserts (core/layout/
   text_run.c) read the same table this algorithm does rather than a second copy. */
LineBreakClass line_break_class_of(uint32_t cp);

/* The action at every position of `cps[0 .. count-1]`, written into `out[0 .. count]` (one more entry than
   characters), as a pass held between positions so a caller that rests can stop after any one of them.
   `out[i]` is the boundary immediately before `cps[i]`: `out[0]` is LB2 "Never break at the start of text"
   (prohibited) and `out[count]` is LB3 "Always break at the end of text" (mandatory). For an empty sequence "an
   empty string would consist of sot followed immediately by eot" and LB2 applies before LB3, so its one position
   is prohibited. UAX #14 revision 55 (tr14-55, Unicode 17.0.0, the edition core/layout/line_break_class.h's UCD
   is) §6 "Line Breaking Algorithm" is stated over the whole sequence, and the pass keeps that: one left-to-right
   scan position per step, then one decided boundary per step. `classes` is one LineBreakClass per character where
   the caller tailors LB1's, or NULL for `line_break_class_of`. `begin` writes `out[0]`; the caller keeps `cps`,
   `classes` and `out` alive and unmoved until `done` or `release`. */
typedef struct {
    const uint32_t *cps;
    const uint8_t *classes;
    size_t count;
    LineBreakAction *out;
    unsigned char *block;   /* owned: the scan's four arrays below, freed when the pass completes or is released */
    uint8_t *cls, *numeric, *odd_ri;
    int32_t *nonspace;
    ptrdiff_t last;         /* the scan's last character LB9 did not ignore, or -1 */
    size_t at;              /* the next scan position, then the next boundary */
    bool scanned, done;
} LineBreakPass;

void line_break_pass_begin(LineBreakPass *p, const uint32_t *cps, const uint8_t *classes, size_t count,
                           LineBreakAction *out);
bool line_break_pass_done(const LineBreakPass *p);
void line_break_pass_step(LineBreakPass *p);
void line_break_pass_release(LineBreakPass *p);

#endif
