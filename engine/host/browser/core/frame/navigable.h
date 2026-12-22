/* HTML §7.4 — creating a navigable, and where a same-origin about:blank child comes from.
 *
 * `window.open()` with no argument and an `<iframe>` with no `src` both produce a navigable whose initial
 * Document is `about:blank`. That Document has no response to take anything from, which is why HTML gives every
 * Document a §7.2.6 POLICY CONTAINER and has §7.4 CLONE THE CREATOR'S when there is a creator. The child
 * inherits its parent's CSP by the ordinary rule, not by an inheritance rule written for CSP — see
 * policy_container.h.
 *
 * AN INSTANCE IS AN ORIGIN-KEYED AGENT, so WHERE the child lives is decided by its ORIGIN. A SAME-ORIGIN child
 * is a second realm in THIS heap — HTML's similar-origin window agent — and its policy container is cloned by
 * an ordinary in-heap copy. A CROSS-ORIGIN child is another instance, and there the clone travels as the
 * creator's SERIALIZED policy on the create notice, which the container can do precisely because it is a flat
 * parse over one owned string: the clone that crosses an instance and the one that crosses a session are the
 * same operation.
 *
 * CREATION IS SYNCHRONOUS, AND THAT IS NOT A CONVENIENCE — IT IS THE SPEC. §4.8.5's iframe INSERTION STEPS
 * create the child navigable, so `frame.contentWindow` answers on the line after the append, and §7.4's
 * `open()` returns its WindowProxy at its own call site. Neither can round-trip to the host. This used to, and
 * the cost was not subtle: every host answered "not created" rather than host a second document, so
 * contentWindow was null and the whole of html/browsers read members of null.
 *
 * WHAT MAKES IT SYNCHRONOUS IS THE NAME. A document is named, and a document created by this one is named
 * "<my name>.<k>" — unique by induction with no allocator and no round trip (world.h). So the engine MINTS the
 * child and the host is TOLD, as a one-way notice. The host still owns routing, because only the trusted zone
 * knows which instance holds which document; what it no longer owns is the identity, which it never needed to.
 *
 * A HOST THAT WILL NOT HOST THE CHILD does not answer that by withholding a name — it simply never provisions
 * the instance, and every read through the proxy parks. That is a host gap, visible as a parked flow, rather
 * than a page-visible null that a page cannot tell from a popup blocker. */
#ifndef ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGABLE_H
#define ENGINE_HOST_BROWSER_CORE_FRAME_NAVIGABLE_H

#include <stdbool.h>

#include <stdint.h>

#include <lexbor/html/html.h>

#include "quickjs.h"
#include "quickjs-step.h"                 /* §7.4.3's reload is a machine: its first step runs the page's code */
#include "core/frame/navigate_event_fire.h" /* §7.2.6.10.4's fire, which §7.4.3 step 1 performs */
/* §7.1.7's POLICY CONTAINER in the form it crosses a seam — a Document is created with one and a navigable is
   created with the clone of its creator's, so both entries below take one. */
#include "core/dom/document.h"           /* DocumentKind — DOM §4.5's type and content type for a Document */
#include "core/frame/policy_container.h"
#include "core/frame/embedder_policy.h"   /* §7.1.4's item, which §7.1.4.2 checks a rooted navigable against */
#include "core/frame/opener_policy.h"     /* §7.5.1's opener policy ROW, which a rooted navigable carries */
#include "core/frame/sandboxing.h"
#include "core/frame/window_features.h"
#include "core/url/origin.h"
#include "core/mime/mime_type.h"   /* §7.4.5's computed type is a MIME type RECORD, not a header value */

/* THE TWO HALVES OF §7.4, AND THEY ARE DECLARED SEPARATELY BECAUSE THEY BELONG TO DIFFERENT OWNERS.
 *
 * Creating a navigable decides WHICH DOCUMENT it has; navigating it to an address FETCHES that address. The
 * first is semantics and belongs to the engine — a Lexbor parse, like every other document this engine holds.
 * The second is the NETWORK and belongs to the host, because SECURITY.md puts every byte of it behind the
 * trusted chokepoint and no engine-side code may reach it.
 *
 * THEY WERE ONE CALLBACK, AND THAT CONFLATION IS WHY ONE HOST DID BOTH AND ANOTHER SILENTLY DID NEITHER. The
 * builder took a `url` and was left to decide what to do with it: the conformance runner fetched, parsed and
 * installed; the PRODUCT host wrote `(void)url;` and returned a realm holding the empty about:blank Document.
 * So `window.open("/admin")` in the shipped engine produced a popup whose scripts never ran, with no assert, no
 * notice and nothing in the output to distinguish it from a page that genuinely had none — a surface reported
 * as explored that was never reached. A seam with two jobs lets a host implement one and look finished.
 *
 * A HOST THAT CANNOT FETCH IS NOT A HOST THAT NAVIGATES TO about:blank. It is a host missing a capability, and
 * §7.4 says so at the point the address arrives rather than handing back an empty document that reads as a
 * real one. */

/* THE NETWORK HALF IS A HOST-OWED ANSWER, not a callback — `document.fetch` (grammar at its writer), issued by §7.4 step
   14's load job and parked on until the host answers with `{url, body, headers}` (navigable.c). The `url` is
   Fetch §2.2.6 "Responses"' RESPONSE URL and is the field only a host can state: HTML §7.4.5 "Populating a
   session history entry" determines the loaded Document's origin over it, and a host is the only party that
   saw the redirect chain — a host that follows none states the address it was asked for, which is a statement
   about its own network rather than an absence. There is nothing for a
   host to install here, which is the point: a synchronous fetcher could only ever be implemented by a host
   whose network happens to be synchronous, and the product host's is the trusted zone's — every request parks
   the asking flow. The one shape that serves both is the one every other host-owed answer in this engine
   already uses, so the load uses it and a host that cannot answer leaves the flow parked, visibly, rather than
   silently keeping an empty document. */

/* HOW THIS AGENT BUILDS A REALM AROUND A DOCUMENT — declared by the HOST, called by §7.4 when the child is
 * SAME-ORIGIN.
 *
 * A same-origin child navigable is a second REALM in this heap, and it must get the SAME platform surface its
 * creator has: a child whose `window` is smaller is a different browser, and every fidelity answer measured in
 * it would be measured in the wrong one. WHICH surface that is belongs to the HOST — it is the host that
 * decides what this build exposes — so the host declares the builder once and §7.4 calls it.
 *
 * `dom` is the child's Document, ALREADY DECIDED: the empty about:blank one §7.4 creates, or the parse of the
 * address's bytes when there was an address and the fetcher answered. `url` is that Document's ADDRESS — a
 * FACT ABOUT IT, which `document.URL`, §4.4's base URL and Location are all built from — and NOT an instruction
 * to fetch anything; the fetch already happened, above, and the parse is the engine's. That distinction is the
 * whole of what was wrong before: the same argument meant "here is the address, do whatever you think that
 * implies", and one host read it as "fetch and parse this" while the other read it as nothing at all. */
/* `policy` is HTML §7.1.7's POLICY CONTAINER this document is CREATED with — §7.1.7's determine step has
   already chosen between the response's own and §7.3.2.1's clone of the CREATOR's, so the builder is handed
   the answer and never the choice. It travels with the parsed tree because a Document's container is built
   from BOTH (this build merges CSP §3.3's `<meta>` policies into the same CSP list), and a builder handed only
   the tree would silently install a document judged against its `<meta>` policies alone.
   ONE ARGUMENT AND NOT ONE PER ITEM: §7.1.7 makes a container one struct whose clone moves every item at once,
   and a seam that spelled the items separately is a seam the next item never reaches. */
/* `top_level_url` is HTML §8.1.3.1's TOP-LEVEL CREATION URL for the environment this realm is built with, and
   it is a SEPARATE argument from `url` because the two answer different questions and only sometimes agree.
   `url` is THIS document's address; `top_level_url` is the address of the environment at the top of the
   navigable's chain, which §8.1.3.5 reads to decide whether this realm is a SECURE CONTEXT and therefore which
   of Web IDL §3.3.13's members exist in it at all. They differ for every nested navigable — an `https` iframe
   inside an `http` page is not a secure context and an `about:blank` iframe of one is not either — so a
   builder handed only `url` would install a platform surface belonging to a document it is not building. */
/* `sandbox_flags` is §7.1.5's ACTIVE SANDBOXING FLAG SET for the Document this realm is being built for, and
   it is a SEPARATE argument from `policy` because §7.1.7's policy container does not contain one — five sites
   in this tree used to say it did. What the container contributes is one HALF of it, through the CSP `sandbox`
   directive alone (§7.1.5's CSP-derived sandboxing flags); the other half is the navigable's CREATION
   sandboxing flags, which come from the `<iframe sandbox>` attribute and the embedder's own set. Which of the
   two algorithms produced the set depends on WHICH ALGORITHM IS CREATING THE DOCUMENT — §7.3.2.1's create
   hands
   the initial about:blank the creation flags alone, §7.5.1's create-and-initialize hands a navigated Document
   §7.4.5's union — so the caller states the whole set and the builder never re-derives it. */
/* THE CONTAINER'S CSP LIST CARRIES CSP §2.2's SELF-ORIGIN, which is why a builder is never asked to derive
   one: §2.2 makes a list a struct of policies AND an origin, and the origin is the half the bytes do not
   contain (§2.2.2 states it from the RESPONSE's URL, while §7.3.2.1's clone hands the CREATOR's to a document
   that came from no response). A builder that answered it from `origin` would be right for an unsandboxed
   document loaded from its own address and wrong for both of those. */
