#ifndef APICLIENT_SOLVER_NAMED_CALLBACK_H
#define APICLIENT_SOLVER_NAMED_CALLBACK_H
#include <stdbool.h>
#include "quickjs.h"

/* Whether `fn` is the function a value of the script address `url`'s query names in `ctx`'s global object: by name, or by
   a path of names (`a.b.c`) through own data properties. A script requested as `?callback=f` whose code is `f({…})` is a
   reply of data, which a page reads where it may not fetch, and is no file. A pure read: no page code runs.
   Two scripts of 489 kept runs' results (2026-12-22) have such an address: twitch.tv's flag configuration, which the page
   takes with `window.__setEppoConfig`, and diagrams.net's Google API loader, a library told whom to call when it is
   ready, which is why the caller asks this only of a call the script's own top-level code makes with a value.
   Named residual. Not covered: a callback a `let` or `const` binds, or one reached through an accessor, a prototype or an
   index. Next diff builds: the name resolved as the call resolved it, by the binding its OP_get_var read. Absence shows
   as: a script of the Files section whose text begins with a call of a name its own address holds. */
bool named_callback_is(JSContext *ctx, const char *url, JSValueConst fn);

#endif
