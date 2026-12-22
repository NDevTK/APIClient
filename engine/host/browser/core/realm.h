/* THE PER-REALM INTRINSICS, IN ONE PLACE EVERY REALM GOES THROUGH.
 *
 * §3.7 gives every realm its own interface prototype objects, and in this engine that decides ANSWERS and not
 * just identities: a C member runs in the realm that DEFINED it (js_call_c_function takes `ctx` from the
 * function object), so a prototype shared between documents answers every document's question out of whichever
 * realm happened to build it first. Each such component therefore has an install that builds THIS realm's copy.
 *
 * WHAT THIS FILE EXISTS FOR IS THAT THE LIST OF THEM MUST NOT BE HAND-COPIED. It was: `event_target_install`
 * was written into three hosts' child-realm builders, one line each, and a component added without touching
 * all three would silently share another realm's prototype with nothing to say so. Three components became
 * nine lines the moment a second interface needed the same treatment, which is the point at which a
 * hand-maintained list stops being maintained.
 *
 * SO A COMPONENT DECLARES ITSELF, at agent init, beside the declaration it already makes there — and every
 * realm runs the declared list. A component that declares nothing installs nothing, which is how a host that
 * does not build a given interface stays correct without anybody writing down which host builds what. The
 * ORDER is the declaration order, which is already the dependency order: Event declares before MessageEvent,
 * so a realm's Event.prototype exists before the prototype that chains to it. */
#ifndef ENGINE_HOST_BROWSER_CORE_REALM_H
#define ENGINE_HOST_BROWSER_CORE_REALM_H

#include <stdbool.h>

#include "quickjs.h"
#include "solver/world.h"   /* WorldId: the timeline that built a realm */
/* FOR `IDL_SITE`, WHICH THE TWO PER-REALM-VALUE MACROS BELOW EXPAND AT THEIR CALLER. A macro body is
   expanded where it is USED, so the convention has to be visible to every caller of this header rather than
   only to this file — and spelling `__FILE__, __LINE__` here instead would be a second copy of a convention
   core/idl_args.h owns, which is the same reason core/events/event_target.h includes it.
   No cycle: idl_args.h names this header only in prose, and neither it nor anything it reaches
   (quickjs-step.h, core/idl_iter.h, solver/concolic.h, solver/rel_op.h) includes core/realm.h. */
#include "core/idl_args.h"

typedef void (*RealmIntrinsic)(JSContext *ctx);

/* Declared ONCE PER AGENT, by the component, from its own `_init`. */
void realm_declare_intrinsic(RealmIntrinsic install);
/* Run for EVERY realm — the agent's first one after its `_init`s, and each child navigable's realm as it is
   built. Exactly once per realm: each component's install asserts its own prototype is not already there.
 *
 * IT ALSO CREATES THE REALM'S ENVIRONMENT, and that is why the one call every realm goes through takes an
 * argument now. HTML §8.1.3.2 creates an environment settings object WITH the realm, and one of its fields is
 * read before any page script runs: §8.1.3.5 decides from the TOP-LEVEL CREATION URL whether this environment
 * is a SECURE CONTEXT, and Web IDL §3.3.13's [SecureContext] members are then INSTALLED OR NOT — so the fact
 * has to exist before the intrinsics do. A component cannot supply it (a realm intrinsic has no document in
 * front of it), and a line each host writes before this call is the hand-copied list this whole file exists to
 * abolish; an ARGUMENT is the version a host cannot forget, because forgetting it does not compile.
 *
 * AND THE TOP-LEVEL CREATION URL IS NULL FOR A WORKER, WHICH IS WHY THE THIRD ARGUMENT ARRIVED. HTML §10.2.6.2
 * "Script settings for workers" sets a worker environment's fields straight out: "creation URL to worker
 * global scope's url, top-level creation URL to null". So the field this call used to REQUIRE is exactly the
 * field a worker environment does not have, and §8.1.3.5 "Secure contexts" is why that costs nothing — its
 * step 1.2 answers for a WorkerGlobalScope and RETURNS before step 2 ever reads the URL. Pass NULL for a
 * worker realm and the value §8.1.3.5 step 1.2.1 reads instead; pass the URL and `false` for a Window one.
 * Each combination is asserted, so the pair a host cannot state wrongly is the only pair that passes. */
