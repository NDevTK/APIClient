/* WindowProxy — HTML §7.2.3 "The WindowProxy exotic object". See window_proxy.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_WINDOW_PROXY_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_WINDOW_PROXY_H
#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "core/frame/opener_policy.h"
/* §7.1.7's POLICY CONTAINER in the form it crosses a seam — a navigable is created with the clone of its
   creator's, so this unit is a direct user of the type. */
#include "core/frame/policy_container.h"
#include "core/frame/sandboxing.h"
#include "core/url/origin.h"

/* The ACCESSOR side of §7.2.1's same-origin check is THE AGENT'S OWN ORIGIN, and it is asked of the one
   place that holds it (origin_agent) rather than passed in: an instance is an origin-keyed agent cluster, so a
   caller-supplied one could only ever agree or be wrong. */
void window_proxy_init(JSContext *ctx);
/* THE AGENT'S HALF UNDONE — a ROW on core/platform.h's third column, which is why it takes the RUNTIME: what
   this gives back is §7.2.3's class, its five pool entries, §7.2.1.3.1's and §7.2.1.3.2's interned names, the
   strings every proxy of this agent recorded and the table of remote navigables, and every one of those is a
   registration in a JSRuntime rather than anything a realm owns. */
void window_proxy_free(JSRuntime *rt);

/* A proxy over a navigable whose active Window is `window` and whose active document's origin is `origin`.
   Both are the binding at this moment; a navigation replaces them, PER FLOW. `doc` names WHICH document that
   Window is — a same-origin child is a second realm in this agent, so "local" is no longer a synonym for "the
   instance root" and the proxy has to say which of this agent's documents it is over. */
/* `url` is the navigable's initial address — what its REALM is built from on the first read that reaches
   through to the active document (see navigable.h). The proxy owns that realm once built; the navigable's own
   members (window/self/frames/parent/top/opener/closed/name) never need it and never build it. */
/* `creator_policy` is HTML §7.1.7's CLONE OF THE CREATING DOCUMENT'S POLICY CONTAINER, serialized — what the
   navigable's INITIAL about:blank Document runs under, since it has no response of its own to carry one. Every
   navigable is created with that document (§7.4 creates it before step 14 navigates anywhere), so every
   navigable is created with this. Taken HERE rather than at materialization, because that Document's realm is
   built lazily and the realm that builds it need not be the one that created the navigable. A LATER document —
   the one step 14's load brings — has a container of its own, and the load carries it (navigable.c).
   IT IS THE CONTAINER AND NOT ITS ITEMS. This used to be two arguments — the CSP list's text and CSP §2.2's
   self-origin — which is a container flattened, and the flattening was the reason §7.1.4's embedder policy
   had nowhere to live: an item added to the container would have arrived at this seam and stopped. One value
   built through one constructor is what makes the next item impossible to drop here. */
/* `top_level_url` is HTML §8.1.3.1's TOP-LEVEL CREATION URL for the environments of this navigable's
   documents, and it rides here for the identical reason `creator_policy` does: it is decided by the OPERATION
   that created the navigable, the realm that will read it is built later, and the document that builds it need
   not be the creator. WHICH url it is, is §7.4 read from both ends — a CHILD navigable is nested, so it
   inherits its creator's (core/realm.h), while an AUXILIARY one is its own top-level traversable and its
   documents' top-level creation URL is its OWN address. Never NULL: every environment has one. */
/* `top_level_origin` is HTML §8.1.3.1's TOP-LEVEL ORIGIN, which is a SECOND field beside the one above and not
   a derivation of it: "This is distinct from the top-level creation URL's origin when sandboxing, workers, and
   worklets are involved." §7.3.2.1 sets the pair together and states each separately — "Let topLevelCreationURL
   be about:blank if embedder is null; otherwise embedder's relevant settings object's top-level creation URL.
   Let topLevelOrigin be origin if embedder is null; otherwise embedder's relevant settings object's top-level
   origin" — where `origin` is the origin of the initial about:blank Document the navigable is created with. So
   a CHILD navigable inherits its creator's and an AUXILIARY one is its own top-level environment, exactly as
   the URL does, and the two answers disagree wherever a URL cannot carry an identity (§7.1.1: an opaque origin
   has "no serialization it can be recreated from"). Never NULL for a local proxy. */
/* `creation_sandbox_flags` is §7.1.5's DETERMINE THE CREATION SANDBOXING FLAGS for this navigable, and it is a
   third field of the same kind as the two above: decided by the OPERATION that created the navigable, read
   when a Document of it is finally built. §7.3.2.1's create-a-new-browsing-context-and-document hands
   exactly this
   set to the initial about:blank Document as its ACTIVE SANDBOXING FLAG SET, and §7.4.5 makes it one half of
   the FINAL SANDBOXING FLAG SET a later navigation's Document gets — so it is read twice, by the two places a
   Document of this navigable comes into existence (window_proxy.c's materialization and navigable.c's load).
   A CREATION FACT, like `is_popup`: no flow can change it, so unlike `url` there is nothing here for the delta
   to capture, and the per-flow answer comes from the INPUTS — an `<iframe sandbox>`'s attribute is a DOM read
   in the creating flow's own delta, and the navigable that read produced belongs to that flow. */
/* `creator_base_url` is HTML §7.4's `creatorBaseURL` — "if creator is non-null, set creatorBaseURL to
   creator's document base URL" — which §7.3.2.1's create-a-new-browsing-context-and-document gives the initial
   `about:blank` Document as its ABOUT BASE URL. NULL is the real answer for a navigable with no creator (the
   root) and for one created with an address (its Document comes from a response). It rides here for the
   reason `creator_policy` does: the initial Document is materialized lazily and by whichever same-origin
   document reads through the navigable first, whose base URL is not the creator's. It is the creator's BASE
   URL and not its address — a creator that ships `<base href>` passes on the base.
   WITHOUT IT a relative URL in a srcless `<iframe>` or a bare `open()` resolves against `about:blank`, whose
   path is opaque, so the URL parser FAILS rather than producing a wrong answer. */
/* `opener_policy` is HTML §7.3.2.1's INHERITED OPENER POLICY for the initial about:blank Document this
   navigable is created with: "if creator's origin is same origin with creator's relevant settings object's
   top-level origin, then set document's opener policy to creator's browsing context's TOP-LEVEL browsing
   context's active document's opener policy". §7.1.3's `unsafe-none` otherwise, which is a real answer and not
   an absence — a creator that is cross-origin with its own top inherits nothing. It is the CREATOR's decision
   and is stated here for the same reason `creator_policy` is: the navigable being created cannot be asked, and by
   the time its Document is materialized the creator's top may have been navigated. */
JSValue window_proxy_new(JSContext *ctx, uint32_t doc, const char *url, const Origin *origin, const char *name,
                         bool is_popup, SandboxFlags creation_sandbox_flags, OpenerPolicyValue opener_policy,
                         SerializedPolicyContainer creator_policy, const char *creator_base_url,
                         const char *top_level_url,
                         const Origin *top_level_origin, JSValueConst parent, JSValueConst opener);

/* §7.1.5's creation sandboxing flags for this navigable — see window_proxy_new. Asked only of a LOCAL proxy:
   a remote navigable's Documents are a peer instance's to create, so the set that would answer for them lives
   there and a value invented here would be a second answer to the peer's own question. */
SandboxFlags window_proxy_creation_sandbox_flags(JSValueConst proxy);

/* THE TOP-LEVEL CREATION URL THE DOCUMENTS OF THIS NAVIGABLE ARE CREATED UNDER. BORROWED — the proxy owns the
   bytes, and like every other string it has ever held they outlive it (see proxy_of), so a parked flow that
   still names an older one resumes onto live memory. NULL only for a REMOTE proxy, whose documents' realms are
   a peer's to build. */
const char *window_proxy_top_level_url(JSValueConst proxy);

/* HTML §8.1.3.1's TOP-LEVEL ORIGIN of the environments of this navigable's documents — the RECORD, because
   that is what every algorithm reading it compares: Permissions §5.1 step 5 generates its permission key from
   "settings's top-level origin" and §3.2 compares two keys with the default permission key comparison
   algorithm, which is "return key1 is same origin with key2" — §7.1.1, whose step 1 is an identity comparison
   a serialization cannot express. BORROWED: an origin lives for the agent (core/url/origin.h), so it sits
   inside the record a write captures exactly as `origin` does, and a navigation REPLACES the pointer rather
   than mutating what it points at. Asked only of a LOCAL proxy: a remote navigable's environments are built by
   the instance that holds its documents, and that instance answers §5.1 for them. */
const Origin *window_proxy_top_level_origin(JSValueConst proxy);

/* §7.4's "popup window is requested" for this navigable — §7.2.2.5's BarProps are the negation of it. */
bool window_proxy_is_popup(JSValueConst proxy);
/* HTML §7.3.2 "Browsing contexts"' is auxiliary for this navigable's browsing context, in the running flow. */
bool window_proxy_is_auxiliary(JSValueConst proxy);
/* HTML §7.3.2's one permitted sandboxed navigator: §7.3.1.7 step 8 sets it on a top-level traversable a
   document under the sandboxed navigation browsing context flag opened (`navigator` borrowed, dup'd; per flow),
   and §7.4.2.4 step 4.1 asks whether a source navigable is it. */
void window_proxy_set_one_permitted_sandboxed_navigator(JSContext *ctx, JSValueConst proxy, JSValueConst navigator);
bool window_proxy_is_one_permitted_sandboxed_navigator(JSValueConst proxy, JSValueConst navigator);
/* HTML §7.3.2.1 "Creating browsing contexts"' create a new auxiliary browsing context, for a top-level navigable
   that already exists: set is auxiliary and make `opener` (borrowed) its opener browsing context. Captured into
   the running flow's delta, with HTML §7.3.1.2's legacy-clone of the opener's traversable's storage shed.
   Asserts the navigable is top-level, not auxiliary and has no opener. */
void window_proxy_become_auxiliary(JSContext *ctx, JSValueConst proxy, JSValueConst opener);
/* Storage §4.3's storage shed a traversable navigable holds, in the running flow: the map
   core/storage/storage_shed.c keeps there, or JS_UNDEFINED while it is still the initial empty shed. Owned.
   Asserts `traversable` is a top-level navigable. */
JSValue window_proxy_session_shed(JSContext *ctx, JSValueConst traversable);
/* Gives the top-level traversable `traversable` the storage shed `shed` (consumed), captured into the running
   flow's delta. */
void window_proxy_set_session_shed(JSContext *ctx, JSValueConst traversable, JSValue shed);

