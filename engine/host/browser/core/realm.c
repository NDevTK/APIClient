/* See realm.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/idl_args.h"   /* §3.3.7 [Exposed] step 1: resolving a [Global] interface's global names */
#include "core/realm.h"
#include "solver/concolic.h"
#include "solver/flow.h"   /* the timeline a realm is built in and the one asking */
#include "core/timing/event_loop.h"   /* a stated time origin is a moment the clock has reached */
#if APICLIENT_DEV
/* THE GENERATED CORPUS TABLE ITSELF, read for the check below and not restated. This is the second
   translation unit to include it (core/idl_args.c is the first), and that is the point rather than a
   duplication: an auditor of a rule derives the rule from the artifact the rule is about, so the set of
   identifiers §3.8 defines on a global is asked of the same generated rows the install path asks. A
   hand-kept list here would be a third copy of a fact whose second copy is what this check exists to catch.
   Under APICLIENT_DEV because the walk below is, and an unused static table at DEV=0 is a diagnostic. */
#include "idl_exposure.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT */
#endif

static RealmIntrinsic *g_list;
static int g_n, g_cap;
/* HAS ANY REALM RUN THE LIST YET? The list is CLOSED at the first realm, and this is what says so. It is not
   under `#if APICLIENT_DEV` because check.h's release DCHECK keeps `(void)sizeof(cond)`, so every identifier a
   dev-only assertion names must still be DECLARED in a release translation unit — the same asymmetry
   core/idl_args.c states over its two global-member helpers, and the reason both builds are checked. */
static bool g_realm_built;

void realm_declare_intrinsic(RealmIntrinsic install)
{
    int i;

    DCHECK(install != NULL, "a component declared a per-realm intrinsic with no install to run");
    /* AND IT WAS DECLARED BEFORE ANY REALM EXISTED. Every realm runs `g_list` AS OF THE MOMENT IT IS BUILT, so
       this is the one invariant that decides whether two realms of one agent get the SAME platform surface. */
    DCHECK(!g_realm_built,
           "a per-realm intrinsic was declared AFTER a realm in this agent had already been built. Every "
           "realm runs this list as of the moment IT is built, so a declaration that lands late gives two "
           "realms of one agent DIFFERENT lists: the earlier realm is missing a construct the later one has, "
           "and no member answers wrongly anywhere — the construct is simply ABSENT from a realm Web IDL "
           "§3.3.7 \"[Exposed]\" step 1 says it is exposed in, which is the one direction this file's own "
           "§3.8 walk reads as a defect in the component rather than in the ORDER. THIS HELD BY CONVENTION "
           "UNTIL THIS LINE AND NOW HOLDS BY CONSTRUCTION: core/platform.c runs its whole declare column and "
           "only then calls realm_install_intrinsics, and every realm_declare_intrinsic in "
           "engine/host/browser sits in a declare-column function — which was a hand reading of a hundred and "
           "fifty call sites, and a reading cannot cover the site somebody adds next. THE FIX IS NEVER TO "
           "DECLARE LATER: a component whose per-realm object depends on something built at run time still "
           "declares HERE with the others and asks its own question INSIDE its install, the way "
           "core/workers/worker_global_scope.c asks §3.8's exposure step at the head of its own");
    for (i = 0; i < g_n; i++)
        DCHECK(g_list[i] != install,
               "a per-realm intrinsic was declared twice — it would then build its prototype twice in every "
               "realm, and the second build leaves everything already chained to the first answering out of a "
               "discarded object");
    if (g_n == g_cap) {
        int cap = g_cap ? g_cap * 2 : 8;
        RealmIntrinsic *g = realloc(g_list, (size_t)cap * sizeof *g);
        CHECK(g != NULL, "realm: OOM recording a per-realm intrinsic — a realm missing one answers a member "
                         "out of another document");
        g_list = g;
        g_cap = cap;
    }
    g_list[g_n++] = install;
}

/* HTML §8.1.3.1's TOP-LEVEL CREATION URL, in the per-realm store this file already owns. `JS_INVALID_CLASS_ID`
   is the "not declared" value because it is quickjs's own reserved class id and therefore the one value
   realm_value_declare can never hand back, so there is one sentinel rather than two.
   THIS USED TO SAY "zero ... because it is also the invalid slot realm_value_set asserts against", which was
   true of an assert that is gone: that entry no longer asks whether the number is positive, it asks the
   RUNTIME whether the class was minted. The conclusion is unchanged and its reason is not, and the reason is
   rewritten rather than deleted because a reader who re-derives the old one will write a second sentinel back.
   The DECLARATION is per AGENT (a slot is a class id, which belongs to a runtime), so it happens on the first
   realm and is released with the agent below. */
static JSClassID g_top_level_url_slot;

/* WEB IDL §3.3.8 [Global]'s GLOBAL NAMES OF THIS REALM, in the same per-realm store and for the same reason as
   the URL above: it is a fact about the ENVIRONMENT, it is settled when the realm is built, and §3.3.7 step 1
   is asked of it while the intrinsics are still installing. Resolved to the generated bit set at the call
   rather than at each ask, so a host names an interface and nothing downstream re-derives what that name
   means. */
static JSClassID g_global_names_slot;
/* HR-TIME §4's TIME ORIGIN OF THIS REALM'S ENVIRONMENT, stated by its creator for the URL's reason: a field of
   the environment, settled at the build and read by an intrinsic (hr_time's) while the list is installing. */
static JSClassID g_time_origin_slot;
/* The timeline that built this realm, as [doc, session, serial, epoch] of its FlowCreation: the running flow's
   creation at the build, or WORLD_NONE's zeros outside every flow. A realm a flow builds is a creation of that flow, which its
   delta does not capture, so the runtime holds it for every flow while it exists only in the builder's lineage. */
static JSClassID g_building_world_slot;

/* HTML §8.1.3.5 "Secure contexts" STEP 1.2.1's OPERAND — the answer the worker's owner gave — in the same
   per-realm store and for the same reason as the two above: it is a fact about the ENVIRONMENT, settled when
   the realm is built, and step 1.2.1 is asked of it while the intrinsics are still installing (every
   [SecureContext] member of every per-realm install runs §3.3.7 step 2 through it). WRITTEN ONLY FOR A WORKER
   REALM, because it is the only realm the step reaches; see realm.h for why the fact crosses as a boolean. */
static JSClassID g_owner_secure_slot;

#if APICLIENT_DEV
/* bsearch over IDL_EXPOSURE's own rows, keyed by the identifier — the same shape core/idl_args.c uses over the
   same table, because the table is sorted by that field and there is one right way to ask it. */
static int idl_exposure_row_name_cmp(const void *key, const void *row)
{
    return strcmp((const char *)key, ((const IdlExposureRow *)row)->name);
}

/* bsearch over a plain sorted array of names — browser/idl_exposure.h's IDL_PROTOTYPE_ONLY, and the same shape
   core/idl_args.c uses over an IDL_GLOBALS row's `own` band. The two are not shared because the natural home
   for one spelling is core/idl_args.h and this diff does not touch that header; they are one line each and
   both are checked against arrays engine/idlgen.mjs refuses to emit unsorted or non-ASCII, which is what makes
   two spellings safe here rather than the shape that drifts. */
static int idl_name_ptr_cmp(const void *key, const void *el)
{
    return strcmp((const char *)key, *(const char *const *)el);
}

