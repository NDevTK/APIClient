/* HTML §8.4 Dynamic markup insertion — `document.write()`, `document.writeln()`, `document.open()` and
 * `document.close()`.
 *
 * §8.4.3's steps decide what is written and announce it to the @S markup sink (solver/solve.h's
 * solve_html_sink, the seam innerHTML and insertAdjacentHTML take) before step 9, since the remaining steps are
 * questions about parser state rather than the value. Steps 9-11 are asked of the Document's parser record
 * (core/html/document_open.h): with the insertion point undefined the write runs §8.4.1's document open steps,
 * and otherwise it inserts at the insertion point and has the parser process up to it. A written `script` runs as
 * §13.2.6.4.8 'The "text" insertion mode' runs it: an inline one nested in the write, and a parsing-blocking one,
 * made at a nonzero script nesting level, by the outer parser after the writing script returns. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_DOCUMENT_WRITE_H
#define ENGINE_HOST_BROWSER_CORE_HTML_DOCUMENT_WRITE_H

#include "quickjs.h"

/* The AGENT's half: the three members' declarations — `write` and `writeln` are `(TrustedHTML or DOMString)...
   text`, so the declaration is what performs Web IDL's variadic DOMString conversion (and runs the page's own
   `toString` on a request, suspending, rather than from inside the algorithm). Declared once per agent,
   beside document_domain_init. */
void document_write_init(JSContext *ctx);
/* The REALM's half: `write`, `writeln` and `close` on Document.prototype. */
void document_write_install(JSContext *ctx, JSValueConst proto);
/* Reached from document_agent_free — declared by document_init, so released by its declarer. It takes the
   RUNTIME because §8.4.1's script-created-parser key (core/html/document_open.h), minted by the init above, is
   a Symbol that outlives every realm. */
void document_write_free(JSRuntime *rt);

#endif