/* §7.2.3's proxy for the realm that is ASKING — `window`, `self`, and the `source` of every message it
   posts. Its realm is this one and is already built, so nothing about it is deferred.
   `name` is the navigable's, and NULL is the host STATING THAT IT DOES NOT KNOW IT — this is the one navigable
   §7.4 did not create, so the browser may have been handed a name by a cross-origin document that set it before
   navigating, and `window.name` then reads as unknown external input. A host that loaded the document itself
   knows the answer is "" and says so.
   §8.1.3.1's TWO TOP-LEVEL FIELDS ARE READ OFF THE REALM THE HOST ALREADY BUILT, not passed in — the URL
   verbatim (realm_top_level_creation_url) and the ORIGIN by running §7.3.2.1 "Creating browsing contexts"'
   determine the origin over it with THIS AGENT'S origin as the source origin, which is the only source
   origin an origin-keyed agent cluster has.
   That is the standard's own answer for the two addresses a URL cannot carry an origin for: an `about:blank`
   top-level environment (§7.3.2.1 creates every top-level browsing context at that address) inherits the
   source, and a real address gives §4.7's tuple. */
/* `opener_policy` is §7.5.1's OPENER POLICY ROW of the Document the host built this realm for — §7.1.3's
   policy obtained from the response that created it (core/frame/navigation_params.h). This is the one
   navigable §7.3.2.1 did not create, so there is nothing to inherit: the host states what the response said,
   exactly as it states the address and the header list it came from. */
/* A navigable window_proxy_new just made has an initial about:blank with no referrer. */
void window_proxy_no_creator_url(JSValueConst proxy);

/* `parent` is HTML §7.3.1.3 "Child navigables"' PARENT NAVIGABLE, and it is an argument because it is the ONE
   fact about this navigable's place in a tree that the instance holding it cannot see. §7.3.1.3 defines the
   term over the link — a navigable "is a child navigable", "which means that its parent is non-null" — so a
   host that passes JS_UNDEFINED is not leaving a field blank, it is STATING that this navigable is a top-level
   traversable, and every algorithm that asks §7.3.1.3's question will answer accordingly.
   THAT STATEMENT USED TO BE MADE BY THIS FUNCTION AND WAS FALSE FOR THE COMMONEST CASE. A cross-origin child
   navigable is provisioned as a peer INSTANCE (SECURITY.md's origin-keyed agent cluster), whose root proxy is
   this mint — so the frames a security tool cares about most presented as top-level pages in the only heap that
   holds them, and §7.1.4.2 step 1, §7.2.2.4's `parent`/`top` and §7.5.9's subtree walks each returned a
   plausible answer about a page that does not exist. The parent travels on the `navigable.create` notice, as
   the identity core/frame/remote_object.h already crosses a navigable in, and reaches here through the host
   entry (engine/host/main.c).
   IT IS A NAVIGABLE OR NOTHING — a WindowProxy, remote or local, or JS_UNDEFINED. JS_NULL is the OPENER slot's
   absence and not this one's (window_proxy.c keeps the two spellings apart because §7.2.2.4 answers `parent`
   with the navigable itself at the top of a tree and `opener` with null).
   AND `creation_sandbox_flags` IS HTML §7.1.5 "Sandboxing"'s SET FOR THAT SAME NAVIGABLE, AN ARGUMENT FOR
   EXACTLY THE PARENT'S REASON. §7.1.5 computes it from the embedder ELEMENT's iframe sandboxing flag set and
   that element's node document's active set, both of which are in the instance that CREATED the navigable —
   so this instance can no more derive it than it can derive its own parent, and the two travel together on
   the `navigable.create` notice. A ZERO STOOD HERE, correct for a top-level traversable (whose §7.1.5 answer
   is a popup sandboxing flag set nothing filled) and correct for a cross-instance child only for as long as
   core/frame/navigable.c REFUSED to announce a sandboxed one; the announcement carries the set now, so the
   zero is a value the host states like the parent beside it. It is read back by §7.4.2.1's snapshot of this
   navigable's target snapshot params at every navigation this instance's root performs — so a peer that took
   the zero navigated a SANDBOXED frame's own document with the sandbox deleted. */
JSValue window_proxy_new_self(JSContext *ctx, uint32_t doc, const char *name, OpenerPolicyValue opener_policy,
                              JSValueConst parent, SandboxFlags creation_sandbox_flags);

/* THE ONE WindowProxy FOR A DOCUMENT — this agent's own when it hosts it, and otherwise a proxy over a
   navigable whose active document lives in ANOTHER WASM instance, minted here on the first ask and answered
   from a table on every ask after it. A remote one carries no Window — there is no local object to hold — so
   every read through it that reaches the active document is a cross-document operation the flow suspends on.
   IT IS ONE DOOR BECAUSE IDENTITY IS ONE FACT. `w[0] === w[0]`, `w.frames[0] === iframe.contentWindow` and
   `event.source === event.source` are page-visible identities over one navigable, and every one of them is
   false the moment two call sites each mint their own proxy for it — which is what the two mint sites this
   replaced did, one per created navigable and one per delivered message. A navigable arriving as an IDENTITY
   from a peer (core/frame/remote_object.c) resolves through this same door, so a name that comes home lands on
   the object this agent already had.
   `name` is the BROWSING CONTEXT's name (the iframe element's `name` attribute, or §7.4's target), NULL for
   none. `parent` is the parent navigable — this instance's own WindowProxy for a child navigable, JS_UNDEFINED
   for a top-level one — and `opener` is §7.2.2.4's, JS_NULL when the navigable was not opened by a script. All
   three describe the navigable at its FIRST ask; a later ask answers with the proxy that already exists,
   because the DOCUMENT is the identity and these are its state. */
JSValue window_proxy_for_document(JSContext *ctx, uint32_t doc, const Origin *origin, const char *name,
                                  JSValueConst parent, JSValueConst opener);

/* THE WindowProxy THIS AGENT ALREADY HOLDS FOR `doc`, or JS_UNDEFINED when it holds none — the half of the
   door above that may not mint, for a caller that has a document NAME and nothing else to build one from (an
   arriving identity's parent and opener slots). Owned on a hit.
   "HOLDS" IS ABOUT THE NAVIGABLE AND NOT ABOUT ITS ACTIVE DOCUMENT, which is the one thing a caller must not
   read past. §7.2.3 "The WindowProxy exotic object" makes the proxy the long-lived half of the pair, so a
   navigable whose Document THIS TIMELINE has never materialized and one whose active document §7.5.10
   "Destroying documents" has destroyed BOTH answer with the navigable: a realm is how an active document is
   reached and never how a navigable is named. A caller that needs the active document asks
   window_proxy_document_state or window_proxy_realm and may not infer it from a hit here — a hit says this
   agent has the navigable and says nothing whatever about what that navigable is showing. */
JSValue window_proxy_of_document(JSContext *ctx, uint32_t doc);

/* WHICH REALM OF THIS AGENT THE DOCUMENT NAMED `doc` IS, IN THE TIMELINE THAT IS ASKING — NULL when this
 * timeline has no Document for that name. This is the (document -> realm) direction HTML §7.3 states as "the
 * navigable whose active document is node's node document", answered from the NAVIGABLE because that is the
 * only place the answer can be per-flow.
 *
 * IT REPLACES AN INSTANCE-GLOBAL ROW, AND THE ROW'S FAILURE IS THE WHOLE ARGUMENT FOR THIS SHAPE. solver/world.c
 * kept one `JSContext *` per document, written by document_install and cleared by document_free, and those two
 * edges are exactly enough to keep it honest against a realm that is GONE and cannot make ONE value right while
 * TWO are live. A realm is per-flow state: `ProxyData`'s own `realm` is a POD field inside the record a write
 * captures, so a navigable's initial about:blank is materialized once per TIMELINE that reads through it, and
 * ANY TWO FLOWS suffice — a flow and the LOAD JOB it enqueued are two, with no fork anywhere. The row aborted on
 * the second write, by name, and that crash was doing protective work rather than being over-strict: holding
 * the LATEST or the FIRST would have handed a cross-instance read the wrong arm's realm.
 *
 * NO `JSContext *` ARGUMENT, AND THAT IS A GUARANTEE RATHER THAN A CONVENIENCE: it reads nothing but POD fields
 * through a bare JS_GetOpaque, so it materializes nothing and captures nothing, and it may therefore stand
 * inside a DCHECK CONDITION — which three of solver/engine.c's sixteen callers do, where a materializing call
 * would be the side effect §Offensive-programming bans in a condition (a realm built in dev and not in
 * release). What makes the answer this flow's with no ctx passed is that the COW machinery has already applied
 * the running flow's delta.
 *
 * NULL IS A REAL ANSWER AND NEVER "NOT FOUND", and it is ONE answer for FOUR states the caller may care about
 * telling apart. THIS SENTENCE SAID TWO, AND IT IS REWRITTEN RATHER THAN DELETED BECAUSE THE TWO IT NAMED ARE
 * THE TWO A READER RE-DERIVES: this agent holds no navigable of that name, and it holds one whose Document
 * THIS TIMELINE has never read through (navigable.h). The third is a navigable whose active document §7.5.10
 * "Destroying documents" DESTROYED in this timeline — its set-the-Document's-browsing-context-to-null step
 * runs and window_proxy_set_destroyed nulls the realm with it — and the fourth is a REMOTE navigable, whose Document is
 * a peer's and which this same table records, so the scan FINDS it and answers NULL. The retired sentence also
 * said a caller that merely needs to know "asks window_proxy_of_document, whose asserts separate the two", and
 * the indictment that stood here — that the entry "ABORTS on the destroyed third rather than answering it" —
 * IS DISCHARGED AND IS KEPT BECAUSE THE REASONING IS WHAT A READER RE-DERIVES: that entry ANSWERS now, for
 * every state in which this agent holds a navigable at all, and the `realm != NULL` assert is gone with the
 * one reading it offered. What moved is not the message but WHICH QUESTION the realm read was answering — a
 * navigable is identified by §7.2.3's proxy and never by a realm — so the four states above are four answers
 * to THIS lookup and are errors only at a caller that asked for an ACTIVE DOCUMENT.
 * ASK window_proxy_document_state FOR THE PARTITION. Only the NAVIGABLE can materialize the INITIAL case, so a
 * caller that needs it materialized holds the proxy and calls window_proxy_realm; the DESTROYED case has no
 * materialization at any time and its readable surface is §7.2.1's cross-origin list, answered from the record
 * with no realm at all. */
JSContext *window_proxy_realm_of_document(uint32_t doc);

/* HTML §7.3.1.2's top-level traversables of this agent whose active document this agent holds in the running
   timeline (not remote, not destroyed; an initial about:blank no read materialized counts): at most `cap` are
   written to `out`, BORROWED until the next navigable is minted or released, and the count is answered. Ctx-free
   for window_proxy_realm_of_document's reason. */
int window_proxy_hosted_top_levels(JSValueConst *out, int cap);

