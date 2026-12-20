/* HTML §7.5.9 UNLOADING DOCUMENTS and §7.5.10 DESTROYING DOCUMENTS, plus the two entries that reach them:
 * §7.3.1's destroy-a-child-navigable and §7.2.2.1's close().
 *
 * WHAT WAS HERE BEFORE WAS ONE BYTE. Removing an `<iframe>` set `closed = 1` on its WindowProxy and returned:
 * the child's Document, its Window and its realm stayed exactly as they were, its queued tasks stayed on the
 * queue and would still run, its descendants were never told, and nothing anywhere recorded that a destruction
 * had happened. A page could not tell that from a navigable that had merely been closed, and neither could the
 * engine — which is the tell that it was not an implementation of anything. §7.5.10 is nine steps and
 * §7.5.10's descendant form is six more, and every one of them is observable.
 *
 * AND `close()` WAS THE SAME BYTE ONE LAYER UP. Both spellings of §7.2.2.1 — window.c's member and the
 * WindowProxy's — set is-closing and stopped, so a page that called `window.close()` got a `closed` of true
 * over a document that was still running: its beforeunload and unload listeners never fired, its timers stayed
 * scheduled, its subframes stayed live. §7.2.2.1 does not close anything itself; it QUEUES §7.3's definitely
 * close, and that is the algorithm that runs the unload, which is the algorithm that runs the destruction. One
 * path, three standards' worth of steps, all of them things a page can watch happen.
 *
 * IT IS A JOB, AND THE SPEC SAYS SO EVERYWHERE. "Destroy a document and its descendants" runs IN PARALLEL,
 * queues a global task per child navigable, and WAITS until the number destroyed equals the child count;
 * "destroy a document" asserts it is running as part of a queued task; "unload a document" asserts the same;
 * §7.4.2.4's check queues one task per document and waits for all of them; §7.2.2.1 step 6 queues definitely
 * close. So none of this is a call the removing or closing steps can make — it is work on the one frontier,
 * preemptible and parkable like every other job, which is also the only shape in which the waits are
 * expressible at all. A synchronous version would have to drive its children to completion, which is the thing
 * this engine does not do at any depth.
 *
 * NUMBER-DESTROYED IS A FACT ABOUT EACH NAVIGABLE, NOT A SHARED COUNTER. The spec writes the count as a
 * variable the child's task increments and the wait as a spin on it, which is one mutable integer shared by N
 * tasks — and a shared integer is exactly what cannot exist here, because two forked arms tearing down the same
 * subtree would be counting into each other's timeline. The equivalent that survives forking is a count on the
 * WINDOWPROXY of the navigable that is waiting, captured per flow by that record's COW capture, counted DOWN,
 * and PER OPERATION — a page's `unload` listener can remove an `<iframe>`, which starts a destroy over a
 * subtree while an unload is still counting children in the same tree.
 *
 * WHAT IT DOES NOT DO IS FREE THE REALM, AND THAT IS THE OWNERSHIP BOUNDARY RATHER THAN A MISSING PRIMITIVE.
 * Every step of §7.5.9 and §7.5.10 is a state change a page can OBSERVE; reclaiming the JSContext is the user
 * agent's own business and happens by REFERENCE DROP, which core/frame/navigable.c owns at the one moment a
 * realm can die (quickjs's realm-teardown hook, reached from inside the collection). A flow suspended inside
 * the destroyed document holds that realm through COUNTED references — its frames, its jobs, its parked
 * continuation, the dups its COW delta took at each capture — so a realm a flow can resume into cannot reach
 * that teardown at all. Which is exactly why NO flow is abandoned, terminated or paged to make one: §7.5.10
 * step 5 removes QUEUED TASKS, work that has not started, and the standard has no object at all for a
 * continuation suspended mid-program. THIS PARAGRAPH USED TO SAY THE OPPOSITE — that a parked flow "must be
 * abandoned before its heap can go, and a flow does not currently record which realm it is in" — which is a
 * guess that reads as a decision, and it contradicted navigable.c's own teardown, where the argument above is
 * written beside the assert that rests on it. §NO BOUNDS is unaffected by any of this and never had to be
 * bent: "STARVE means deprioritize-and-page, NEVER terminate" is about what the SCHEDULER may do to a flow,
 * and nothing here touches the frontier. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_DOCUMENT_LIFECYCLE_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_DOCUMENT_LIFECYCLE_H

#include "quickjs.h"
#include "core/idl_args.h"

/* §7.3.1.6 "Navigable destruction"'s DESTROY A CHILD NAVIGABLE, STEP 5 — the container has already dropped its
   content navigable (step 3, which belongs to the element, since that is where the slot is) and its Navigation
   has already been informed (step 4, which belongs to §7.2.6.8, since that is where the standard defines it).
   What is left is the part that is about the DOCUMENT: destroy it and everything below it, as a job.
   IT SAID "STEPS 4-5" AND PERFORMED ONLY ONE OF THEM, and so did the removing steps that call it — the same
   two numbers written twice, agreeing with each other and with nothing else. Step 4 is a whole algorithm that
   runs the page's code, and the effect of describing it as done was that a child navigable removed mid-navigate
   kept an ongoing navigate event for ever: no `abort` at the AbortSignal a `navigate` listener handed to a
   `fetch()`, no `navigateerror`, and then §7.5.10's step 5 below dropped its queued tasks underneath it. A step number is
   a claim the next reader can check; a range that names a step the body does not contain is the one kind of
   citation that cannot be checked at all, because it reads as coverage.
   `proxy` is the child navigable's WindowProxy. Calling it for a navigable whose active document has already
   been destroyed is a no-op, and that is an invariant of THIS engine and not a step of §7.5.10 — the reason is
   written where the skip is, together with the citation it used to carry, which named a real step whose answer
   is something else entirely. */