/* WEB IDL §3.8 Platform objects implementing interfaces' DESCRIPTOR, ASSERTED OVER THE FINISHED GLOBAL — the
   one check that can see an install which never called the install entry.
   WHY IT CANNOT LIVE AT THE ENTRY. `define the global property references` has exactly one door here
   (core/idl_args' idl_define_global_property_reference), and the failure this guards is a component that does
   not USE that door: it reaches for JS_SetPropertyStr, which is ECMAScript §10.1.9.2 OrdinarySetWithOwnDescriptor
   creating the property through CreateDataProperty, whose descriptor is writable AND ENUMERABLE AND
   configurable. §3.8 performs "DefineMethodProperty(target, id, interfaceObject, false)" and ECMAScript
   §10.2.8 DefineMethodProperty ( homeObj, name, closure, enumerable ) writes the triple down — "Let
   propertyDesc be the PropertyDescriptor { [[Value]]: closure, [[Writable]]: true, [[Enumerable]]: enumerable,
   [[Configurable]]: true }" — so with §3.8's `false` substituted the two agree on the value and disagree on
   [[Enumerable]]. An assert INSIDE the entry is blind to every caller that never arrives at it, and would in
   any case stamp the entry's own file and line for all hundred-odd callers, naming an action with no object.
   THE IDENTIFIER IS THE SITE. This does not thread a caller's __FILE__ anywhere: the message names the
   IDENTIFIER, and an identifier is an address — `git grep '"Screen"' engine/host/browser` is one command and
   lands on the line that installed it. That is what makes a walk over a finished object an actionable crash
   rather than a report that something, somewhere, is wrong.
   WHY IT IS SOUND. The subject is a realm this codebase has just finished building, before one byte of page
   script has run, so every property name it reads is a name this codebase wrote — never a value a stranger
   stated, which is the only thing that would make an abort here a switch somebody else holds. The two sets
   cannot collide by accident either, and the reason is STRUCTURAL rather than a property of today's corpus: the
   table is keyed by the identifiers §3.8 puts on a global, so a §3.7.6 attribute or §3.7.7 operation of the
   [Global] interface — which §3.7.6 requires to be ENUMERABLE, and which is spelled `location`, `document`,
   `fetch` — HAS NO ROW AT ALL and bsearch answers NULL for it. Case is corroboration and not the argument, and
   it is deliberately not written here as a count: most of these identifiers are capitalised, some are not
   (`console`, a §3.13.1 namespace object; a §3.7.2 [LegacyWindowAlias] such as `webkitURL`), every one of the
   lower-case ones IS in this band and answers to the same descriptor, and the set moves whenever the corpus is
   regenerated — `grep '^[a-z]' <(…IDL_EXPOSURE identifiers…)` is the derivation, and a number written here
   would be a claim about a generated file another diff owns. No ECMAScript intrinsic global name is a Web IDL
   identifier either, so the JS engine's own globals are outside the set.
   WHAT IT DOES NOT SEE, named because a check trusted past its evidence is worse than none: an interface
   object a HOST puts on the global AFTER the platform's own installs finish (a harness global, a solver seam)
   is outside the walk. Those are not §3.8 property references and none of them is named by the corpus; the day
   one is, this check is the thing that has to move rather than the thing that was wrong.
   AND IT IS ASKED AT BOTH ENDS OF A REALM'S CONSTRUCTION, WHICH USED TO BE ONE END AND A WRONG CLAIM. It ran
   only where the per-realm intrinsic list finishes, under a comment saying the invariant is about the FINISHED
   global — an argument that is exactly right and was being applied to the wrong operand, which is the failure
   a well-argued banner is most likely to hide. A realm whose global object is a WorkerGlobalScope IS finished
   there; a WINDOW realm is not, because core/platform.c's per-document install column runs afterwards, and at
   the revision this was written that column placed 82 of the 143 §3.8 property references in this tree. So the
   walk was auditing under half of a Window's global and reporting it as the whole. Moving it to the other end
   would have been the mirror of that — blind to every worker realm, which is the realm kind §3.3.7 [Exposed]
   step 1 exists to make different — so core/platform.c calls it as well, and this stays where a realm that
   never reaches a document install is still judged. Running twice over one global costs nothing: the walk
   allocates no state, decides nothing, and the properties it asserts are monotone.
   AND IT ASKS BOTH HALVES OF ITS OWN MESSAGE, WHICH USED TO BE ONE HALF AND A CLAIM. The enumeration was
   `JS_GPN_ENUM_ONLY`, so the walk saw ONLY the enumerable failure — the site that reaches for JS_SetPropertyStr
   — while the crash it raised went on to say that such an interface "is ALSO present in every realm its
   exposure set excludes". That second sentence is about §3.3.7 [Exposed] step 1 and the walk was not asking it:
   a site that bypasses §3.8's door with JS_DefinePropertyValueStr and the RIGHT descriptor skips step 1 exactly
   as loudly and is INVISIBLE to an enumerable-only walk. An assert whose message claims more than the check
   performs is the one failure this instrument cannot afford, because it is read as the ground truth for §3.8.
   So the enumeration is now every own string-keyed property and the row decides which QUESTION is owed:
   `JS_GPN_SET_ENUM` fills in `is_enumerable` per property (quickjs.h declares that as the flag's whole
   purpose), the descriptor half is asserted from that field, and the exposure half is asked of
   idl_exposed_in_realm — §3.3.7 step 1's ONE statement, asked ON BOTH SIDES OF THE ROW SINCE §3.3.7's subject
   list is "An interface, callback interface, namespace, or member construct", through idl_exposed_in_realm
   for a row-bearing identifier and through core/idl_args' idl_member_exposed_in_realm for a member — never
   re-spelled here as `row->set & global names`,
   which is why this pays for a second bsearch it could have avoided. core/idl_args.h states that rule from the
   other side: an auditor that spelled the condition itself would be a second copy of the standard, and two
   right answers to one question is the shape that drifts.
   THE ROW IS THE DISCRIMINATOR BETWEEN AN INTERFACE OBJECT AND A [Global] MEMBER, and it is DERIVED. Widening
   past ENUM_ONLY brings in the §3.7.6 attributes and §3.7.7 operations of the [Global] interface — `document`,
   `location`, `alert`, `matchMedia` — which §3.7.6 requires to be ENUMERABLE and which would fail the
   descriptor half if they were in this population at all. They are not, and nothing here decides that:
   IDL_EXPOSURE is keyed by "the identifier Web IDL §3.8 `define the global property references` puts on a
   global", so a MEMBER has no row by construction and bsearch answers NULL for it. The two bands cannot
   collide by accident either, and that is settled by the paragraph above STRUCTURALLY — a member has no row —
   with one further fact this widening newly leans on: the intersection of the corpus with ECMAScript §19's
   global object properties is EMPTY, so the JS engine's own intrinsics, every one of them non-enumerable and
   none of them through §3.8's door, cannot be mistaken for a property reference. Under ENUM_ONLY that was
   inert, because an intrinsic is not enumerable and the walk never saw one; it is load-bearing now, it is a
   fact about two generated vocabularies rather than about this file, and it is re-derived by intersecting
   IDL_EXPOSURE's identifiers with §19's list rather than by trusting this sentence.
   NAMED RESIDUAL — THE PRECONDITION IS CARRIED BY NOBODY. WHAT IS NOT COVERED: the soundness argument above —
   that every property name this reads is a name this codebase wrote — is a fact about WHEN it is called, and this
   function cannot see it. Both callers are inside a realm's construction, before one byte of script has run in
   the realm being walked — but that is a sentence about the call graph, which is exactly the shape a privilege
   may not be justified by. A page CAN add own properties to its own global: an ordinary [[Set]] makes an
   ENUMERABLE one, which is the descriptor half's pre-existing population and not something this widening
   added, while `Object.defineProperty(globalThis, id, {value: 0})` makes a NON-enumerable one and would reach
   the exposure half. Either way a page would hold an abort switch over the engine, and only unreachability
   stops it. WHAT THE NEXT DIFF BUILDS: a per-realm fact recording that script has begun in this realm — none exists today,
   and `quantum_slice_open` is NOT it, because a child navigable's realm is legitimately constructed inside a
   parent's open slice, so asserting it here would fire on a correct case — set where a realm first runs a
   classic script and DCHECKed false at the top of this walk. HOW ITS ABSENCE WOULD SHOW: this walk gains a
   caller outside realm construction, and the engine then aborts on an identifier NO component in this tree
   installs, so `git grep '"<identifier>"' engine/host/browser` lands only in the generated table — a crash
   whose own remedy has no site is the tell that the name came from outside. */