/* THAT NULL, PARTITIONED — one question with one answer, where the realm read above is one answer to four
 * questions. It is the same scan with the same guarantees: no ctx, no materialization, no capture, so it may
 * stand wherever that one stands.
 *
 * WHY A PARTITION AND NOT A LIST IN A CRASH MESSAGE. solver/engine.c's realm lookup aborted under a message
 * naming three candidate causes, and the state that actually fires on the cross-instance seam — a timeline
 * that ran `window.close()` and therefore holds a navigable with NO active document — was not among them, so
 * the crash sent its reader to materialize a Document for a browsing context that is null (which proxy_realm
 * refuses by name) or to a residual about HOST TIME (which that residual's own HOW-ITS-ABSENCE-SHOWS clause
 * correctly excludes, since it requires no flow-time caller on the frame list). A caller that can NAME the
 * state can take the one action that state admits; a caller handed three candidates guesses. */
typedef enum {
    /* this timeline holds a navigable of that name and its active document's realm is materialized */
    WP_DOC_ACTIVE = 0,
    /* §7.5.10 "Destroying documents" ran over this navigable's active document IN THIS TIMELINE: there is no
       active document, there will not be one, and §7.2.1's cross-origin list is what remains readable */
    WP_DOC_DESTROYED,
    /* the navigable exists and still shows the initial about:blank Document §7.4 created it with, which no
       read of THIS timeline has reached through — the one state window_proxy_realm materializes */
    WP_DOC_INITIAL,
    /* the navigable's active document is a PEER's: no realm of this heap is it, now or ever */
    WP_DOC_REMOTE,
    /* a navigable of this timeline presented it and a navigation has since replaced it, so it is not fully
       active (HTML §7.3.1 "Navigables"' active document; §8.1.7.1's runnable task) */
    WP_DOC_REPLACED,
    /* this timeline holds no navigable that is or was presenting it — never opened here */
    WP_DOC_NO_NAVIGABLE
} WindowProxyDocumentState;

WindowProxyDocumentState window_proxy_document_state(uint32_t doc);
/* The active Document of the navigable that presented `doc` in the asking timeline before navigations replaced it; `doc`
   itself where none did. */
uint32_t window_proxy_document_shown_since(uint32_t doc);

/* THE NAVIGABLE A VALUE NAMES, whichever of its two spellings it is: the value itself when it IS a
   WindowProxy, and the asking realm's WindowProxy when it is that realm's Window GLOBAL, stated here so a caller
   that must not tell the two apart (an encoder handing a navigable to another agent) cannot. JS_UNDEFINED when
   the value is neither. BORROWED. */
JSValueConst window_proxy_navigable_of(JSContext *ctx, JSValueConst v);

/* The ECMAScript value script is handed for `v`: a Window's navigable's WindowProxy, anything else itself
   (HTML §7.2.3). For a member answering with a value an algorithm holds, such as an event's target. BORROWED. */
JSValueConst window_proxy_script_value(JSContext *ctx, JSValueConst v);

/* §7.2.2.1's IS CLOSING. The proxy a page is holding stays the object it was — the spec files check that it
   does — and reports `closed` from here on. Captured into the RUNNING FLOW's delta, so a sibling arm that
   never closed the window still sees it open. Only ever a TOP-LEVEL traversable: ask
   window_proxy_is_top_level first, which is the early return §7.2.2.1 opens with. */
void window_proxy_set_closing(JSContext *ctx, JSValueConst proxy);
/* §7.2.2.1 step 3's and §7.3's own step 1's TEST — is closing ALONE, which is not what `closed` answers. A
   traversable that is closing has not been destroyed yet (its documents are still unloading), and a navigable
   whose document WAS destroyed was never closing at all, so a close path that asked `closed` would refuse to
   close a frame's container's traversable and would re-enter itself for a destroyed one. */
bool window_proxy_closing(JSValueConst proxy);

/* IS THIS NAVIGABLE A TOP-LEVEL TRAVERSABLE — §7.2.2.1's early return and §7.3's is-closing precondition, one
   fact asked from one place so both spellings of close() make the same test. */
bool window_proxy_is_top_level(JSValueConst proxy);

/* HTML §7.5.10 "Destroying documents" STEPS 6 AND 7, WHICH ARE ONE WRITE HERE.
 *
 * Step 6 is "Set document's browsing context to null" — the half of §7.2.2.1's `closed` that destruction owns,
 * and what §7.5.10 step 5's wait reads off each child navigable. Step 7 is "Set document's node navigable's
 * active session history entry's document state's document to null", and that is the NAVIGABLE letting go of
 * the Document: §7.3.1 "Navigables" says "a navigable's active document is its active session history entry's
 * document" and §7.4.1.1 "Session history entries" says "to get a session history entry's document, return its
 * document state's document", so step 7 makes this navigable's ACTIVE DOCUMENT null.
 *
 * THAT SECOND HALF IS THE ENGINE'S ONLY RECLAMATION EDGE, which is why the two may not be separate calls. A
 * realm is kept alive by its own function objects and those hang off its Window (core/frame/navigable.h), so
 * the navigable's reference to that Window is the ONE counted reference this engine holds to a child document's
 * entire realm. A destroy that set the flag and kept the Window announced a destruction and reclaimed nothing:
 * the count of live child realms could only ever rise, and a session that visits sites continuously has no
 * other way for one to fall. Written together, no site can perform one and forget the other.
 *
 * IT IS A REFERENCE DROP AND NEVER A FREE, and that distinction is what makes it safe with a flow parked inside
 * the document being destroyed. This write is per-flow like every other read of this record (it goes through
 * proxy_of), so a sibling arm that never removed the frame keeps its own binding and its own Window; and a flow
 * SUSPENDED in the destroyed document holds that realm through its own frames, jobs and delta, none of which
 * this touches. The realm therefore lives exactly as long as some world can still reach it, and dies as the
 * garbage CYCLE navigable.h describes when none can — decided by the collector, which is the only thing that
 * can decide it, rather than by whichever flow happened to run the destroy job. Written only by the destroy job
 * (core/frame/document_lifecycle.c). */
void window_proxy_set_destroyed(JSContext *ctx, JSValueConst proxy);
bool window_proxy_destroyed(JSValueConst proxy);
/* HTML §4.8.5's "ready for post-load tasks" for a remote child navigable's active document, as this agent learns it:
   the routed §7.5.8 load report (core/dom/document.h's DOCUMENT_LOAD_ROUTED_OP) for that document was taken in the
   running timeline. The setter is the report's taking; a navigation to another document answers false again. */
bool window_proxy_peer_loaded(JSValueConst proxy);
void window_proxy_set_peer_loaded(JSValueConst proxy);
/* Which reading of the person's display a top-level traversable's documents see (see the field in window_proxy.c),
   and the person's resize to the next one. Per flow. */
uint32_t window_proxy_display_call(JSValueConst proxy);
void window_proxy_set_display_call(JSValueConst proxy, uint32_t call);
/* Which Document this navigable shows (see the field in window_proxy.c): equal answers at two instants of one
   flow mean the active document was not replaced between them. Per flow. */
uint32_t window_proxy_active_document(JSValueConst proxy);

/* HOW MANY TIMES §7.5.10 "Destroying documents" STEP 7'S RELEASE HAS RUN — the ASK, counted where the release
 * is PERFORMED and never inferred from whether a realm came back.
 *
 * IT EXISTS BECAUSE THE OUTCOME IS GATED AND THE GATE MAY DECLINE FOR A GOOD REASON. A realm is given back
 * only once nothing holds it, and on a FORKING session something legitimately does: `window` is on this
 * file's PROXY_VALS, so cow_capture_host_record DUPS the child's Window into the delta of every flow that
 * reached this proxy while the slot was still set, and §NO BOUNDS never terminates those flows. A parked arm
 * is a timeline in which the frame still exists and is RIGHT to hold it. So `childRealmsMade ==
 * childRealmsPeak` is the EXPECTED steady state on a forking document until the frontier drains, and a census
 * of the OUTCOME cannot tell that correct refusal from a release that never ran — it fires on both. This
 * count is independent of every arm the gate has, because it answers "did anyone ask", which is a fact about
 * this codebase's own components and therefore the only kind an assert may stand on.
 *
 * IT IS A LIFETIME COUNTER AND MAY BE DIFFERENCED, unlike `navigable_realm_count()` and like
 * `navigable_realm_made()`: it states how many releases this agent has performed, never how many stand now.
 *
 * IT COUNTS ASKS ACROSS ARMS AND IS DELIBERATELY NOT COW-CAPTURED. `destroyed` is on the record and rewinds
 * with the flow, so a rewound arm that destroys the same navigable again performs a SECOND release and is a
 * second ask. "Did anyone ask" is a fact about the RUN; a per-flow count would answer it only for whichever
 * timeline happened to be current at the census, which is the question nobody is asking.
 *
 * IT IS NOT `childRealmRefsReleased`, which counts REFERENCE drops attributed to no origin (navigable.h). This
 * counts one spec step running.
 *
 * RESET BY window_proxy_free — a census of ONE agent, like navigable.h's three.
 *
 * RETIREMENT: this goes when the outcome itself becomes attributable — navigable.h's named residual (take-site
 * attribution over a GC object, so a host record holding another realm's Window is nameable) — because a row
 * could then asserts the outcome and name its holder, and the ask would no longer be the strongest decidable
 * claim. */
long long window_proxy_destroy_releases(void);

/* THE OTHER END OF THAT SAME WRITE, ASKED AT THE MOMENT A REALM DIES — the proxy-side half of the bracket
 * whose first half is the post-step-9 assert in window_proxy_set_destroyed. That one says "after the
 * transition this record names no realm and no Window"; this one says "at the instant a realm is torn down, no
 * record names it while having already given the Window back", and the two are about the ONE pairing the field
 * comment states: `realm` is a RAW BORROW that is only ever valid while `window` is set, because the Window is
 * what keeps a child realm alive at all. A record in the other combination is a live navigable holding a
 * JSContext this teardown is freeing, and the next read through it answers out of freed memory.
 *
 * IT IS NOT `window_proxy_destroyed`, AND THAT IS NOT A SPELLING CHOICE. A realm reaches its teardown by three
 * routes and `destroyed` is true on exactly one of them: §7.5.10's destroy sets it, a NAVIGATION does not (it
 * moves `realm` and `window` to the new document and leaves the superseded realm to the collector), and a
 * whole-graph collection does not either (a navigable nobody destroyed dies with the page). An assert reading
 * that byte would fire on the other two.
 *
 * NOR IS IT "`realm` no longer names this realm", which is the sentence a reader reaches for first and which
 * the collector makes false: this hook is reached when the realm's refcount hits zero, and for a CHILD realm
 * that is normally the cycle collector's doing (navigable.h), so the proxy is often unreachable GARBAGE in the
 * same sweep with its record not yet swept and `realm` still set. That state is safe precisely because the
 * Window is still held — a record still holding it could not have let the realm reach zero unless the
 * collector had already proved the whole cluster unreachable — which is why the Window is half of the
 * question rather than a detail beside it.
 *
 * A RECORD THE COLLECTOR HAS ALREADY TAKEN ANSWERS FALSE, and that is a POSITIVE STATEMENT rather than a
 * default filling a hole: the runtime releases the record whole, so a proxy with none holds no binding to
 * anything and nothing can read a realm through it. §7.5.10's own note is why that case exists at all — "Even
 * after destruction, the Document object itself might still be accessible to script, in the case where we are
 * destroying a child navigable" — so the proxy and the realm are two objects one collection may take in
 * either order.
 *
 * PURE: no allocation, no JS value touched, no reference taken, no page code run — it is called from inside a
 * collection (the realm-teardown hook fires there), where allocating or dup'ing would re-enter the walk that
 * is running, and where a COW capture would dup values onto an object being torn down. It reads the record
 * through JS_GetAnyOpaque for that same reason, and it tests the `window`
 * slot's TAG without dereferencing it, because the Window may itself already have been finalized. */