void document_lifecycle_destroy_child(JSContext *ctx, JSValueConst proxy);

/* §7.2.2.1's ("Opening and closing windows") `close()` METHOD STEPS — THE ONE CLOSE PATH, and both spellings
   of the method reach it: the Window's member and the WindowProxy's are one method on one navigable, so a test
   either of them made alone would be a test the other could disagree with (they already did — the proxy
   honoured step 2's early return for a frame and the Window's member did not).
   `ctx` is the INCUMBENT realm, which step 6 asks two of its three questions about: whether the incumbent's
   browsing context is familiar with the one being closed, and whether the incumbent's navigable is allowed by
   sandboxing to navigate it. `proxy` is thisTraversable — the navigable the receiver names.
   It sets is closing SYNCHRONOUSLY (so the caller's next line reads `closed` as true) and QUEUES §7.3's
   definitely close, which fires beforeunload over the whole subtree, then unloads it, then destroys it.
   A step machine, because step 6's third conjunct may read the incumbent's transient activation (§7.4.2.4 steps
   3.2-3.3), a suspending read; both spellings declare their member with it. */
extern const IdlStepDecl DOCUMENT_LIFECYCLE_CLOSE_DECL;

/* HTML §7.3.1.6 "Navigable destruction"'s close a top-level traversable, performed by the agent that holds
   the traversable's active document when another agent's definitely-close task asks it (a `windowproxy.close`
   record, core/frame/remote_op.c). `ctx` is that document's realm and names the traversable. The asker has
   already decided §7.2.2.1 step 6's three conjuncts against its own incumbent; this runs step 1's is-closing
   return, records the asker's step 6.1 on this agent's copy, and definitely closes.
   Named residual. Not covered: the record does not say which origin asks, so this agent cannot re-check
   §7.3.2.2's familiar with against the asker, and an instance that never opened this window can close it.
   Next diff builds: the trusted zone stamps the asking document's origin on the record, as it does for
   `windowproxy.post`, and this re-runs familiar with against it. Absence shows as a popup's unload firing
   after a close() from an instance with no opener or ancestor link to it. */
void document_lifecycle_close_traversable(JSContext *ctx);

/* The person's request to close the browser, which quits the user agent: HTML §7.4.2.4's check if unloading is
   canceled for each top-level traversable whose active document this agent holds, one after another, ending at the
   first canceled; the person's world states `quit.checked continue` or `canceled-by-beforeunload` to the zone, which
   closes the traversables (document_lifecycle_close_top_levels) only once every instance's check continued. `ctx`
   is any realm of this agent. */
void document_lifecycle_check_unload_for_quit(JSContext *ctx);