/* `kind` is DOM §4.5 "Interface Document"'s TYPE AND CONTENT TYPE for the Document being built — HTML
   §7.5.1's two creation arguments, chosen by §7.4.5's load-a-document arm for a response and by §7.3.2.1
   "Creating browsing contexts" for the initial `about:blank`. A builder NEVER derives it: the arm is a fact
   about the response, which the builder does not have, and a builder that answered "text/html" would be
   stating the one thing every Document in this engine used to say whatever had been fetched. */
/* `permissions_policy` is PERMISSIONS POLICY §9.1's TWO RESPONSE HEADER FIELD VALUES, which HTML §7.5.1 runs
   "creating a permissions policy from a response" over. A builder NEVER derives them and there is nothing it
   could derive them FROM: they are a fact about the response, which the builder does not have, and §9.5's
   «[], []» — what a builder would fall back to — is the MOST PERMISSIVE declared policy there is, so a builder
   guessing here would answer `Enabled` for every feature the framed server withheld. */
/* `about_base_url` is HTML §7.4's ABOUT BASE URL for the Document this builds, or NULL. A builder NEVER
   derives it and there is nothing it could derive it FROM: §7.4.2.2 "Beginning navigation" takes it from the
   INITIATOR, so it is a fact about the operation this component is performing and not about the navigable
   being filled — the same sentence `policy` two lines up is carried with, and the same reason.
   IT CROSSES HERE RATHER THAN BEING WRITTEN AFTERWARDS because the Document RECORD does not exist until the
   builder has returned: core/dom/document.c builds it inside document_install and then runs §4.2.3's freeze
   and §4.8.5's iframe walk over the finished tree, both of which ask §2.4.3 "Document base URLs" for a base
   URL. A value written after the builder is a value written after those two have already been answered, which
   for an iframe srcdoc document is §2.4.3 step 1's assert on ordinary markup. */
/* `is_iframe_srcdoc` is HTML §4.8.5 "The `iframe` element"'s CLASS for the Document this builds — "the
   resulting Document must be considered an iframe srcdoc document", said of the Document produced by that
   section's step 1 and of no other creation. A builder NEVER derives it, and unlike the rows above it there
   is a WRONG derivation close to hand that looks right: the address. It is not the same question. §2.4.1's
   note says the class's URLs "only vary in their fragment", so the class is CONTAINED IN the match set, and
   the containment is strict at both ends — a DOMParser parse or a DOM §4.4 clone inside a srcdoc frame COPIES
   that address onto a Document no navigation made, and `<iframe src="about:srcdoc">` takes §4.8.5's
   `Otherwise` arm and is not of the class while §7.4.2.2 gives it an about base URL anyway. §2.4.3 reads the
   CLASS at its step 1 and a URL MATCH at its step 2, which is the standard telling them apart in one
   algorithm. It travels WITH the creation for the identical reason the row above does: the Document RECORD
   does not exist until the builder has returned, and this is the fact that decides what §4.2.3's freeze and
   §4.8.5's iframe walk are told when they ask §2.4.3 inside it. */
/* `time_origin` is the new environment's HR-TIME §4 time origin, borrowed, which the builder states to
   realm_install_intrinsics (core/realm.h) for the Document's navigation start time: the navigable's creation
   moment for §7.3.2.1's initial about:blank, JS_UNDEFINED (created by the build) for a navigation. */
typedef JSContext *(*RealmBuilder)(JSRuntime *rt, lxb_html_document_t *dom, const char *url,
                                   const char *top_level_url, const char *origin, DocumentKind kind,
                                   SerializedPolicyContainer policy,
                                   SerializedResponsePermissionsPolicy permissions_policy,
                                   SandboxFlags sandbox_flags,
                                   uint32_t doc_id, JSValueConst nav_proxy, const char *about_base_url,
                                   bool is_iframe_srcdoc, JSValueConst time_origin);
void navigable_set_realm_builder(RealmBuilder b);

/* BUILD THE REALM OF A SAME-ORIGIN NAVIGABLE THIS AGENT HOLDS. The answer is BORROWED, and that is a statement
 * about who owns a realm rather than a convention for this call: a realm is kept alive by its own function
 * objects (each holds a counted reference to the realm that defined it), those hang off the Window, and the
 * Window hangs off the navigable's WindowProxy — so a realm lives exactly as long as its NAVIGABLE is
 * reachable, and dies as a garbage cycle when it is not. Anything that took an owning reference would be an
 * external ROOT making its realm, and everything the realm reaches, permanently reachable. See navigable.c.
 *
 * WHEN IT IS BUILT IS DECIDED BY WHAT THE NAVIGABLE DOES, and the two answers are one spec sentence read from
 * both ends.
 *
 * A NAVIGABLE WITH AN ADDRESS IS MATERIALIZED AT CREATION, because §7.4 step 14 NAVIGATES it and navigating
 * RUNS THE DOCUMENT'S SCRIPTS. Those scripts owe nothing to the creator — a popup posts back to its opener
 * without the opener ever touching the proxy — so a realm built on first touch is a popup that never ran.
 * Twelve files in html/browsers reported nothing whatsoever for exactly that reason. This is not a cost
 * question: not running a document changes what the page DOES.
 *
 * A NAVIGABLE WITH NO ADDRESS IS MATERIALIZED ON FIRST TOUCH, and there the deferral genuinely has no
 * observable. `open()` and an `<iframe>` with no `src` hold the INITIAL about:blank Document §7.4 creates them
 * with; that Document has no scripts by construction, so nothing in it can run and the only way to observe it
 * at all is a read through its WindowProxy — which is where it is built. The navigable itself is fully there
 * meanwhile: named, counted by `parent.length`, nested, destroyable.
 *
 * THE DEFERRED HALF IS LOAD-BEARING, and it was measured rather than assumed. A forced-execution frontier holds
 * thousands of flows and each one's boot runs the same `open()` in its own world, so materializing every
 * never-touched about:blank is a platform per flow: the heap ran out at ~2030 flows, with the initial
 * about:blank parse itself failing to allocate. Building them all and paging the low-value tail to the cold
 * tier is the design that would remove even this line — a JSContext is not a snapshot, so that is a real
 * mechanism to build and not a rewording of the deferral. */
/* THE RESPONSE IS AN ARGUMENT, because fetching it is a SUSPEND and this function cannot suspend — it is
   called from `proxy_realm`, which answers a property read in the turn that made it. So whoever HAS a response
   passes it and whoever has none passes NULL, and the two are the same call: `body`/`body_len` are the bytes
   the address served (NULL for `about:`, and NULL for a fetch that failed — a browser showing an error page
   still has a navigable), and `csp` is the policy the Document is CREATED with, which is the response's
   `Content-Security-Policy` when there was a response and §7.2.6's inherited clone when there was not. WHOSE
   clone that is depends on the operation and only the caller knows: creating a navigable clones the CREATOR's
   (kept on the navigable, because a srcless child's realm is built later and by whichever document reads
   through it first), navigating one clones the INITIATOR's, the document whose script ran. */
/* `origin` is §7.3.1's answer for THIS document — the RECORD, because the identity is what a same-origin check
   compares and the host boundary below takes only its serialization (a host builds a realm; it does not decide
   a principal). It is asserted to be same origin with the agent's, which is what makes that split sound. */
/* `sandbox_flags` is §7.1.5's ACTIVE SANDBOXING FLAG SET for the Document being built, stated by the caller
   for the same reason `policy` is and answering a question the container cannot: §7.3.2.1's create gives
   the initial
   about:blank the navigable's CREATION sandboxing flags, and §7.4.5's navigation gives its Document the UNION
   of those and the response policy's CSP-derived flags. */
/* `about_base_url` is HTML §7.4's ABOUT BASE URL for the Document this builds — `creatorBaseURL` for §7.2's
   initial `about:blank`, and §7.4.5's INITIATOR base URL for a navigation whose destination is an `about:`
   URL. NULL for every Document that comes from a response, which is §2.4.3's null and the ordinary case. It is
   a parameter and not a read off anything, for the reason `policy` beside it is: whose base URL it is belongs
   to the OPERATION (the creator's for a create, the initiator's for a navigation) and never to the navigable
   being filled.
   THERE IS NO `is_iframe_srcdoc` BESIDE IT HERE, AND THAT IS A STATEMENT RATHER THAN AN OMISSION: this entry
   serves §7.2's initial `about:blank` alone — its own first assert REFUSES a response — and HTML §4.8.5's
   srcdoc arm is a NAVIGATION carrying a document resource, which reaches the stepped entry and never this
   one. A Document built through here is of that class in no reading, so the value it would be handed is the
   constant false, and a parameter that can only take one value is a knob a caller could get wrong for no
   capability at all. */
/* `created` is HTML §7.3.2.1's unsafeContextCreationTime the navigable was created at (window_proxy.c's record),
   borrowed: the initial about:blank's navigation start time, and so its Window's time origin. */
/* `content_type` is the RESPONSE's `Content-Type` value as Fetch §2.2.2's `get` joined it, and the ONE thing
   read off it here is HTML §13.2.3.2 "Determining the character encoding"'s transport-layer charset (through
   Fetch §3.5's legacy extract an encoding). It is NOT what decides which parse this Document gets — that is
   `computed_type` below, and the two are read by different standards from the same header. It rides beside
   `body`/`body_len` because it is a fact about the same response and about nothing else: the navigable cannot
   answer it, and a builder that guessed it would decide a document's encoding from nothing. NULL means THERE
   WAS NO RESPONSE: §7.2's initial `about:blank`, or an address whose fetch failed. That is not "charset
   unknown" — those Documents get DOM §4.5's utf-8 default — and it is a different fact from a response that
   carried no `Content-Type` header, which has bytes and reaches §13.2.3.2's other steps. */