/* `agent` is the realm's agent (HTML §8.1.2.1, realm.[[AgentSignifier]]), owned by the runtime: the record
 * its own entry created for an agent's first realm, and that agent's record for every later realm of it. */
/* `time_origin` is the environment's HR-TIME §4 time origin as an unsafe moment of the event loop's monotonic
 * clock (core/timing/event_loop.h), stated by the operation that creates the environment, borrowed: HTML §7.2.2.6
 * gives a Window's as its Document's navigation start time, which §7.3.2.1 reads as unsafeContextCreationTime
 * when the browsing context is created, so a realm built later (a deferred about:blank) is handed that earlier
 * moment. JS_UNDEFINED states that the environment is created by this build, its moment read from the realm's
 * own agent's clock once the realm names its agent: an agent's first realm, a worker's (§10.2.4 reads
 * unsafeWorkerCreationTime as it creates the realm), a joined or a navigated Document. */
void realm_install_intrinsics(JSContext *ctx, JSAgentRecord *agent, const char *top_level_creation_url,
                              const char *global_interface, bool owner_is_secure_context,
                              JSValueConst time_origin);
/* HR-TIME §4's time origin of `ctx`'s environment, the raw moment realm_install_intrinsics was handed, not
 * coarsened (core/timing/hr_time.h coarsens at its reads). Owned. */
JSValue realm_time_origin(JSContext *ctx);

/* The timeline that built `ctx`: the running flow's world at realm_install_intrinsics, WORLD_NONE outside every
 * flow. Set once by the install, which every reader follows. */
WorldId realm_building_world(JSContext *ctx);
/* Whether `ctx` exists in the running timeline (solver/flow.h's flow_running_continues over its builder). */
bool realm_of_running_timeline(JSContext *ctx);

/* HTML §8.1.3.2's environment settings objects whose responsible event loop is `ctx`'s: the realm after `prev`
 * (NULL starts the walk) that shares `ctx`'s agent, was built through realm_install_intrinsics, and exists in the
 * running timeline (realm_of_running_timeline), or NULL. Borrowed. */
JSContext *realm_next_environment(JSContext *ctx, JSContext *prev);

/* WEB IDL §3.3.8 [Global]: is this realm's global object a WorkerGlobalScope, or a WorkletGlobalScope — HTML
 * §8.1.3.5 "Secure contexts" step 1.2's and step 1.3's conditions, over the mask above. core/idl_args.h owns
 * the reading of the mask and states why it answers an interface question; these two exist so the ONE reader
 * that needs them does not have to hold a realm and a mask at once. */
bool realm_global_is_worker(JSContext *ctx);
bool realm_global_is_worklet(JSContext *ctx);
/* The value the attribute `name` of this realm's global holds, for a read of it through another realm's getter (Web
   IDL §3.7.6): recorded by the install, borrowed; read owned. */
void realm_hold_value(JSContext *ctx, const char *name, JSValueConst value);
JSValue realm_held_value(JSContext *ctx, const char *name);
/* The realm whose global object is `global`, which must be one: Web IDL §3.1's associated realm of a global, as
   HTML's "relevant realm" reads it for a Window. Borrowed. */
JSContext *realm_of_global(JSContext *ctx, JSValueConst global);