bool window_proxy_realm_dangling(JSValueConst proxy, JSContext *realm);

/* HTML §7.2.2 "The Window object"'s "A WINDOW'S NAVIGABLE" — "the navigable whose active document is the
 * Window's associated Document's, or null if there is no such navigable" — answered as "is it null". §7.2.2.4
 * "Accessing related windows" opens `top`, `parent` and `frameElement` with a test over it, so it is ONE
 * question three members ask and it is asked in ONE place.
 *
 * IT IS A FOURTH FACT AND NOT A SPELLING OF THE THREE ABOVE, AND THE DIFFERENCE IS WHEN IT BECOMES TRUE.
 * §7.5.10's step 7 is one writer, and §7.5.10's descendant form runs in parallel and queues a task per
 * document — so `window_proxy_destroyed` is not true until a job has run. §7.3.1.6's destroy-a-child-navigable
 * step 3 is the other, it is SYNCHRONOUS inside the tree mutation, and it is the one a page reads: §7.2.2.4's
 * own closing example asserts `iframeWindow.top === null` on the line after `element.remove()`. So this is a
 * WALK up §7.3.1.3's container relation rather than a field — removing one `<iframe>` severs one link and
 * leaves every container element below it intact, so a grandchild is detached by an ancestor's sever and by
 * nothing of its own. It stops at a link whose container element is in another instance, because what is above
 * that is the peer's tree. Per-flow, side-effect-free, and it runs no page code. */
bool window_proxy_navigable_null(JSContext *ctx, JSValueConst proxy);

/* "THIS NAVIGABLE'S BROWSING CONTEXT IS NULL" — the fact itself, rather than either of the two writes that
 * make it true, and the reader this record was missing.
 *
 * IT HAS TWO WRITERS AND THIS HEADER ALREADY SAYS SO: §7.5.10's destroy above ("set document's browsing
 * context to null") and §7.1.3.2's opener-policy group swap below, whose own paragraph opens by calling itself
 * "THE OTHER WRITER of §7.2.2.1's this's browsing context is null". What did not exist was one place to ASK,
 * so a caller that needed the fact reached for `window_proxy_destroyed` — which reports one writer — and was
 * silently wrong for the other. That is not hypothetical arithmetic: HTML §7.2.4 opens EVERY Location setter
 * and every Location method with "if this's relevant Document is null, then return", and a Location object's
 * relevant Document is null exactly when this is true, so a swapped-out window would have gone on to NAVIGATE
 * where the spec returns.
 *
 * IT IS NOT `window_proxy_closed`, which is a THIRD question: §7.2.2.1's `closed` is also true while a
 * traversable is CLOSING, and a closing traversable still has its browsing context and its documents. Three
 * facts, three readers; the one that folds two of them is the one that answers a member wrongly.
 *
 * IT HAS A THIRD WRITER, AND IT IS THE ONLY ONE PAGES CAN SEE. Both writers named above are the QUEUED
 * destruction and a navigation's swap; §7.3.1.6's destroy-a-child-navigable step 3 severs the container
 * relation SYNCHRONOUSLY, inside the tree mutation, and every observation of this fact in the corpus is made
 * on the line after `iframe.remove()`. `embedded-opener-remove-frame.html` states the difference in its own
 * structure — a removed FRAME's `opener` is checked immediately and a closed POPUP's behind a `step_timeout`.
 * So this takes `ctx` and asks window_proxy_navigable_null for that third disjunct rather than testing a byte,
 * and §7.2.2.1's `closed`, §7.2.2.4's `opener` and §7.2.4's relevant Document all reach it through here.
 * IT IS STILL NOT `window_proxy_destroyed`, which reports one writer of three. */
bool window_proxy_browsing_context_null(JSContext *ctx, JSValueConst proxy);

/* HTML §7.1.3.2 "Browsing context group switches due to opener policy", step 10 — THE OTHER WRITER of
 * §7.2.2.1's "this's browsing context is null", and the one that is not a destruction.
 *
 * Its note is the whole of it: "In this case we are going to perform a browsing context group swap.
 * browsingContext will not be used by the new Document that we are about to create." The navigation goes on to
 * build its Document in a NEW top-level browsing context, in a new group — which SECURITY.md's
 * `(browsing context group, origin)` key makes another WASM instance — and this record is what the page's own
 * handle on the window keeps pointing at. browsing-the-web's MAKE ACTIVE ("Set document's browsing context's
 * WindowProxy's [[Window]] internal slot value to window") goes through the DOCUMENT's browsing context, so on
 * an ordinary navigation the handle follows the navigable and on a swap it does not: it keeps the Window it
 * had, and `closed` is true about it from here on. That is the observable the opener sees, and severing the
 * opener link instead would leave it reading `closed === false` on a window real Chrome has already cut off.
 *
 * IT DESTROYS NOTHING, which is why it is not `window_proxy_set_destroyed`. The Document, its Window and its
 * realm are exactly where they were — a read through the handle still answers about THAT document — and
 * `window_proxy_destroyed` still answers false, so §7.5.10 may later run over this navigable in full and
 * reclaim it. Written by core/frame/browsing_context_group.c, which is where the swap is. */
void window_proxy_discard_browsing_context(JSContext *ctx, JSValueConst proxy);

/* THE SUBTREE WAIT — §7.4.2.4's totalTasks, §7.5.9 step 5's numberUnloaded and §7.5.10 step 5's
   numberDestroyed are one mechanism, on the navigable that is waiting and counted DOWN. `_set` records how
   many child navigables this one is waiting on, before any of them is queued; `_report` reports one child's
   completion. Per-flow, so two forked arms tearing down one subtree do not count into each other.
   PER OPERATION, because two of them can be in flight over one tree: a page's `unload` listener may remove an
   `<iframe>`, which starts §7.5.10 over a subtree while §7.5.9 is still counting children in it, and one count
   would let that destroy's report empty the unload's wait. `op` is the operation's index — core/frame/
   document_lifecycle.c names them, and WP_SUBTREE_OP_N is the record's capacity, asserted at every call so a
   fourth operation cannot be added without widening it. */
#define WP_SUBTREE_OP_N 3
/* WHAT A REPORT MEANS, and the three answers are three cases rather than a boolean and a fallback:
   LAST is the wait being over — the only moment the waiting navigable's own body may be queued;
   MORE is a sibling still outstanding;
   NONE is "no navigable above is running this operation", which makes the reporter the ROOT it was started at
   and is where the operation's continuation belongs. A frame removed on its own reports NONE to a parent that
   is not going anywhere; a boolean answer could not tell that from MORE, and the two want opposite things. */
enum { WP_WAIT_NONE = 0, WP_WAIT_MORE, WP_WAIT_LAST };
void window_proxy_child_wait_set(JSContext *ctx, JSValueConst proxy, int op, uint32_t n);
int  window_proxy_child_wait_report(JSContext *ctx, JSValueConst proxy, int op);
/* Whether the navigable waits on a child for operation `op`: a walk of it is in flight above that child. */
bool window_proxy_child_waiting(JSValueConst proxy, int op);
/* §7.4.2.4 check if unloading is canceled's unloadPromptShown and finalStatus ("canceled-by-beforeunload") as
   WP_PROMPT_* bits, kept on the navigable per flow: core/frame/document_lifecycle.c's check writes them on each
   navigable its walk is waiting at, so every task of one check reads what the others did. */
enum { WP_PROMPT_SHOWN = 1, WP_PROMPT_CANCELED = 2 };
int  window_proxy_unload_prompt(JSValueConst proxy);
void window_proxy_unload_prompt_set(JSContext *ctx, JSValueConst proxy, int bits);
/* THE PEER WAIT — a child navigable whose active document another agent holds reports through that agent, so the
   walk waiting on it keeps the continuation here instead of sending it: the peer is untrusted, and a continuation
   it echoed back could run any of them. `_set` records `after` (>= 0) when the operation is asked of the peer and
   asserts none is outstanding for `op`; `_take` answers it once and clears it, or -1 when none is outstanding,
   which a report from the peer that was never asked for reads. Per flow, like the subtree wait. */
void window_proxy_peer_wait_set(JSContext *ctx, JSValueConst proxy, int op, int after);
int  window_proxy_peer_wait_take(JSContext *ctx, JSValueConst proxy, int op);

/* §7.3.2.2's "browsing context A is FAMILIAR WITH browsing context B", asked as "is the INCUMBENT realm's
   browsing context familiar with the one `proxy` names" — which is the only form §7.2.2.1 step 6 uses, and the
   form in which A is a realm this instance is standing in rather than a second proxy to resolve.
   It is the standard's four-part disjunction over the navigable state this record already holds: same origin;
   A's top-level browsing context IS B; B is auxiliary and A is familiar with B's opener; or an ancestor of B is
   same origin with A. The third is what makes `w = open("https://other/"); w.close()` work — a cross-origin
   popup this document opened is familiar through its opener even though the origins differ. */
bool window_proxy_familiar_with(JSContext *ctx, JSValueConst proxy);

/* §7.2.1's member surface FOR ONE REALM, so a component that owns one of the cross-origin-accessible members
   (postMessage) installs it where every proxy of that realm sees it. OWNED: the caller frees. */
JSValue window_proxy_proto(JSContext *ctx);

/* §7.2.1's members on that prototype, built for ONE realm and declared into core/realm.h's list by
   window_proxy_init. A LOCAL proxy answers every one by reading its own Window in this turn. A REMOTE one
   answers the NAVIGABLE's own state — window/self/frames/globalThis/parent/top/opener/closed/name, plus
   close() — in this turn too, because the navigable belongs to the instance that created it; only a member that
   reads through to the ACTIVE DOCUMENT SUSPENDS the flow on a host request carrying (document, world,
   member).
   THE SURFACE IS NOT ONLY THIS COMPONENT'S. §7.2.1.3.1 CrossOriginProperties' thirteen names must ALL be own
   properties of it (a listed name the surface does not own is answered `undefined`, which §7.2.1.3.2's last
   step rules out), and three of them belong to other components: `postMessage` is window_message.c's and
   §6.6.6's `focus`/`blur` are core/html/focus.c's. Each is installed by its OWNER onto this one object — never
   restated here — and proxy_get_own's steps 4-6 assert per name that the object ended up with all thirteen. */
