#include "core/platform.h"

#include "check.h"
#include "core/workers/worker_global_scope.h"
#include "core/realm.h"
#include "core/frame/navigable.h"
#include "core/idl_async_iter.h"
#include "test_forced_selftest.h"

/* HTML §10.2.4 "Processing model"'s run a worker, step 4 of its twelve top-level steps — "Let agent be the
 * result of obtaining a dedicated/shared worker agent given outside settings and is shared" — IN ITS
 * SEQUENTIAL ARM, which is the arm nothing in this build already answers.
 *
 * WHY THE SEQUENTIAL ARM AND NOT §10.2.4's OWN. That step's agent is CONCURRENT with its owner, and
 * core/platform.c already refuses a concurrent one BY NAME — `DCHECK(g_declared_in == NULL, "a second agent
 * tried to declare the platform while one is already live")` — under a three-clause residual that states what
 * the next diff builds (agent-state slots reached through the runtime that declared them rather than through
 * a file-scope static) and predicts, correctly, that the day a host brings one up it fires THERE. Provisioning
 * that arm would spend a build re-reading a comment. What no comment answers is whether a second agent works
 * AFTER the first is released: `platform_agent_free` clears `g_declared_in`, so such an agent passes that
 * guard and reaches every component's `_init` reading the statics its own `_free` was meant to put back. That
 * is precisely what core/agent_state.h's pre-init discipline exists for, and that header says of the numbers a
 * forgetful release leaves behind that "the only reader of that number is the component's own next `_init`,
 * and by the time it reads one the agent that wrote it is gone". Nothing in this project has ever read one.
 *
 * WHAT IT OMITS, SO A FAILURE LOCALISES TO THE PLATFORM'S OWN COLUMN. It brings up no solver: `concolic_init`,
 * `flow_registry_init`, `dom_cow_set_ctx`, `endpoint_init` and `solve_init` are this HOST's per-process
 * bring-up rather than rows on core/platform.h's agent column, and main released them above. So no program is
 * compiled here and no flow is created — the question is whether a second agent can be DECLARED at all, and a
 * frontier re-entry between the question and its answer would be a second unknown wearing the first one's
 * abort. A compiled program in this realm is the diff AFTER this one and is named in the report, not smuggled
 * in here. The teardown below is this agent's platform column, the three agent-level releases that
 * column does NOT reach, its realm half and its DECLARATION CYCLE: copying main's whole tail
 * would be the hand-copied host sequence core/platform.h and core/realm.h exist to abolish, and if this
 * teardown aborts on an ordering that tail supplies, THAT is this fixture's first honest answer.
 *
 * ITS WITNESS IS THREE CONSTANT MARKERS. An absent abort is worthless alone — a run that never reached this
 * block and a run whose second agent came up perfectly are the same silence. `@A2ENTER` says a second
 * JSRuntime exists and is the positive control for everything below it; `@A2REALM` says a
 * DedicatedWorkerGlobalScope realm was built IN THAT AGENT and its `self` accessor body ran; `@A2OK` says the
 * agent was released and its runtime freed. Each is a literal, because a payload composed from anything this
 * engine computed could itself be concolic and would go silent exactly when the engine is working.
 * AND THE SCORING RULE THOSE MARKERS WERE HANDED OVER WITH WAS REFUTED BY A RUN, SO IT IS RECORDED HERE
 * RATHER THAN LEFT FOR THE NEXT READER TO INHERIT. The rule was: no `@A2ENTER` means the run died BEFORE
 * this block and says nothing about a second agent. A build has now printed none of the three and aborted
 * EIGHT LINES PAST the first marker, inside this function, having built the second agent and its realm. The
 * payload axis was not what failed — the markers are literals and that was right. The CHANNEL was: stdout is
 * buffered, and engine/qjs's DFAIL did not flush it before aborting where engine/host's always has, so
 * WHICH HALF OF THE TREE ABORTED decided whether these lines survived. That is fixed at the emitter
 * (engine/qjs/quickjs-check.h) and not here, because it was never this fixture's defect: every stdout
 * diagnostic in this project had it.
 * SO AN ABSENT MARKER IS READ AS `THE CHANNEL OR THE BLOCK` AND NEVER AS `THE BLOCK` ALONE, and the
 * discriminator is the abort's own `at` — a file:line inside this function means the block ran whatever the
 * markers say. A witness establishes reachability only while something guarantees its channel outlives the
 * thing being witnessed. */