/* HTML §8.1.3.5 "Secure contexts" STEP 1.2.1's OPERAND — "If global's owner set[0]'s relevant settings object
 * is a secure context, then return true".
 *
 * IT IS A BOOLEAN AND NOT AN OWNER, AND THAT IS THE DESIGN RATHER THAN A SIMPLIFICATION. A worker is a
 * DIFFERENT AGENT (SECURITY.md's origin-keyed agent cluster), so the owner's environment settings object lives
 * in another instance and a live reference to it crosses nothing — not a process, not an instance, not a park.
 * What crosses is the ANSWER, and the standard says in its own note that the answer is the same whichever
 * owner you ask: "We only need to check the 0th item since they will necessarily all be consistent." So the
 * fact is settled by the creating agent at worker-creation time and INHERITED, exactly as §8.1.3.1's
 * top-level creation URL is inherited by a child navigable rather than looked up.
 *
 * NAMED RESIDUAL. WHAT IS NOT COVERED: §10.2.1.1 "The WorkerGlobalScope common interface"'s owner set itself —
 * "A WorkerGlobalScope object has an associated owner set (a set of Document and WorkerGlobalScope objects)" —
 * is not built, so nothing can ADD an owner, and the only reader of that set this engine has is step 1.2.1,
 * whose answer arrives as this value instead. WHAT THE NEXT DIFF BUILDS: §10.2.1.1's interface, whose state
 * includes that set; step 1.2.1 then reads owner set[0]'s stored answer through it and this accessor becomes
 * the set's first element rather than a field. HOW ITS ABSENCE WOULD SHOW: a NESTED dedicated worker — a
 * worker created by a worker, which §10.2.3 "The worker's lifetime" is explicitly about ("i.e. if we are
 * creating a nested dedicated worker") — has a WorkerGlobalScope in its owner set rather than a Document, and
 * with no set there is nowhere for the outer worker to be recorded; the inner one's answer would have to be
 * re-stated by whoever creates it instead of being read off the outer global. */
bool realm_owner_is_secure_context(JSContext *ctx);

/* WEB IDL §3.3.8 [Global]'s GLOBAL NAMES this realm's global object implements — the REALM side of §3.3.7
 * [Exposed] step 1's "realm.[[GlobalObject]] does not implement an interface that is in construct's exposure
 * set". Resolved ONCE, from the interface name the host stated above, into the bit set
 * browser/idl_exposure.h generates from the corpus's own [Global] annotations.
 *
 * IT IS AN ARGUMENT TO THE CALL ABOVE FOR THE SAME REASON THE TOP-LEVEL CREATION URL IS, and the reason is
 * worth restating because this is the second field to arrive by it: a realm's platform SURFACE is decided
 * before its intrinsics are built, a component cannot supply the fact (a realm intrinsic has no host in front
 * of it), and a line each host writes before the call is the hand-copied list this whole file exists to
 * abolish. An argument is the version a host cannot forget, because forgetting it does not compile.
 *
 * WHY A NAME AND NOT A BIT SET: the vocabulary of global names is the corpus's, so a host spelling one out of
 * a generated enum would be a host that has to include a generated table to build a realm. The interface's own
 * identifier — "Window", "DedicatedWorkerGlobalScope" — is what the IDL calls it and what §3.3.8 keys, and a
 * name the corpus does not declare [Global] aborts at the realm rather than at the first member that would
 * have been wrong about it. */
unsigned realm_global_names(JSContext *ctx);

/* HTML §8.1.3.1's TOP-LEVEL CREATION URL of THIS realm's environment — "a URL that represents the creation
 * URL of the `top-level` environment".
 *
 * IT IS INHERITED, NOT LOOKED UP. A nested navigable's environment takes the field from its PARENT
 * environment at creation, exactly as HTML §7.3.2.1 Creating browsing contexts clones the creator's policy
 * container at creation ("Set document's policy container to a clone of creator's policy container") — so a
 * document does not walk to its top to answer, and a later navigation of the top cannot retroactively change
 * what a child was created under. That inheritance is where the ancestral rule Secure Contexts §4.2 argues for
 * actually lives: an `https` iframe inside an `http` page holds the `http` address here and is correctly NOT a
 * secure context, while an `about:blank` iframe holds its creator's address rather than the free pass §3.2
 * gives `about:blank` at the top.
 *
 * OWNED — a JS string, released by the caller. It is a JS value because a per-realm fact is held in quickjs's
 * own per-context slot (below), which is the store that is already freed with the realm.
 *
 * IT IS AN ERROR TO ASK A WORKER REALM. HTML §10.2.6.2 "Script settings for workers" sets a worker
 * environment's "top-level creation URL to null", so there is no string to return and no reader entitled to
 * one — the field is not written for such a realm at all rather than written with a stand-in, because a
 * stand-in is a plausible datum and this one would decide §8.1.3.5's answer. The two readers this engine has
 * besides §8.1.3.5 both INHERIT the field into a child navigable, which a worker does not have, so the
 * DCHECK names the question rather than guarding a case anybody meant to reach. */
JSValue realm_top_level_creation_url(JSContext *ctx);