void realm_assert_global_property_references(JSContext *ctx)
{
    JSPropertyEnum *tab = NULL;
    uint32_t n = 0, i;
    JSValue global = JS_GetGlobalObject(ctx);
    int ok = JS_GetOwnPropertyNames(ctx, &tab, &n, global, JS_GPN_STRING_MASK | JS_GPN_SET_ENUM);

    /* This block only exists in a dev build, so the DCHECK is live here and the failure arm below it is not a
       path: a non-zero status aborts, and `tab`/`n` are never read out of a failed call. */
    DCHECK(ok == 0, "the realm's global could not be enumerated to check Web IDL §3.8's descriptor");
    for (i = 0; i < n; i++) {
        const char *name = JS_AtomToCString(ctx, tab[i].atom);
        const IdlExposureRow *row;

        /* A SKIPPED NAME IS A HOLE IN A CENSUS, so this is an abort and not a `continue`. The walk's whole
           worth is that its population is EVERY own property of the finished global; a name quietly dropped
           because it could not be materialized leaves the audit reporting clean about a property it never
           looked at, which is the shape this instrument exists to catch happening to the instrument. */
        DCHECK(name != NULL,
               "a property name of the realm's global could not be materialized as a string, so Web IDL §3.8's "
               "descriptor could not be asked of it — the only way this fails is allocation");
        row = bsearch(name, IDL_EXPOSURE, sizeof IDL_EXPOSURE / sizeof IDL_EXPOSURE[0],
                      sizeof IDL_EXPOSURE[0], idl_exposure_row_name_cmp);
        /* NO ROW MEANS THIS IS NOT A §3.8 PROPERTY REFERENCE — a §3.7.6 attribute or §3.7.7 operation of the
           [Global] interface, an ECMAScript intrinsic, or a name a host added — so none of those owes the
           DESCRIPTOR question below, which is §3.8's alone. A MEMBER does owe §3.3.7 [Exposed] step 1, and
           that is asked INSIDE this branch rather than below it, because the branch is where the members are.
           See the banner for why the classification is the generated table's to make. */
        if (row == NULL) {
            /* AND A PASSING WALK OVER IDL_EXPOSURE ALONE IS NOT COVERAGE, WHICH IS WHY THIS BRANCH IS NOT A
               BARE `continue` ANY MORE. That table is keyed on the identifiers §3.8 `define the global property
               references` puts on a global, so a MEMBER cannot have a row in it — not because none was written
               but because the table is not about members at all. Every §3.7.6 attribute and §3.7.7 operation
               therefore reached this line, was classified as "not our question", and left; the walk reported
               clean about a population its own predicate could not contain. That is a blind spot wearing a
               check's grammar, and the next reader of a green run will read it as coverage unless it says so
               here.
               IDL_PROTOTYPE_ONLY IS THE BAND THAT CAN SEE IT, and it is a fact about the CORPUS rather than
               about this realm: a name no §3.3.8 [Global] interface declares is one §3.8 never writes onto any
               global, so it is wrong here whatever kind of global this is. That is why nothing below asks for
               a row, a mask or a [Global] identifier — the question has no realm in it, which is also what
               makes it askable in a worker realm, where `importScripts` and `fonts` are two of the six.
               IT IS A `DCHECK` AND ITS OPERAND IS OURS. The name came off a global this codebase finished
               building, before one byte of script ran in it — the same precondition the two asserts below
               stand on, and the same one the banner names as carried by nobody. */
            DCHECKF(bsearch(name, IDL_PROTOTYPE_ONLY, COUNTOF(IDL_PROTOTYPE_ONLY),
                            sizeof IDL_PROTOTYPE_ONLY[0], idl_name_ptr_cmp) == NULL,
                    "`%s` is an OWN property of this realm's global and Web IDL §3.8 Platform objects "
                    "implementing interfaces never writes it onto one. Its [Global] arm defines the members "
                    "of the object's PRIMARY interface — §3.7.7 Operations fixes that set as \"the list of "
                    "regular operations that are members of definition\" — and no §3.3.8 [Global] interface "
                    "in the corpus declares `%s`, so the only algorithm that could place it is §3.7.3 "
                    "Interface prototype object, onto the prototype of whichever interface DOES declare it. "
                    "The one place §3.8 walks the object's chain copies the [[Unforgeables]] slot and nothing "
                    "else, and this name is not in one. A page sees the difference: "
                    "`Object.getOwnPropertyDescriptor(globalThis, '%s')` answers a descriptor here and "
                    "`undefined` in every browser. Install it on the declaring interface's prototype instead: "
                    "`git grep '\\\"%s\\\"' engine/host/browser` finds the site", name, name, name, name);

            /* AND WEB IDL §3.3.7 [Exposed] STEP 1 OF THE *MEMBER*, WHICH IS THE TWIN OF THE EXPOSURE ASSERT IN
               THE ROW-BEARING ARM BELOW AND HAD NO SITE UNTIL NOW. §3.3.7 names its own subjects — "An
               interface, callback interface, namespace, or member construct is exposed in a given realm" — so
               the step is owed by a MEMBER exactly as by an interface object, and the only reason the arm
               below could not ask it is that its operand is IDL_EXPOSURE, whose key is the identifier §3.8
               puts on a global. A member has no row there, so every §3.7.6 attribute and §3.7.7 operation
               arrives HERE and was asked only the realm-independent IDL_PROTOTYPE_ONLY band above.
               THE DIRECTION IS `PRESENT ⇒ PERMITTED` AND THAT IS WHY IT IS ASKABLE OVER AN OUTCOME AT ALL.
               core/idl_args.h's rule is that an invariant over a GATED operation censuses the ASK, because a
               census of what LANDED cannot tell a component that never asked from one the gate correctly
               refused. The gate here is §3.7.6's "If attr is not exposed in realm, then continue." and
               §3.7.7's "If op is not exposed in realm, then continue.", and a refusal is an ABSENCE: the
               member is not placed, so it is not a property, so this walk never enumerates it. An
               `owed ⇒ present` census would fire on every Window-only member in a worker realm; this one
               cannot fire on a refusal because a refusal contributes nothing to the population. What it can
               see is the opposite and is the thing no ask-side check reaches — a member that got here without
               being asked.
               ITS POPULATION IS SAFE BECAUSE THE SILENCE IS, not because this branch is filtered. A name with
               no IDL_MEMBER_EXPOSURE row is EXPOSED (§3.3.7's `*`, and core/idl_args.h states why the silent
               direction is the sound one), and every ECMAScript intrinsic, every `__apiclient*` operand
               binding and every fixture host surface is exactly such a name — none of them is in any of the
               four generated bands. So this asserts a POSITIVE over a population it does not control, and it
               is sound only because the predicate answers TRUE for everything outside the corpus. That is the
               whole reason §3.8's own-property band is not also asked here: `idl_realm_global_declares` answers FALSE for
               `Object`, for `Math` and for every host name, so asking it in this branch would abort on the
               first intrinsic the walk reaches. See the residual below for the operand that question needs.
               IT IS THE MEMBER HALF OF WHAT core/idl_args.c's idl_global_member_refused ASKS AT THE DOOR, and
               the two are not a second copy: that one is the ASK and runs in release because §3.7.6's
               continue-step is the standard's own behaviour, this one is the OUTCOME and exists in a dev build
               only, and neither can see what the other sees. A member placed with a raw JS_SetPropertyStr
               reaches no door at all, which is the population this line is for.
               NAMED RESIDUAL — §3.8's OWN-PROPERTY BAND IS STILL NOT ASKED OF A MEMBER. WHAT IS NOT COVERED: a member
               that IS exposed in this realm under §3.3.7 step 1 and that this realm's own §3.3.8 [Global]
               interface does not DECLARE — §3.8 takes one arm for a global, "If interface is declared with
               the [Global] extended attribute, then: Define the regular operations of interface on instance,
               given realm", and §3.7.7 fixes that set as "the list of regular operations that are members of
               definition", so an INHERITED member belongs on §3.7.3's interface prototype object and never as
               an own property. IDL_PROTOTYPE_ONLY sees only the members NO [Global] interface declares, so a
               member declared by ANOTHER [Global] interface passes both checks here. WHAT THE NEXT DIFF
               BUILDS: the chain-wide union of every [Global] interface's members, re-emitted by
               engine/idlgen.mjs with a reader — browser/idl_exposure.h's own foot names this walk as the
               consumer that would, and says the union is deliberately not emitted until one exists — used as
               the POPULATION FILTER that the per-realm band check is missing: a name in the union but not in
               this realm's IDL_GLOBALS row is the defect, and a name outside the union is an intrinsic or a
               host surface and owes nothing. HOW ITS ABSENCE WOULD BE OBSERVED: a global object answers
               `Object.getOwnPropertyDescriptor(globalThis, id)` with a descriptor for a member the realm's
               own [Global] interface does not declare, where a browser answers `undefined` because the member
               is reached up the prototype chain — and no assert in this file speaks, because step 1 answers
               true for it and IDL_PROTOTYPE_ONLY does not contain it. */
            DCHECKF(idl_member_exposed_in_realm(ctx, name),
                    "`%s` is an own property of this realm's global and Web IDL §3.3.7 [Exposed] step 1 says "
                    "it must not be — \"If construct's exposure set is not `*`, and realm.[[GlobalObject]] "
                    "does not implement an interface that is in construct's exposure set, then return "
                    "false\" — and §3.3.7 asks that of a MEMBER as much as of an interface, its own subject "
                    "list being \"An interface, callback interface, namespace, or member construct is exposed "
                    "in a given realm\". So a browser answers `'%s' in globalThis` FALSE for a global object "
                    "of this kind. The one place that step is asked of a member is core/idl_args' "
                    "idl_global_member_refused, which every §3.7.6 attribute and §3.7.7 operation entry in "
                    "that file calls and which makes the entry return without building anything — so a member "
                    "standing here despite it did not come through one of those entries. Its descriptor may "
                    "well be right, which is why no check above caught it. Route the install through "
                    "core/idl_args' member entries: `git grep '\\\"%s\\\"' engine/host/browser` finds it",
                    name, name, name);
            JS_FreeCString(ctx, name);
            continue;
        }
        DCHECKF(!tab[i].is_enumerable,
                "`%s` is an ENUMERABLE own property of this realm's global, and Web IDL §3.8 Platform objects "
                "implementing interfaces performs DefineMethodProperty(target, id, interfaceObject, false) for "
                "it — ECMAScript §10.2.8 DefineMethodProperty ( homeObj, name, closure, enumerable ) makes that "
                "{ [[Writable]]: true, [[Enumerable]]: FALSE, [[Configurable]]: true }, so a browser never "
                "shows this name to `for (var k in globalThis)` or to `Object.keys(globalThis)`. It got here "
                "through an ordinary [[Set]] rather than through core/idl_args' "
                "idl_define_global_property_reference, which is §3.8's one door. Route the install: "
                "`git grep '\\\"%s\\\"' engine/host/browser` finds it", name, name);
        /* AND THE OTHER HALF OF THAT DOOR. The descriptor above is what a [[Set]] gets wrong; this is what
           EVERY bypass gets wrong, including one whose descriptor is right — §3.3.7 step 1 is asked INSIDE
           idl_define_global_property_reference and nowhere else, so a name that reached this global by any
           other route has never been asked whether it belongs in this realm at all. */
        DCHECKF(idl_exposed_in_realm(ctx, name),
                "`%s` is an own property of this realm's global and Web IDL §3.3.7 [Exposed] step 1 says it "
                "must not be — \"If construct's exposure set is not `*`, and realm.[[GlobalObject]] does not "
                "implement an interface that is in construct's exposure set, then return false\" — so a "
                "browser answers `'%s' in globalThis` FALSE for a global object of this kind. The one place "
                "that step is asked is core/idl_args' idl_define_global_property_reference, which SKIPS the "
                "define when it answers false, so a name standing here despite it did not come through §3.8's "
                "door. Its descriptor may well be right, which is why the check above did not catch it. Route "
                "the install: `git grep '\\\"%s\\\"' engine/host/browser` finds it", name, name, name);
        JS_FreeCString(ctx, name);
    }
    for (i = 0; i < n; i++) JS_FreeAtom(ctx, tab[i].atom);
    js_free(ctx, tab);
    JS_FreeValue(ctx, global);
}

/* ---- Web IDL §3.8's other direction: every interface object this realm owes was asked for ----------------
   See realm.h for why §3.7.3's class string is the observation site and the ask, not the placement, is the
   other side. What lives here is the store and the walk.

   The store is C memory keyed by the realm's serial (JS_GetContextSerial, never reused), so each realm's
   question is answered from its own record. It is not a JS object: the census is dev-only bookkeeping, and an
   object, shape, atom or class id minted for it is heap the release build does not have, which the collection
   owe, the cycle collector's work and every other walk priced by heap entries would count, so the two builds
   would run different schedules. Each identifier is copied. A prototype is recorded by its address and holds no
   reference, because a reference only the dev build takes is a root only one regime's collector sees; the
   address is compared, and dereferenced only through a counted holder (realm_interface_prototype_object). */
typedef struct RealmCensusSet {
    char **key;     /* open addressing over `cap` slots, a power of two; NULL is an empty slot */
    uintptr_t *id;  /* beside each key: the §3.7.3 set's prototype address, 0 in the other two */
    uint32_t cap, n;
} RealmCensusSet;

typedef struct RealmCensus {
    uint64_t serial;
    RealmCensusSet tagged;    /* §3.7.3: identifiers this realm built an interface prototype object for */
    RealmCensusSet asked;     /* §3.8: identifiers some component asked this realm's global for */
    RealmCensusSet members;   /* §3.7.6-§3.7.7: `Iface.prototype.member` installed in this realm */
} RealmCensus;