static void second_agent_selftest(const char *origin)
{
    JSRuntime *rt2;
    JSContext *ctx2;
    JSValue proto;
    JSPropertyDescriptor self_desc;
    JSAtom self_atom;
    int has_self;

    printf("@A2ENTER\n");
    /* This agent brings up no solver, so it is a browser-only host: the first agent's release withdrew its
       source overlay, and a platform that mints sources must hear this host's answer before its first realm. */
    concolic_declare_browser_only();
    rt2 = JS_NewRuntime();
    CHECK(rt2 != NULL, "a second agent's JSRuntime could not be created");
    /* The value class's behaviour, though no solver comes up: this agent's realm intrinsics mint concolic values
       (Screen's members are the display's), and a class's behaviour is registered per runtime. */
    concolic_value_class_init(rt2);
    JS_SetMaxStackSize(rt2, 4 * 1024 * 1024);   /* the value this host gives its first runtime */
    ctx2 = JS_NewContext(rt2);
    CHECK(ctx2 != NULL, "a second agent's first realm could not be created");
    CHECK(JS_AddIntrinsicDOMException(ctx2) == 0,
          "the DOMException intrinsic failed to install in a second agent's first realm");

    /* THROUGH THE WORKER AGENT ENTRY, WHICH IS WHAT THIS BLOCK USED TO HAND-ASSEMBLE. It read
       `platform_agent_init(ctx2, origin, top_level_url, false, OPENER_POLICY_UNSAFE_NONE)` followed by a
       SECOND context in this runtime carrying the DedicatedWorkerGlobalScope realm — so the agent it built held
       a WINDOW realm (that entry ends in one) and a worker realm beside it, which §8.1.2.1 "Integration with the
       JavaScript agent formalism" does not define: it types an agent BY ITS GLOBAL, "Dedicated worker agent —
       Contains a single DedicatedWorkerGlobalScope", and an agent with two globals of two kinds is no type at
       all. It also ran §8.1.2.2's obtain-a-similar-origin-WINDOW-agent over this agent's cluster, which is the
       wrong one of that section's two allocations: "The following defines the allocation of the agent clusters
       of all other types of agents" introduces the one a worker takes.
       THE RETIRED CLAIM IS KEPT BECAUSE A READER RE-DERIVES IT FROM THE ARM NAMES. This block's comment cited
       §8.1.2.2 and used to say "takes the isTopLevel=false arm for a DEDICATED worker … so this agent is the owner's cluster's,
       not a new origin's" — true of a dedicated worker obtained per §10.2.4 step 4 and NOT true of what the code
       did or of what this fixture can do. That arm's first step is "Assert: outside settings is not null" and its
       second reads `ownerAgent` out of that settings object's realm, so it needs an owner agent that is LIVE;
       main's tail released the first agent before this function was called, so there is none, and the arm this
       agent is entitled to is the one an owner-less agent takes.
       SO `is_top_level` IS TRUE, AND THAT IS A STATEMENT ABOUT THIS FIXTURE RATHER THAN ABOUT ITS GLOBAL. The
       remaining mismatch is a NAMED RESIDUAL below. `can_block` is TRUE, which is §8.1.2.2's own answer for the
       dedicated and shared cases ("obtaining a worker/worklet agent given outside settings, isShared, and
       true"), and it is what §8.1.2.1's create-an-agent then puts on the agent: "Only shared and dedicated
       worker agents allow the use of JavaScript Atomics APIs to potentially block."
       AND THE LAST ARGUMENT IS THE OWNER'S §8.1.3.5 ANSWER, WHICH CANNOT BE COMPUTED HERE AND IS NOT DEFAULTED.
       It used to read `secure_context_is(ctx2)`, which asked THIS agent's own first realm — circular, and not
       the owner the step names. §8.1.3.5 "Secure contexts" step 1.2.1 reads "global's owner set[0]'s relevant
       settings object", and the agent that would be in this global's owner set is the one main brought up at
       TF_TOP_URL and has already freed. Its answer is TRUE because that address's scheme is `https`, which
       §8.1.3.5 step 2's potentially trustworthy test answers for, and stating it is the only thing available
       once the owner is gone.
       NAMED RESIDUAL — THIS AGENT'S ARM AND ITS GLOBAL DISAGREE.
         NOT COVERED: `is_top_level` TRUE is the arm a SHARED or a SERVICE worker takes, and the global below is
           a DedicatedWorkerGlobalScope, whose arm is FALSE. The pair is not a spec-expressible agent. The code
           is correct for what it does — it asks whether a second agent can be DECLARED at all, which is this
           function's whole subject — and narrower than §10.2.4 step 4, whose agent has an owner.
         WHAT THE NEXT DIFF BUILDS: the worker realm core/platform.c's residual names, an Agent Record and a
           realm in the first agent's LIVE runtime, after which this fixture passes FALSE and
           core/frame/agent_cluster.c's isTopLevel=FALSE arm stops being a crash and joins the owner's cluster.
         HOW ITS ABSENCE WOULD SHOW: a reader asks which §8.1.2.2 arm a DedicatedWorkerGlobalScope agent of this
           build takes and finds the answer is the one no dedicated worker takes, with no live owner anywhere in
           the process for the other arm to read. */
    platform_worker_agent_init(ctx2, origin, "DedicatedWorkerGlobalScope",
                               /* is_top_level */ true, /* can_block */ true,
                               /* owner_is_secure_context */ true);

    /* §10.2.1.1's `self`, READ OFF THE SHAPE AND NEVER THROUGH A `[[Get]]`.
       THIS WAS A `JS_GetPropertyStr` AND THE CLAIM BESIDE IT WAS THAT A MEMBER BODY ANSWERING IS "the only
       thing that says this agent's realm ANSWERS rather than merely carrying the right property names".
       That claim is retired rather than deleted, because it is the reason a reader re-reaches for the call.
       It is wrong twice. It is wrong about THIS FIXTURE'S QUESTION: this function asks whether a second
       AGENT can be declared, and whether a member BODY runs is a later and separate question that needs a
       flow — which this function deliberately does not bring up. And it is wrong about what C may do:
       §10.1.8.1 OrdinaryGet step 7 is `Return ? Call(getter, receiver)`, and a C activation has no flow
       base under it, so a getter invoked from here drives to completion instead of parking. The engine
       refuses it by name and rates the two repairs, putting first the one this site takes: a HOST
       DIAGNOSTIC must reach no page code at all, so it reads the slot off the shape.
       THE OTHER REPAIR IS UNAVAILABLE HERE RATHER THAN REJECTED. Routing the read needs a step machine
       already on the chain to issue the keyed request, and this agent has no frontier and no flow, so
       there is no chain to issue it from. Giving the second agent a flow is the diff AFTER this one and is
       what would restore the body claim.
       WHAT THE SHAPE READ ESTABLISHES, stated so it is not read as more: §3.7.3's not-[Global] arm placed
       `self` as an ACCESSOR on THIS realm's WorkerGlobalScope.prototype, in an agent that is not the first
       this process brought up. That is the declare column and the realm-intrinsic column both having run
       in a second agent, which is this function's whole subject. It does NOT establish that the getter
       answers, and `@A2REALM` may not be quoted as saying so.
       IT ASKS THE PROTOTYPE AND NOT THE GLOBAL because that is where the member is: `WorkerGlobalScope` is
       `[Exposed=Worker]` and NOT [Global], so §3.7.3's not-[Global] arm puts its members on the prototype,
       and `JS_GetOwnSlotDesc` of the GLOBAL would answer 0 for a member that is correctly installed.
       worker_global_scope_proto also answers JS_UNDEFINED for a realm whose [Global] names are not a
       worker's, so asking it is itself the statement that this realm is one. */
    proto = worker_global_scope_proto(ctx2);
    CHECK(!JS_IsUndefined(proto),
          "a second agent's realm was built as a DedicatedWorkerGlobalScope one and has no "
          "WorkerGlobalScope.prototype — the realm intrinsic that builds it is declared once per agent, so "
          "either that declaration did not happen in this agent or this realm's [Global] names are not a "
          "worker's after being built with a worker's");
    self_atom = JS_NewAtom(ctx2, "self");
    has_self = JS_GetOwnSlotDesc(ctx2, &self_desc, proto, self_atom);
    JS_FreeAtom(ctx2, self_atom);
    CHECK(has_self == 1,
          "§10.2.1.1's `self` is not an own property of a second agent's WorkerGlobalScope.prototype — the "
          "realm intrinsic installs it, so a prototype that exists without it is one this agent built "
          "through a column that stopped part way");
    CHECK((self_desc.flags & JS_PROP_GETSET) != 0,
          "§10.2.1.1's `self` arrived on a second agent's WorkerGlobalScope.prototype as a DATA property — "
          "Web IDL §3.7.6 makes a readonly attribute an ACCESSOR, and a data property there is a member "
          "installed through something other than the attribute mint");
    JS_FreeValue(ctx2, self_desc.value);
    JS_FreeValue(ctx2, self_desc.getter);
    JS_FreeValue(ctx2, self_desc.setter);
    JS_FreeValue(ctx2, proto);
    printf("@A2REALM\n");

    concolic_undeclare_sources("test_forced");   /* the `{state}` precondition tf_realm_install declared */
    platform_agent_free();
    /* AND THE THREE AGENT-LEVEL RELEASES THAT ARE NOT ON core/platform.h's COLUMN, in main's own order.
       THESE WERE OMITTED AND THE OMISSION LEAKED A REALM, which is the boundary the comment on this teardown
       already named — "if this teardown aborts on an ordering main's tail supplies, THAT is this fixture's
       first honest answer". It did, and this is the answer, recorded rather than quietly repaired because the
       reasoning that omitted them is the reasoning a reader repeats: platform_agent_free runs the release
       COLUMN, and a reader who has just read core/platform.h takes that for the whole of an agent's teardown.
       It is not. `navigable_free` appears in core/platform.c only in a COMMENT about the hosts calling it, so
       the column never reaches it — and core/frame/navigable.c mints `g_group = JS_NewArray(ctx)` in its
       DECLARE, deliberately, so that the browsing context group's list belongs to the pre-boot baseline and a
       flow that opens a window has its write captured by that flow's delta alone. So the second agent's
       declare column minted an Array held by a counted reference from a C static, and nothing here gave it
       back: the runtime went down with a REALM still live, and everything that realm reaches — its global,
       its interface prototypes, its intrinsics — leaked behind it.
       THE DIAGNOSTIC NAMED IT EXACTLY AND THE FIRST READING MISSED IT, which is why the fix at
       engine/qjs/quickjs.c's `[gcroot]` block rides with this one: the culprit line read
       `Array [  ] { length: 0 }` with its address and a refcount of 1, and an EMPTY array minted at init and
       held by one C static is a short list. It was invisible to a grep for the report's own tag.
       THE FIRST AGENT IS THE ARMED CONTROL AND IT IS IN THE SAME LOG: main's tail calls all three, its
       JS_FreeRuntime raised nothing, and `@A2ENTER` printed after it — so the leak is this agent's and not a
       standing one this fixture merely became the first to reach.
       `document_free` IS CALLED THOUGH THIS AGENT INSTALLED NO DOCUMENT, and that is safe rather than
       hopeful: its first line is an early return for "a realm that never had a document", naming this case.
       Calling it is what keeps this teardown symmetric with main's instead of resting on an assumption about
       what this agent did — which is the assumption that produced the leak above. */
    document_free(ctx2);
    realm_intrinsics_free();
    navigable_free(ctx2);
    /* `solver_agent_free` IS THE ONE MAIN CALLS AND THIS DOES NOT, and it is omitted rather than forgotten:
       this agent brings up no solver at all (see the banner), so there is nothing of its to release and the
       call would be a claim about state that was never created. If a later build aborts naming solver state,
       THAT assumption is what was wrong and this is the line to change. */
    idl_args_free(ctx2);   /* the per-realm half, in main's own order relative to the context free */
    JS_RunGC(rt2);
    JS_FreeContext(ctx2);
    JS_FreeRuntime(rt2);
    /* AND THIS AGENT'S OWN DECLARATION CYCLE, ENDED BY THE TWO ENTRIES THAT END ONE — neither of which is
       the platform's agent column or a realm's. This agent ran a declare column, so it owes both, and both
       were written for a successor: idl_args_pool_free gives back the step-id map because "a next agent in
       this process would have read the previous one's member indices out of it", and idl_async_iter_free
       zeroes its end-of-iteration class id because that "is what makes the NEXT agent's first declaration
       mint and REGISTER one again". They are after JS_FreeRuntime for the reason main states at its own
       pair: each block holds a step definition the runtime borrowed. */
    idl_args_pool_free();
    idl_async_iter_free();
    printf("@A2OK\n");
}

TF_SELFTEST_STR(second_agent_selftest);
