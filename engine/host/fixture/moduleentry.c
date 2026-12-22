#include "test_forced_rows.h"

/* The rows of the `moduleentry` document (fixture/moduleentry.h). */
static void probes_moduleentry(const char *js, Probe *tab, int *n) {
    const char *modentry_why = NULL;
    int modentry_tt = 1;
    fold_row(&modentry_tt, &modentry_why, !!strstr(js, "\"/api/modreach\""),
             "NOT REACHED: there is no /api/modreach record at all, so §8.1.4.4's MODULE entry never ran this "
             "document's module. The source carries a top-level `await`, which §16.1.6 ParseScript refuses, so "
             "a CLASSIC classification of this row fails the compile and emits nothing — read the "
             "`program-did-not-compile` step-unit row beside this one to tell that from the SCHEDULE");
    const char *modtla_why = NULL;
    int modtla_tt = 1;
    fold_row(&modtla_tt, &modtla_why, !!strstr(js, "\"/api/modreach\""),
             "NOT REACHED: there is no /api/modreach record at all, so the module body never began and the "
             "await below it was never reached. That is `module-entry`'s finding, not this row's");
    fold_row(&modtla_tt, &modtla_why, param_value_is(js, "/api/modtla", "w", "resumed"),
             "the module body BEGAN and did not come back from its top-level `await`: /api/modreach is here "
             "and /api/modtla is not. §16.2.1.6.1.3.1's async-evaluated body parks into the slot "
             "JS_ResumeParkedFlow drains at the top of the scheduler loop, so a continuation that never "
             "resumed is the park seam dropping a module's frame where it carries every other flow's — and "
             "a module whose evaluation never completes leaves its promise pending for ever");
    const char *mmetain_why = NULL;
    int mmetain_tt = 1;
    fold_row(&mmetain_tt, &mmetain_why, !!strstr(js, "\"/api/mmetain\""),
             "NOT REACHED: no /api/mmetain record, so the inline module did not run past its await");
    fold_row(&mmetain_tt, &mmetain_why,
             param_value_is(js, "/api/mmetain", "u", "miURL") && param_value_is(js, "/api/mmetain", "r", "miRES") &&
                 param_value_is(js, "/api/mmetain", "p", "miNULL"),
             "an inline module's import.meta is not `{ url: document.baseURI, resolve }` over a null prototype");
    const char *mmetaext_why = NULL;
    int mmetaext_tt = 1;
    fold_row(&mmetaext_tt, &mmetaext_why, !!strstr(js, "\"/api/mmetaext\""),
             "NOT REACHED: no /api/mmetaext record, so `/chunk/mdmeta.js` was not loaded or did not run");
    fold_row(&mmetaext_tt, &mmetaext_why,
             param_value_is(js, "/api/mmetaext", "u", "mxURL") && param_value_is(js, "/api/mmetaext", "r", "mxRES"),
             "an external module's import.meta.url is not its own address, or `resolve` did not resolve against it");
    const char *mfdtop_why = NULL;
    int mfdtop_tt = 1;
    fold_row(&mfdtop_tt, &mfdtop_why, param_value_is(js, "/api/mfdtop", "d", "ok"),
             "the module's top-level FUNCTION DECLARATION is not a function at the module body's own level. "
             "§16.2.1.7.3.1's lexical pass runs InstantiateFunctionObject and InitializeBinding for it BEFORE "
             "§16.2.1.7.3.2 ExecuteModule, so no point in this body can observe a pre-instantiation value — "
             "read the `d` param: `undefined` is the binding born VAR-shaped and read as a plausible datum, "
             "and an ABSENT record is the statement not having run at all, which this row cannot tell from a "
             "document whose tail no program reached");
    const char *mfdnest_why = NULL;
    int mfdnest_tt = 1;
    fold_row(&mfdnest_tt, &mfdnest_why, !!strstr(js, "\"/api/mfdtop\""),
             "NOT REACHED: there is no /api/mfdtop record at all, so the module statement this row is about "
             "never ran and the closure chain below it was never exercised. That is `mfd-top`'s finding, not "
             "this row's");
    fold_row(&mfdnest_tt, &mfdnest_why, param_value_is(js, "/api/mfdnest", "d", "Fok"),
             "the module's top-level FUNCTION DECLARATION resolved at the module body's own level and NOT from "
             "two FunctionExpression levels below it: /api/mfdtop carries `ok` and /api/mfdnest does not carry "
             "`Fok`. The binding is one Module Environment Record cell either way, so the two reads cannot "
             "disagree about §16.2.1.7.3.1 — what differs is the CHAIN get_closure_var builds from the use "
             "down through each nesting level, which is where a lost or mis-indexed closure variable makes a "
             "correctly-initialized cell read as `undefined` at a call the page then reports as `not a "
             "function` arbitrarily far from the module. This is the shape a real ESM chunk's `@swc/helpers` "
             "shim has, so a 0 here is a whole bundle's endpoints lost on line 1");
    const char *mh_ask_why = NULL;
    int mh_ask = 1;
    fold_row(&mh_ask, &mh_ask_why, param_value_is(js, "/api/mhask", "w", "mhASK"),
             "NOT REACHED: there is no /api/mhask record, so the statement holding the only STATIC-import graph "
             "in this fixture never ran its FIRST and unconditional emission. That is the SCHEDULE and not the "
             "module graph — every row gated on this one is unaskable until it answers");
    const char *mh_dep_why = NULL;
    int mh_dep = 1;
    fold_row(&mh_dep, &mh_dep_why, param_value_is(js, "/api/mhdep", "w", "mhDEP"),
             "the statement RAN and the STATICALLY IMPORTED dependency never evaluated: no /api/mhdep record, so "
             "ECMAScript §16.2.1.6.1.1 \"LoadRequestedModules ( [ hostDefined ] )\" either never asked the host for "
             "`./mddep.js` or asked for an address this host does not serve. TWO READINGS THIS ROW CANNOT "
             "SEPARATE, named here because no fixture edit can: the child-load phase did not descend at all, or "
             "it descended and the RELATIVE specifier resolved against something other than the referrer's own "
             "module name — js_host_resolve_imported_module states that "
             "`the module name is also its resolution base for nested imports`, backticked because it is this "
             "tree's own prose and a quoted run would be compared against the nearest cited standard. "
             "READ `mod-const` BESIDE THIS ROW: it loads a one-node module dynamically "
             "through the same serve path and the same park kind, so its 1 excludes both of those and leaves "
             "the static descent, while its 0 means this row is not about the graph at all. READ `mh-nofail` "
             "TOO: a 0 there says the load REJECTED and names the reason, where a 1 says it never settled");
    const char *mh_host_why = NULL;
    int mh_host = 1;
    fold_row(&mh_host, &mh_host_why, param_value_is(js, "/api/mhhost", "w", "mhHOST"),
             "the dependency evaluated and the IMPORTER did not: no /api/mhhost record. ECMAScript §16.2.1.6.1.3.1 "
             "\"InnerModuleEvaluation ( module, stack, index )\" evaluates a module's dependencies before the "
             "module itself, so a child that ran with no parent behind it is a walk that stopped between them — "
             "which is a LINK failure rather than a load one, since ECMAScript §16.2.1.6.1.2 \"Link ( )\" runs in "
             "between and ECMAScript §16.2.1.7.3.1 \"InitializeEnvironment ( )\" throws a SyntaxError for an "
             "export it cannot resolve");
    const char *mh_bind_why = NULL;
    int mh_bind = 1;
    fold_row(&mh_bind, &mh_bind_why, param_value_is(js, "/api/mhbind", "w", "mhBIND"),
             "the importer's body ran and could not read the NAMED imported binding: ECMAScript §16.2.1.7.2.2 "
             "\"ResolveExport ( exportName [ , resolveSet ] )\" is the arm that answers it — \"ResolveExport "
             "attempts to resolve an imported binding to the actual defining module and local binding name\" — "
             "and ECMAScript §16.2.1.7.3.1 \"InitializeEnvironment ( )\" is what puts the resulting "
             "cell in the importing module's environment. `mhWRONG` is that cell holding something other "
             "than the dependency's own "
             "value, which is a resolution that answered the wrong module or the wrong name; the token ABSENT "
             "with `mhHOST` present is the read having THROWN, which is the real bundle's "
             "`<name> is not initialized` on an imported binding rather than on a local one");
    const char *mh_default_why = NULL;
    int mh_default = 1;
    fold_row(&mh_default, &mh_default_why, param_value_is(js, "/api/mhdefault", "w", "mhDEF"),
             "the importer's body ran and the STATIC DEFAULT import read back no usable value: `mhNODEF` is the "
             "ESM-interop read a real bundle also fails. It is a DIFFERENT cell from the one `mod-default` "
             "reads — that row reads `default` off a namespace OBJECT, which ECMAScript §16.2.1.13 "
             "\"GetModuleNamespace ( module )\" mints, and this one reads an imported BINDING resolved at link "
             "time — so the two reading differently localises the defect to whichever of the two mints the cell. "
             "The token ABSENT with `mh-bind` answered is the read having THROWN");
    const char *mh_nofail_why = NULL;
    int mh_nofail = 1;
    fold_row(&mh_nofail, &mh_nofail_why, !strstr(js, "\"/api/mhfail\""),
             "the graph load REJECTED: /api/mhfail is in this document, so `await import('/chunk/mdhost.js')` "
             "threw and its `w` carries the error NAME. A `TypeError` is HTML §8.1.6.7.3 "
             "HostLoadImportedModule's onSingleFetchComplete refusing a reply — which for a `text/javascript` "
             "body means the child's address was never served rather than that its type was wrong — and a "
             "`SyntaxError` is ECMAScript §16.2.1.7.3.1 \"InitializeEnvironment ( )\" having failed to "
             "resolve an export, "
             "which is a LINK failure and the one state that reaches this row with `mh-dep` answered");
    const Probe rows[] = {
        { "module-entry", modentry_tt, "/api/modreach", SESS_EXPLORE, modentry_why },
        { "module-tla", modtla_tt, "/api/modtla", SESS_EXPLORE, modtla_why },
        { "module-meta-inline", mmetain_tt, "/api/mmetain", SESS_EXPLORE, mmetain_why },
        { "module-meta-external", mmetaext_tt, "/chunk/mdmeta.js", SESS_EXPLORE, mmetaext_why },
        { "mfd-top", mfdtop_tt, "/api/mfdtop", SESS_EXPLORE, mfdtop_why },
        { "mfd-nest", mfdnest_tt, "/api/mfdnest", SESS_EXPLORE, mfdnest_why },
        { "mh-ask", mh_ask, "/api/mhask", SESS_EXPLORE, mh_ask_why },
        { "mh-dep", mh_dep, "/chunk/mdhost.js", SESS_EXPLORE, mh_dep_why, .gate = "mh-ask" },
        { "mh-host", mh_host, "/chunk/mdhost.js", SESS_EXPLORE, mh_host_why, .gate = "mh-dep" },
        { "mh-bind", mh_bind, "/chunk/mdhost.js", SESS_EXPLORE, mh_bind_why, .gate = "mh-host" },
        { "mh-default", mh_default, "/chunk/mdhost.js", SESS_EXPLORE, mh_default_why, .gate = "mh-host" },
        { "mh-nofail", mh_nofail, "/api/mhfail", SESS_EXPLORE, mh_nofail_why, .reach = "mh-ask" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_moduleentry);