/* `computed_type` is §7.4.5's "the COMPUTED TYPE of navigationParams's response" — MIME Sniffing §7's answer
   for this response, computed by the caller because that is where the response is. It is a SEPARATE parameter
   from `content_type` beside it because the two are different facts read by different algorithms: the header
   VALUE is what HTML §13.2.3.2 asks for a charset (through Fetch §3.5's legacy extract an encoding), and the
   COMPUTED type is what decides which parse the Document gets. Deriving the second from the first at the
   builder is what stood here, and it made a response with no `Content-Type` — the ordinary case for a server
   handler that sets no header — an untyped one that crashed instead of being sniffed.
   NULL means THERE WAS NO RESPONSE, in exact step with `body`: §7.2's initial `about:blank` and an address
   whose fetch failed have nothing to compute a type from and are HTML by §7.4. A response that carried no
   `Content-Type` HAS bytes and reaches this with a computed type like any other, because §7 always produces
   one. The pairing is asserted rather than trusted. */
JSContext *navigable_realm(JSContext *ctx, uint32_t doc, const char *url, const char *top_level_url,
                           const Origin *origin, JSValueConst nav_proxy, const char *body, size_t body_len,
                           const char *content_type, const MimeType *computed_type,
                           SerializedPolicyContainer policy,
                           const char *about_base_url, SandboxFlags sandbox_flags, JSValueConst created);

/* THE AGENT'S HALF: §7.4's `open` member, declared once. */
void navigable_init(JSContext *ctx);

/* Install §7.4's scriptable entry point — `window.open`. The origin an initial about:blank child inherits is
   THE AGENT'S (origin_agent), so it is not passed per document: an instance is an origin-keyed agent cluster,
   and a per-document principal would be a second answer to a question the agent already answers. `origin` is
   the serialization the host stated for this document, and it is here to be CHECKED against that one answer. */
void navigable_install(JSContext *ctx, JSValueConst global, const char *origin);

/* §7.4 STEP 14's NAVIGATE over a navigable that already has an active document — fetch the new document, build
   the realm its scripts run in, and hand both to §7.2.3's replace. Answers the SAME proxy (owned), because a
   navigation does not make a new one — that is the whole reason WindowProxy exists — or JS_UNDEFINED when the
   address does not parse, which §7.4 turns into a SyntaxError at the call site. */
/* Every navigable of this agent whose document it holds, in tree order (a container before what it contains,
 * siblings in their containers' tree order), as an Array of WindowProxy (owned). HTML §8.1.1 gives a
 * similar-origin window agent one event loop, so the consumers (§8.1.7.3's document list, §8.7's timer source,
 * the load lifecycle) ask about the agent, not one tree. The roots are the asking document's top-level
 * traversable, the group's other top-level traversables (an auxiliary navigable is its own), and every
 * navigable this instance was rooted in under a peer's parent (navigable_root), which no walk from a top-level
 * traversable reaches. Each caller applies its own filters; the order is the spec's. A peer's, destroyed or
 * unmaterialized navigable is not listed (an unmaterialized one holds §7.4's script-less about:blank). The walk
 * is iterative, since its depth is the page's iframe nesting. */
JSValue navigable_tree_order(JSContext *ctx);

/* HTML §7.4.2.2 Beginning navigation's navigate steps 14-15, for this realm's navigable navigated by this realm's
   document (so step 14.1's initiator is same origin with the active document): `requested` is "auto" or
   "replace", `url` the destination serialized. Answers "push" or "replace", a static string, since the answer
   outlives a park. */
const char *navigable_history_handling(JSContext *ctx, const char *url, const char *requested);

/* HTML §7.4.1.2 "Document state"'s POST resource: a request body and a request content-type
   (`application/x-www-form-urlencoded`, `multipart/form-data; boundary=…` or `text/plain`). Borrowed. */
typedef struct {
    const uint8_t *body;
    size_t body_len;
    const char *content_type;
} PostResource;

/* `document_resource` is HTML §7.4.2.2 "Beginning navigation"'s own third input, declared in the algorithm's
 * first sentence: "To navigate a navigable navigable to a URL url using an optional Document-or-null
 * sourceDocument (default null), with an optional POST resource, string, or null documentResource (default
 * null) …". This engine carries the STRING arm and nothing else, which is §4.8.5's srcdoc: *navigate an iframe
 * or frame* passes "the value of element's srcdoc attribute" and §7.4.5 "Populating a session history entry"'s
 * CREATE NAVIGATION PARAMS FROM A SRCDOC RESOURCE is the one algorithm that reads it back — "let
 * documentResource be entry's document state's resource … let response be a new response with URL
 * about:srcdoc, header list « (`Content-Type`, `text/html`) », body the UTF-8 encoding of documentResource, as
 * a body". NULL for every destination that has a response of its own.
 *
 * IT RIDES BESIDE THE ADDRESS AND IS NOT ENCODED INTO IT, because the address of every navigation that carries
 * one is the SAME four words. `about:srcdoc` names the constructor and the resource is the document; a scheme
 * that carried its own bytes would make every reader of a destination — the fetch, §7.1.7's determine step,
 * §7.3.2.1's determine-the-origin, §2.4.3's base URL — parse a document out of a URL to answer a question
 * about a URL. */
/* `post` is documentResource's POST resource arm, which §4.10.22.3's plan to navigate passes for a form submitted
   as entity body; NULL otherwise. At most one of `document_resource` and `post` is non-NULL (asserted).
   This entry cannot suspend, so it is for a navigation §7.4.2.2 owes neither the navigate event nor §7.4.2.4's
   transient activation question (asserted): §7.2.2.1 step 15's navigate of a traversable holding its initial
   about:blank, and §4.8.5's post-connection navigate of an `<iframe>` inserted with a `javascript:` src (whose
   scheme arm precedes the event), which passes §7.4.2.2's initialInsertion true. Every other caller is a machine
   over navigable_navigate_begin/_run or navigable_navigate_call. */
JSValue navigable_navigate(JSContext *ctx, JSValueConst proxy, const char *url, const char *document_resource,
                           const PostResource *post, const char *referrer_policy, bool initial_insertion);

/* What the page computed a navigation's `url` or string `document_resource` from, where that is unknown external
   input: a value whose example those bytes are, else JS_UNDEFINED. The load's request goes to the example's bytes
   and is recorded as the unknown, and the Document it creates keeps the value as its address
   (core/dom/document.h's document_url_value), so its own Location derives from the same source. A `url` whose value
   holds no example has no bytes: the caller passes NULL for them, and navigable_navigate_unknown performs what is
   left of the navigation. Borrowed. */
typedef struct {
    JSValueConst url;
    JSValueConst resource;
} NavigationComputed;
#define NAVIGATION_COMPUTED_NONE { JS_UNDEFINED, JS_UNDEFINED }
/* navigable_navigate over such operands. */
JSValue navigable_navigate_computed(JSContext *ctx, JSValueConst proxy, const char *url, const char *document_resource,
                                    const NavigationComputed *computed, const char *referrer_policy,
                                    bool initial_insertion);

/* HTML §7.4.2.2's navigate of `proxy`, past its sandboxing question, to `destination`: unknown external input with
   no example, so no address. The navigable keeps its active document; the navigation is
   recorded on the @H surface with what the run computed (the unknown, its provenance, the running path's marks)
   and its load job's request is declined by this engine before any host sees it, since a request holding a value
   with no example never leaves (solver/engine.h's engine_host_request_unaddressed). Borrows `destination`. */
void navigable_navigate_unknown(JSContext *ctx, JSValueConst proxy, JSValueConst destination,
                                const char *referrer_policy);

/* HTML §7.4.3 "Reloading and traversing"'s RELOAD, over the navigable whose ACTIVE DOCUMENT is this realm's.
 *
 * IT IS NOT "NAVIGATE TO MY OWN ADDRESS", and the difference is not academic — it is why this is its own
 * algorithm and not a call to navigable_navigate above with `document_url`. Three of its steps say so:
 *   — ITS DESTINATION IS THE ACTIVE SESSION HISTORY ENTRY'S URL, not the Document's. Those are two fields with
 *     two writers (core/frame/session_history.h), and §7.4.4's URL and history update steps move one without
 *     the other in the general case; reading the wrong one is how a reload would fetch an address the page
 *     never asked for.
 *   — §7.4.2.2 "Beginning navigation" STEP 15'S FRAGMENT ARM MUST NOT RUN. `https://x/y#a` reloaded satisfies
 *     every conjunct of that test — the destination equals the active entry's URL with exclude fragments set
 *     to true and its fragment is non-null — so routing a reload through navigate would answer
 *     `location.reload()` on any page with a fragment by firing `popstate` and fetching nothing at all.
 *     §7.4.3 has no same-document arm.
 *   — ITS NAVIGATE EVENT'S NavigationType IS "reload", which a router's own `navigate` listener branches on,
 *     and its destinationNavigationAPIState is the ENTRY's rather than the wrapper's default.
 *
 * IT IS A STEP MACHINE BECAUSE ITS FIRST STEP RUNS THE PAGE'S CODE. Step 1 fires a push/replace/reload
 * navigate event at the Navigation, which any `navigate` listener may cancel with `preventDefault()`, and a
 * cancelled reload fetches nothing. So `location.reload()` suspends inside its own call, siblings run, and it
 * resumes — the same conversion core/frame/location.c's setters and its assign/replace already took.
 *
 * WHOSE NAVIGABLE IT IS, ANSWERED BY THE REALM AND NEVER BY A PARAMETER. §7.4.6.1 says a reload "is always
 * treated as if it were done by the navigable itself, EVEN IN CASES LIKE parent.location.reload()", which is
 * also what makes reading the initiator's own facts here correct rather than the §scheduler violation it would
 * be for a navigation: for a reload the operation's initiator IS the target. And a Location's members run in
 * the realm that DEFINED them (core/frame/location.c's loc_assert_this_realm), so `parent.location.reload()`
 * already arrives in the parent's realm — `ctx` is the target navigable's active document either way.
 *
 * WHAT ITS LAST STEP COLLAPSES TO, and the one thing it costs, is stated at the enqueue in navigable.c and
 * asserted there rather than described here. */
