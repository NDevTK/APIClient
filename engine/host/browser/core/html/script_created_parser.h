/* The task in which a script-created parser (HTML §8.4.1 step 16) waits: for a pending parsing-blocking script a
   §8.4.3 write at script nesting level 0 made, and for a style sheet that holds the parser.

   HTML §13.2.6.4.8 'The "text" insertion mode' has the write itself execute that script, spinning the event loop
   inside it. Chrome 159.0.8154.112 returns from the write at once: the script runs in a later task, a write
   meanwhile only inserts its characters, and a close() leaves the readiness "loading" until the parser has reached
   the end of its input. This is that behaviour: the parser is paused, and its task waits as a load's parser does
   (script_blocking_style_sheet.h), executes the script, reads on, and ends the stream if it was closed. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_SCRIPT_CREATED_PARSER_H
#define ENGINE_HOST_BROWSER_CORE_HTML_SCRIPT_CREATED_PARSER_H

#include "quickjs.h"

/* Pauses the parser whose record this flow holds on the Document `doc_obj` wraps (core/html/document_open.h), at
   nesting level 0, and queues its task. The pending script, if any, is on the record. */
void script_created_parser_pause(JSContext *ctx, JSValueConst doc_obj);

void script_created_parser_init(JSContext *ctx);   /* the task's machine, once per agent */
void script_created_parser_free(void);

#endif
