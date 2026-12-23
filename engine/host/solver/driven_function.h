/* The functions a drive called: the name and the place of each body the page defines and never called, so a record
   whose value rests on an argument this engine supplied (`{orphan<hash>.arg0}`, engine.c's engine_orphan_call) can be
   read as an argument of that function. */
#ifndef ENGINE_HOST_SOLVER_DRIVEN_FUNCTION_H
#define ENGINE_HOST_SOLVER_DRIVEN_FUNCTION_H
#include <stdint.h>

#include "core/json_buf.h"
#include "quickjs.h"

/* `fn`, driven under the name `hash`, stated once a session. */
void driven_function_note(JSContext *ctx, JSValueConst fn, uint64_t hash);
/* The noted functions the `n` compositions of `records` name, as a JSON array in the order first named:
   `{"orphan":"<hash>","name":string|null,"parameters":[string|null],"script":string,"line":n,"column":n}`, the place
   counted as Error.prototype.stack counts it. A record a store brought back can name one this session never drove,
   which has no row. Answers 0 where the buffer was refused. */
int driven_functions_json(JsonBuf *b, const JsonBuf *const *records, int n);
/* Drops every note, at the session's end. */
void driven_functions_release(void);

#endif