typedef struct {
    uint8_t stage;                /* NAV_RELOAD_STAGES in navigable.c */
    /* §7.4.3 step 1.4's destinationURL — the ACTIVE SESSION HISTORY ENTRY's URL, taken WITH the operation as a
       string that parks. Between step 1's dispatch and step 4's job every `navigate` listener the page has
       runs, and any of them may push an entry or navigate; a machine that re-read the entry on resume would
       reload whatever a listener left behind. */
    JSValue url;
    NavigateEventFireWork fire;   /* step 1 */
} NavigableReloadWork;

void navigable_reload_start(NavigableReloadWork *w);
void navigable_reload_visit(JSContext *ctx, NavigableReloadWork *w, JSStepVisit *v);
/* §7.4.3 step 1's values, read at the moment the operation is CREATED. `userInvolvement` is "none" and
   `navigationAPIState` and `apiMethodTracker` are null — the defaults §7.2.4's `reload()` and §7.2.5's delta
   traverse step 4 call this with, its only callers — so step 1's "if userInvolvement is not `browser UI`" is taken and step 1.3 leaves
   destinationNavigationAPIState at the active entry's state. Each becomes a parameter with the caller that
   passes something else, which is §7.2.6.7's `navigation.reload()`. */
void navigable_reload_begin(JSContext *ctx, NavigableReloadWork *w);
/* THE ALGORITHM, DRIVEN. JS_STEP_CALL/JS_STEP_YIELD = return it, 0 = §7.4.3 has finished (its load is
   enqueued, or a `navigate` listener cancelled it — the caller cannot tell those apart and must not, because
   §7.2.4's `reload()` has no return value and a cancellation is not an error), JS_STEP_ABRUPT = it threw. */
int navigable_reload_run(JSContext *ctx, NavigableReloadWork *w, JSValue in, JSValue **out_cb, int *out_argc);

/* HTML §7.4.2.2 "Beginning navigation"'s navigate past its fragment arm, for a destination whose step the caller
 * reaches running the page's code: the cross-document navigate event ("If all of the following are true:
 * userInvolvement is not `browser UI`; navigable's active document's origin is same origin-domain with
 * sourceDocument's origin; navigable's active document's is initial about:blank is false; and url's scheme is a
 * fetch scheme, then … fire a push/replace/reload navigate event … If continue is false, then return"), then the
 * load navigable_navigate enqueues. A record a machine holds across the event's listeners, as NavigableReloadWork
 * is for §7.4.3; navigable_navigate_call is the same record behind a door for a caller that can only park. */
typedef struct {
    uint8_t stage;                /* NAV_NAVIGATE_STAGES in navigable.c */
    JSValue proxy;                /* the navigable (owned) */
    /* The destination, parsed and serialized before the event as §7.4.2.2 parses it, so a listener that moves
       the document's base URL cannot move it; with the referrer policy and documentResource (its POST arm
       [ArrayBuffer body, content-type], its string arm, or JS_NULL), the operation's inputs (owned). */
    JSValue url;
    JSValue referrer_policy;
    JSValue resource;
    /* While §7.4.2.4 waits on the source's transient activation (stage NAV_NAVIGATE_SANDBOX), `url` is the
       caller's unresolved url and these are the rest of navigable_navigate_begin's operands: sourceElement and
       formDataEntryList (owned, JS_NULL for none), the requested history handling ("replace" or "auto"), the user
       navigation involvement and exceptionsEnabled. */
    JSValue source_element;
    JSValue form_data;
    uint8_t handling_replace;
    uint8_t user_involvement;
    uint8_t exceptions_enabled;
    uint8_t ua_phase;             /* user_activation_transient_run's sub-sequence */
    /* The navigable's active window when the event began (owned): `navigation` is its navigation API, so the
       event fires in its realm, which is the source's only when the source navigates its own navigable. */
    JSValue target_global;
    NavigateEventFireWork fire;
} NavigableNavigateWork;

void navigable_navigate_start(NavigableNavigateWork *w);
void navigable_navigate_visit(JSContext *ctx, NavigableNavigateWork *w, JSStepVisit *v);
/* Begins §7.4.2.2's navigate of `proxy` to `url` (resolved against this realm's document) with documentResource
   `document_resource` or `post` (at most one non-NULL, as navigable_navigate's), `referrer_policy`, the requested
   NavigationHistoryBehavior ("auto" or "replace"), `user_involvement`, `source_element` (an Element of this realm's
   document, or JS_NULL; borrowed), `form_data_entry_list` (the FormData holding a form submission's entry list, or
   JS_NULL; borrowed) and exceptionsEnabled, sourceDocument being this realm's document. Answers true when `w`
   holds work for navigable_navigate_run to drive (§7.4.2.4's transient activation question, the navigate event,
   or both); false when the navigation was performed or refused
   without either, with navigable_navigate's answer in `*presult` (owned): the navigable for a navigation step 6
   refused with exceptionsEnabled false, and JS_EXCEPTION with a SecurityError pending for one refused with it true.
   The caller has routed a fragment navigation to §7.4.2.3.3 first. */
bool navigable_navigate_begin(JSContext *ctx, NavigableNavigateWork *w, JSValueConst proxy, const char *url,
                              const char *document_resource, const PostResource *post, const char *referrer_policy,
                              const char *requested_handling,
                              UserNavigationInvolvement user_involvement, JSValueConst source_element,
                              JSValueConst form_data_entry_list, bool exceptions_enabled, JSValue *presult);
/* The same over operands the page computed from unknown input (NavigationComputed). */
bool navigable_navigate_computed_begin(JSContext *ctx, NavigableNavigateWork *w, JSValueConst proxy, const char *url,
                                       const NavigationComputed *computed, const char *document_resource,
                                       const PostResource *post, const char *referrer_policy,
                                       const char *requested_handling, UserNavigationInvolvement user_involvement,
                                       JSValueConst source_element, JSValueConst form_data_entry_list,
                                       bool exceptions_enabled, JSValue *presult);
/* Drives the activation question and the event, then the load when it answered continue; `h` is the calling
   machine's header, which the activation question forks through. JS_STEP_CALL/JS_STEP_YIELD/JS_STEP_FORK = return
   it, 0 = done (`*presult` the navigable, owned, also when a `navigate` listener canceled it or §7.4.2.4 refused
   it with exceptionsEnabled false), JS_STEP_ABRUPT = it threw. */
int navigable_navigate_run(JSContext *ctx, JSStepHdr *h, NavigableNavigateWork *w, JSValue in, JSValue **out_cb,
                           int *out_argc, JSValue *presult);
/* navigable_navigate_begin and _run as a request the caller's machine parks on, for "auto" history handling and no
   documentResource: a call into a door whose state is the record, in the request buffer `cb` (at least
   NAVIGABLE_NAVIGATE_CB_SLOTS) under `phase`. The first leg answers JS_STEP_CALL or 0 when nothing was owed; the
   resume consumes `in` and answers 0, or a negative code when it threw. `url` is a String, or the unknown it was
   computed from (NavigationComputed's). For a link's activation behaviour. */
#define NAVIGABLE_NAVIGATE_CB_SLOTS 7
int navigable_navigate_call(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst proxy,
                            JSValueConst url, const char *referrer_policy, UserNavigationInvolvement user_involvement,
                            JSValueConst source_element, JSValue in, JSValue **out_cb, int *out_argc);
/* Enqueues the document-load job of a fresh open of this page at `addr`, on this realm's navigable (see
   core/frame/open_again.h and the residual at the definition). */
void navigable_open_again_load(JSContext *ctx, const char *addr);

/* HTML §7.4.2.3.2's evaluate a javascript: URL, queued as §7.4.2.2 step 21's task on the navigation and traversal
 * task source. It is not a fetch and not §7.4 step 14's load: the URL's own bytes are the program, run as a program
 * of the running flow rather than through a C `JS_Eval`, because it is page code that may loop, await or recurse
 * and has to park.
 * `doc` names the target navigable's active document, whose realm the task materializes if nothing has read
 * through the navigable yet. `url` is the serialized URL, whose scheme must be `javascript`. */
void navigable_evaluate_javascript_url(uint32_t doc, const char *url, bool initial_insertion);
/* §7.4.2.3.2 navigate to a javascript: URL's "if newDocument is null" arm for initialInsertion true, over the realm
   of targetNavigable's active document: the iframe load event steps of its container, while it is showing its
   initial about:blank. The scheduler calls it at the program's completion. */
void navigable_javascript_url_null(JSContext *target);
/* Its steps 1-3 over the serialized javascript: URL `url`: the script source, the UTF-8 decoding of the
   percent-decoding of `url` without its leading `javascript:`, a scalar value string of `*out_n` bytes. Owned. The
   @S navigation derivation reads the script source a candidate's address would run (solver/solve_url.c). */
