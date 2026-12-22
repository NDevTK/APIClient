/* A request body read back from its text as the structure the page composed it from (solver/body_node.h), over the
   pieces of the text: the page's own bytes, and each unknown the page put into it, which stands whole where
   JSON.stringify serialized it (ECMA-262 §25.5.4), a URLSearchParams listed it or a concatenation placed it. `text` is a
   String or an unknown; an answer is the caller's.
   Named residual. Not covered: a text read to its end inside the call, while the sending flow runs. Next diff builds: the
   read as a resting stage of the request's record. Its absence shows as a step overrunning the slice at a request whose
   body is more than a quantum long. */
#ifndef ENGINE_HOST_SOLVER_BODY_TEXT_H
#define ENGINE_HOST_SOLVER_BODY_TEXT_H

#include "quickjs.h"
#include "solver/body_node.h"

/* ECMA-404's grammar, every String, Number and literal decoded by the runtime's own JSON.parse. NULL where the text is
   not one JSON value whose structure is the page's: an unknown alone, or one standing where the grammar has punctuation. */
BodyNode *body_text_json(JSContext *ctx, JSValueConst text);
/* URL §5.1's application/x-www-form-urlencoded list, NULL for an empty one. */
BodyNode *body_text_form(JSContext *ctx, JSValueConst text);

#endif