/* WEB IDL §3.8 Platform objects implementing interfaces' DESCRIPTOR **AND** §3.3.7 [Exposed] STEP 1, ASSERTED
 * OVER A REALM'S GLOBAL — see realm.c for what the walk reads and why an assert at §3.8's own entry could not
 * make either statement.
 *
 * IT ASKS TWO QUESTIONS OF ONE FACT, AND THE FACT IS THE GENERATED ROW. For every own string-keyed property of
 * the global that IDL_EXPOSURE names — which is exactly the identifiers §3.8 `define the global property
 * references` puts there, so a §3.7.6 attribute or §3.7.7 operation of the [Global] interface has no row and is
 * not in this population at all — it asserts that the property is NOT enumerable (§3.8's descriptor, which an
 * ordinary [[Set]] gets wrong) and that the identifier IS exposed in this realm (§3.3.7 step 1, which EVERY
 * bypass gets wrong, including one whose descriptor is right). Splitting them is not two auditors: one walk,
 * one table, one site, and the exposure half is asked of core/idl_args' idl_exposed_in_realm rather than
 * re-spelled here, because §3.3.7 step 1 has one statement in this tree and an auditor that restated it would
 * be the second copy.
 *
 * A CALLER MUST BE INSIDE THE REALM'S CONSTRUCTION, and that is a PRECONDITION this function cannot check. The
 * walk asserts over names it assumes THIS CODEBASE wrote; a page can add own properties to its own global, so
 * a caller that ran this after script had executed in the realm being walked would hand that page an abort
 * switch over the engine — an ordinary [[Set]] reaching the descriptor half, an Object.defineProperty reaching
 * the exposure half. Nothing here can see when it was called. realm.c carries the residual with what the next
 * diff builds; until it exists, a new caller is a change to that file and not only to this one.
 *
 * IT HAS TWO CALLERS BECAUSE A REALM'S CONSTRUCTION HAS TWO ENDS, AND THAT IS ROUTING RATHER THAN A COPY.
 * The invariant is about a FINISHED global, and which call finishes one depends on what kind of realm it is: a
 * realm whose global object is a WorkerGlobalScope is finished when realm_install_intrinsics returns, and a
 * WINDOW realm is not — core/platform.c's per-document install column runs afterwards and puts most of this
 * browser's §3.8 property references there. Asked only at the first end it audits a FRACTION of a Window's
 * global and reports it as the whole; MOVED to the second end it stops seeing worker realms altogether, which
 * is the realm kind whose surface §3.3.7 [Exposed] step 1 exists to make different. So it is one function
 * asked at both ends, and running twice over a Window's global costs nothing: the walk allocates no state,
 * decides nothing, and asserts two properties that are both monotone — a name that got there through an
 * ordinary [[Set]] does not stop having been set, and an identifier this realm's global names exclude does not
 * start being exposed.
 *
 * DEV ONLY, like the walk itself: the condition is a full own-property enumeration of the global, which is
 * work rather than a side-effect-free test, so it is the block and not merely the DCHECK that is compiled out.
 * A caller therefore guards its call with APICLIENT_DEV rather than relying on an empty body. */
#if APICLIENT_DEV
void realm_assert_global_property_references(JSContext *ctx);
#endif