/* The live realms' records; a realm's goes at its teardown (realm_census_release) or with the agent. */
STATIC_INSTRUMENT static RealmCensus *g_census;
STATIC_INSTRUMENT static int g_census_n, g_census_cap;

static uint32_t census_hash(const char *k)
{
    uint32_t h = 2166136261u;   /* FNV-1a */

    for (; *k; k++) h = (h ^ (uint8_t)*k) * 16777619u;
    return h;
}

/* The slot holding `k`, or the empty slot it would go in. */
static uint32_t census_slot(const RealmCensusSet *s, const char *k)
{
    uint32_t i = census_hash(k) & (s->cap - 1);

    while (s->key[i] != NULL && strcmp(s->key[i], k) != 0) i = (i + 1) & (s->cap - 1);
    return i;
}

static bool census_has(const RealmCensusSet *s, const char *k, uintptr_t *id)
{
    uint32_t i;

    if (s->cap == 0) return false;
    i = census_slot(s, k);
    if (s->key[i] == NULL) return false;
    if (id) *id = s->id[i];
    return true;
}

/* Records `k` (copied) with `id`; a second note of one identifier replaces its id, as a define over a key did. */
static void census_put(RealmCensusSet *s, const char *k, uintptr_t id)
{
    uint32_t i, j;

    if (2 * (s->n + 1) > s->cap) {
        RealmCensusSet g = { 0 };

        g.cap = s->cap ? 2 * s->cap : 64;
        g.key = calloc(g.cap, sizeof *g.key);
        g.id = calloc(g.cap, sizeof *g.id);
        CHECK(g.key != NULL && g.id != NULL, "realm: OOM growing a Web IDL §3.8 census");
        for (i = 0; i < s->cap; i++) {
            if (s->key[i] == NULL) continue;
            j = census_slot(&g, s->key[i]);
            g.key[j] = s->key[i];
            g.id[j] = s->id[i];
        }
        g.n = s->n;
        free(s->key);
        free(s->id);
        *s = g;
    }
    i = census_slot(s, k);
    if (s->key[i] == NULL) {
        s->key[i] = strdup(k);
        CHECK(s->key[i] != NULL, "realm: an identifier could not be recorded in a Web IDL §3.8 census");
        s->n++;
    }
    s->id[i] = id;
}

static void census_set_free(RealmCensusSet *s)
{
    uint32_t i;

    for (i = 0; i < s->cap; i++) free(s->key[i]);
    free(s->key);
    free(s->id);
}

/* This realm's record; with `create` false a realm that never noted has none, which the walk tells apart from an
   empty one. */
static RealmCensus *realm_census(JSContext *ctx, bool create)
{
    uint64_t serial = JS_GetContextSerial(ctx);
    int i;

    for (i = 0; i < g_census_n; i++)
        if (g_census[i].serial == serial) return &g_census[i];
    if (!create) return NULL;
    if (g_census_n == g_census_cap) {
        int cap = g_census_cap ? 2 * g_census_cap : 4;
        RealmCensus *g = realloc(g_census, (size_t)cap * sizeof *g);

        CHECK(g != NULL, "realm: OOM recording a realm's Web IDL §3.8 census");
        g_census = g;
        g_census_cap = cap;
    }
    memset(&g_census[g_census_n], 0, sizeof g_census[0]);
    g_census[g_census_n].serial = serial;
    return &g_census[g_census_n++];
}

void realm_census_release(JSContext *ctx)
{
    RealmCensus *c = realm_census(ctx, false);

    if (c == NULL) return;
    census_set_free(&c->tagged);
    census_set_free(&c->asked);
    census_set_free(&c->members);
    *c = g_census[--g_census_n];
}

static void realm_census_free_all(void)
{
    while (g_census_n > 0) {
        RealmCensus *c = &g_census[--g_census_n];

        census_set_free(&c->tagged);
        census_set_free(&c->asked);
        census_set_free(&c->members);
    }
    free(g_census);
    g_census = NULL;
    g_census_cap = 0;
}

void realm_note_interface_prototype_object(JSContext *ctx, JSValueConst proto, const char *iface)
{
    DCHECK(iface != NULL && *iface,
           "Web IDL §3.7.3 Interface prototype object's census was told an interface prototype object had been "
           "built for no identifier — §3.7.3 makes the class string the interface's own identifier, so a "
           "prototype with nothing to be called is one nothing downstream can ask a question about");
    DCHECK(JS_IsObject(proto),
           "Web IDL §3.7.3 Interface prototype object's census was handed something that is not an object — "
           "§3.7.3's own step is OrdinaryObjectCreate(proto), so the thing being tagged is an Object or the "
           "algorithm did not run");
    census_put(&realm_census(ctx, true)->tagged, iface, (uintptr_t)JS_VALUE_GET_PTR(proto));
}

bool realm_built_interface_prototype_object(JSContext *ctx, const char *iface)
{
    const RealmCensus *c = realm_census(ctx, false);

    DCHECK(iface != NULL && *iface,
           "Web IDL §3.7.3 Interface prototype object's census was asked about no identifier");
    return c != NULL && census_has(&c->tagged, iface, NULL);
}

bool realm_is_interface_prototype_object(JSContext *ctx, const char *iface, JSValueConst obj)
{
    const RealmCensus *c = realm_census(ctx, false);
    uintptr_t id;

    DCHECK(iface != NULL && *iface && JS_IsObject(obj),
           "Web IDL §3.7.3 Interface prototype object's census was asked about no identifier or no object");
    return c != NULL && census_has(&c->tagged, iface, &id) && id == (uintptr_t)JS_VALUE_GET_PTR(obj);
}

const char *realm_interface_prototype_name(JSContext *ctx, JSValueConst obj)
{
    const RealmCensus *c = realm_census(ctx, false);
    uintptr_t at = (uintptr_t)JS_VALUE_GET_PTR(obj);
    uint32_t i;

    DCHECK(JS_IsObject(obj), "Web IDL §3.7.3 Interface prototype object's census was asked to name no object");
    for (i = 0; c != NULL && i < c->tagged.cap; i++)
        if (c->tagged.key[i] != NULL && c->tagged.id[i] == at) return c->tagged.key[i];
    return NULL;
}

JSValue realm_interface_prototype_object(JSContext *ctx, const char *iface)
{
    JSRuntime *rt = JS_GetRuntime(ctx);
    const RealmCensus *c = realm_census(ctx, false);
    uint32_t bound = JS_CLASS_INIT_COUNT + JS_ClassIDsMinted(rt);
    uintptr_t id;
    JSClassID k;

    if (c == NULL || !census_has(&c->tagged, iface, &id)) return JS_UNDEFINED;
    for (k = 1; k < bound; k++) {
        JSValue p;

        if (!JS_IsRegisteredClass(rt, k)) continue;
        p = JS_GetClassProto(ctx, k);
        if (JS_IsObject(p) && (uintptr_t)JS_VALUE_GET_PTR(p) == id) return p;
        JS_FreeValue(ctx, p);
    }
    DFAILF("`%s`'s Web IDL §3.7.3 Interface prototype object, which this realm built, is held by none of its class "
           "slots, so the census holds an address nothing counted keeps alive; an interface whose prototype a check "
           "reads stores it with JS_SetClassProto", iface);
    return JS_UNDEFINED;
}

void realm_note_property_reference_asked(JSContext *ctx, const char *id)
{
    DCHECK(id != NULL && *id,
           "Web IDL §3.8 Platform objects implementing interfaces' census was told a property reference had "
           "been asked for with no identifier — §3.8 keys every one of its DefineMethodProperty calls by an "
           "identifier and there is nothing else to record");
    census_put(&realm_census(ctx, true)->asked, id, 0);
}

void realm_note_member_installed(JSContext *ctx, JSValueConst target, const char *member)
{
    const char *tag;

    DCHECK(JS_IsObject(target) && member != NULL && *member, "a member install was noted with no target or name");
    tag = realm_interface_prototype_name(ctx, target);
    if (tag == NULL) return;   /* not an interface prototype object: a global, an instance or a namespace */
    {
        size_t tn = strlen(tag), mn = strlen(member);
        char *key = malloc(tn + sizeof ".prototype." + mn);

        CHECK(key != NULL, "realm: OOM naming an installed member");
        memcpy(key, tag, tn);
        memcpy(key + tn, ".prototype.", sizeof ".prototype." - 1);
        memcpy(key + tn + sizeof ".prototype." - 1, member, mn + 1);
        census_put(&realm_census(ctx, true)->members, key, 0);
        free(key);
    }
}