char *navigable_javascript_url_source(const char *url, size_t *out_n);

/* HTML §7.3.1.7 "Navigable target names" — THE RULES FOR CHOOSING A NAVIGABLE'S **SECOND** RETURN VALUE.
 *
 * "Let targetNavigable and windowType be the result of applying the rules for choosing a navigable" is
 * §7.2.2.1's step 12, and §4.6.5 step 6 says the other half out loud — "let targetNavigable be THE FIRST
 * RETURN VALUE of applying the rules". Two values, and which of the two callers reads the second is the whole
 * shape of what happens next, so it is not an implementation detail this file may drop.
 *
 * WHAT DROPPING IT COST, because it was dropped and the price was three defects wearing three names.
 * §7.2.2.1 splits on this value: step 15 is the "new*" arm and step 16 the "existing or none" arm, and step 16
 * is where BOTH of the things an existing navigable needs live — 16.1's navigate, which happens only "if
 * urlRecord is not null", and 16.2's opener link, which has no counterpart in step 15 at all because a created
 * navigable got its opener from its create. With one unconditional navigate standing in for both arms:
 * `open("", name)` navigated where 16.1 does not; `open(url, "<existing name>")` never linked the opener; and
 * step 17's return, which asks this value FIRST ("if windowType is 'new with no opener', then return null")
 * before its noopener clause — a clause that EXCLUDES `_self`, `_parent` and `_top` — returned null for
 * `open(url, "_self", "noopener")`, a call that must answer with the WindowProxy of the navigable it just
 * navigated. One missing return value, three wrong answers, none of which looks like the others.
 *
 * ALL THREE ARE PRODUCED. `new with no opener` is §7.3.1.7 step 8.3.4's third assignment — "if
 * currentDocument's opener policy's value is `same-origin` or `same-origin-plus-COEP`, and currentDocument's
 * origin is not same origin with currentDocument's relevant settings object's top-level origin" — and
 * navigable_open evaluates it against §8.1.3.1 "Environments"' top-level origin of this navigable's own
 * environment. The clause carries TWO further assignments that leave through other arguments (the create's
 * name and its features' `noopener`), which is why that site asserts the three together rather than trusting
 * this value alone; see it for what its own crash used to say and got wrong.
 *
 * THIS PARAGRAPH SAID THE RULES PRODUCED TWO OF THE THREE AND CALLED THE CLAUSE A NAMED SUBPROBLEM, which was
 * true and is kept in outline because the reasoning that produced it is re-derivable and was wrong in a way a
 * reader will repeat: it held that an origin-keyed agent has one document origin, so there was nothing here to
 * compare against. The top-level origin is a field of an ENVIRONMENT rather than of the agent, and for the
 * cross-origin child navigable this clause is entirely about it is the TOP's origin — a different record, and
 * one this file was already reading for §7.3.2.1's inheritance.
 * RETIREMENT: this record goes when a peer root's own mint asserts that the top-level origin it was handed is
 * NOT this agent's on its child arm, because the distinction is then an exercised assertion rather than a
 * paragraph here. */
typedef enum {
    /* §7.3.1.7 step 2's INITIAL VALUE — the rules answered with a navigable that ALREADY EXISTED (steps 4-7:
       the empty name, `_self`, `_parent`, `_top`, or a find-by-target-name hit). §7.2.2.1 step 16 is its arm. */
    WINDOW_TYPE_EXISTING_OR_NONE = 0,
    /* §7.3.1.7 step 8.3's third option, whose step 8.3.2 sets this — a new top-level traversable was created.
       §7.2.2.1 step 15 is its arm. */
    WINDOW_TYPE_NEW_AND_UNRESTRICTED,
    /* §7.3.1.7 step 8.3.4's opener-policy clause — a COOP document whose origin is not its
       environment's top-level origin. §7.2.2.1 step 17 is its arm and returns null. */
    WINDOW_TYPE_NEW_WITH_NO_OPENER,
} WindowType;

/* HTML §7.3.1.7 "Navigable target names" — THE RULES FOR CHOOSING A NAVIGABLE, and NOTHING AFTER THEM.
   It used to be the rules PLUS an unconditional navigate, which is §4.6.5 step 11's tail and is the WRONG tail
   for §7.2.2.1 — see WindowType above for what that cost. Each caller now runs its own steps over the two
   values this answers with. TWO callers, and they are not variants of each other: §7.2.2.1's window open steps
   reach it after parsing a features string, and §4.6.5's FOLLOWING A HYPERLINK reaches it from an `<a>`'s
   activation behaviour with `noopener` read off `rel`. The rules for choosing a navigable are ONE algorithm; a
   second copy in the hyperlink path would be the second answer that is always subtly wrong.
   `target` IS THE TARGET ITS OWN ALGORITHM PRODUCED — the string the page passed to `window.open`, or the
   result of §4.2.3's GET AN ELEMENT'S TARGET — and NULL or the empty string means "no target", which §7.3.1.7
   step 4 answers with the CURRENT navigable. A caller wanting the other meaning states it: §7.2.2.1 step 5
   maps an empty target to "_blank" before applying these rules, and that mapping lives at that caller because
   it is that algorithm's step and not this one's.
   `source_element` IS §4.6.5 step 11's sourceElement — the `a`, `area` or `form` this navigation came from,
   and NULL for a script-initiated one. IT IS NOT DECORATION AND IT IS NOT OPTIONAL. §7.3.1.7's rules take any
   string, so the ONE difference between the two callers is invisible in the name they hand over: an element's
   target has passed §4.2.3 step 2's dangling-markup reset and `window.open`'s deliberately has not
   (`dangling-markup-window-name.html` asserts both halves). Without the element there is nothing here to assert
   against, and a call site that reads a `target` attribute raw joins the algorithm silently — which is how a
   window came to be named after smuggled markup. With it, that call site CRASHES.
   `out_window_type` receives §7.3.1.7's SECOND return value and is NOT optional — a caller that does not read
   it is a caller running one arm of a two-arm algorithm, which is the state this parameter exists to end.
   NO NAVIGABLE IS NAVIGATED HERE. An existing one is the caller's to navigate (§7.2.2.1 step 16.1 and §4.6.5 step
   11 disagree about an empty url), and a created one holds its initial about:blank for the caller's step 15 or
   step 11. `*out_at_destination` is true for the one exception, a noopener traversable, which is created in a
   new browsing context group at `url` (navigable_create) and owes no navigate; `url` is read only for it.
   Answers the chosen navigable's WindowProxy (owned), JS_NULL when step 8's sandboxed auxiliary navigation
   option creates nothing, or JS_UNDEFINED when a noopener destination does not parse. */
/* `post` is the POST resource a noopener destination's create navigates with (§4.10.22.3's entity body), or
   NULL; it is read only when `*out_at_destination` is set.
   The rules are asked in the order a step machine asks them, since step 8's first option (the popup blocker)
   asks §6.4.1's transient activation, a fork, and its third consumes user activation (§6.4.2), a step machine:
   `navigable_open_choose` answers steps 2-7's navigable (owned), or JS_UNDEFINED where step 8 requests a new
   top-level traversable; `navigable_open_sandboxed` is step 8's second option; and `navigable_open_create` is
   its third, after the caller found transient activation and consumed it (asserted unsandboxed). */
JSValue navigable_open_choose(JSContext *ctx, const char *target, const WindowFeatures *feat,
                              lxb_dom_node_t *source_element, WindowType *out_window_type);
bool    navigable_open_sandboxed(JSContext *ctx);
/* Whether the user agent "has been configured to not show popups" (step 8's first option): true unless a host
   configures otherwise before the agent runs. */
void    navigable_set_popup_blocker(bool enabled);
bool    navigable_popup_blocker(void);
JSValue navigable_open_create(JSContext *ctx, const char *url, const char *target, const WindowFeatures *feat,
                              WindowType *out_window_type, bool *out_at_destination, const PostResource *post,
                              const char *referrer_policy);
void navigable_free(JSContext *ctx);

/* HOW MANY CHILD REALMS ARE LIVE — the working set child_document's OOM `CHECK` names, asked of the only
   component that knows it. LIVE, not built: a realm leaves this count when it is torn down, which is when its
   navigable stops being reachable, so the number tracks reachable navigables rather than flows that ever made
   one. It exists because the alternative was inferring it from
   JS_ComputeMemoryUsage's `memory_used_*`, which is the runtime's MISCELLANEOUS bucket (every property array
   and every fast-array element vector lands in it) and answers a different question with a similar-looking
   number — see the @HEAP line in solver/engine.c. */
int navigable_realm_count(void);
/* The i'th live child realm, 0 <= i < navigable_realm_count(), borrowed: the list takes no reference, so the
   pointer is good until the collector tears the realm down. */
JSContext *navigable_realm_at(int i);