/* WEB IDL §3.8 Platform objects implementing interfaces' OTHER DIRECTION — every interface object this realm
 * OWES is one some component asked §3.8's door for. The walk above is the PRESENT ⇒ CORRECT half and is blind
 * by construction to the failure below, because it enumerates properties that EXIST: an interface object that
 * was never placed at all is not a property, so there is nothing for it to walk and nothing for it to judge.
 *
 * THE OBSERVATION SITE IS §3.7.3's CLASS STRING, AND IT IS THE ONE THING THAT SURVIVES THE DELETION. The
 * failure this catches is a component whose per-realm install still BUILDS the interface prototype object and
 * no longer asks for the property — a tail call that went with a deleted install thunk, which is how `BarProp`
 * came to answer `[object BarProp]` off a live prototype while `window.BarProp` did not exist. Nothing about
 * the global records that, so the census is taken where the object is still being built: §3.7.3 Interface
 * prototype object is the step that mints it, core/idl_args' idl_interface_tag is this engine's one statement
 * of that step, and it runs on the SAME per-realm path that stopped placing the name. §3.7.3 also makes the
 * population the right one — "There will exist an interface prototype object for every interface defined,
 * regardless of whether the interface was declared with the [LegacyNoInterfaceObject] extended attribute" — so
 * an interface this engine has BUILT is one this census sees, and an interface it has not built is honestly
 * outside the population rather than charged as a gap.
 *
 * THE OTHER SIDE IS THE ASK AND NOT THE PLACEMENT, which is what makes this independent of BOTH of §3.3.7
 * [Exposed]'s steps. §3.8's door refuses on step 1 and core/idl_args' idl_install_interface_object_exposed
 * refuses on step 2 one call above it, and both refusals are CORRECT — so a census of what LANDED would fire
 * on every Window-only interface in a worker realm and on every [SecureContext] one in an insecure realm. What
 * is recorded instead is that a component ASKED, before either gate, and whether the ask is then granted is
 * the door's business and is already asserted from the other side by the walk above.
 *
 * A NO-ROW IDENTIFIER OWES NOTHING, AND THAT NEEDS NO SECOND BIT. browser/idl_exposure.h is keyed by the
 * identifiers §3.8 puts on a global, and its generator emits no row for a construct §3.8 step 3.1 refuses —
 * "If interface is not declared with the [LegacyNoInterfaceObject] or [LegacyNamespace] extended attributes,
 * then:" — so within THIS census's population a missing row means §3.8 places nothing for the identifier,
 * whatever the reason. The reasons do not have to be told apart, because they take the same action. One is a
 * §3.7.4 Named properties object, which is not an interface at all and is tagged here only because §3.7.4
 * gives it a class string built out of one: "The class string of a named properties object is the
 * concatenation of the interface's identifier and the string" — and that string is Properties, which is
 * exactly how core/frame/window.c comes to tag one WindowProperties. The other is an interface §3.8 step 3.1
 * declines to place. Neither owes a property. The third reading a bare no-row carries elsewhere — a [Global] member, an ECMAScript intrinsic, an identifier no corpus declares
 * — cannot arise in this population: idl_interface_tag's own §3.7.3 assertion refuses an identifier
 * browser/idl_inheritance.h has no row for, one call before the census is taken.
 *
 * THE CALLER STATES THAT THE REALM IS FINISHED, AND THAT IS WHY THIS IS ITS OWN ENTRY RATHER THAN A SECOND
 * QUESTION INSIDE THE WALK ABOVE. That walk's two halves are MONOTONE, so asking them at both ends of a
 * realm's construction is free; owed ⇒ asked is not monotone, and at the end of realm_install_intrinsics a
 * WINDOW realm legitimately holds interface prototype objects whose property reference core/platform.c's
 * per-document column has not placed yet. `CSSRuleList` is one: tagged by a per-realm intrinsic, asked for by
 * the document column. So there is no derivation inside that WALK which could tell the two ends apart.
 * Derive the split rather than trusting a number here: `node engine/placeaudit.mjs` prints how many identifier
 * placements each column makes.
 *
 * AND FOR ONE REALM KIND THE FACT IS NOT THE CALLER'S AT ALL, WHICH IS THE SENTENCE THAT USED TO STAND HERE
 * RETIRED RATHER THAN DELETED — it read that the fact lives in the caller and the caller states it by calling
 * this entry rather than the other one, and a reader who re-derives it from the paragraph above will re-add it.
 * WHICH end finishes a realm is decided by the realm's [Global] KIND and by nothing a host knows that this file
 * does not: a WorkerGlobalScope realm is finished when realm_install_intrinsics returns, so THAT function asks
 * this entry on its worker arm and no host may state it. The caller half survives for a WINDOW realm, whose
 * second end is core/platform.c's per-document column and whose completion this file cannot see.
 * THE MEASURED REASON IS THAT THE HAND-COPIED FORM DID NOT HOLD: every worker realm goes through the one call,
 * the audit was a separate line each builder had to remember, and one builder carried it while a later one did
 * not — so the realm kind Web IDL §3.3.7 [Exposed] step 1 exists to make different read as audited while the
 * newer site's realm was judged by nothing. A per-realm line a host can forget is what this file's own banner
 * exists to abolish, and an ASSERTION is not exempt from that because it asserts rather than installs.
 *
 * DEV ONLY, and the note entries with it: they keep a per-realm record in C memory, never JS heap, so the dev
 * build's heap and every walk priced by it are the release build's; the block and not merely the DCHECK is
 * compiled out. A caller guards its call with APICLIENT_DEV. */
