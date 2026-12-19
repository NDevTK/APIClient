#ifndef ENGINE_HOST_FIXTURE_POPOVER_H
#define ENGINE_HOST_FIXTURE_POPOVER_H

/* THE CLOSE-REQUEST DOCUMENT — the fourth, and it exists because the road from HTML §6.12 "The popover
 * attribute"'s show popover step 15.10 to the close action it supplies had never been TRAVERSED. Every link in
 * it was written, reviewed and asserted at its own ends: §6.12's establish, the MODELLED arrival core/html/
 * close_request.c queues, §6.10.1 "Close requests"' step 7, §6.10.2 "Close watcher infrastructure"'s process
 * close watchers, its request to close, its close, and the dispatch that calls hide a popover. What no process
 * in this tree had ever done is RUN one end to end, and CLAUDE.md names that state exactly: an unexecuted
 * design is untested code, and what it hides does not present as an absence. (That sentence is PARAPHRASED and
 * not put in quotation marks, for the reason core/html/close_watcher.c states about its own retired one: a
 * quoted run standing beside a citation is read as the STANDARD's words, and engine/citegen.mjs cannot tell a
 * fabricated sentence from a piece of this tree quoting itself — it read the quotation that stood here as a
 * claim about HTML §6.10.2 and said so, which is the tool being right.)
 *
 * WHY IT IS A DOCUMENT OF ITS OWN AND NOT A STATEMENT IN THE FULL ONE, which is the whole of what makes its
 * verdict readable. `model-a-potential-close-request` (solver/step_unit.h) counts a SCHEDULER STEP and not a
 * document's popovers: every member at a task boundary where a close request would act asks one, so over a
 * frontier the row is a function of how many members got there and says nothing whatever about §6.12. Over a
 * document with one flow before the ask, every close arm traverses the one group, which is what the rows read.
 *
 * SO IT IS WRITTEN TO HAVE EXACTLY ONE FLOW, and each of the three ways it could have more is refused on
 * purpose rather than by accident:
 *   - NO CONCOLIC SOURCE. `state.*` and `location.hash` are what the other three documents fork on; this one
 *     reads none, so no predicate in it has two feasible arms.
 *   - NO UNCALLED FUNCTION. The one function body it ships is the `beforetoggle` listener, and show popover
 *     step 9 CALLS it before the flow ever runs out of work — so the orphan arm above the close-request arm
 *     takes nothing and seeds no sibling.
 *   - NO FORK INSIDE THE ALGORITHMS IT RUNS. §6.12's show popover step 23 runs §6.6.6's ALLOW FOCUS STEPS,
 *     whose second clause is §6.4.1's transient activation and therefore a fork — but its FIRST clause
 *     short-circuits for a document allowed to use `focus-without-user-activation`, which a top-level
 *     traversable's own document is; and §6.10.2's request to close step 6 asks §6.4.1's history-action
 *     activation only when "manager's groups's size is less than manager's allowed number of groups", which is
 *     1 < 1 here. Both are properties of THIS document rather than of the engine, which is why they are stated
 *     here beside it and asserted by the row that counts the steps.
 *
 * THE LISTENER TAKES A REST PARAMETER, and that is CLAUDE.md §C-stack's fixture rule rather than decoration: a
 * callback frame with `narg_alloc == 0` BORROWS its argument slots, which is sound only when they are the
 * caller's operand stack, and every other argument shape a listener can be written with takes the identical
 * borrowed path. A rest parameter is the one shape that builds an array out of those slots, so it is the only
 * one that can find a frame that does not own them. No listener in any other document here has one.
 *
 * WHAT IT OBSERVES, AND WHY THE OBSERVATION IS AN ENDPOINT. The chain's terminal act is §6.12's hide a popover
 * step 12 firing `beforetoggle` with oldState "open" and newState "closed" — the page's own handler, reached
 * only if every link held — so the fetch that handler makes IS the traversal, recorded on the surface this
 * fixture already reads. Its provenance is the second half of the claim: the arrival was modelled and nothing
 * performed it, so CLAUDE.md §A-REQUEST-CARRIES-THE-PROVENANCE grades everything past it FORCED, and the two
 * fires of one listener therefore land in TWO records of one address that differ by grade. */
static const char HTML_POPOVER[] =
    "<!doctype html><html><body>"
    "<div popover=auto id=pv></div>"
    "<script>"
    "var pv = document.getElementById('pv');"
    /* `a.length` rides the request because the rest array's SIZE is the borrowed-slot bug's observable: a frame
       that does not own its arguments builds the rest array out of storage somebody else frees. */
    "pv.addEventListener('beforetoggle', function(...a){"
      "fetch('/api/popover?old=' + a[0].oldState + '&state=' + a[0].newState + '&n=' + a.length);"
    "});"
    /* AND THE `toggle` HALF, WHICH IS THE ONLY THING THAT CAN SEE THE STATE ACTUALLY CHANGE. §6.12's hide a
       popover fires `beforetoggle` at its step 12 and QUEUES the `toggle` at its step 18, three steps past the
       clears of the popover trigger, the opened-in-popover mode and the popover visibility state — so a hide
       that fired its `beforetoggle` and then lost its way out of that stage is indistinguishable from a
       complete one to a `beforetoggle` listener and is named by this one. It is a TASK, so it also puts a
       queued job of the flow's own between the two modelled arrivals. */
    "pv.addEventListener('toggle', function(e){"
      "fetch('/api/popovertoggle?state=' + e.newState);"
    "});"
    "pv.showPopover();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";
#endif /* ENGINE_HOST_FIXTURE_POPOVER_H */
