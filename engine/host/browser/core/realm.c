/* Per-realm state: the list of installs every realm runs, the fields of its environment, and the slots both
   keep values in. See realm.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/concolic.h"
#include "solver/flow.h"
#include "core/timing/event_loop.h"
#if APICLIENT_DEV
/* The generated table of the identifiers Web IDL §3.8 defines on a global, for the dev-build walks below. */
#include "idl_exposure.h"
#include "solver/static_guard.h"
#endif

static RealmIntrinsic *g_list;
static int g_n, g_cap;
/* Whether a realm has run the list, which closes it. Declared in release too, where a DCHECK still compiles its
   condition. */
static bool g_realm_built;

void realm_declare_intrinsic(RealmIntrinsic install)
{
    int i;

    DCHECK(install != NULL, "a component declared a per-realm intrinsic with no install to run");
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

/* The fields of a realm's environment, each a per-realm value written once by realm_install_intrinsics. The
   slot ids are the agent's, declared at its first realm. This one is HTML §8.1.3.1's top-level creation URL,
   which no worker realm has. */
static JSClassID g_top_level_url_slot;

/* The [Global] interfaces the realm's global implements (Web IDL §3.3.8), as the mask of idl_global_names_of.
   §3.3.7's [Exposed] test reads it while the installs run. */
static JSClassID g_global_names_slot;
/* High Resolution Time §4's time origin, as the realm's creator stated it. */
static JSClassID g_time_origin_slot;
static JSClassID g_held_values_slot;
/* The flow that built the realm, as [doc, session, serial, epoch] of its FlowCreation, or zeros outside every
   flow. The realm exists only in that flow and its descendants, but the runtime holds it for all, since a delta
   does not capture it. */
static JSClassID g_building_world_slot;

/* Whether the worker's owner is a secure context (HTML §8.1.3.5 step 1.2.1). Written for a worker realm only. */
static JSClassID g_owner_secure_slot;

#if APICLIENT_DEV
static int idl_exposure_row_name_cmp(const void *key, const void *row)
{
    return strcmp((const char *)key, ((const IdlExposureRow *)row)->name);
}

static int idl_name_ptr_cmp(const void *key, const void *el)
{
    return strcmp((const char *)key, *(const char *const *)el);
}

/* Every own property of a finished global, against Web IDL. It finds an install that did not go through
   core/idl_args.c's doors, which an assert inside a door cannot. The message names the identifier, which finds
   the install.

   IDL_EXPOSURE has a row for each interface object, namespace object and legacy alias §3.8 defines on a global.
   A name with a row must not be enumerable, as §3.8 defines it, and must be exposed in this realm. A name with
   none is a member of the global's interface, an ECMAScript global or a name a host added. Such a member must
   be exposed too, and must be one that some [Global] interface declares; the other two are in none of the
   generated tables, so every test passes them.

   core/platform.c calls it again once a window's per-document installs have run, which is where a window's
   global is finished. */

/* Named residual. Not covered: that no script has run in the realm. A page can add any property to its global,
   so a call after that would let it abort the engine. Next diff builds: a per-realm fact set where a realm runs
   its first script, asserted here. Absence shows as: an abort over an identifier that no component installs. */
void realm_assert_global_property_references(JSContext *ctx)
{
    JSPropertyEnum *tab = NULL;
    uint32_t n = 0, i;
    JSValue global = JS_GetGlobalObject(ctx);
    int ok = JS_GetOwnPropertyNames(ctx, &tab, &n, global, JS_GPN_STRING_MASK | JS_GPN_SET_ENUM);

    DCHECK(ok == 0, "the realm's global could not be enumerated to check Web IDL §3.8's descriptor");
    for (i = 0; i < n; i++) {
        const char *name = JS_AtomToCString(ctx, tab[i].atom);
        const IdlExposureRow *row;

        /* A name passed over in silence would leave the walk claiming what it did not check. */
        DCHECK(name != NULL,
               "a property name of the realm's global could not be materialized as a string, so Web IDL §3.8's "
               "descriptor could not be asked of it — the only way this fails is allocation");
        row = bsearch(name, IDL_EXPOSURE, sizeof IDL_EXPOSURE / sizeof IDL_EXPOSURE[0],
                      sizeof IDL_EXPOSURE[0], idl_exposure_row_name_cmp);
        if (row == NULL) {
            /* §3.8 puts on a global only the members of its own interface; one that no [Global] interface
               declares belongs on a prototype. */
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

            /* §3.3.7 for a member. A refused member is not installed and so not seen here; this finds one that
               nothing asked about.

               Named residual. Not covered: a member that another [Global] interface declares and this realm's
               does not. It is exposed and so passes, though §3.8 defines only the global's own interface. Next
               diff builds: the union of all [Global] interfaces' members from engine/idlgen.mjs, as the filter
               for a test against this realm's IDL_GLOBALS row. Absence shows as: an own property descriptor on
               the global for a member that a browser finds on its prototype chain. */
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
        /* The descriptor can be right and the door still have been bypassed. */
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

/* The census behind realm_assert_interface_objects_asked: which interfaces a realm built a prototype for, and
   which it was asked to define on its global. realm.h says why both are recorded.

   It is C memory keyed by the realm's serial, because it exists in dev builds only: heap it allocated would
   change what the collector does and so the schedule. A prototype is recorded by address and not referenced,
   for the same reason; the address is compared, and followed only through a class slot that holds it. */
typedef struct RealmCensusSet {
    char **key;     /* open addressing over `cap` slots, a power of two; NULL is an empty slot */
    uintptr_t *id;  /* the prototype's address in `tagged`, 0 in the others */
    uint32_t cap, n;
} RealmCensusSet;

typedef struct RealmCensus {
    uint64_t serial;
    RealmCensusSet tagged;    /* interfaces with a prototype in this realm */
    RealmCensusSet asked;     /* identifiers some component asked to define on the global */
    RealmCensusSet members;   /* `Iface.prototype.member`, for the members installed */
} RealmCensus;

/* The live realms' records. A realm's goes at its teardown (realm_census_release) or with the agent. */
STATIC_INSTRUMENT static RealmCensus *g_census;
STATIC_INSTRUMENT static int g_census_n, g_census_cap;

static uint32_t census_hash(const char *k)
{
    uint32_t h = 2166136261u;   /* FNV-1a */

    for (; *k; k++) h = (h ^ (uint8_t)*k) * 16777619u;
    return h;
}

/* The slot that holds `k`, or the empty one it would go in. */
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

/* Records `k` (copied) with `id`, which replaces an earlier one. */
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

/* This realm's record. Without `create`, NULL for a realm that has none. */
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
    if (tag == NULL) return;   /* a global, an instance or a namespace */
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

    /* An empty census would make the walk below pass for everything. */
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
        /* Nothing is defined on a global for this identifier. */
        if (row == NULL) continue;
        /* Nor for an interface that is not exposed in this realm. */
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
    /* Before any install, since a member body reads the surrounding agent. */
    JS_SetRealmAgent(ctx, agent);
    /* Before any install, since some mint their values once for the realm's life: one minted before the host
       declares would decide each branch over it and never fork. */
    DCHECK(concolic_source_overlay_declared(),
           "a realm's intrinsics were built before this host declared whether it EXPLORES — a per-realm member "
           "minted through concolic_source_wrap freezes the answer standing at this instant, so every gate a "
           "page writes over one of them would decide instead of forking, for this realm's whole life. Declare "
           "first: concolic_install_source_overlay for a solver host, concolic_declare_browser_only for a "
           "conformance one, both before platform_agent_init");
    names = idl_global_names_of(global_interface);
    /* HTML §8.1.2.1: only an agent of a dedicated or shared worker can block. */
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
        /* HTML §10.2.6.2 makes it null for a worker. */
        DCHECK(top_level_creation_url == NULL,
               "a WORKER realm was built WITH a top-level creation URL — HTML §10.2.6.2 Script settings for "
               "workers sets a worker environment's \"creation URL to worker global scope's url, top-level "
               "creation URL to null\", and §8.1.3.5 Secure contexts step 1.2 answers for a WorkerGlobalScope "
               "and returns before step 2 would read one. Pass NULL and the owner's answer");
    } else {
        DCHECK(top_level_creation_url != NULL && *top_level_creation_url,
               "a realm was built with no TOP-LEVEL CREATION URL — HTML §8.1.3.5 reads it to decide whether "
               "this environment is a SECURE CONTEXT, and Web IDL §3.3.13's members are installed or absent by "
               "that answer, so a realm without it is a realm whose platform surface is undecided");
        /* A window has no owner set (§8.1.3.5 step 1.2.1). */
        DCHECK(!owner_is_secure_context,
               "a non-worker realm was built stating an OWNER's secure-context answer — HTML §8.1.3.5 Secure "
               "contexts step 1.2.1 reads that from a WorkerGlobalScope's §10.2.1.1 owner set, and a Window "
               "environment has no owner set for the value to be about. A Window realm passes false");
    }
    /* It decides what the installs below may define on this global. */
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
    if (g_held_values_slot == JS_INVALID_CLASS_ID)
        g_held_values_slot = realm_value_declare(ctx, "Web IDL §3.7.6 the values this global's attributes hold");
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
    {
        JSValue held = JS_NewObjectProto(ctx, JS_NULL);

        CHECK(!JS_IsException(held), "realm: the record of its attributes' held values could not be allocated");
        realm_value_set(ctx, g_held_values_slot, held);
    }
    if (JS_IsUndefined(time_origin)) {
        /* The environment is created by this build, so the agent's clock answers. */
        realm_value_set(ctx, g_time_origin_slot, event_loop_now(ctx));
    } else {
        /* A creation moment is read from the clock, so the clock has reached it. event_loop_before_decided
           never forks. */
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
    /* The names first, since what follows reads them. */
    realm_value_set(ctx, g_global_names_slot, JS_NewInt32(ctx, (int32_t)names));
    if (idl_global_names_are_worker(names)) {
        realm_value_set(ctx, g_owner_secure_slot, JS_NewBool(ctx, owner_is_secure_context));
    } else {
        JSValue url = JS_NewString(ctx, top_level_creation_url);

        CHECK(!JS_IsException(url), "realm: the environment's top-level creation URL could not be allocated");
        realm_value_set(ctx, g_top_level_url_slot, url);
    }
    /* Closed before the walk: a declaration from inside an install would change the list being walked. */
    if (!g_realm_built) g_realm_built = true;   /* a later realm can be built inside a flow, which only reads it */
    for (i = 0; i < g_n; i++)
        g_list[i](ctx);
#if APICLIENT_DEV
    /* The whole of a worker's global, and a window's before its per-document installs. */
    realm_assert_global_property_references(ctx);

    /* That every interface with a prototype was also asked for on the global. A worker realm is finished here;
       core/platform.c asks it of a window after its per-document installs. */
    if (idl_global_names_are_worker(names))
        realm_assert_interface_objects_asked(ctx);

    /* Every member is on its prototype now, so an [Unscopable] name with no member is a defect. */
    idl_assert_unscopables_name_members(ctx);
#endif
}

JSValue realm_top_level_creation_url(JSContext *ctx)
{
    DCHECK(g_top_level_url_slot != JS_INVALID_CLASS_ID,
           "a realm's top-level creation URL was read in an agent where no realm has been built — the field is "
           "created WITH the realm, so a reader that gets here is standing outside every realm there is");
    /* A worker has none, and every reader acts on the address. */
    DCHECK(!realm_global_is_worker(ctx),
           "HTML §8.1.3.1 Environments' top-level creation URL was read in a WORKER realm, where §10.2.6.2 "
           "Script settings for workers sets it to null. §8.1.3.5 Secure contexts asks this realm's question "
           "at its step 1.2 instead (realm_owner_is_secure_context); a reader inheriting the field into a "
           "child navigable is standing in a realm that has none, because a worker has no navigables");
    return realm_value_get(ctx, g_top_level_url_slot);   /* asserts that this realm ran the install */
}

JSValue realm_time_origin(JSContext *ctx)
{
    DCHECK(g_time_origin_slot != JS_INVALID_CLASS_ID,
           "a realm's time origin was read in an agent where no realm has been built");
    return realm_value_get(ctx, g_time_origin_slot);   /* asserts that this realm ran the install */
}

bool realm_global_is_worker(JSContext *ctx)
{
    return idl_global_names_are_worker(realm_global_names(ctx));
}

bool realm_global_is_worklet(JSContext *ctx)
{
    return idl_global_names_are_worklet(realm_global_names(ctx));
}

void realm_hold_value(JSContext *ctx, const char *name, JSValueConst value)
{
    JSValue held = realm_value_get(ctx, g_held_values_slot);

    CHECK(JS_DefinePropertyValueStr(ctx, held, name, JS_DupValue(ctx, value), JS_PROP_C_W_E) >= 0,
          "realm: an attribute's held value could not be recorded");
    JS_FreeValue(ctx, held);
}

JSValue realm_held_value(JSContext *ctx, const char *name)
{
    JSValue held = realm_value_get(ctx, g_held_values_slot), v = JS_GetPropertyStr(ctx, held, name);

    JS_FreeValue(ctx, held);
    DCHECKF(!JS_IsUndefined(v), "a Window's realm holds no value for `%s`, whose attribute its install mints", name);
    return v;
}

JSContext *realm_of_global(JSContext *ctx, JSValueConst global)
{
    JSContext *r = NULL;

    DCHECK(JS_IsObject(global), "the realm of a global was asked of a value that is no object");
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
    DCHECK(realm_global_is_worker(ctx),
           "HTML §8.1.3.5 Secure contexts step 1.2.1's operand — the worker owner's own secure-context answer "
           "— was read in a realm whose global is not a WorkerGlobalScope. Step 1.2 is what reaches 1.2.1, and "
           "a realm that does not take that branch is answered by step 2 over its top-level creation URL");
    v = realm_value_get(ctx, g_owner_secure_slot);   /* asserts that this realm ran the install */
    /* Read off the tag: a check on a coercion's result would be a side effect that release drops. */
    DCHECK(JS_VALUE_GET_TAG(v) == JS_TAG_BOOL,
           "HTML §8.1.3.5 step 1.2.1's operand is not the boolean this file wrote there — the slot is written "
           "once, by realm_install_intrinsics, from the answer the creating agent stated");
    r = JS_VALUE_GET_BOOL(v) != 0;
    JS_FreeValue(ctx, v);
    return r;
}

static FlowCreation realm_building(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_building_world_slot);   /* asserts that this realm ran the install */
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
        /* A ShadowRealm the page made has no names, and no environment. */
        names = JS_GetClassProto(r, g_global_names_slot);
        built = !JS_IsNull(names);
        JS_FreeValue(r, names);
        /* A realm that a sibling flow built is no environment of the running timeline. */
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
    v = realm_value_get(ctx, g_global_names_slot);   /* asserts that this realm ran the install */
    /* Read off the tag: a check on a coercion's result would be a side effect that release drops. */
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
    /* Another agent may follow and declare its own list. */
    g_realm_built = false;
    g_top_level_url_slot = JS_INVALID_CLASS_ID;
    g_global_names_slot = JS_INVALID_CLASS_ID;
    g_owner_secure_slot = JS_INVALID_CLASS_ID;
    g_time_origin_slot = JS_INVALID_CLASS_ID;
    g_held_values_slot = JS_INVALID_CLASS_ID;
    g_building_world_slot = JS_INVALID_CLASS_ID;
#if APICLIENT_DEV
    /* Records of realms that no teardown hook released. */
    realm_census_free_all();
#endif
}

/* A per-realm value's slot: a class id whose per-context prototype slot holds the value, which goes with the
   context. No object has the class. It is registered as a slot and not as a class, so that quickjs's intrinsic
   namer passes it over: `what` is a description and not a brand. A prototype is declared with
   realm_proto_declare, so that it is named. */
JSClassID realm_value_declare(JSContext *ctx, const char *what)
{
    JSClassID id = 0;

    DCHECK(what != NULL && *what, "a per-realm value was declared with no name — a dump would not say whose");
    JS_NewClassID(JS_GetRuntime(ctx), &id);
    CHECK(JS_NewRealmValueSlotClass(JS_GetRuntime(ctx), id, what) == 0,
          "realm: a per-realm value slot could not be declared");
    return id;
}

/* Whether `s` can be a class brand: ASCII, as JSClassDef asks, and with no dot, which the intrinsic namer
   separates with. Compiled in release too, where a DCHECK still compiles its condition. */
static inline bool realm_proto_name_is_brand(const char *s)
{
    const unsigned char *p = (const unsigned char *)s;

    for (; *p; p++)
        if (*p >= 0x80 || *p == '.') return false;
    return true;
}

/* A per-realm interface prototype's slot. An ordinary class, so that the intrinsic namer names the prototype by
   it; the interface's instances may have another class. */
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

/* A macro, so that the abort names the entry. realm.h's macros supply the caller's file and line. */
#define REALM_VALUE_SITE_PRESENT(at_file_) \
    DCHECK((at_file_) != NULL, \
           "a per-realm value was reached with no call site — realm.h's realm_value_get/realm_value_set " \
           "macros are what supply the pair at the call, and a realm.c-internal path with no caller to name " \
           "passes REALM_VALUE_SITE_INTERNAL rather than a null")

/* Asks the runtime rather than comparing with a sentinel: it also proves the bounds of the array the entry
   indexes. A macro, so that the abort names the entry. */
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
    /* The caller's address finds the component whose install is missing. */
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
