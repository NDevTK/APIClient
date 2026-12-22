/* css-lists-3 §4 "Automatic Numbering With Counters" as Chrome 155.0.8059.84 numbers: Blink's
 * CountersAttachmentContext under its own name. Chrome does not run §4.4's counters sets; it walks the boxes in
 * tree order keeping, per counter name, a stack of (creator, value) entries, and a page observes where the two
 * differ (css16-chrome/ctr3.html and ctr4.html in the lane scratchpad): a counter a `counter-reset` creates on a
 * sibling of an element that inherited one of the same name from an ancestor is dropped when the walk leaves
 * the sibling, so the following siblings count on the ancestor's, and §4.6's implicit `list-item` counter is
 * HTML's own. The walk is the box tree's pre-order: an element that generates a box, then its ::marker,
 * ::before, flat-tree children and ::after; §4.5's elements that generate no box change no counter. It also
 * keeps css-content-3 §4.2 "Inserting Quotation Marks: the *-quote keywords"' quote depth over the same boxes,
 * the order Blink's StyleContainmentScope gives its LayoutQuotes (css18-chrome/fxqt1.html).
 *
 * A layout job holds one walk per document element (core/layout/layout_job.h). It advances only as far as a
 * generated box whose `content` reads a counter or a quote, or a ::marker that shows its item's number, and builds that box's text
 * (core/layout/generated_content.h) when it reaches it, because §4.7's counter() and §4.2's depth are the values
 * at that place in the walk. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_COUNTERS_ATTACHMENT_CONTEXT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_COUNTERS_ATTACHMENT_CONTEXT_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

struct CaWalk;
typedef struct {
    struct CaWalk *walks;   /* one per document element walked, owned */
    size_t n, cap;
} CountersAttachmentRecord;
void counters_attachment_record_release(CountersAttachmentRecord *r);

/* Walks the held job's counters through `pe`, a ::marker, ::before or ::after record that generates a box, which builds
   its text. `ask` asks every style the walk reads before reading it, under the caller's resting drive: false
   ("not yet") at the first that parked or past the drive's allowance, the walk's place held. */
bool counters_attachment_walk_to(lxb_dom_element_t *pe, bool ask);

/* §4.7: the values counter() (`only_last`) or counters() of counter `name` (`len` bytes) read at `pe`, the
   generated box the walk is building the text of: outermost first, `{0}` where no counter of that name is in
   scope. `*n` values into an OWNED array (free). */
int *counters_attachment_values(lxb_dom_element_t *pe, const char *name, size_t len, bool only_last, size_t *n);

/* css-content-3 §4.2's quote depth at the next quote item of `pe`, the generated box the walk is building the text
   of, which the item then moves as Blink's LayoutQuote::GetNextDepth does:
   open-quote and no-open-quote (`open`) add one; close-quote and no-close-quote subtract one, and "A close-quote
   or no-close-quote that would make the quote depth negative ... is ignored". */
int counters_attachment_quote_depth(lxb_dom_element_t *pe, bool open);

/* The number the list item of ::marker record `pe` shows (core/layout/list_item_ordinal.h), whose text the walk is
   building. */
int counters_attachment_list_item_number(lxb_dom_element_t *pe);

#endif