void window_proxy_install_proto(JSContext *ctx);
#if APICLIENT_DEV
/* Asserts every own key of this realm's §7.2.3 surface is a string that `global` (the realm's Window W) also
   owns. Called once W's per-document install column has run, the first point both are complete. */
void window_proxy_assert_surface_owned(JSContext *ctx, JSValueConst global);
#endif

/* WEB IDL §3.7.6 "Attributes"' `jsValue` FOR A MEMBER WHOSE ANSWER IS A NAVIGABLE — "the this value, if it is
   not null or undefined, or realm's global object otherwise", mapped onto the navigable it names. §3.7.7
   Operations carries the identical step, so `close()` uses it too.
   IT IS THE RECEIVER'S, NEVER THE REALM'S. A member of a [Global] interface installed once and answered out of
   `document_window_proxy(ctx)` answers for whichever navigable its realm has, whoever asks — and HTML §7.2.3.5
   step 3 hands a same-origin WindowProxy the OTHER document's getter with the proxy as receiver, so that is not
   a corner case but the ordinary cross-document read. The realm is the fallback for a MISSING receiver only.
   BORROWED, or JS_UNINITIALIZED with §3.7.6's TypeError pending — a receiver that does not implement Window is
   a throw and not an answer about some other window. */
JSValueConst window_proxy_this_navigable(JSContext *ctx, JSValueConst this_val);

/* THE SAME §3.7.6 SENTENCE, ANSWERED AS THE OBJECT RATHER THAN AS THE NAVIGABLE — the platform object the
   member was invoked on, which is what §7.2.2.4's opener setter's "DefinePropertyOrThrow(this, "opener", …)"
   and [Replaceable]'s CreateDataPropertyOrThrow write to. The two answers DIFFER exactly where the receiver is
   missing: the navigable is this realm's WindowProxy and the object is its GLOBAL, and a define aimed at the
   proxy lands where §7.2.3.5 answers out of §7.2.3's own surface and the page can never read it back.
   OWNED. Both are derived from ONE test of "null or undefined", stated in window_proxy.c. */
JSValue window_proxy_this_object(JSContext *ctx, JSValueConst this_val);

/* §3.7.6's OTHER SENTENCE — "If jsValue does not implement target, then ... throw a TypeError" — for
   target = Window, and answered WITHOUT a navigable lookup. window_proxy_this_navigable is the wrong function
   to reach for when all a member needs is the OBJECT: it DCHECKs on a foreign realm's Window because it cannot
   name that window's navigable, and [Replaceable]'s CreateDataPropertyOrThrow never asks which window it is.
   The two objects that implement Window are a Window (any realm's — the global carries the class) and a
   WindowProxy, which §7.2.3.5 step 3 hands the accessor as its receiver. Side-effect-free. */
bool window_proxy_implements_window(JSValueConst js_value);

/* WEB IDL §3.5 Security's `perform a security check`, WHOSE STEPS HTML §7.2.1.1 Integration with IDL DEFINES —
 * "Note: The HTML Standard defines how a security check is performed", in §3.5's own words. `type` is §3.5's
 * third input verbatim: "the type of the function object – "method" (when it corresponds to an IDL operation),
 * or "getter" or "setter" (when it corresponds to the getter or setter function of an IDL attribute)".
 *
 * IT IS THE OTHER HALF OF §7.2.1, AND THE HALF WITH NO PROPERTY LOOKUP UNDER IT. §7.2.3.5 [[GetOwnProperty]]
 * filters what a cross-origin WindowProxy HANDS OUT, and that is the whole of what this component used to have
 * — which is exactly right for `otherW.setTimeout` and says nothing at all about
 * `setTimeout.call(otherW, f)`, where the function came from the READER's own window and the receiver was
 * carried past the lookup. Web IDL puts the check inside the function rather than beside the property for that
 * reason: create an operation function's try-list performs it BEFORE the brand TypeError and before the
 * overload resolution, so a cross-origin receiver is refused whatever the call spelling was, and a page tells
 * that SecurityError apart from a TypeError and from an answer.
 *
 * THE LIST IS DECLARED BESIDE THE MEMBERS AND IS NOT ASKED AT THE READ — §7.2.1.3.1 CrossOriginProperties's
 * thirteen records live at CROSS_ORIGIN in window_proxy.c, each carrying the [[NeedsGetter]] and
 * [[NeedsSetter]] the standard writes beside its [[Property]], and both halves are load-bearing: a filter that
 * refused everything would pass a test that only checks the throw, and `close`, `focus`, `blur` and
 * `postMessage` must go THROUGH with a cross-origin receiver while `location`'s getter and setter both do and
 * a Location `href` GETTER does not.
 *
 * Returns 0 when §7.2.1.1 RETURNS (the call proceeds) and -1 with its "SecurityError" DOMException pending.
 * `identifier` is the member's IDL identifier and must be a live string for the length of the call. */
typedef enum {
    WP_SEC_METHOD,   /* §3.5's "method" — an IDL operation */
    WP_SEC_GETTER,   /* §3.5's "getter" — an IDL attribute's getter function */
    WP_SEC_SETTER    /* §3.5's "setter" — an IDL attribute's setter function */
} WindowProxySecurityType;

/* ONE ENTRY OF §7.2.1.3.1 CrossOriginProperties ( O )'s return value, which the standard writes as a RECORD
   and not as a name: « { [[Property]]: "location", [[NeedsGetter]]: true, [[NeedsSetter]]: true }, … ». The
   type is declared with the check rather than beside either list because BOTH arms return one — the Window
   arm's thirteen live in window_proxy.c and the Location arm's two in core/frame/remote_location.h — and the
   §7.2.1.1 loop below reads them through the same three fields. An entry with neither flag is an OPERATION,
   which is precisely the shape §7.2.1.1's "type is method and e has neither [[NeedsGetter]] nor
   [[NeedsSetter]]" tests for; `{ [[Property]]: "replace" }` is the standard's own spelling of it. */
typedef struct {
    const char *name;      /* §7.2.1.3.1's [[Property]] */
    bool        needs_get; /* [[NeedsGetter]] — absent in the standard's record means false */
    bool        needs_set; /* [[NeedsSetter]] */
} CrossOriginProperty;
int window_proxy_security_check(JSContext *ctx, JSValueConst platform_object, const char *identifier,
                                WindowProxySecurityType type);

/* §7.2.1.3.1 CrossOriginProperties ( O )'s WINDOW ARM, ASKED BY NAME — its record, or NULL for a name the
   standard does not list. The check above answers "may THIS access proceed" for an object in this heap; this
   answers the prior question "is this name on the list at all", which is what the PERFORMING end of a
   cross-instance read has to ask before it runs a program for a member another instance named. Two callers,
   ONE list: a second table of the thirteen wherever the second question is asked is exactly the copy
   window_proxy.c's capture-time loop exists to make impossible. Side-effect-free; needs no realm. */
const CrossOriginProperty *window_proxy_cross_origin_property(const char *name);

/* §7.2.1.3.4 CrossOriginGetOwnPropertyHelper ( O, P )'s GETTER, CAPTURED PER REALM BEFORE ANY PAGE SCRIPT RUNS.
 *
 * WHAT THE STANDARD ASKS FOR IS NOT A PROPERTY READ. §7.2.1.3.4's accessor branch sets crossOriginGetter to
 * "an anonymous built-in function, created in the current realm, that performs the same steps as the getter of
 * the IDL attribute P on object O" — the getter's STEPS, reached without consulting the object's own slot. An
 * ordinary [[Get]] of the peer's global is a different operation and answers differently the moment the page
 * has written to the member: Web IDL §3.3.11 [Replaceable] says assigning to one of these "will result in an
 * own property with the same name being created on the object which has the value being assigned. This
 * property will shadow the accessor property" — so `window.length = 5` on the peer replaces the accessor
 * outright, and an ordinary read then answers 5 where a browser still answers the child-navigable count.
 * FOUR OF THE NINE ACCESSOR ENTRIES CARRY IT — HTML §7.2.2 The Window object's IDL marks `self`, `frames`,
 * `length` and `parent` [Replaceable]; `opener` is a writable `attribute any`, which a page replaces through
 * its own setter steps rather than by shadowing. Five of the nine members a peer can be asked for are
 * therefore page-writable, and NO test on the ANSWER can tell a replaced number from a real one — which is
 * why this is a capture and not a check.
 *
 * CAPTURED EAGERLY, AT THE ONE PER-DOCUMENT INSTALL EVERY REALM GOES THROUGH (core/platform.c's `window_proxy`
 * row, which sits after the `window` and `location` rows that install these nine). A capture on first use
 * would take whatever the flow that touched it first had already left on the global, which is the same defect
 * one level in: a baseline fact minted inside one flow's world. It is held in a PER-REALM slot for the reason
 * core/realm.h states — a getter is a function object of the realm that defined it, and a module static would
 * answer every document's question out of whichever realm was built first.
 *
 * `name` is one of §7.2.1.3.1's thirteen and its entry's [[NeedsGetter]] must be true; an entry with neither
 * flag is §7.2.1.3.4's OPERATION branch, which has no getter to run. OWNED: the caller frees. */
JSValue window_proxy_cross_origin_getter(JSContext *ctx, const char *name);

/* AND THE CAPTURE ITSELF — core/platform.c's per-document install column for this component. It runs after
   every row that installs one of §7.2.1.3.1's accessor members, and its own assert is what says so: a member
   installed later, or as something other than an accessor, aborts here naming itself rather than going quiet
   and leaving a peer to answer that one member out of the page's own global. */
void window_proxy_install_window_getters(JSContext *ctx, JSValueConst global);

/* AND WHETHER THAT RECEIVER IS THE ONE THE MEMBER'S OWN REALM ANSWERS FOR. An attribute whose value the realm
   ALREADY HOLDS is correct exactly while §3.7.6's idlObject is this realm's Window — normally true, because
   each realm installs its own getter over its own value and js_call_c_function sets ctx to the member's realm.
   A receiver lifted from another navigable onto this realm's accessor by hand is where the held value becomes
   this realm's answer to a question about a different window, and that is a DCHECK rather than a return.
   Side-effect-free. */
bool window_proxy_receiver_is_own_realm(JSContext *ctx, JSValueConst js_value);

/* The realm of the Window a member's receiver is, which Web IDL §3.7.6's getter steps answer about: a WindowProxy's
   active document's, or a Window's own. NULL for a proxy whose navigable was destroyed or is another instance's.
   Borrowed. */
JSContext *window_proxy_receiver_realm(JSContext *ctx, JSValueConst js_value);

/* §7.2.2.1's `closed` — a fact about the NAVIGABLE, so the Window's getter and the proxy's read the same answer.
   It is the spec's OR: true if the browsing context is null (the destruction ran) or is closing is true.
   Per-flow: captured into the running flow's delta, so a sibling arm that never closed it still sees it open. */