/* THE TWO NUMBERS THAT MAKE THE ONE ABOVE ANSWERABLE — see navigable.c's note beside the statics.
 * `made` is MONOTONE: every child realm this agent has ever recorded. `peak` is the HIGH-WATER of the live
 * count. Neither is a bound: nothing branches on either, and no realm is refused because of what they say.
 *
 * THEY EXIST BECAUSE A LIVE COUNT ALONE CANNOT TELL RECLAMATION FROM ABSENCE. `navigable_realm_count()` is
 * small both for a run that built no child realm and for a run that built a great many and reclaimed all of
 * them, and those are opposite facts about §A-CAPABILITY-MATERIALIZED-PER-FLOW's ceiling. With these, `made`
 * equal to `peak` says every realm this run built was alive at one instant — so NOT ONE was reclaimed, which
 * is the ceiling — and `made` above `peak` says at least one realm died while others were being made, which
 * is the reclamation having run.
 *
 * THAT COMPARISON IS A FACT ABOUT A RUN AND NOT ABOUT A STATE, which is why no DCHECK here makes it: there is
 * no instant at which "a realm has been reclaimed by now" is an invariant, so a should-never-happen would
 * fire on a run that had simply not reached its first collection. It is published on every host through
 * solver/result.c's `_heap`, and READ — not asserted — by test_forced.c's `realm-reclaim` row, which asserts
 * the ASK instead (`destroyStep9Releases`; see window_proxy.h). The outcome's gate may decline for a good
 * reason and the ask's cannot, and the paragraph below beginning "test_forced.c's `realm-reclaim` row runs
 * under SESS_EXPLORE" is where that was established.
 *
 * READ THEM BEFORE navigable_free, which clears all three: they are a census of ONE agent. */
int navigable_realm_made(void);
int navigable_realm_peak(void);

/* HOW MANY REFERENCES EACH LIVE CHILD REALM IS HELD BY, RIGHT NOW — the reading that says WHO is holding one,
 * where the three counters above say only THAT one is held.
 * WHY IT IS NEEDED AT ALL, stated as the measurement rather than as a suspicion: across 66 smoke logs whose
 * revisions all carry BOTH halves of the mark hook — checked by CONTENT at each revision and not by ancestry,
 * because that capability has a pure-deletion-then-restore in its history and every revision in the gap is a
 * DESCENDANT of the fix and WITHOUT it — 60 of 60 heap samples read `childRealms == childRealmsMade ==
 * childRealmsPeak`, at up to 71 realms made. So the documented cure is present in every measured run and not
 * one realm has ever been given back, and the question stopped being "is the cycle visible" and became "what
 * still names it".
 * IT WAS BUILT TO DISCRIMINATE TWO HYPOTHESES AND IT HAS ANSWERED A THIRD, on the cheaper side of both. The
 * two were a count O(1) and flat, meaning ONE undeclared edge and a bounded repair; or a count SCALING with
 * the flow count, meaning the holders are the flows, which the teardown's own assert names ("including a flow
 * parked inside it (its heap frames hold that realm's function objects, and those hold the realm)") and which
 * §NO BOUNDS makes STRUCTURAL, the repair being §7.5.10's destroy dealing with what is parked inside.
 * MEASURED, over the two smoke runs whose logs carry this reading — three samples hold a live realm at all:
 * `min == max` EXACTLY in every one, the per-realm count is CONSTANT WITHIN A RUN (one run reads it at both a
 * two-realm and a three-realm sample), and the total is exactly N times it. Between those two samples the
 * engine advanced, neither standing realm gained a reference, and the realm created in between arrived
 * holding the same constant.
 * AND IT WAS THEN PREDICTED RATHER THAN DESCRIBED, which is the whole of why it is worth this much space: the
 * identity above was read off two runs, written down as a claim about every run, and a later build's smoke —
 * at a revision its own stamp names, and carrying MORE live realms than either earlier run reached — read
 * `min == max` again and a total again exactly N times it. A sample that generates an identity cannot also
 * test it; this one was tested on a count it had never seen.
 * THAT RULES OUT THE FLOWS BY AN IDENTITY RATHER THAN A MAGNITUDE, which is what makes it worth quoting off a
 * corpus this small: flows park in PARTICULAR realms, so holders that were flows would make per-realm counts
 * DIVERGE and GROW — `min == max` forbids the first, a constant across samples forbids the second. It is not
 * the single edge either: it is some thousands. WHERE THEY WERE TAKEN IS NOW MEASURED, WHICH RETIRES THE
 * READING THIS PARAGRAPH USED TO PRESERVE —
 * `all taken at realm CONSTRUCTION and none accumulated by execution`, the thing anyone re-derives from
 * `min == max` and the thing no total can refute, since a realm that runs a script accumulates a reference
 * for as long as its bytecode lives and two realms that took the SAME number produce the identity either
 * way. Its stated retirement was a run showing a COMPILE origin at a
 * nonzero count, and realm_reclaim_probe.html beside this header is one: three realms holding the initial
 * about:blank and a fourth that ran one function read `js_create_function_post` as `[0,2,2]` — zero across
 * the plain realms, two on the scripted one — beside `JS_NewCFunction3` at 3868 per realm. So execution DOES
 * accumulate and construction outweighs it by three orders of magnitude, and the SPREAD is what said so where
 * the realm total could not: that total is 4359 on BOTH kinds, the scripted realm having taken three more
 * references and given three more back. A row whose `min` and `max` differ is this census answering a
 * question `min == max` on the whole realm had made look settled.
 * AND WHAT THE BREAKDOWN SETTLES IS LARGER THAN THE ORIGIN OF A REFERENCE: every origin it names is INSIDE the
 * cycle the list note in navigable.c says the collector breaks — the realm's own C function objects, its
 * auto-init property records and its own bytecode. There is no undeclared JS_DupContext edge left to find, so
 * a realm reference is not the lever, and neither is the collector: the probe carries a WeakRef to a pure
 * cycle nothing outside holds, and a `deref()` that answers undefined in the SAME RUN is a mark-sweep having
 * run and having declined to free a realm whose frame was removed. It reads so under five schedules while
 * every realm stands. That eliminates two of the three candidates test_forced.c's `realm-reclaim` row names
 * and says in its own words it "cannot tell you which", and the third — this file's teardown forgetting a
 * member — cannot be it either, because a hook the collector reaches only at a zero count was never reached.
 * SO WHAT IS LEFT IS A COUNTED REFERENCE TO THE CHILD'S WINDOW RATHER THAN TO ITS REALM. The Window roots the
 * function objects and they root the realm, so a root there is invisible in every row printed here, and a
 * repair aimed at this census is aimed at the wrong object. NAMED RESIDUAL — WHAT IS NOT COVERED: this
 * census attributes references to the REALM and none to the child's GLOBAL, so it can say the root is not a
 * realm reference and cannot say whose it is. WHAT THE NEXT DIFF BUILDS: the same take-site attribution over a
 * GC object, so a host record holding a counted reference of another realm's Window is nameable the way
 * JS_DupContext's callers already are. HOW ITS ABSENCE SHOWS: a reader running the probe can state that the
 * collector ran and left the realm standing, and cannot name one holder — every row sums to the realm's own
 * graph and the census reconciles exactly, so there is nothing in the output to point a repair at.
 * AND THE ELIMINATION ABOVE DOES NOT HOLD, BECAUSE THE CONTROL THAT MADE IT ARMS BEFORE THE RELEASE IT IS
 * READ AGAINST. It is rewritten rather than deleted because it is what anyone re-derives from the probe's
 * output, and because its CONCLUSION may yet survive — what is refuted is the EVIDENCE, which is the half a
 * reader inherits. The probe takes its collector control inside the SAME SYNCHRONOUS SCRIPT as its
 * `f.remove()` calls, and a removal's document half is a QUEUED TASK: HTML §7.3.1.6 "Navigable destruction"
 * step 5 ("Destroy a document and its descendants given navigable's active document") is reached through
 * core/frame/document_lifecycle.c's descend job and then its self job, and at that line neither has run. Every
 * child's Window is therefore still held by its own navigable's record, exactly as it should be, and the
 * mark-sweep that WeakRef witnesses CANNOT free a child realm however correct the reclamation is. The removal
 * it witnesses is step 3's SLOT CLEAR, never HTML §7.5.10 "Destroying documents" step 7's RELEASE.
 * SO THE COLLECTOR IS NOT ELIMINATED, AND IT IS THE CHEAPER CANDIDATE. A realm is held by a CYCLE — the list
 * note in navigable.c names it, record->proxy->Window->function objects->realm — so refcounting alone can never
 * free one and ONLY a mark-sweep can. The probe forces exactly one and forces it BEFORE the release, and the
 * pressure that forced it leaves its own array live, so js_trigger_gc's bar is raised past anything the destroy
 * jobs then allocate and no second collection runs before the census. A standing realm count is what that
 * produces whether or not anything else is wrong. The probe now takes a SECOND control after the cascade has
 * drained, which is what makes the two readings separable at all.
 * AND THE TWO DOCUMENTS THAT PRODUCE THIS NUMBER DO NOT HAVE ONE ANSWER, which is why a single conclusion fits
 * neither. The probe FORKS NOWHERE, so no delta holds anything and the ordering above is the whole of it.
 * test_forced.c's `realm-reclaim` row runs under SESS_EXPLORE, and there a holder IS nameable: window_proxy.c's
 * `PROXY_VALS` names `window` as an owned value of the record, so cow_capture_host_record DUPS the child's
 * Window into the delta of every flow that reaches that proxy while the slot is still set — cow.c states the
 * contract, "Each entry names a JSValue this capture will DUP and this delta will later FREE". A sibling arm
 * parked before the removal therefore holds the Window, which is CORRECT (that arm is a timeline in which the
 * frame still exists, and §NO BOUNDS never terminates it) and is invisible to every row this census prints,
 * because these rows count references to the REALM. `made == peak` is then the EXPECTED steady state on a
 * forking document until the frontier drains.
 * THE `realm-reclaim` ROW USED TO READ THAT AS A DEFECT AND NO LONGER DOES, which is this paragraph's own
 * next-diff clause discharged rather than a claim left standing. It asserted the OUTCOME of an operation whose
 * gate legitimately declines, so it was red on every forking run — and a verdict red on every run becomes
 * furniture, which is how a reader comes to dispatch somebody at a reclamation that is already built. It now
 * asserts the ASK — HTML §7.5.10 "Destroying documents" step 7's release, counted where it is performed and
 * published as `destroyStep9Releases` — and reports the comparison unasserted beside it.
 * RETIREMENT: this record goes when a run is quoted whose collection is known to have followed step 7 — the
 * probe's late control RAN beside its realm counts — so which candidate stands is a measurement and not an
 * argument.
 * WHO TOOK THEM IS ANSWERED BY navigable_realm_ref_sites BELOW — per ORIGIN, counted where the reference is
 * taken and never inferred from a total, so a repair has something to aim at and an edge REMOVED is
 * distinguishable from an edge never taken. AND THE CONSTANTS BELONG TO RUNS RATHER THAN TO COMMITS — those
 * logs carry no head stamp — so the difference between two runs' constants is attributable to no diff.
 * IT IS A GAUGE AND IT MAY NOT BE DIFFERENCED, like `childRealms` and unlike `childRealmsMade`: it states what
 * is true at the instant of the call, so two samples of it are two readings and never a rate.
 * IT FORCES NO COLLECTION AND MUST NOT. Whether a realm is collectable is the collector's question and asking
 * it by running one would make this a decision input rather than a reading (quickjs.h says so of
 * JS_ContextRefCount itself). It needs none: a run that allocates gigabytes collects many times unprompted, so
 * a realm still live at any sample has already survived every collection before it. NAMED RESIDUAL — WHAT IS
 * NOT COVERED: how many collections that is, because no collection count is exposed (JSMemoryUsage carries
 * none). WHAT THE NEXT DIFF BUILDS: that counter on JSMemoryUsage. HOW ITS ABSENCE SHOWS: a reader can say a
 * realm survived collections and cannot say how many, so a run that happened to collect zero times reads
 * identically to one that collected a thousand and could not free it.
 * `live` IS `navigable_realm_count()` and is returned beside the rest so a caller reads one instant rather
 * than two. `min` and `max` are -1 when `live` is 0 — a value a live realm's refcount cannot take, because a
 * realm whose count reached zero has already left this list through the teardown — so an empty set is a
 * POSITIVE statement and not a zero that reads like one holder. Any out parameter may be NULL. */