void realm_assert_interface_objects_asked(JSContext *ctx)
{
    const RealmCensus *c = realm_census(ctx, false);
    uint32_t i;

    /* BOTH POPULATIONS ARE NON-EMPTY, AND THAT IS THE ASSERT THAT KEEPS THE REST FROM BEING VACUOUS. A walk
       over an empty census passes for every realm and every defect, so a recording that silently stopped
       happening — an install path that no longer reaches idl_interface_tag, a note compiled out of one of the
       two doors — would read as a clean audit. This is asked of a FINISHED realm, which by the time it gets
       here has run the whole per-realm intrinsic list, so neither census can legitimately be absent. */
    DCHECK(c != NULL && c->tagged.n > 0,
           "a realm was declared FINISHED and Web IDL §3.7.3 built no interface prototype object in it — the "
           "per-realm intrinsic list runs before any caller can say this, and every one of its components "
           "builds at least one, so an empty census is this instrument having stopped recording rather than a "
           "realm having nothing in it. The one recording site is core/idl_args' idl_interface_tag");
    DCHECK(c != NULL && c->asked.n > 0,
           "a realm was declared FINISHED and no Web IDL §3.8 property reference was ever asked of its global "
           "— §3.8's door and core/idl_args' idl_install_interface_object_exposed are the two recording sites, "
           "and a realm that reached neither has placed no interface object at all");
    for (i = 0; c != NULL && i < c->tagged.cap; i++) {
        const char *name = c->tagged.key[i];
        const IdlExposureRow *row;

        if (name == NULL) continue;
        row = bsearch(name, IDL_EXPOSURE, sizeof IDL_EXPOSURE / sizeof IDL_EXPOSURE[0],
                      sizeof IDL_EXPOSURE[0], idl_exposure_row_name_cmp);
        /* §3.8 PLACES NOTHING FOR THIS IDENTIFIER, so nothing is owed and no bit is needed to say why — see
           realm.h for the two readings this band carries here and why they take the same action. */
        if (row == NULL) continue;
        /* AND §3.8's OWN STEP 1 DECIDES WHICH OF THEM THIS REALM IS OWED: "Let interfaces be a list that
           contains every interface that is exposed in realm". A Window-only interface whose prototype a
           per-realm intrinsic built in a WORKER realm is not in that list, so no component owes an ask for it
           — asked of core/idl_args' idl_exposed_in_realm, which is §3.3.7 step 1's one statement in this tree
           rather than a second copy of it written here. */
        if (!idl_exposed_in_realm(ctx, name)) continue;
        DCHECKF(census_has(&c->asked, name, NULL),
                "Web IDL §3.7.3 Interface prototype object built `%s`.prototype in this realm and NOTHING ever "
                "asked §3.8 Platform objects implementing interfaces for the matching `%s` property on its "
                "global — so a page reads `[object %s]` off a live prototype while `%s` itself is undefined and "
                "`x instanceof %s` throws. §3.8's step 1 is \"Let interfaces be a list that contains every "
                "interface that is exposed in realm\", and §3.3.7 [Exposed] step 1 says this realm is one of "
                "them, so the property is owed here. This is NOT the door refusing: the ask is recorded BEFORE "
                "both of §3.3.7's steps, so what is missing is the CALL. The usual cause is an install whose "
                "tail call went with a deleted thunk, leaving the prototype build behind. Route it: "
                "`git grep '\\\"%s\\\"' engine/host/browser` lands on the component that built the prototype, "
                "and the call it owes is core/idl_args' idl_define_global_property_reference",
                name, name, name, name, name, name);
    }
}
#endif

void realm_install_intrinsics(JSContext *ctx, JSAgentRecord *agent, const char *top_level_creation_url,
                              const char *global_interface, bool owner_is_secure_context,
                              JSValueConst time_origin)
{
    unsigned names;
    int i;

    DCHECK(ctx != NULL, "the per-realm intrinsics were installed into no realm");
    /* The realm names its agent before any intrinsic runs, since a member body reads the surrounding agent. */
    JS_SetRealmAgent(ctx, agent);
    /* AND THE HOST HAS SAID WHETHER IT EXPLORES, BEFORE ANY OF THEM RUN. An intrinsic below may mint a member
       through solver/concolic.h's source seam — navigator.c mints its whole environment record there, once,
       for this realm's LIFETIME — and that seam's answer is the whole of whether the value forks control flow.
       A realm built before the host declares therefore keeps the browser-only answer for the rest of the
       session, with nothing to say so: the members exist, carry the right example, coerce and compare
       correctly, and simply DECIDE at every gate a bundle writes over them instead of forking. Measured on
       this project's own smoke fixture, whose host installed the overlay a hundred lines after bringing its
       agent up: `navigator.userAgent.indexOf('Chrome') >= 0` and `navigator.maxTouchPoints > 0` took one arm
       each for the whole run and the sibling worlds were never created, while `screen.width < 768` in the same
       document forked — because screen.c mints unconditionally and asks nobody.
       IT IS ASSERTED HERE AND NOT AT THE SEAM ALONE because this is the one call every realm of every host
       goes through (the agent's first, and every child navigable's), so a host that gets the order wrong is
       told at the realm it built too early rather than at whichever member happens to be minted first. */
    DCHECK(concolic_source_overlay_declared(),
           "a realm's intrinsics were built before this host declared whether it EXPLORES — a per-realm member "
           "minted through concolic_source_wrap freezes the answer standing at this instant, so every gate a "
           "page writes over one of them would decide instead of forking, for this realm's whole life. Declare "
           "first: concolic_install_source_overlay for a solver host, concolic_declare_browser_only for a "
           "conformance one, both before platform_agent_init");
    /* WHICH FIELDS THIS ENVIRONMENT OWES IS DECIDED BY WHAT KIND OF GLOBAL IT HAS, so the [Global] interface is
       resolved before either of them is checked. That ordering is the fix rather than a detail: this used to
       require a TOP-LEVEL CREATION URL of every realm, on the argument that "§8.1.3.1's field is null only for
       a worker or a worklet, and this engine has neither". The spec half of that sentence is exactly right —
       HTML §10.2.6.2 "Script settings for workers" sets a worker environment's fields as "creation URL to
       worker global scope's url, top-level creation URL to null" — and the half about this tree stopped being
       true, so the assert forbade the one realm kind it had correctly described. */
    names = idl_global_names_of(global_interface);
    /* HTML §8.1.2.1: "Only shared and dedicated worker agents allow the use of JavaScript Atomics APIs to
       potentially block", and each of those agents contains its one global. */
    DCHECK(JS_AgentCanBlock(agent) == idl_global_names_can_block(names),
           "a realm's agent states a [[CanBlock]] its global's kind does not have: HTML §8.1.2.1 lets only a "
           "dedicated or shared worker agent block, so the host gave this realm another kind's agent");
    if (idl_global_names_are_worklet(names))
        DFAILF("a realm was built stating it implements `%s`, a Web IDL §3.3.8 [Global] WORKLET interface — "
               "HTML §8.1.3.5 Secure contexts step 1.3 (\"If global is a WorkletGlobalScope, then return "
               "true\") is written below and needs no operand, but which of §8.1.3.1 Environments' fields a "
               "WORKLET environment states is not derived anywhere in this tree: §10.2.6.2 Script settings for "
               "workers is a WORKER algorithm and reading it as a worklet's would be a guess about a standard "
               "nobody fetched. Derive the worklet environment's fields and state them here", global_interface);
    if (idl_global_names_are_worker(names)) {
        /* §10.2.6.2 SETS IT TO NULL, so a host that HAS one to pass has built the wrong environment — most
           likely by handing a worker realm the OWNER document's address, which is a Window's field and would
           make §8.1.3.5 answer this realm out of step 2 over a URL that is not this environment's. */
        DCHECK(top_level_creation_url == NULL,
               "a WORKER realm was built WITH a top-level creation URL — HTML §10.2.6.2 Script settings for "
               "workers sets a worker environment's \"creation URL to worker global scope's url, top-level "
               "creation URL to null\", and §8.1.3.5 Secure contexts step 1.2 answers for a WorkerGlobalScope "
               "and returns before step 2 would read one. Pass NULL and the owner's answer");
    } else {
        /* EVERY OTHER ENVIRONMENT HAS ONE, created AT an address. A host with nothing to pass here has not
           decided which document this realm is, which is the same thing location.c's install asserts one layer
           up and for the same reason: the empty string used to be answered quietly and the quiet answer hid a
           host passing the wrong field entirely. */
        DCHECK(top_level_creation_url != NULL && *top_level_creation_url,
               "a realm was built with no TOP-LEVEL CREATION URL — HTML §8.1.3.5 reads it to decide whether "
               "this environment is a SECURE CONTEXT, and Web IDL §3.3.13's members are installed or absent by "
               "that answer, so a realm without it is a realm whose platform surface is undecided");
        /* AND IT HAS NO OWNER SET TO HAVE AN ANSWER FROM. §8.1.3.5 step 1.2.1 reads "global's owner set[0]'s
           relevant settings object", and an owner set is §10.2.1.1 state that only a WorkerGlobalScope has —
           so `true` here is a host stating a fact that does not exist, and `false` is the one value that says
           nothing. Asserting it is what makes the fourth argument impossible to state wrongly rather than
           merely easy to state correctly. */
        DCHECK(!owner_is_secure_context,
               "a non-worker realm was built stating an OWNER's secure-context answer — HTML §8.1.3.5 Secure "
               "contexts step 1.2.1 reads that from a WorkerGlobalScope's §10.2.1.1 owner set, and a Window "
               "environment has no owner set for the value to be about. A Window realm passes false");
    }
    /* AND WHICH [Global] INTERFACE ITS GLOBAL OBJECT IMPLEMENTS, for the same reason and one line further on:
       Web IDL §3.3.7 [Exposed] step 1 decides which interface objects the intrinsics below may put on this
       global at all, so the answer has to exist before the first of them runs. A host that does not state it
       has not decided what KIND of realm this is, which is a different question from which document it is —
       and one this engine could not previously ask, which is why every realm it builds is a Window one. */
    DCHECK(global_interface != NULL && *global_interface,
           "a realm was built with no [Global] INTERFACE — Web IDL §3.3.7 [Exposed] step 1 asks which "
           "interface this realm's global object implements, and the answer decides which of the platform's "
           "interface objects exist here at all. A Window realm states \"Window\"");
    if (g_top_level_url_slot == JS_INVALID_CLASS_ID)
        g_top_level_url_slot = realm_value_declare(ctx, "HTML §8.1.3.1 the environment's top-level creation URL");
    if (g_global_names_slot == JS_INVALID_CLASS_ID)
        g_global_names_slot = realm_value_declare(ctx, "Web IDL §3.3.8 [Global] the realm's global names");
    if (g_owner_secure_slot == JS_INVALID_CLASS_ID)
        g_owner_secure_slot = realm_value_declare(ctx, "HTML §8.1.3.5 the worker owner's secure-context answer");
    if (g_time_origin_slot == JS_INVALID_CLASS_ID)
        g_time_origin_slot = realm_value_declare(ctx, "HR-TIME §4 the environment's time origin");
    if (g_building_world_slot == JS_INVALID_CLASS_ID)
        g_building_world_slot = realm_value_declare(ctx, "the timeline (WorldId) that built the realm");
    {
        FlowCreation c = flow_running_creation();
        JSValue rec = JS_NewArray(ctx);

        CHECK(!JS_IsException(rec), "realm: the building timeline's record could not be allocated");
        JS_DefinePropertyValueUint32(ctx, rec, 0, JS_NewUint32(ctx, c.world.doc), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, rec, 1, JS_NewUint32(ctx, c.world.session), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, rec, 2, JS_NewUint32(ctx, c.world.serial), JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, rec, 3, JS_NewUint32(ctx, c.epoch), JS_PROP_C_W_E);
        realm_value_set(ctx, g_building_world_slot, rec);
    }
    if (JS_IsUndefined(time_origin)) {
        /* Created by this build: the agent is named above, so its clock answers. */
        realm_value_set(ctx, g_time_origin_slot, event_loop_now(ctx));
    } else {
        /* A moment of the clock or a derivation of one, and one the clock has reached: a creation moment from
           the clock's future would be a moment some caller computed. Read, never asked, so it fires on a decided
           contradiction (event_loop_before_decided never forks). */
        DCHECK(JS_IsNumber(time_origin) || concolic_is(time_origin),
               "a realm was built with a time origin that is neither a moment of the monotonic clock nor a "
               "derivation of one — its creator states the moment the environment was created");
#if APICLIENT_DEV
        APICLIENT_UNPRICED_BLOCK {
            JSValue now = event_loop_now(ctx);

            DCHECK(event_loop_before_decided(ctx, now, time_origin) != 1,
                   "a realm was built with a time origin the monotonic clock has not reached — the creation "
                   "moment is read from the clock when the browsing context is created, never computed");
            JS_FreeValue(ctx, now);
        }
#endif
        realm_value_set(ctx, g_time_origin_slot, JS_DupValue(ctx, time_origin));
    }
    /* THE GLOBAL NAMES FIRST, because everything below and every install after it reads them: §3.3.7 step 1
       through idl_exposed_in_realm, and §8.1.3.5's own branch through realm_global_is_worker. */
    realm_value_set(ctx, g_global_names_slot, JS_NewInt32(ctx, (int32_t)names));
    if (idl_global_names_are_worker(names)) {
        realm_value_set(ctx, g_owner_secure_slot, JS_NewBool(ctx, owner_is_secure_context));
    } else {
        JSValue url = JS_NewString(ctx, top_level_creation_url);

        CHECK(!JS_IsException(url), "realm: the environment's top-level creation URL could not be allocated");
        realm_value_set(ctx, g_top_level_url_slot, url);
    }
    /* THE LIST IS CLOSED FROM HERE. Set before the walk rather than after it, because an install that reached
       realm_declare_intrinsic would be declaring into the very vector this loop is indexing. */
    if (!g_realm_built) g_realm_built = true;   /* the first realm's write; a frame's realm, built in a flow, reads */
    for (i = 0; i < g_n; i++)
        g_list[i](ctx);
#if APICLIENT_DEV
    /* EVERY §3.8 PROPERTY REFERENCE THE PER-REALM INTRINSIC LIST PLACED. It is asked here and not inside a
       component because the invariant is about the GLOBAL and not about one name: a component can only see the
       one it installed, and what has to be true is a statement about the whole object.
       IT IS NOT NECESSARILY THE WHOLE OF THIS REALM'S GLOBAL, and saying so is the point — for a realm whose
       global object is a WorkerGlobalScope this IS the end of its construction, and for a WINDOW realm
       core/platform.c's per-document install column runs after this returns and asks the same question again
       at the end that finishes THAT realm. See the banner above for why one function with two callers is
       routing rather than a second copy. */
    realm_assert_global_property_references(ctx);

    /* AND THE OTHER DIRECTION, FOR THE ONE REALM KIND WHOSE CONSTRUCTION ENDS HERE. The walk above is the
       PRESENT ⇒ CORRECT half; realm.h's realm_assert_interface_objects_asked is the OWED ⇒ ASKED half, which
       may be asked ONLY where no further Web IDL §3.8 placement will happen in this realm — and WHICH end that
       is is a fact about the realm KIND, which the sentence above already states: a WorkerGlobalScope realm is
       finished when this function returns, and a WINDOW realm is not, because core/platform.c's per-document
       install column runs after it and legitimately leaves interface prototype objects whose property
       reference that column has not placed yet. So the worker arm is asked HERE and the Window arm at the end
       that finishes a Window.
       IT IS ROUTING AND NOT A FALLBACK BY §C-stack's TEST: delete the Window end and this question still has to
       be asked, because the invariant is about a FINISHED global and only the realm kind decides which call
       finishes one. `names` is the local the two argument checks above already read, so nothing here re-derives
       Web IDL §3.3.8's answer a second time.
       IT REPLACES A HAND-COPIED HOST LINE THAT WAS ALREADY MISSING AT ONE OF THE SITES THAT BUILD A WORKER
       REALM, which is the measured reason it is DERIVED rather than documented. Every worker realm is built by
       this one call, and the audit was a separate line each builder had to remember: one builder carried it
       and a later one did not, so the axis read as covered while the newer site's realm was judged by nothing.
       Derive the two populations rather than trusting a count here — `git grep -n 'realm_install_intrinsics('`
       against `git grep -n 'realm_assert_interface_objects_asked('` — and note that the first is now the
       complete population for a worker realm, which is what this line buys. That is the hand-maintained
       per-realm line this file's own banner exists to abolish, arriving in an ASSERTION instead of an install.
       RETIREMENT: this record goes when the WINDOW end is stated from inside this file too — core/platform.c
       telling this file that its per-document column has finished, rather than calling the entry itself —
       because no host can then omit the audit for any realm kind and there is no hand-copied form left for a
       reader to re-derive. */
    if (idl_global_names_are_worker(names))
        realm_assert_interface_objects_asked(ctx);

    /* AND WEB IDL §3.7.3's [Unscopable] BLOCK AGAINST THE MEMBERS THIS LIST JUST INSTALLED. It belongs HERE and
       not at the owed-half entry, and the difference is a population rather than a preference: that entry
       states §3.8's condition and is reached only where no further placement will happen — the worker arm above
       and core/platform.c's document column for a Window — while this one needs §3.7.6's and §3.7.7's — every
       member is on its prototype — which is true of every realm exactly at the end of this loop, because an
       interface that carries an [Unscopable] row declares its install here and defines its members in the same
       function that tags its prototype. core/idl_args.c owns the question; what
       this line states is the ORDERING fact, which is this file's to state and not that one's. */
    idl_assert_unscopables_name_members(ctx);
#endif
}