bool window_proxy_closed(JSContext *ctx, JSValueConst proxy);

/* §7.2.1's TWO RECORD-ANSWERABLE MEMBERS, FOR A CALLER THAT HAS A DOCUMENT NAME AND A MEMBER NAME AND NO REALM
 * OF THE TARGET — the receiving half of a cross-instance `windowproxy.get`. Returns 1 with `*out` set to the
 * member's value, or 0 with `*out` untouched; `member` is HTML §7.2.1.3.1 "CrossOriginProperties ( O )"' own
 * property name, which is the spelling the asking half writes into the record.
 *
 * THE TWO ARE `length` AND `closed`, AND THAT IS A PROPERTY OF THE STANDARD RATHER THAN OF THIS ENGINE.
 * HTML §7.2.2.2 "Indexed access on the Window object" makes one a COUNT — "The length getter steps are to return
 * this's associated Document's document-tree child navigables's size" — and HTML §7.2.2.1 "Opening and closing
 * windows" makes the other a pair of FLAGS this agent writes: "The closed getter steps are to return true if
 * this's navigable is null or its is closing is true; otherwise false." Both are facts §7.2.3's record
 * already holds, so neither needs the active document's realm REACHED, let alone materialized — which is why
 * this is the one entry a peer's read can be answered through when there is no such realm at all.
 *
 * `ctx` MAY BE ANY REALM OF THIS AGENT AND NEED NOT BE THE NAMED DOCUMENT'S, which is the whole point and is
 * sound for exactly these two: it is used to MINT the primitive (JS_NewInt32 / JS_NewBool) and to walk this
 * agent's own navigable records, never to reach into the document being asked about. A caller handing the value
 * onward must not read that permission any wider — see solver/engine.c's flow_perform, where the assert that
 * stops a member whose answer is an OBJECT being converted in the wrong realm is written.
 *
 * 0 IS `THIS ENTRY CANNOT ANSWER` AND NEVER A VALUE. It is 0 for a member that is not one of the two, and for a
 * document whose active Document is a PEER's or whose name this timeline holds no navigable of — and in those
 * last two the CALLER's own realm lookup aborts naming the work, which is strictly more than this entry could
 * say. Answering `length` 0 for either would be a count of a document this agent knows nothing about, reported
 * as a real one. */
int window_proxy_record_member_of_document(JSContext *ctx, uint32_t doc, const char *member, JSValue *out);

/* IS THIS ONE OF THE PROXY OBJECTS THIS COMPONENT MINTS? An implementation question, asked of values this
   component holds and about to read ProxyData out of. It is NOT the Web IDL type test — see below. */
bool window_proxy_is(JSValueConst v);

/* THE Web IDL TYPE `WindowProxy`, which is a different question. A page's own `window` is a WindowProxy (§7.2.2
   says `window`, `self` and `frames` all return one, the realm's [[GlobalThisValue]]), and the realm's global
   object implements Window as well and still reaches a page where the engine hands it out as a receiver, so it
   is admitted as itself. Takes ctx because "is it THIS realm's global" is asked of the realm. */
bool window_proxy_is_window(JSContext *ctx, JSValueConst v);

/* IS THE NAVIGABLE'S ACTIVE DOCUMENT IN ANOTHER INSTANCE? Asked of the world registry as "does this agent hold
   that document's realm" — never as "is it the document I am", which answers `true` for a same-origin sibling
   sitting in the same runtime. Asserts that the proxy's document and its Window agree, because a proxy where
   they disagree answers a cross-instance read out of the wrong heap. */
bool window_proxy_is_remote(JSValueConst proxy);

/* WHICH DOCUMENT the navigable's active document is — what the host routes a cross-document request by. */
uint32_t window_proxy_doc(JSValueConst proxy);

/* Sends core/frame/remote_op.h's `verb` about the peer document `proxy`'s navigable shows to the agent holding it
   (the document, the asking world with its ancestry, the addressee, then `operand` when not NULL) and returns the
   rendezvous for engine_host_answered. Every field's fit is CHECKed: a truncated name reaches no instance and a
   truncated addressee names a timeline this flow never committed to. Precondition: a running flow. */
uint32_t window_proxy_peer_request(JSContext *ctx, JSValueConst proxy, const char *verb, const char *operand);

/* The navigable of this agent showing peer document `doc` whose parent navigable is `ctx`'s document's (owned), or
   JS_UNDEFINED when there is none. `doc` comes from another instance's record, so a miss is that record's refusal. */
JSValue window_proxy_remote_child(JSContext *ctx, uint32_t doc);

/* The navigable's identity across navigations: the Document it was created presenting (HTML §7.3.1.3's
   initial about:blank, or an auxiliary's first), whose name every later active document's is minted below. */
uint32_t window_proxy_navigable_document(JSValueConst proxy);
/* The active document, in the running timeline, of the navigable `window_proxy_navigable_document` names, or 0
   when this timeline holds no live navigable of that identity (it was closed or destroyed). */
uint32_t window_proxy_active_document_of_navigable(uint32_t navigable);

/* The navigable's CURRENT active Window, as this flow sees it (owned). Crashes for a proxy whose navigable is
   in another WASM instance — that resolve is a host round trip and is not built; see window_proxy.c. */
JSValue window_proxy_window(JSContext *ctx, JSValueConst proxy);

/* THE ACTIVE DOCUMENT'S REALM, MATERIALIZED IF IT IS NOT YET (navigable.h). Only for a navigable this agent
   HOLDS — it crashes for a peer's, which is a suspend and not a realm. A same-origin document is in this heap
   and every read of it is answered in the asking turn, because the spec is synchronous there and a suspend
   would be OBSERVABLE. */
JSContext *window_proxy_realm(JSContext *ctx, JSValueConst proxy);

/* HAS THIS NAVIGABLE'S ACTIVE DOCUMENT BEEN MATERIALIZED YET? Asked by a walk over the navigable TREE, which
   must not build a realm just to look at it: an unmaterialized navigable holds the initial about:blank Document
   §7.4 created it with, and that Document has NO child navigables by construction — so "not materialized" and
   "no children" are the same answer, and materializing every navigable a forced-execution frontier ever created
   in order to ask is the heap exhaustion navigable.c's deferral exists to avoid. */
bool window_proxy_materialized(JSValueConst proxy);

/* HTML §6.4.1 Data model's values of a deferred navigable's active window, which §6.4.2's notification and
   consumptions set before anything has built that Window's realm (core/html/user_activation.c owns their meaning):
   `last` is JS_UNDEFINED where neither wrote it, else the unsafe moment of the notification or negative infinity
   where a consumption spent it; `history` is a byte of flags user_activation.c defines. Per flow. The read borrows `*last`; the write consumes `last` and asserts the navigable is
   hosted and deferred. proxy_realm hands both to the realm it builds (user_activation_adopt). */
void window_proxy_deferred_activation(JSValueConst proxy, JSValueConst *last, uint8_t *history);
void window_proxy_set_deferred_activation(JSContext *ctx, JSValueConst proxy, JSValue last, uint8_t history);

/* §7.2.2.4's `parent`, `top` and `opener` — the NAVIGABLE's, so a Window answers them from the same record its
   own WindowProxy does. One navigable, one answer, whether a page reads `parent` or `otherW.parent`. Owned. */
JSValue window_proxy_parent(JSContext *ctx, JSValueConst proxy);
/* THE NAVIGABLE THIS ONE IS NESTED IN, for an ENGINE walk rather than for `window.parent`: JS_UNDEFINED at the
   top instead of the proxy itself, because a walk up the tree wants "nothing above this". Owned. */
JSValue window_proxy_parent_navigable(JSContext *ctx, JSValueConst proxy);
/* §7.3.1.3's parent of the navigable an instance is rooted in, when the host states a peer's: `identity` is that
   navigable's identity record (core/frame/remote_object.h), kept as text because each timeline mints its own proxy
   for a peer's navigable. Stated once, at rooting, before any timeline takes the navigable. */
void window_proxy_state_peer_parent(JSValueConst proxy, const char *identity);
/* Whether its §7.3.1.3 parent is a peer's navigable, in every timeline, the baseline included: the statement. */
bool window_proxy_parent_is_peer(JSValueConst proxy);
/* That identity, or NULL for a navigable with no stated peer parent. Borrowed (interned). */
const char *window_proxy_peer_parent(JSValueConst proxy);
/* The asking timeline takes it: `parent` (borrowed) is that timeline's proxy for the stated navigable, written into
   this timeline's view of the parent slot. */
void window_proxy_take_peer_parent(JSContext *ctx, JSValueConst proxy, JSValueConst parent);
/* HTML §7.3.1.3 "Child navigables"' CONTAINER OF A NAVIGABLE — "the navigable container whose content
   navigable is navigable, or null if there is no such element". The container ELEMENT's wrapper (owned), or
   JS_NULL for a navigable nested through nothing (a top-level traversable, and every auxiliary one §7.3.1.7
   step 8 creates).
   IT IS RECORDED AT THE CREATE AND CONFIRMED AGAINST THE FORWARD EDGE, and both halves of that are what make
   it §7.3.1.3's relation rather than a second copy of it. RECORDED, because create-a-new-child-navigable is
   handed the element ("To create a new child navigable, given an element element") and sets the link as one of
   its own steps — so the reverse edge is written there, by the operation that has the element in hand, and is
   never searched for down a document tree afterwards. CONFIRMED, because §7.3.1.6's destroy-a-child-navigable
   severs the relation by clearing the ELEMENT's content navigable, which in this engine is a per-flow write on
   the wrapper (core/html/html_iframe.c) — so a stored pointer READ ALONE would keep naming an element the
   running flow has already detached, and would keep naming it in a sibling arm that detached it while this one
   did not. Reading the forward slot back IS the definition above, it costs one own-property read, and it is
   the only spelling in which the answer is per-flow without a second write to capture. */
JSValue window_proxy_container(JSContext *ctx, JSValueConst proxy);
/* §7.3.1.3's create-a-new-child-navigable step "Set element's content navigable to navigable", from the
   NAVIGABLE's side — the half html_iframe.c's slot on the wrapper cannot hold. ONE WRITER: §7.4's create
   (core/frame/navigable.c), which is the one algorithm that is handed a container element, and which asserts
   the pairing between having one and being a child navigable so a child cannot be created without it. */
void window_proxy_set_container(JSContext *ctx, JSValueConst proxy, JSValueConst element);