#if APICLIENT_DEV
/* WEB IDL §3.7.3 Interface prototype object — this realm built one for `iface`, and THIS IS THE OBJECT.
   Called from core/idl_args' idl_interface_tag, which is the one statement of that step in this tree, so a
   component cannot build a prototype outside the census without first inventing a second way to give it a
   class string.
   THE OBJECT IS RECORDED AND NOT ONLY THE NAME, and the difference is what makes a whole class of check
   possible. §3.7.3 defines %Symbol.unscopables% BEFORE it defines the interface's members, so an invariant
   over a FINISHED prototype cannot be asked at the call that builds it — and until this carried the object
   there was no way to reach a realm's prototype by identifier at all, so such a check had nowhere to stand.
   It is one record and not two: the fact recorded is that this realm built THIS object for THAT interface, and
   each consumer asks its own question of it — realm_assert_interface_objects_asked reads the KEYS and ignores the
   value, idl_args.c's §3.3.14 [Unscopable] walk reads the VALUE. The object is recorded by address and holds no
   reference. */
void realm_note_interface_prototype_object(JSContext *ctx, JSValueConst proto, const char *iface);
/* Whether this realm built `iface`'s interface prototype object. False is the sound arm, not a failure: a worker
   realm has no Element. */
bool realm_built_interface_prototype_object(JSContext *ctx, const char *iface);
/* Whether `obj` is the interface prototype object this realm built for `iface`. Asked of a live `obj`; an address
   a freed prototype left and `obj` reuses answers true. */
bool realm_is_interface_prototype_object(JSContext *ctx, const char *iface, JSValueConst obj);
/* The identifier this realm built `obj` as an interface prototype object for, found by address so the object's
   class string is never read (a read materializes a lazily defined one); NULL for any other object. The census
   owns the string. */
const char *realm_interface_prototype_name(JSContext *ctx, JSValueConst obj);
/* That object back, by identifier, read from the realm class slot that holds it: an interface whose prototype a
   check reads stores it with JS_SetClassProto, and one held by no slot fails. JS_UNDEFINED for an interface this
   realm never built. OWNED by the caller. */
JSValue realm_interface_prototype_object(JSContext *ctx, const char *iface);
/* The realm is torn down: its census goes with it. */
void realm_census_release(JSContext *ctx);
/* WEB IDL §3.8's `define the global property references` — a component ASKED this realm's global for `id`.
   Called at the two entries that can refuse: §3.8's door itself, before §3.3.7 step 1, and
   idl_install_interface_object_exposed, before §3.3.7 step 2. Recorded BEFORE either refusal, because a
   refusal is the standard answering and not a component failing to ask. */
void realm_note_property_reference_asked(JSContext *ctx, const char *id);
/* A §3.7.6/§3.7.7 member named `member` was installed on `target`. Recorded as `Interface.prototype.member` when
   `target` is an interface prototype object this realm built, found by address; any other target (the
   global, an instance, a namespace) records nothing. Called by core/idl_args' installers after their
   continue-step. Relies on every component tagging its prototype before installing members (idl_interface_tag). */
void realm_note_member_installed(JSContext *ctx, JSValueConst target, const char *member);
/* The assertion over the two. ONLY where no further §3.8 placement will happen in this realm — see above.
   TWO CALLERS, AND ONLY ONE OF THEM IS A HOST: realm_install_intrinsics asks it on its WORKER arm, because that
   is where a WorkerGlobalScope realm's construction ends; core/platform.c asks it at the end of the
   per-document column, because that is where a WINDOW realm's does. A worker-realm builder that also asks it
   is a second copy of an answer this file already derives. */
void realm_assert_interface_objects_asked(JSContext *ctx);
#endif

/* Agent teardown: the declarations are the agent's. */
void realm_intrinsics_free(void);