JSValue realm_top_level_creation_url(JSContext *ctx)
{
    DCHECK(g_top_level_url_slot != JS_INVALID_CLASS_ID,
           "a realm's top-level creation URL was read in an agent where no realm has been built — the field is "
           "created WITH the realm, so a reader that gets here is standing outside every realm there is");
    /* AND THIS REALM'S ENVIRONMENT HAS ONE. HTML §10.2.6.2 Script settings for workers sets a worker
       environment's "top-level creation URL to null", so the slot is deliberately not written for such a realm
       — and it is asserted HERE rather than answered with a stand-in because every reader of this field acts
       on the address: §8.1.3.5 decides a platform surface from it, and the other two INHERIT it into a child
       navigable. A stand-in would be a plausible datum in all three. */
    DCHECK(!realm_global_is_worker(ctx),
           "HTML §8.1.3.1 Environments' top-level creation URL was read in a WORKER realm, where §10.2.6.2 "
           "Script settings for workers sets it to null. §8.1.3.5 Secure contexts asks this realm's question "
           "at its step 1.2 instead (realm_owner_is_secure_context); a reader inheriting the field into a "
           "child navigable is standing in a realm that has none, because a worker has no navigables");
    return realm_value_get(ctx, g_top_level_url_slot);   /* asserts THIS realm ran the install */
}

JSValue realm_time_origin(JSContext *ctx)
{
    DCHECK(g_time_origin_slot != JS_INVALID_CLASS_ID,
           "a realm's time origin was read in an agent where no realm has been built");
    return realm_value_get(ctx, g_time_origin_slot);   /* asserts THIS realm ran the install */
}

bool realm_global_is_worker(JSContext *ctx)
{
    return idl_global_names_are_worker(realm_global_names(ctx));
}

bool realm_global_is_worklet(JSContext *ctx)
{
    return idl_global_names_are_worklet(realm_global_names(ctx));
}

JSContext *realm_of_global(JSContext *ctx, JSValueConst global)
{
    JSContext *r = NULL;

    DCHECK(JS_IsObject(global), "the realm of a global was asked of a value that is no object");
    /* A global belongs to exactly one realm, so the first match is the answer. */
    while ((r = JS_NextRealm(JS_GetRuntime(ctx), r)) != NULL) {
        JSValue g = JS_GetGlobalObject(r);
        bool same = JS_VALUE_GET_PTR(g) == JS_VALUE_GET_PTR(global);

        JS_FreeValue(r, g);
        if (same) return r;
    }
    DCHECK(false, "the realm of a global was asked of an object that is no realm's global object");
    return NULL;
}