/* THE SAME LINK WHEN THE ELEMENT IS IN ANOTHER WASM INSTANCE, and it carries an ANSWER rather than an object.
 * SECURITY.md keys an instance on `(browsing context group, origin)`, so the navigable an instance is ROOTED
 * in is routinely a cross-origin `<iframe>` whose element belongs to the CREATING instance's tree — a member
 * whose value is an OBJECT does not cross an instance boundary at all until the remote-object handle exists,
 * and answering one by serializing it is how a cross-document read starts returning something that is not the
 * thing. What crosses instead is what that container ANSWERED: Permissions Policy §9.5's result for this
 * navigable, in the text core/permissions_policy/permissions_policy.h serializes an inherited policy into, or
 * that grammar's PERMISSIONS_POLICY_SERIALIZED_NO_CONTAINER.
 *
 * WHY THE ANSWER AND NOT THE ELEMENT'S FACTS: §9.5's two arguments are the container element and the origin of
 * the Document being created, and both of them belong to the creator — so §9.5 runs ONCE, where they are. A
 * peer re-running §9.7 would be a second site evaluating one algorithm, and it would need the container
 * document's whole permissions policy (its §9.8 steps read the DECLARED allowlists, at two origins), its
 * origin, and the `allow` attribute's bytes. A LIVE read is not the alternative either: §Security makes a
 * cross-instance read a suspend point, and a Document's install has no flow under it to suspend.
 *
 * STATED THROUGH core/frame/navigable.h's navigable_root_container, which is where the pairing with §7.3.1.3's
 * PARENT is asserted. NULL from the reader is "nobody stated it", which is not an answer: core/dom/document.c
 * crashes on it rather than reading it as §9.7 step 1's null container. BORROWED. */
void window_proxy_set_remote_container(JSValueConst proxy, const char *serialized_policy);
const char *window_proxy_remote_container(JSValueConst proxy);

/* AND HTML §3.1.3 "Ancestor origins"' INTERNAL ANCESTOR ORIGIN OBJECTS LIST FOR THAT SAME NAVIGABLE, when its
 * ancestors are in another instance — the sibling of the pair above and not a second spelling of it.
 *
 * IT IS A THIRD CROSS-INSTANCE ANSWER RATHER THAN A DERIVATION OF THE FIRST TWO. §3.1.3 takes a Document and a
 * referrer policy and reads three things this instance does not hold: the PARENT DOCUMENT's own internal list
 * (its step 5), that document's ORIGIN RECORD (its steps 9 and 10), and the CONTAINER ELEMENT (its step 6).
 * The parent identity on the provisioning record is not a substitute for any of them — it names a navigable,
 * and §3.1.3 reads a Document's recorded ancestry, which no identity carries.
 *
 * AND THE RECORD'S ORIGINS ARE NOT ENOUGH TO RUN THE STEPS AT THIS END, which is the sharp half. Step 10 asks
 * whether an ancestor "is same origin with parentDoc's origin"; §7.1.1 decides an opaque origin by IDENTITY
 * and every opaque origin serializes to the same three bytes `null`, so a peer comparing text would mask an
 * entry that is not the parent's the moment the parent is itself opaque — which is not an exotic case but the
 * `data:`-iframe one, where the child is in a peer instance precisely BECAUSE its origin is opaque. So the
 * creator runs §3.1.3 once, with all three inputs in one heap, and the finished list crosses as text.
 *
 * STATED THROUGH core/frame/navigable.h's navigable_root_ancestor_origins, which is where the pairing with
 * §7.3.1.3's PARENT is asserted: a navigable with a remote parent is a child navigable and its list is
 * non-empty; one with no parent is a top-level traversable and its list is empty. NULL from the reader is
 * "nobody stated it", which is not an answer — core/dom/document.c crashes on it rather than installing an
 * empty list, which would make a cross-origin frame report itself top-level. BORROWED. */
void window_proxy_set_remote_ancestor_origins(JSValueConst proxy, const char *serialized_list);
const char *window_proxy_remote_ancestor_origins(JSValueConst proxy);

/* AND HTML §15.3.2 "The page"'s CONTAINER FRAME ELEMENT for that same navigable: the `marginheight` and
 * `marginwidth` its container element maps to pixel lengths, as core/css/css_presentational_hints.h serializes
 * them. The element is in the creating instance, so the creator composes the answer from it and the answer
 * crosses; the body element's own attributes outrank it and are read here.
 * STATED THROUGH core/frame/navigable.h's navigable_root_frame_owner. NULL from the reader means the container
 * is in this heap or there is none. BORROWED. */
void window_proxy_set_remote_frame_owner(JSValueConst proxy, const char *serialized_margins);
const char *window_proxy_remote_frame_owner(JSValueConst proxy);

/* HTML §15.3.2's SIZE of a child navigable: its container's content box (width, height in CSS pixels) as the
 * embedder's last update the rendering laid it out (core/frame/viewport.h's viewport_size_child), which a
 * peer child is stated as a routed record, as Chromium sends a RemoteFrame's FrameVisualProperties. Zero until
 * then. The read answers how many times it has changed on this path; the write answers whether it changed, and
 * counts the change. Per flow. Asserted to be a child navigable's proxy. */
uint32_t window_proxy_container_box(JSValueConst proxy, double out[2]);
bool window_proxy_set_container_box(JSValueConst proxy, const double box[2]);

/* AND §7.2.2.4's `opener` AS THE NAVIGABLE IT IS, for the same reason: `opener` maps this document's own
   navigable onto the GLOBAL, which is the right answer for a page reading the member and the wrong one for an
   engine walk — a Window is not a WindowProxy, so a walk handed it asks "is this a proxy", is told no, and
   silently walks nothing. JS_NULL when the navigable was not opened by a script. Owned. */
JSValue window_proxy_opener_navigable(JSContext *ctx, JSValueConst proxy);
JSValue window_proxy_top_of(JSContext *ctx, JSValueConst proxy);
/* THE TOP-LEVEL TRAVERSABLE'S NAVIGABLE, which is NOT what `top` answers and that difference is load-bearing.
   `window.top` of the asking realm's own navigable is that realm's GLOBAL, because `window === window.top` is
   an identity every page rests on; an ENGINE walk over the navigable tree (HTML §8.1.7.3 step 2's document
   list) wants the WindowProxy in every case including that one. A walk handed the scriptable answer reaches a
   Window, asks "is this a proxy", is told no, and silently walks NOTHING. Owned. */
JSValue window_proxy_top_navigable(JSContext *ctx, JSValueConst proxy);
JSValue window_proxy_opener(JSContext *ctx, JSValueConst proxy);
/* §7.2.2.4's `opener` SETTER, null branch: DISOWN the opener — the link is severed on the NAVIGABLE, so every
   later read of it (this Window's `opener`, the proxy's) answers null and no own property is defined. It is
   the half of that setter that is not Web IDL's replace-with-a-value, and it is a real state change rather
   than a value assignment, which is why it lives on the navigable. Per-flow: captured into the running flow's
   delta, so a sibling arm that did not disown still has its opener. */
void window_proxy_disown_opener(JSContext *ctx, JSValueConst proxy);
/* HTML §7.2.2.1 "Opening and closing windows", the window open steps, step 16.2 — "if noopener is false, then
 * set targetNavigable's active browsing context's OPENER BROWSING CONTEXT to sourceDocument's browsing
 * context". THE OTHER WRITER of the same link `window_proxy_new` sets at creation, and the one an EXISTING
 * navigable needs.
 *
 * WHY IT DID NOT EXIST AND WHAT ITS ABSENCE LOOKED LIKE. Every opener this engine had was set at CREATION, by
 * the create that mints an auxiliary navigable — which is right for `open(url)` and answers nothing at all for
 * `open(url, name)` that finds a navigable ALREADY THERE. §7.3.1.7's rules answer that call with an existing
 * navigable and windowType "existing or none", and step 16.2 is the only step that links it back; with no
 * setter there was no step, so `window.open("/x", "<an existing iframe's name>")` navigated the frame and left
 * its `opener` null for ever. `embedded-opener-remove-frame.html` fails on that line — its FIRST assert,
 * before any of the removal behaviour it is named for — which is why the file reads as a detach test and is
 * really an opener test that never gets past its own setup.
 *
 * IT IS A STATE CHANGE ON THE NAVIGABLE, not a value assignment, which is the same statement `disown` above
 * makes and the reason the pair lives here rather than in §7.2.2.4's Web IDL setter: that setter's non-null
 * branch is [Replaceable]'s DEFINE (it shadows the accessor with an own data property on the receiver and
 * changes no browsing context at all), while this one is what a page then READS through it.
 * `opener` is BORROWED — this dups it. Per-flow: captured into the running flow's delta through the accessor,
 * so an arm that opened a named window links an opener its sibling does not have. */
void window_proxy_set_opener(JSContext *ctx, JSValueConst proxy, JSValueConst opener);

/* IS THE NAVIGABLE'S ACTIVE DOCUMENT SAME ORIGIN WITH THIS ONE? §7.2.1's check — §7.1.1's SAME ORIGIN over
   two origin RECORDS (core/url/origin.h), so its step 1 is a nonce comparison and an OPAQUE origin is same
   origin with ITSELF and with nothing else. A `data:` document's `about:blank` child is that case, and
   §7.3.2.1's determine the origin makes the pair on purpose.
   IT IS NOT THE "IS THIS ORIGIN OPAQUE" QUESTION, and it used to be reached as one: a serialized comparison
   answered false for every opaque origin, so §7.2.6.3's disabled clause, Storage's storage key and the file
   picker's first check all got the answer they wanted from the wrong predicate. They ask origin_is_opaque
   directly now — see each of those files. */
bool window_proxy_same_origin_of(JSValueConst proxy);

/* IS THE NAVIGABLE'S ACTIVE DOCUMENT SAME ORIGIN-DOMAIN WITH THIS ONE? §7.1.1's OTHER algorithm, and
   §7.3.1.3 "Child navigables"' `content document` filters `iframe.contentDocument` by THIS one rather than
   by the check above. They differ exactly where `document.domain` has been set, which is now a member
   (core/dom/document_domain.c).
   IT TAKES A REALM WHERE THE SAME-ORIGIN CHECK DOES NOT, and that asymmetry is the spec's: same ORIGIN may be
   answered against the agent's one record because every origin in this heap is same origin with it, while a
   DOMAIN belongs to a DOCUMENT — so this compares against the ASKING realm's Document's origin. */
bool window_proxy_same_origin_domain_of(JSContext *ctx, JSValueConst proxy);

/* IS THIS ENVIRONMENT'S ORIGIN SAME ORIGIN WITH ITS TOP-LEVEL ORIGIN? — the question HTML §4.10.5.4's
   showPicker() step 2, Permissions §5.1 step 4's default 'self' allowlist and File System Access §2.2's and
   §3.1's SecurityError checks each ask of the CURRENT realm, and which each of them had written out for
   itself: fetch the top-level traversable's navigable and ask §7.2.1 of it. Three copies of one sentence is
   three chances for one case to be read differently.
   A TOP-LEVEL DOCUMENT IS ITS OWN TOP, so the answer is true for one — INCLUDING one whose origin is opaque,
   because §7.1.1 step 1 says an opaque origin is same origin with itself. A caller that also wants the opaque
   case refused asks for it, which is what File System Access §3.1's verify does: its steps 1 and 2 are two
   checks, and they were one only while this predicate answered false for an opaque origin. */