/* A PER-REALM VALUE THAT IS NOT A PROTOTYPE.
 *
 * §3.7's intrinsics are not all interface prototypes. `Response.json(data)` serialises with %JSON.stringify% —
 * the INTRINSIC, so a page reassigning `JSON.stringify` must not change it — and that intrinsic belongs to the
 * realm the member runs in. Held in a module static it is one realm's function object answering for every
 * document, which is the same defect as a shared prototype and harder to see because nothing about the value
 * says which realm it came from.
 *
 * THE STORE IS QUICKJS'S OWN PER-CONTEXT SLOT ARRAY, reached by declaring a class whose slot never holds a
 * prototype. That array is what the runtime already frees with the context, so a realm's value is released
 * exactly when the realm is and there is no second lifetime to get wrong. Declared ONCE PER AGENT (from a
 * component's `_init`), set from that component's per-realm install, read wherever the member runs.
 *
 * AND THE TYPE IS `JSClassID`, WHICH IS WHAT THIS HANDS OUT RATHER THAN A NUMBER THAT HAPPENS TO FIT. The
 * declaration's body is JS_NewClassID plus JS_NewClass, so a slot IS a class id — the same object, minted by
 * the same allocator, indexed into the same `class_proto` array — and returning it as `int` erased that in
 * the type system: a slot and a step id and core/idl_args' method id became one C type, so a call routed to
 * the wrong door compiled. The erasure is also what made `-1` spellable as a pre-declaration value, and a
 * `-1` reaching JS_GetClassProto is a read of element 0xFFFFFFFF rather than a wrong answer.
 * THE PRE-DECLARATION VALUE IS THEREFORE `JS_INVALID_CLASS_ID`, quickjs's own reserved 0, and it is not a
 * choice this header makes: JS_CLASS_OBJECT is 1, nothing registers id 0, and JS_NewClassID reads a zero as
 * not-yet-minted. A static with no initialiser is already at it. */
JSClassID realm_value_declare(JSContext *ctx, const char *what);

/* AND THE SIBLING DOOR, FOR THE CASE THE ENTRY ABOVE EXCLUDES BY ITS OWN TITLE: A PER-REALM INTERFACE
 * PROTOTYPE OBJECT.
 *
 * The store is the same per-context slot and the mint is the same allocator, so nothing about the MECHANISM
 * separates these two — which is exactly why the DOOR has to. `ctx->class_proto[id]` is where quickjs keeps a
 * class's prototype, so an interface prototype held there is the slot being used FOR ITS OWN PURPOSE, and the
 * registry entry that comes with it is then a class in every sense a reader cares about: its `class_proto`
 * holds a prototype, and its `class_name` is the interface's BRAND — the spelling §20.1.3.6 prints and the
 * one quickjs's intrinsic namer composes `%<Interface>.prototype%` out of. The entry above is the other case
 * and says so in its first line, and routing a prototype through it is what put a free-form DESCRIPTION where
 * a brand belongs and aborted a real page: see JS_IntrinsicName's residual for the incident and the list.
 *
 * SO THE ARGUMENT IS AN INTERFACE IDENTIFIER AND NOT A DESCRIPTION, and that is asserted rather than asked
 * for. What an interface's identifier IS comes from Web IDL §2.1 "Names" — the token after the `interface`
 * keyword — and the two properties this door demands of it come from the two readers rather than from that
 * section: `class_name`'s own contract (JSClassDef: "pure ASCII only!", which JS_NewClass restates) makes it
 * ASCII, and the intrinsic namer's `.` separator makes a dotted brand compose a key that reads as some other
 * interface's prototype. Both are satisfied BY CONSTRUCTION by every identifier reaching here, which is why
 * this door can assert what the sibling one could only be given a guard for — 65 of that door's names are
 * non-ASCII today, so the same assert there would abort every dev realm at init.
 * THE COMPONENT'S FULL SENTENCE IS NOT LOST — it is what agent_state_realm_slot still takes, which is the
 * field asking `whose slot is this` where this one asks `what is this object's brand`. One field, one
 * question, which is the whole of what the two doors are for.
 *
 * THE REGISTRY KIND STAYS `agent_state_realm_slot` AND IS NOT agent_state_class, which is the one place the
 * obvious precedent is the wrong thing to copy. core/timing/user_timing.c mints PerformanceMark and
 * PerformanceMeasure this way and routes both to agent_state_class; core/agent_state.h's own named residual
 * draws the line elsewhere — SLOT_CLASS is "a class worn by objects" and SLOT_REALM "a class that exists only
 * for its per-context prototype slot" — and every slot reaching THIS door is the second. The identity in
 * core/platform.c counts the two bands TOGETHER against one allocator, so the choice cannot break it either
 * way; what it decides is whether the check that residual names (a SLOT_CLASS row's class has instances, a
 * SLOT_REALM row's does not) will accuse these rows when it is built. Returns a minted class id. */