/* HTML §7.3.1.6 "Navigable destruction"'s close a top-level traversable, performed by the user agent for each
   top-level traversable whose active document this agent holds once the person's quit was checked, which quits the
   user agent ("User agents may destroy a top-level traversable at any time (typically, in response to user
   requests)"): the presented one and the person's popups alike, unloaded and destroyed with no second check. `ctx`
   is any realm of this agent. Unlike close(), the person's close does not set is closing, so §7.5.9 fires pagehide
   before the visibility update, as Chrome 155 does on a ctrl+w, a popup's included. */
void document_lifecycle_close_top_levels(JSContext *ctx);

/* HTML §7.4.2.2 navigate's in-parallel step 1 for the person's navigation of the presented top-level traversable
   from the browser UI: check if unloading is canceled (§7.4.2.4) for the active document's inclusive descendant
   navigables, as queued tasks; when every document has answered, the instance states `unload.checked` to the zone,
   which begins the navigation's fetch. `ctx` is the presented document's realm. Chrome 155 starts the fetch 500 ms
   after it asked when no answer came (render_frame_host_impl.cc's kUnloadTimeout), which the zone's clock decides. */
void document_lifecycle_check_unload_for_navigation(JSContext *ctx);

/* The three subtree operations: §7.4.2.4's check if unloading is canceled, §7.5.9's unload a document and its
   descendants and §7.5.10's destroy a document and its descendants. Their order indexes the WindowProxy's
   per-operation waits and core/frame/remote_op.c's verbs. */
enum { LC_BEFOREUNLOAD, LC_UNLOAD, LC_DESTROY, LC_OP_N };

/* Subtree operation `op` over a child navigable whose container another agent holds, which queued it with a
   `windowproxy.beforeunload`, `.unload` or `.destroy` record (core/frame/remote_op.c): §7.5.9 step 4's and
   §7.5.10 step 4's global task given childNavigable's active window, which runs the operation over that
   child. `ctx` is the child's active document's realm. `bits` is the asker's §7.4.2.4 unloadPromptShown as
   WP_PROMPT_SHOWN (window_proxy.h), 0 for the other two operations. When the operation finishes it reports to the
   container's agent. A record naming a navigable whose parent is not a peer's, or a destroyed one, is refused. */
void document_lifecycle_peer_subtree(JSContext *ctx, int op, int bits);

/* The report of `op` from the child navigable whose agent's timeline is `asker_world` (the record's world field,
   world.h's wire form): §7.5.9 step 4.1's incrementUnloaded, §7.5.10 step 4.1's incrementDestroyed or §7.4.2.4
   step 7.4's increment of completedTasks, run for the waiting walk of the agent holding the container. `ctx` is
   the container document's realm. `bits` is the child subtree's §7.4.2.4 (unloadPromptShown, finalStatus
   canceled) as WP_PROMPT_* bits, 0 for the other two operations. A report this agent did not ask for
   (window_proxy_peer_wait_take) is refused: the record is another instance's text. */
void document_lifecycle_peer_reported(JSContext *ctx, int op, const char *asker_world, int bits);

/* HTML §7.4.6.1 "Updating the traversable"'s deactivate a document for a cross-document navigation, for the
 * Document the person's navigation away replaced; its one caller is the person's leave (solver/engine.c's
 * engine_person_act and its replay). Not §7.3.1.6 "Navigable destruction": no navigable is destroyed, but §7.5.9
 * ends "if oldDocument's salvageable state is false, then destroy oldDocument", so one machine serves both.
 * No `pageswap` or `beforeunload`: the zone seats the incoming Document in another instance before this runs, as
 * §7.4.6.1 orders it, and §7.4.2.4's check runs before the navigation starts. afterPotentialUnloads, which lets the
 * incoming document's scripts run, is the zone's: when the unload ends, the person's world states `unload.done`
 * (host/src/session.rs unload_done). `ctx` is the outgoing document's realm and the whole input: §7.5.9's unload
 * a document and its descendants step 6 queues on its relevant global object, and newDocument only feeds unload
 * timing info, which this user agent does not carry. §7.5.10 step 5 does not remove this operation: the unload
 * reaches it from inside its own task, which has left the queue (solver/engine.c's job-drop hook). */
void document_lifecycle_unload_replaced(JSContext *ctx);

/* The agent's half: registers the lifecycle's step machines with the runtime, and gives the ids back. */
void document_lifecycle_init(JSContext *ctx);
void document_lifecycle_free(void);

#endif