void navigable_realm_refs(int *live, int *min, int *max, long *total);

/* WHICH EDGES HOLD THEM — the reading above broken down by the ORIGIN that took each reference, which is the
 * question `min`/`max`/`total` answer nothing about: a census can report every live child realm held by some
 * thousands and name not one of them, so nobody can aim a repair and nobody can score one, an edge REMOVED
 * reading exactly like an edge never taken.
 * AN ORIGIN IS THE FUNCTION THAT TOOK THE REFERENCE, AND THE SET OF THEM IS DERIVED. quickjs.h states the
 * mechanism: a realm's count has exactly one increment in the engine, and that increment carries its caller's
 * own name, so a take site added later opens its own row and there is no list here or anywhere for a reader to
 * keep in step. That is the same reason idlgen reads the real IDL and the type-crossing audit parses the
 * switch that owns its rule — a restated rule is a second copy, and the copy nobody runs is the one that
 * drifts.
 * `min` AND `max` ARE ACROSS LIVE REALMS AND AN ABSENT ORIGIN COUNTS AS 0 FOR THAT REALM, which is what makes
 * the rows comparable: a realm that never reached some origin holds zero of its references, and rendering
 * that as "no row" would let one realm's silence read as every realm's.
 * `total` IS GROSS TAKES AND `*released` IS WHAT WAS GIVEN BACK. Neither is the live per-origin attribution,
 * because a release is charged to no origin — quickjs.h says why — so the parts reconcile against the total
 * beside them rather than equalling it: `live_realms + Σ total − released == childRealmRefsTotal`, which this
 * function ASSERTS with both halves in one hand and a reader of the published census can redo. Where
 * `*released` is 0 the breakdown IS the live attribution; a reader who does not check it is reading gross
 * takes as live holders.
 * IT IS ONE INSTANT, LIKE THE READING ABOVE, and it is a GAUGE for the same reason: two samples of it are two
 * readings and never a rate. It forces no collection and asks the engine for nothing but what it already
 * counted.
 * ANSWERS the number of rows written, 0 when no child realm is live, and -1 when THIS BUILD CARRIES NO
 * ATTRIBUTION (a release build) — a value a population cannot take, so "not watched" is a positive statement
 * and never a zero that reads as "held by nobody". `*released` is -1 in that same case. `out` holds at least
 * `cap` rows and `cap` short of the origins present ABORTS rather than truncating, because a dropped row
 * publishes parts that do not add up to the total printed beside them. */
#define NAVIGABLE_REALM_REF_SITES_MAX 32
typedef struct NavigableRealmRefSite {
    const char *site;   /* the engine's own literal; outlives the realm */
    int         min;    /* fewest taken by any ONE live realm, 0 where a realm never reached this origin */
    int         max;    /* most taken by any one live realm */
    long        total;  /* gross takes summed over every live realm */
} NavigableRealmRefSite;
int navigable_realm_ref_sites(NavigableRealmRefSite *out, int cap, long *released);

/* §7.4's CREATE A NEW NAVIGABLE. `url` is the child's initial address; NULL, "" or "about:blank" all mean the
   initial about:blank Document, which inherits this document's origin and policy container. Returns the child's
   WindowProxy, or JS_UNDEFINED when `url` does not parse — the caller decides what that means, because §7.4
   throws a SyntaxError for it where §4.8.5 does not. */
/* `name` is the browsing context name to give it (an iframe's `name` attribute, §7.4's target), or NULL.
   `is_child` distinguishes §4.8.5's CHILD navigable — nested in this one, so its `parent` is this Window — from
   §7.4's AUXILIARY one, which is its own top and links back through `opener`. */
/* `feat` is §7.4's parsed features argument, or NULL for §4.8.5's iframe — which has no features to
   parse, is never a popup, and never has an opener. */
/* `iframe_sandbox_flags` is §7.1.5's IFRAME SANDBOXING FLAG SET of the container element — the parse of its
   `sandbox` content attribute, or an EMPTY set when the element carries no such attribute. It is the embedder's
   half of determine-the-creation-sandboxing-flags and only §4.8.5's caller has it: the attribute is read
   through the DOM chokepoint in the CREATING FLOW's delta, which is what makes a child navigable's sandboxing
   per-flow without anything here having to capture it. Must be empty for an AUXILIARY navigable (`is_child`
   false), which has no embedder element at all — §7.1.5 answers that case from the POPUP sandboxing flag set,
   which this function derives from the creator's own active set. */
/* `container` is HTML §7.3.1.3 "Child navigables"' NAVIGABLE CONTAINER — the ELEMENT wrapper this navigable is
   presented by, which create-a-new-child-navigable is handed by name ("To create a new child navigable, given
   an element element") and links in one of its own steps. JS_NULL for §7.3.1.7 step 8's AUXILIARY navigable,
   which no element presents.
   IT IS AN ARGUMENT AND NEVER A LATER SETTER, for the reason every other creation fact on this seam is one:
   §7.3.1.3 defines the container as the element whose content navigable is this navigable, so the only place
   the answer exists without a search down a document tree is the algorithm that was given the element. A create
   that recorded nothing would leave §7.2.2.4's `frameElement` to hunt for its own answer, and a navigable
   materialized in a flow that never walked that tree would not have one to find.
   THE PAIRING WITH `is_child` IS ASSERTED, so a child navigable cannot be created with no element to present
   it and an auxiliary one cannot be created with one. */
/* `document_resource` is §7.4.2.2's `documentResource` for the navigation this create FOLDS IN — see
   navigable_navigate above for what the value is and why it travels beside the address. It is NULL for every
   caller but §4.8.5's srcdoc arm, and when it is non-null `url` is `about:srcdoc`: that pairing is asserted at
   the enqueue rather than described here, because a resource on any other address would be a document nothing
   parses and an `about:srcdoc` with none is the empty frame this file used to produce.
   IT IS WHAT MAKES THE `about:` NO-LOAD DEFERRAL A STATEMENT ABOUT THE DESTINATION RATHER THAN ABOUT ITS
   SCHEME. §7.4's create enqueues no load for an `about:` address because such a destination has no response
   and no content, so navigating to it produces the Document the navigable already holds — and a srcdoc
   destination is the one `about:` URL that HAS content, which is why the guard reads this argument and not
   just the scheme. */
/* `post` is the POST resource the create's own navigate to `url` carries (navigable_navigate's), or NULL. */
JSValue navigable_create(JSContext *ctx, const char *url, const char *name, bool is_child,
                         const WindowFeatures *feat, SandboxFlags iframe_sandbox_flags,
                         JSValueConst container, const char *document_resource, const PostResource *post,
                         const char *referrer_policy);