bool realm_owner_is_secure_context(JSContext *ctx)
{
    JSValue v;
    bool r;

    DCHECK(g_owner_secure_slot != JS_INVALID_CLASS_ID,
           "HTML §8.1.3.5 step 1.2.1's operand was read in an agent where no realm has been built — the field "
           "is created WITH the realm, so a reader that gets here is standing outside every realm there is");
    /* A WORKER REALM IS THE ONLY ONE THAT WRITES IT, so this is the same two-sided statement the URL accessor
       above makes from the other side: neither field is answered for the realm kind that does not state it. */
    DCHECK(realm_global_is_worker(ctx),
           "HTML §8.1.3.5 Secure contexts step 1.2.1's operand — the worker owner's own secure-context answer "
           "— was read in a realm whose global is not a WorkerGlobalScope. Step 1.2 is what reaches 1.2.1, and "
           "a realm that does not take that branch is answered by step 2 over its top-level creation URL");
    v = realm_value_get(ctx, g_owner_secure_slot);   /* asserts THIS realm ran the install */
    /* READ OFF THE TAG, NEVER THROUGH A COERCION — the same rule realm_global_names states just below, and for
       the identical reason: JS_ToBool's result is what would say whether the read worked, so a check that read
       it would be a check with a side effect, compiled out in release. This value is one this file wrote with
       JS_NewBool and nothing else can reach the slot. */
    DCHECK(JS_VALUE_GET_TAG(v) == JS_TAG_BOOL,
           "HTML §8.1.3.5 step 1.2.1's operand is not the boolean this file wrote there — the slot is written "
           "once, by realm_install_intrinsics, from the answer the creating agent stated");
    r = JS_VALUE_GET_BOOL(v) != 0;
    JS_FreeValue(ctx, v);
    return r;
}

static FlowCreation realm_building(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_building_world_slot);   /* asserts THIS realm ran the install */
    uint32_t f[4];
    int i;

    for (i = 0; i < 4; i++) {
        JSValue v = JS_GetPropertyUint32(ctx, rec, (uint32_t)i);

        DCHECK(JS_VALUE_GET_TAG(v) == JS_TAG_INT || JS_VALUE_GET_TAG(v) == JS_TAG_FLOAT64,
               "a realm's building-timeline record holds a field that is not the number the install wrote");
        CHECK(JS_ToUint32(ctx, &f[i], v) == 0, "realm: the building timeline's record could not be read");
        JS_FreeValue(ctx, v);
    }
    JS_FreeValue(ctx, rec);
    return (FlowCreation){ .world = { .doc = f[0], .serial = f[2], .session = f[1] }, .epoch = f[3] };
}

WorldId realm_building_world(JSContext *ctx) { return realm_building(ctx).world; }

bool realm_of_running_timeline(JSContext *ctx)
{
    return flow_running_continues(realm_building(ctx));
}

JSContext *realm_next_environment(JSContext *ctx, JSContext *prev)
{
    JSAgentRecord *agent = JS_GetRealmAgent(ctx);
    JSContext *r = prev;

    DCHECK(g_global_names_slot != JS_INVALID_CLASS_ID,
           "the environments of an agent were walked before any realm was built in it");
    while ((r = JS_NextRealm(JS_GetRuntime(ctx), r)) != NULL) {
        JSValue names;
        bool built;

        if (JS_GetRealmAgent(r) != agent) continue;
        /* The global names are the first field realm_install_intrinsics writes, so a realm holding them has an
           environment; a ShadowRealm the page made in this agent has none. */
        names = JS_GetClassProto(r, g_global_names_slot);
        built = !JS_IsNull(names);
        JS_FreeValue(r, names);
        /* HTML §8.1.7.3 Processing model's microtask checkpoint: "whose responsible event loop is this event
           loop", asked in the running timeline. A realm a sibling flow built is in the runtime but is no
           environment of this one. */
        if (built && realm_of_running_timeline(r)) return r;
    }
    return NULL;
}

unsigned realm_global_names(JSContext *ctx)
{
    JSValue v;
    int32_t names = 0;

    DCHECK(g_global_names_slot != JS_INVALID_CLASS_ID,
           "a realm's Web IDL §3.3.8 [Global] global names were read in an agent where no realm has been "
           "built — the field is created WITH the realm, so a reader that gets here is standing outside every "
           "realm there is");
    v = realm_value_get(ctx, g_global_names_slot);   /* asserts THIS realm ran the install */
    /* READ OFF THE TAG, NEVER THROUGH A COERCION. `JS_ToInt32` would have been the obvious spelling and it is
       the banned one: its result is what says whether the read worked, so the check that reads it is a check
       with a SIDE EFFECT — compiled out in release, `names` is never written, every construct whose exposure
       set is not `*` loses its global property, and a release build's whole platform surface goes with it.
       The value is one this file wrote with JS_NewInt32 and nothing else can reach the slot, so the tag is the
       invariant and reading it is not a conversion at all. */
    DCHECK(JS_VALUE_GET_TAG(v) == JS_TAG_INT,
           "a realm's Web IDL §3.3.8 [Global] global names are not the integer this file wrote there — the "
           "slot is written once, by realm_install_intrinsics, with the mask idl_global_names_of resolved");
    names = JS_VALUE_GET_INT(v);
    JS_FreeValue(ctx, v);
    return (unsigned)names;
}

void realm_intrinsics_free(void)
{
    free(g_list);
    g_list = NULL;
    g_n = g_cap = 0;
    /* AND THE AGENT MAY BE BROUGHT UP AGAIN. This is the teardown of an agent's whole declaration state, so
       the closure it recorded goes with the list it was about — a stale `true` here would refuse the next
       agent's entire declare column. */
    g_realm_built = false;
    /* The slot's VALUES are the realms' and went with them; what the agent holds is the slot id, which is a
       class id in a runtime that is going away with it. */
    g_top_level_url_slot = JS_INVALID_CLASS_ID;
    g_global_names_slot = JS_INVALID_CLASS_ID;
    g_owner_secure_slot = JS_INVALID_CLASS_ID;
    g_time_origin_slot = JS_INVALID_CLASS_ID;
    g_building_world_slot = JS_INVALID_CLASS_ID;
#if APICLIENT_DEV
    /* The censuses of realms no teardown hook released (a runtime without one) go with their agent. */
    realm_census_free_all();
#endif
}

/* A slot IS a class id whose per-context prototype slot holds something that is not a prototype. Nothing is
   ever constructed with the class — it exists for the SLOT, which is the per-realm store quickjs already keeps
   and already frees with the context. The `what` string is the class name, so a heap dump names the slot.
   AND THE ENGINE IS TOLD THAT THIS ENTRY IS A SLOT, WHICH USED TO BE A PLAIN `JS_NewClass` AND IS THE ROOT OF
   A CRASH ON EVERY REAL APPLICATION PAGE. Registering it as an ordinary class put a free-form DESCRIPTION into
   a field whose readers take it for a class BRAND, and quickjs's intrinsic namer is one of those readers: it
   walks `ctx->class_proto` for the object it was asked about, finds it in a slot, and composes
   `%<that description>.prototype%` as the object's CONSTRAINT KEY. Every part of that is wrong at once — the
   object is not a prototype, the description is not a class name, and a description carrying a `.` collides
   with the very `X.prototype` spelling the namer's separator is. Measured: 89 of the 97 names declared through
   this door carry a dot, and `CSSOM §6.6.1 CSSStyleDeclaration.prototype` aborted a real page 2 of 2 drives.
   THE FIX IS THE KIND AND NEVER THE SPELLING. Shortening these descriptions to dotless tokens would repair the
   collision and leave the wrong claim standing — the namer would go on reporting a per-realm map as some
   class's prototype — and it would be a sweep over prose that is deliberate and argued for at each site. So
   the slot says what it IS, once, at the one door that mints one, and the namer passes it over; §NO BOUNDS is
   untouched because nothing was hashed, escaped or truncated, and no name became ambiguous.
   AND THE PROTOTYPES THAT WERE DECLARED HERE HAVE A DOOR OF THEIR OWN — realm_proto_declare, below. This one
   is for a value that is NOT a prototype, which is what realm.h's title for it says and what the skip above
   costs: a slot the namer passes over answers no name, which is right for a count map and wrong for an
   interface's prototype object. Sending a prototype through this door is therefore not merely untidy, it is
   the one input that makes the skip lose something. */
JSClassID realm_value_declare(JSContext *ctx, const char *what)
{
    JSClassID id = 0;

    DCHECK(what != NULL && *what, "a per-realm value was declared with no name — a dump would not say whose");
    JS_NewClassID(JS_GetRuntime(ctx), &id);
    CHECK(JS_NewRealmValueSlotClass(JS_GetRuntime(ctx), id, what) == 0,
          "realm: a per-realm value slot could not be declared");
    return id;
}

/* AS MUCH OF AN INTERFACE IDENTIFIER AS A BRAND HAS TO SATISFY: every byte ASCII, and no `.`. Web IDL §2.1
   "Names" is where the identifier comes from and neither property is stated there — they are the two
   READERS' (JSClassDef's `class_name` contract and the intrinsic namer's separator), which is why this tests
   them rather than citing a grammar for them. It is a PREDICATE and not a repair — a name that fails it is a
   caller that reached the wrong door, and there is nothing here to clamp.
   IT IS NOT UNDER `#if APICLIENT_DEV`, WHICH IS WHERE IT WAS WRITTEN AND WHERE IT DOES NOT COMPILE. The
   reasoning that put it there is sound and is the reasoning a reader re-derives: its only caller is a DCHECK,
   the DCHECK is compiled out in release, so a pure helper left standing there is a function nothing calls.
   What that misses is check.h's own contract for the release arm — `DCHECK(cond, msg)` is
   `((void)sizeof(cond))`, TYPE-CHECKED AND NEVER EVALUATED — so the condition must still NAME something the
   compiler can type in release, and a dev-only helper makes it an implicit declaration instead. That is the
   arm's whole point: a condition that has rotted is a compile error rather than a surprise on the day
   somebody builds dev. `static inline` is what keeps the unused-in-release definition from being a warning,
   so the function is present in both regimes and called in one. */
static inline bool realm_proto_name_is_brand(const char *s)
{
    const unsigned char *p = (const unsigned char *)s;

    for (; *p; p++)
        if (*p >= 0x80 || *p == '.') return false;
    return true;
}

