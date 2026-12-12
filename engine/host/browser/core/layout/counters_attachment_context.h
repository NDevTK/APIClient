/* css-lists-3 §4 "Automatic Numbering With Counters" as Chrome 155.0.8059.84 numbers: Blink's
 * CountersAttachmentContext under its own name. Chrome does not run §4.4's counters sets; it walks the boxes in
 * tree order keeping, per counter name, a stack of (creator, value) entries, and a page observes where the two
 * differ (css16-chrome/ctr3.html and ctr4.html in the lane scratchpad): a counter a `counter-reset` creates on a
 * sibling of an element that inherited one of the same name from an ancestor is dropped when the walk leaves
 * the sibling, so the following siblings count on the ancestor's (§4.3 keeps it in their scope), and the
 * implicit `list-item` counter of §4.6 is HTML's own, with `li[value]` and a reversed list's item count not yet
 * known when it is created. The walk is the box tree's pre-order: an element that generates a box, then its
 * ::marker, ::before, flat-tree children and ::after; §4.5's elements that generate no box (a `display: none`
 * subtree, a `display: contents` element, a pseudo-element whose `content` is `none`) change no counter.
 *
 * A layout job holds one walk per document element (core/layout/layout_job.h). It advances only as far as a
 * generated box whose `content` reads a counter, and builds that box's text (core/layout/generated_content.h)
 * when it reaches it, because §4.7's counter() is the value at that place in the walk. */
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

/* Walks the held job's counters through `pe`, a ::before or ::after record that generates a box, which builds
   its text. `ask` asks every style the walk reads before reading it, under the caller's resting drive: false
   ("not yet") at the first that parked or past the drive's scan allowance, the walk's place held. */
bool counters_attachment_walk_to(lxb_dom_element_t *pe, bool ask);

/* §4.7: the values counter() (`only_last`) or counters() of counter `name` (`len` bytes) read at `pe`, the
   generated box the walk is building the text of: outermost first, `{0}` where no counter of that name is in
   scope. `*n` values into an OWNED array (free). */
int *counters_attachment_values(lxb_dom_element_t *pe, const char *name, size_t len, bool only_last, size_t *n);

#endif