/* THE NAVIGABLE AN INSTANCE IS ROOTED IN — the one navigable_create above did NOT make, because it was made in
 * another instance or by the browser itself — together with HTML §7.1.4.2 "Embedder policy checks" for the
 * response it is being rooted with. It is here rather than in a host because there are THREE hosts and this is
 * one rule: a copy per host is three rules waiting to disagree, which is the same reason §7.1.7's
 * determine-navigation-params-policy-container is called by each of them and restated by none.
 *
 * `parent_navigable` IS HTML §7.3.1.3 "Child navigables"' PARENT, AS TEXT. The section defines the term over
 * the link and not over a property — a navigable "is a child navigable", "which means that its parent is
 * non-null" — so a host with nothing to say here is not omitting a field, it is declaring a TOP-LEVEL
 * TRAVERSABLE. SECURITY.md makes a cross-origin document a separate INSTANCE, so the commonest child navigable
 * there is (a cross-origin `<iframe>`) is the ROOT of a peer instance, and a peer that declared itself
 * top-level answered §7.1.4.2 step 1, §7.2.2.4's `parent`/`top` and §7.5.9/§7.5.10's subtree walks with four
 * plausible facts about a page that does not exist — never a crash.
 * IT CROSSES AS core/frame/remote_object.h's NAVIGABLE IDENTITY and never as a document name, because the
 * receiving instance holds no proxy for that navigable and a name is not enough to MINT one (remote_object.c:
 * a minted parent needs its own origin, name, parent and opener). `u` is that grammar's undefined and is the
 * POSITIVE statement that this navigable has no parent.
 *
 * `inherited` IS §7.1.7's CLONE THE HOST WAS HANDED and `response_embedder` IS §7.1.4's ITEM OBTAINED FROM THIS
 * DOCUMENT'S OWN RESPONSE — the two operands of §7.1.4.2's steps 3-6. Its steps 1 and 2 are the caller's
 * (core/frame/embedder_policy.h), and here step 1 is the parent above while step 2 — "navigable's CONTAINER
 * DOCUMENT's policy container's embedder policy" — is `inherited`. THAT SUBSTITUTION IS PROVABLE RATHER THAN
 * CONVENIENT: §7.3.1.3's create-a-new-child-navigable creates the browsing context and document "given
 * element's node document, element, and group", so the CREATOR whose container was cloned onto the record that
 * provisioned this instance IS "navigable's container's node document" — one Document, named two ways. What
 * embedder_policy.h warns against is a LOAD JOB's INITIATOR container, which is a third document the moment
 * `frames[0].location = …` runs, and no record provisions an instance for that navigation. A live read is not
 * an alternative to prefer: the container document is in another instance and §Security makes a cross-instance
 * read a SUSPEND POINT, which a rooting entry has no flow under it to suspend.
 *
 * AND `creation_sandbox_flags` IS HTML §7.1.5 "Sandboxing"'s SET FOR THIS SAME NAVIGABLE — a FOURTH statement
 * the host makes about it, in the class of the parent above rather than of the container beside it. §7.1.7's
 * policy container holds a CSP list, an embedder policy, a referrer policy and two integrity policies and no
 * sandboxing flag set, and §7.3.2.1 sets the two from different algorithms in different steps. §7.1.5's own
 * inputs are the embedder ELEMENT's iframe sandboxing flag set and that element's node document's active set,
 * both in the instance that CREATED the navigable, so this instance can derive it no more than it can derive
 * its parent — which is why the two travel together on the `navigable.create` notice. It is what §7.4.2.1's
 * snapshot of this navigable's target snapshot params answers with at every navigation the instance performs
 * from its own root. */
JSValue navigable_root(JSContext *ctx, uint32_t doc, const char *name, OpenerPolicyValue opener_policy,
                       const char *parent_navigable, SerializedPolicyContainer inherited,
                       const EmbedderPolicy *response_embedder, SandboxFlags creation_sandbox_flags);
/* The asking timeline takes a rooted navigable `proxy` (borrowed): a §7.3.1.3 parent stated as a peer's is resolved
   into this timeline's proxy for it, and the navigable becomes a root of this agent's event loop walk
   (navigable_tree_order), which no walk from a top-level traversable reaches; a top-level one is neither. Asked once
   per timeline that holds the navigable: the root's at the baseline (main.c's qjs_init), a joined document's by
   each timeline's take (solver/engine.c's flow_join_take), since a timeline before its take does not hold it. */
void navigable_root_take(JSContext *ctx, JSValueConst proxy);

/* AND HTML §7.3.1.3 "Child navigables"' OTHER LINK FOR THAT NAVIGABLE — its CONTAINER, which is the element
 * whose content navigable it is. For the navigable an instance is ROOTED in, that element is in the CREATING
 * instance's tree, so what crosses is not the element but what it ANSWERED: Permissions Policy §9.5's result,
 * as core/permissions_policy/permissions_policy.h serializes an inherited policy, or that grammar's
 * PERMISSIONS_POLICY_SERIALIZED_NO_CONTAINER for a navigable that has no container at all.
 *
 * IT IS A SECOND STATEMENT AND NOT AN ARGUMENT TO THE ROOTING ABOVE, WHICH IS §7.3.1.3'S OWN ORDER. The
 * section creates a navigable and links it afterwards — "Let navigable be a new navigable … Set element's
 * content navigable to navigable" — which is exactly the order core/frame/navigable.c's create performs for a
 * navigable of THIS agent (window_proxy_set_container runs after the mint). A host rooting an instance stands
 * at the same point, one boundary away, and states the same link. Both statements come from the zone that
 * ROUTED the create, because it is the only party that can see above this instance at all.
 *
 * IT MUST BE MADE BEFORE THE FIRST DOCUMENT OF THAT NAVIGABLE IS INSTALLED, because §9.5 runs once per
 * Document a navigable is given (core/dom/document.c) and reads it there. A host that skips it does not get a
 * permissive default: that install CRASHES, naming this call.
 *
 * WHY THE ANSWER RATHER THAN §9.7's INPUTS, why a live read is not the alternative, and what the two links
 * assert about each other: core/frame/window_proxy.h's window_proxy_set_remote_container and the definition. */
void navigable_root_container(JSContext *ctx, JSValueConst proxy, const char *container_policy);

/* AND HTML §3.1.3 "Ancestor origins"' INTERNAL ANCESTOR ORIGIN OBJECTS LIST FOR THAT NAVIGABLE'S DOCUMENT,
 * composed by the instance that holds the ancestors and carried as text in the form core/dom/document.h
 * serializes one, or that grammar's DOCUMENT_ANCESTOR_ORIGINS_SERIALIZED_NONE for a Document with no
 * container document at all.
 *
 * IT IS A THIRD STATEMENT AND NOT A DERIVATION OF THE FIRST TWO, which is the whole reason it is its own call.
 * §3.1.3's steps read the PARENT DOCUMENT's own recorded list, that Document's ORIGIN RECORD, and the
 * CONTAINER ELEMENT. The parent statement above carries a navigable IDENTITY, which names a navigable and says
 * nothing about a Document's recorded ancestry; the container statement carries Permissions Policy §9.5's
 * answer, which is a different algorithm over two of the same inputs. Neither yields this one.
 *
 * WHY THE ANSWER RATHER THAN §3.1.3's INPUTS. Two of the three cannot cross at all — an element is an object,
 * and an ORIGIN RECORD is precisely what a serialization drops, since §7.1.1 decides an opaque origin by
 * IDENTITY and every opaque origin is the three bytes `null`. Step 10 compares an ancestor against "parentDoc's
 * origin", so a peer running the steps over carried text would mask an ancestor that is not the parent's
 * whenever the parent is opaque — and that is the ORDINARY case here, not a corner: a `data:` iframe is in a
 * peer instance BECAUSE its origin is opaque. A LIVE read is not the alternative either, for the reason the
 * container's is not: §Security makes a cross-instance read a suspend point and a Document's install has no
 * flow under it to suspend.
 *
 * IT MUST BE MADE BEFORE THE FIRST DOCUMENT OF THAT NAVIGABLE IS INSTALLED, because §7.3.2.1 runs §3.1.3's
 * steps once per Document a navigable is given and reads it there. A host that skips it does not get an empty
 * list — which would be the positive claim that this Document is top-level, invisible to any page: that
 * install CRASHES, naming this call.
 *
 * WHERE THE PAIRING WITH §7.3.1.3's PARENT IS ASSERTED, and what each direction of a disagreement would mean:
 * the definition. */
void navigable_root_ancestor_origins(JSContext *ctx, JSValueConst proxy, const char *ancestor_origins);

/* AND HTML §15.3.2 "The page"'s CONTAINER FRAME ELEMENT MARGINS FOR THAT NAVIGABLE: the `marginheight` and
 * `marginwidth` its container element maps to pixel lengths, as core/css/css_presentational_hints.h serializes
 * them, or CSS_FRAME_OWNER_MARGINS_NONE for a navigable with no container frame element. The element is in the
 * creating instance and is parsed there; the body element's own attributes, which outrank it, are read here.
 * Asserted against §7.3.1.3's parent: a navigable with no parent has no container.
 * NAMED RESIDUAL: the margins are those the container held at §7.3.1.3's create. A later write to its
 * `marginheight` or `marginwidth` is not stated to this instance; the next diff sends the container's restated
 * margins from the attribute change steps of `frame` and `iframe`, as a notice the zone routes to the child's
 * instance, which restyles the body. Its absence shows as a cross-origin frame keeping its creation-time body
 * margins after its embedder rewrites the attribute. */
void navigable_root_frame_owner(JSContext *ctx, JSValueConst proxy, const char *frame_owner);

/* HTML §7.2.2.4's OPENER of the navigable this instance is rooted in, stated by the host as the parent is:
 * `opener_navigable` is the creator's identity in core/frame/remote_object.h's grammar, or `N` for none. An
 * auxiliary navigable opened without `noopener` is created given its opener's browsing context (§7.3.1.7), and
 * that browsing context lives in the creating instance, so only the record that provisions this one can carry
 * it. A child navigable has a parent and no opener; asserted against the parent link already rooted. */
void navigable_root_opener(JSContext *ctx, JSValueConst proxy, const char *opener_navigable);

#endif