bool window_proxy_same_origin_with_top(JSContext *ctx);

/* THE BROWSING CONTEXT'S NAME, as this flow sees it — "" when it has none. HTML §7.2.2.3 "Named access on the
   Window object" matches against it, so the walk that answers `window.myFrameName` needs to read it.
   BORROWED. */
const char *window_proxy_name(JSValueConst proxy);

/* §7.2.2.1's name as the attacker source it is where nobody stated it, and its display shape. */
#define WINDOW_NAME_SRC   "window.name"
#define WINDOW_NAME_SHAPE "{" WINDOW_NAME_SRC "}"

/* §7.2.2.1's `name`, READ AND WRITTEN THROUGH THE ONE PLACE IT LIVES. A Window and its WindowProxy are two
   spellings of one navigable, so `window.name` inside a document and `w.name` from its opener are one attribute
   of one record — window.c answers the global's accessor from here rather than from a second source. The value
   is CONCRETE where the navigable's name was stated (§7.4 states it) and CONCOLIC where it was not, which is
   the navigable the instance started in. */
JSValue window_proxy_name_value(JSContext *ctx, JSValueConst proxy);
/* Whether window_proxy_name_value would answer the attacker source WINDOW_NAME_SRC rather than a stated name, so
   a reading machine can rest before the read (concolic_source_cut_due). Reads the fields the value is read from. */
bool window_proxy_name_is_source(JSContext *ctx, JSValueConst proxy);
/* The navigable's name becomes unknown again, as one a cross-origin opener set: what a fresh open of this
   page gives the new document, since §7.2.2.1's open names the new navigable after the opener's target. */
void window_proxy_name_forget(JSContext *ctx, JSValueConst proxy);
JSValue window_proxy_name_assign(JSContext *ctx, JSValueConst proxy, JSValueConst v);

/* The active document's ORIGIN RECORD, as this flow sees it — what §7.2.1's same-origin check reads, and
   what a caller asking "is this origin opaque" (Storage's storage key, §7.2.6.3's disabled clause) asks
   origin_is_opaque of. BORROWED: an origin lives for the agent (core/url/origin.h). */
const Origin *window_proxy_origin(JSValueConst proxy);

/* NAVIGATE — REPLACE THE NAVIGABLE'S ACTIVE DOCUMENT while the proxy object stays the same, which is the whole
   reason a WindowProxy exists: a page holding `iframe.contentWindow` across a navigation holds the same object
   and reaches the NEW document through it.
   ALL SEVEN FACTS MOVE AT ONCE — realm, Window, document id, address, top-level creation URL, top-level
   origin, origin — because they are one binding. An earlier attempt replaced the Window and the origin and
   left the REALM behind, so the two halves of one navigable named different documents; that is why they are
   one call and not seven setters. `top_level_url` and `top_level_origin` are the environment the CALLER built
   the new realm under: §7.4.2.2's navigate gives a TOP-LEVEL traversable's new environment `currentURL` and the
   new document's own origin, and leaves a nested navigable's pair where its creation put it ("If navigable is
   not a top-level traversable ... set topLevelCreationURL to parentEnvironment's top-level creation URL and
   topLevelOrigin to parentEnvironment's top-level origin"). The caller is the one that knows which, because it
   is a fact about the operation's target.
   PER FLOW: the whole record is captured into the running flow's delta at the accessor, so a sibling arm that
   never navigated still resolves this proxy to the document it knew, and a parked flow resumes into its own.
   `realm` is BORROWED — the agent owns every realm it built (navigable.c) — and the superseded one is NOT torn
   down here: a flow parked inside it resumes there, which is what makes it a time-travel entity rather than a
   page a browser could throw away. */
/* `opener_policy` is §7.5.1's OPENER POLICY ROW of the Document this navigation creates — "opener policy …
   navigationParams's cross-origin opener policy", obtained from the response the load fetched. It is the
   OPERATION's like every other argument here and is never read back off the navigable, which at this moment
   still holds the document being replaced. */
void window_proxy_navigate(JSContext *ctx, JSValueConst proxy, JSContext *realm, uint32_t doc,
                           const char *url, const char *top_level_url, const Origin *top_level_origin,
                           const Origin *origin, OpenerPolicyValue opener_policy);

/* The same replacement for a navigable whose incoming Document is in another agent (HTML §7.4.5 determined a
   response origin that is not this agent's, and §7.1.3.2 kept the browsing context): the proxy becomes remote
   over `doc`, a name this agent minted and does not host, at `url` and `origin`, and gives up the Window it held;
   a top-level traversable's environment moves to `url` and `origin`, a nested navigable's stays (HTML §8.1.3.1).
   PER FLOW, like the local form. The outgoing realm is not torn down, for the local form's reason. */
void window_proxy_navigate_to_peer(JSContext *ctx, JSValueConst proxy, uint32_t doc, const char *url,
                                   const Origin *origin);
/* That move for a navigable whose outgoing Document is unloaded first: `succeeded_by_peer` holds the incoming one, and
   `go_to_successor`, which HTML §7.5.10's destroy of the outgoing one runs where it would leave the navigable without a
   Document, performs the move; false where there is none. */
void window_proxy_succeeded_by_peer(JSContext *ctx, JSValueConst proxy, uint32_t doc, const char *url,
                                    const Origin *origin);
bool window_proxy_go_to_successor(JSContext *ctx, JSValueConst proxy);

/* HTML §7.5.1's OPENER POLICY ROW of this navigable's ACTIVE DOCUMENT — the value §7.1.3.2's group-switch
   check and §7.3.2.1's creation inheritance both read, and the reason the row is held on the navigable rather
   than on a Document object is in window_proxy.c beside the field: both readers walk from a browsing context
   to whichever Document is active in it, and a navigable holding the initial about:blank has no realm to hold
   one until something touches it. PER FLOW. Asked of a REMOTE proxy this CRASHES rather than answering
   `unsafe-none`, which is a legal value and would be indistinguishable from an answer. */
OpenerPolicyValue window_proxy_opener_policy(JSValueConst proxy);

/* THE NEGATION OF HTML §3.1.1 "The Document object"'s "is initial about:blank", asked of the navigable because
   a navigable still showing the Document §7.4 created it with has no realm to hold a Document-side field. §7.4
   creates every navigable with that Document, so `false` here plus an `about:blank` address IS the standard's
   fact. Testing the address alone is wrong in this tree: §7.4 step 14's load navigates to `about:blank` for
   real, and that document is not the initial one.
   THE NAME IS THE FIRST WRITER'S AND THE FLAG HAS TWO — window_proxy_navigate above, which replaces the active
   document, and window_proxy_clear_initial_about_blank below, which replaces no document at all. Read this as
   the standard's boolean, never as "was this navigable navigated", or the second writer reads as a lie.
   PER FLOW, through the same capture every other read of this record goes through. */
bool window_proxy_ever_navigated(JSValueConst proxy);

/* HTML §7.4.2.5 Aborting navigation's set the ongoing navigation, for a navigation §7.4.2.2 Beginning navigation
   begins on a navigable this agent holds: the navigable's ongoing navigation becomes a fresh navigation ID, which
   is answered. Per flow. */
uint32_t window_proxy_set_ongoing_navigation(JSValueConst proxy);

/* The same, set to null: the navigation is given up, and a child navigable stops delaying its parent's `load`. Per flow. */
void window_proxy_clear_ongoing_navigation(JSValueConst proxy);

/* The navigable's ongoing navigation as the running flow sees it: the ID of the navigation last begun on it, or 0
   for none. Per flow. */
uint32_t window_proxy_ongoing_navigation(JSValueConst proxy);
/* A javascript: URL's program is about to run in the navigable, and, once it has completed, whether a navigation of the
   navigable has begun since. Per flow. */
void window_proxy_script_program_begins(JSValueConst proxy);
bool window_proxy_navigated_by_script_program(JSValueConst proxy);

/* The navigation `navigation_id` has made its document, or has ended with none (a network error, a response that
   is no document). A child navigable then stops delaying its parent's `load` (HTML §7.3.1 Navigables' "is
   delaying load events"), unless a later navigation of it has begun. Per flow. */
void window_proxy_navigation_ended(JSValueConst proxy, uint32_t navigation_id);
bool window_proxy_delaying_load_events(JSValueConst proxy);

/* The form submission scheduled to navigate this navigable: the queued task of §4.10.22.3's plan to navigate, 0 for
   none. Chrome 155.0.8059.84 keys it on the target navigable where the standard keys it on the form (each form's
   planned navigation): a second submission into the same navigable in one task replaces the first, whichever form
   or document submitted it, and one form submitted into two navigables navigates both. Per flow. */
uint64_t window_proxy_planned_form_navigation(JSValueConst proxy);
void window_proxy_set_planned_form_navigation(JSValueConst proxy, uint64_t task);

/* HTML §8.4.1 "Opening the input stream" step 13's "Set document's is initial about:blank to false" — the ONE
   byte, and never routed through window_proxy_navigate: §8.4.1 replaces a Document's CONTENT while keeping the
   same Document object, so every other row of the binding a navigation moves is unchanged here. PER FLOW, so
   an arm whose script opened the document and a sibling standing on the unwritten page get different answers
   out of §7.4.4 "Non-fragment synchronous \"navigations\"" step 4. Called for a navigable a PEER holds this
   CRASHES: the flag is a fact about a Document in another agent's heap, and clearing it is a routed operation
   rather than a local write. */
void window_proxy_clear_initial_about_blank(JSValueConst proxy);

/* HTML §7.3's "IS CREATED BY WEB CONTENT" for a top-level traversable — one of the two disjuncts of §7.2.2.1's
   SCRIPT-CLOSABLE, and the one that decides whether `w = open(...); w.close()` closes a window whose session
   history has grown past a single entry. True for every navigable §7.4 created (window_proxy_new), false for
   the one the instance started in (window_proxy_new_self), which the host loaded. */
bool window_proxy_created_by_web_content(JSValueConst proxy);
/* Whether a page's window open steps created this navigable with an opener (HTML §7.3.2's is auxiliary at its
   creation), which an attack world's opener does not make true. The setter is the host's statement for a
   top-level traversable a peer created, made once while rooting it (navigable_root_opener). */
bool window_proxy_opened_by_page(JSValueConst proxy);
void window_proxy_set_opened_by_page(JSValueConst proxy);
/* States that a document at `url` is made in `proxy`, and answers whether it is the one an attack opens: the first of this
   agent's one top-level traversable that no page opened. One attack opens one address, so a document the run navigates to
   later, there or in another traversable, is never it. */
bool window_proxy_attacker_opens(JSValueConst proxy, const char *url);
/* The address an attack opens `proxy` at, or NULL for a navigable it does not open. Borrowed for the agent's life. */
const char *window_proxy_opened_address(JSValueConst proxy);

#endif