JSClassID realm_proto_declare(JSContext *ctx, const char *interface_name);

/* THE READ AND THE WRITE CARRY THE CALLER'S SITE, which is why each is a MACRO over an `_at` function.
 *
 * A DCHECK stamps the file and line it is WRITTEN at, and both entries below assert from ONE line in
 * realm.c — so `a per-realm value was read in a realm that never ran the install that sets it` named a
 * remedy with no object: which read, in which component, of which realm's install. CLAUDE.md's rule for
 * this shape is that the site TRAVELS WITH THE OPERATION, captured at the caller and threaded to the check.
 *
 * WHY A MACRO AND NOT A HELPER. __FILE__ and __LINE__ inside a function are that FUNCTION's, so a wrapper
 * introduced to share the capture would name realm.c again for every caller — the defect it was reaching
 * for. A function-like macro is expanded AT THE CALL, so the pair is the caller's by construction and NO
 * CALL SITE HAD TO BE EDITED: every existing call is unchanged text and now carries its own address.
 *
 * WHY THE PAIR IS REQUIRED AND NOT DEFAULTED. Both `_at` entries take it, so a caller that reaches one
 * without a site does not compile, and realm.c refuses a NULL rather than printing "(null)". An optional
 * site is what lets an unconverted caller masquerade as one with nothing to say. */
void    realm_value_set_at(JSContext *ctx, JSClassID slot, JSValue v, const char *at_file, int at_line);
JSValue realm_value_get_at(JSContext *ctx, JSClassID slot, const char *at_file, int at_line);
#define realm_value_set(ctx_, slot_, v_) \
    realm_value_set_at((ctx_), (slot_), (v_), IDL_SITE)   /* CONSUMES v */
#define realm_value_get(ctx_, slot_) \
    realm_value_get_at((ctx_), (slot_), IDL_SITE)         /* OWNED: the caller frees */
/* What a realm.c-INTERNAL forwarder types instead of IDL_SITE; see idl_args.h's IDL_SITE block for the whole
   argument, including why it is declared with no user today. IDL_SITE inside realm.c would stamp realm.c and
   read as a read site, which is the lie this mechanism exists to remove. realm.c's three present calls are
   not forwarders — each is a distinct operation with its own preconditions, naming one slot's read — so each
   uses IDL_SITE and stamps itself truthfully. */
#define REALM_VALUE_SITE_INTERNAL  "core/realm.c (an internal path with no caller site to carry)", -1

/* A step of a standard whose producer is not in this build, asserted at the step. Many steps drain a work-set
 * some other interface fills; where this engine has none of that interface the set is empty by construction.
 * `path` names the producer and `what` names the standard, the step and its work, so the DCHECK fires at the
 * step that must be written the moment the producer lands.
 *
 * `path` is an interface identifier (`ResizeObserver`), answered by the Web IDL §3.7.3 census of interface
 * prototype objects this realm built, or `Interface.prototype.member`, answered by the census of members the
 * §3.7.6/§3.7.7 installers placed on that prototype (realm_note_member_installed). Both are written only by the
 * engine, never read off the global, so a page defining a name of its own cannot fire this. Both are dev-only,
 * as is the assert.
 *
 * Only a member or an interface a page could name is a producer here. An internal algorithm (CSSOM View's
 * perform a scroll, HTML §7.4.6.4's target element) is asked of the component that owns it: core/dom/
 * element_scrolling.h and core/dom/document.h. And a step's operand can have several writers (HTML's previously
 * focused element is written by both §4.11.4 and §6.12); a probe naming one of them reports a reachable step as
 * unreachable, so ask what writes the operand before choosing a path. */
void realm_awaits(JSContext *ctx, const char *path, const char *what);

#endif