/* A PER-REALM INTERFACE PROTOTYPE OBJECT — see realm.h for why this is a second door rather than an argument
   to the one above, and for why the registry kind stays SLOT_REALM. The body is what realm_value_declare's
   was before the crash: an ORDINARY class, because here the entry really is one. Nothing is constructed with
   it either — an interface whose instances wear a class of their own, or SHARE one with a sibling interface,
   still needs one prototype PER REALM and this is the slot quickjs keeps for exactly that.
   THE NAME IS ASSERTED AND THE SIBLING DOOR'S IS NOT, and the difference is a measurement rather than a
   preference: 65 of that door's 97 names are non-ASCII today, so the same assert there would abort every dev
   realm at init, while every name reaching THIS door is a Web IDL identifier and ASCII by construction. So
   the contract JSClassDef states in its own words ("pure ASCII only!") is enforced where it can be met, at
   the moment it is met, rather than written down and hoped for. */
JSClassID realm_proto_declare(JSContext *ctx, const char *interface_name)
{
    JSClassID id = 0;
    JSClassDef d;

    DCHECK(interface_name != NULL && *interface_name,
           "a per-realm interface prototype was declared with no interface name — the name is the BRAND the "
           "intrinsic namer composes `%<Interface>.prototype%` out of, so an empty one names nothing");
    DCHECKF(realm_proto_name_is_brand(interface_name),
            "`%s` is not an interface identifier — a per-realm interface prototype's name is the class BRAND, "
            "so it is Web IDL §2.1 \"Names\"' identifier, ASCII and carrying no `.`. A non-ASCII "
            "byte interns as one latin-1 code point per byte and a dot collides with the very "
            "`X.prototype` spelling the intrinsic namer's separator is. A DESCRIPTION belongs in the "
            "agent_state_realm_slot row beside this call, and a per-realm value that is not a prototype "
            "belongs at realm_value_declare",
            interface_name);
    d = (JSClassDef){ interface_name };
    JS_NewClassID(JS_GetRuntime(ctx), &id);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), id, &d) == 0,
          "realm: a per-realm interface prototype slot could not be declared");
    return id;
}

/* THE SITE IS THE CALLER'S AND IT IS NOT OPTIONAL — see realm.h's macros, which supply it. A NULL is the one
   way a site could still be absent once both entries take the pair, and it is refused rather than printed as
   "(null)": a record whose address reads `(null):0` is a plausible datum in exactly the field this mechanism
   exists to make load-bearing.
   IT IS A MACRO AND NOT A HELPER, for the same reason the entries themselves are macros: a shared function
   would stamp its own line for both entries, so the one assert in this file whose whole subject is a MISSING
   address would itself name neither the read nor the write. Expanded here it names which. */
#define REALM_VALUE_SITE_PRESENT(at_file_) \
    DCHECK((at_file_) != NULL, \
           "a per-realm value was reached with no call site — realm.h's realm_value_get/realm_value_set " \
           "macros are what supply the pair at the call, and a realm.c-internal path with no caller to name " \
           "passes REALM_VALUE_SITE_INTERNAL rather than a null")

/* THE SLOT IS A MINTED CLASS ID, AND THAT IS WHAT IS ASSERTED — NOT THAT IT SITS OUTSIDE A LIST OF SENTINELS.
   Both entries USED TO READ `slot > 0`, which is a RANGE over the two pre-declaration values an `int` can
   hold — a property of the slot's C TYPE and not of the quantity. That is the wrong shape of predicate twice
   over, and the reasoning is kept because a reader who re-derives it will write the range back.
     - IT DOES NOT SURVIVE THE TYPE THE QUANTITY ACTUALLY HAS. A slot is a class id and quickjs spells one
       `typedef uint32_t JSClassID`, under which `> 0` refuses `0` and ADMITS `-1`: it arrives as 0xFFFFFFFF,
       passes, and indexes `ctx->class_proto` out of bounds — a wild read in release, where every assert
       between this line and the array is compiled out. A guard whose correctness depends on the operand
       staying signed is a guard that a signature change silently turns into a hole.
     - AND IT IS WEAKER THAN THE INVARIANT EVEN WHERE IT HOLDS. `int` is also the C type of a step id and of
       core/idl_args' method id in this engine, and every one of those is `> 0` too. The range admits an
       operand that was never a slot at all, which is exactly the confusion a range cannot see.
   WHAT REPLACES IT IS THE RUNTIME'S OWN QUESTION, asked of the runtime rather than of the bit pattern.
   JS_IsRegisteredClass is `class_id < rt->class_count && rt->class_array[class_id].class_id != 0` over a
   `JSClassID` parameter, and each conjunct earns its place here: the first is a BOUNDS PROOF for the very
   array both entries are about to index, since JS_NewClass1 grows `class_proto` and `class_count` together;
   the second refuses JS_INVALID_CLASS_ID, which quickjs defines as 0 and which nothing can register because
   JS_CLASS_OBJECT is 1 and `JS_NewClassID` treats a zero as not-yet-minted. `-1` fails the first conjunct
   under either signedness, so this one predicate was correct while the operand was still `int` and is correct
   now that it is `JSClassID` — which is why it could land BEFORE the type did. It also refuses a
   registered-looking integer that no mint ever handed out, which the range it replaced admitted.
   IT IS A MACRO FOR THE REASON `REALM_VALUE_SITE_PRESENT` IS: a shared function would stamp its own line for
   both entries, so a @WHY about a slot would name neither the read nor the write. The verb is the parameter
   because the caller's address says WHERE and only the entry says WHICH DOOR the operand came through. */
#define REALM_VALUE_SLOT_MINTED(ctx_, slot_, verb_, at_file_, at_line_) \
    DCHECKF(JS_IsRegisteredClass(JS_GetRuntime(ctx_), (slot_)), \
            "%s:%d " verb_ " a per-realm value through a slot this runtime never minted — the slot is the " \
            "class id realm_value_declare returns, so a component whose own `_init` never ran, or whose " \
            "static slot was read before that `_init` wrote it, arrives here holding its pre-declaration " \
            "value rather than a class id", \
            (at_file_), (at_line_))

void realm_value_set_at(JSContext *ctx, JSClassID slot, JSValue v, const char *at_file, int at_line)
{
    JSValue prev;

    REALM_VALUE_SITE_PRESENT(at_file);
    REALM_VALUE_SLOT_MINTED(ctx, slot, "set", at_file, at_line);
    prev = JS_GetClassProto(ctx, slot);
    DCHECKF(JS_IsNull(prev), "%s:%d set a per-realm value twice in one realm — the first is what everything "
                             "already built in this realm is holding, so this write would hand later readers "
                             "a different object than the one earlier readers are already using",
            at_file, at_line);
    JS_FreeValue(ctx, prev);
    JS_SetClassProto(ctx, slot, v);
}

JSValue realm_value_get_at(JSContext *ctx, JSClassID slot, const char *at_file, int at_line)
{
    JSValue v;

    REALM_VALUE_SITE_PRESENT(at_file);
    REALM_VALUE_SLOT_MINTED(ctx, slot, "read", at_file, at_line);
    v = JS_GetClassProto(ctx, slot);
    /* THE ADDRESS IS THE WHOLE OF THE REMEDY HERE. What went wrong is a missing SET, and the set is in some
       other component's per-realm install — so the reader's own file and line is what says which install to
       look for, and which realm kind (a worker's, a worklet's, a child navigable's) reached a component that
       only ever installs into one of them.
       TWO STATES REACH THIS ABORT AND THEY TAKE OPPOSITE WORK, SO IT NAMES BOTH AND THE DISCRIMINATOR.
       IT USED TO NAME ONLY THE SECOND — "a realm that reached here without it is one whose builder does not
       run that component" — and that clause is kept because it is the reading a reader re-derives from the
       declaration mechanism alone: every builder DOES go through realm_install_intrinsics, so the sentence
       sent its one reader hunting a second hand-picking child-realm builder for a defect that was one row's
       POSITION in core/platform.c's column. An assert that names a remedy is read once, by somebody who has
       already decided to do the work, so the wrong remedy is not doubted — it is executed. */
    DCHECKF(!JS_IsNull(v), "%s:%d read a per-realm value whose install has not run in THIS realm — this read's "
                           "own component is what names the slot, and the install that writes it is declared "
                           "through realm_declare_intrinsic. WHICH OF TWO STATES THIS IS, THE STACK SAYS. If "
                           "the read is from a per-realm INSTALL, the list is run in DECLARATION order and the "
                           "writing component's row in core/platform.c's column sits AFTER the reading one's, "
                           "so the reader runs first in every realm including the agent's own: move the "
                           "WRITER'S ROW earlier and state the constraint there — no builder is wrong, and a "
                           "component whose row cannot move asks its question from a MEMBER instead, where "
                           "every install has already run. Only if the read is from a member, a per-document "
                           "install or a host is this a realm whose builder does not run the declared list",
            at_file, at_line);
    return v;
}

void realm_awaits(JSContext *ctx, const char *path, const char *what)
{
#if APICLIENT_DEV
    const char *dot = strchr(path, '.');
    bool present;

    DCHECK(path != NULL && *path, "a producer assertion named no producer");
    if (dot == NULL) {
        present = realm_built_interface_prototype_object(ctx, path);
    } else {
        const RealmCensus *c = realm_census(ctx, false);

        DCHECK(strncmp(dot, ".prototype.", sizeof ".prototype." - 1) == 0 &&
                   strchr(dot + sizeof ".prototype." - 1, '.') == NULL,
               "a producer assertion's path is neither an interface nor `Interface.prototype.member`");
        present = c != NULL && census_has(&c->members, path, NULL);
    }
    DCHECK(!present, what);
#else
    (void)ctx;
    (void)path;
    (void)what;
#endif
}
