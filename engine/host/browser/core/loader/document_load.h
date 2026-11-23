/* HTML §7.4.5 "Populating a session history entry"'s LOAD A DOCUMENT — the routing of a response onto the
   §7.5 subsection that loads it. See document_load.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_LOADER_DOCUMENT_LOAD_H
#define ENGINE_HOST_BROWSER_CORE_LOADER_DOCUMENT_LOAD_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/html/html.h>

#include "core/mime/mime_type.h"
#include "core/loader/document_load_type.h"   /* DocumentLoadType — which §7.5 arm a load runs */
#include "solver/dom_cow.h"   /* DomParseRootKind — whose tree a parse builds, declared by whoever opens it */
#include "core/html/html_parse.h"   /* HtmlScriptingMode — HTML §13.2.4.5's flag, stated by whoever opens the parse */
#include "quickjs.h"
#include "quickjs-step.h"   /* JSStepTreeOps — a load is a structure its driver's fork copies */

/* §7.4.5's load-a-document, from the computed type through to a parsed Document: the ONE route from a
   RESPONSE to a parser in this engine.
 *
 * `type` is §7.4.5's "the computed type of navigationParams's response" — MIME Sniffing §7 "Determining the
 * computed MIME type of a resource"'s answer, which core/loader/document_load_type.h's
 * `document_load_computed_type` produces out of the response's header list and its bytes. `document` is a
 * Document the caller created and has not parsed into; `text` is the characters that response decoded to and
 * `size` may be zero; `root_kind` is core/html/html_parse.h's.
 *
 * `encoding` IS THE OTHER HALF OF WHAT THESE BYTES ARE, AND IT IS A PARAMETER SO THAT IT CANNOT BE SKIPPED
 * SILENTLY. It is the id HTML §13.2.3.2 "Determining the character encoding" answered for this response, and
 * `text` must be what core/loader/document_load_decode.h's decode of these same bytes under it produced.
 * §13.2.3.1 "Parsing with a known character encoding" is the sentence that makes it load-bearing: "When the
 * HTML parser is to operate on an input byte stream that has a known definite encoding, then the character
 * encoding is that encoding and the confidence is certain" — so every §7.5 arm below is operating on a KNOWN
 * encoding whether or not anybody determined one, and an entry that determined none was asserting UTF-8 by
 * omission. Two of the three entries did exactly that, and the result was a real tree with U+FFFD wherever the
 * response had a byte above 0x7F, and a `document.characterSet` of UTF-8 — no crash and nothing to read.
 *
 * IT IS ASKED HERE AND NOT AT THE THREE §7.5 LOADERS, and the line is not a compromise: the encoding is a fact
 * about a RESPONSE, and this router is the only thing in the engine that is ever handed one. Each §7.5 arm is
 * handed CHARACTERS and has no response left to ask about, which is why the assert those arms carry is the
 * one they CAN make — that the type they were given is the arm they serve.
 *
 * A RESPONSE IS WHAT THIS TAKES, WHICH IS WHY §7.4's INITIAL `about:blank` DOES NOT COME THROUGH IT. That
 * Document has no response, so there is no type to compute and nothing to dispatch on: it is an HTML document
 * by §7.4 and its caller parses its skeleton directly. Every OTHER document built out of bytes this engine
 * fetched belongs here, and the reason is CLAUDE.md §Browser half's: a question some entries ask and others do
 * not is one missing capability wearing two names. Three entries build a Document out of a response in this
 * engine — a child navigable's, the WPT runner's top-level document, and the production ABI's — and each of
 * them used to hold its own copy of the dispatch and its own crash. Three copies of a rule are three rules.
 *
 * `scripting` is core/html/html_parse.h's HTML §13.2.4.5 flag, carried through unread: every response this
 * dispatches on belongs to a Document whose browsing context the CALLER knows and this component does not.
 *
 * A CALLER THAT IGNORES THE RETURN VALUE HAS REINSTATED THE SILENT WRONG TREE THIS COMPONENT EXISTS TO ABOLISH
 * — the release half of the unbuilt-arm crash is the status, and it only stops a response reaching the wrong
 * parser if somebody reads it. All three entries CHECK it. */

/* ---- THE LOAD AS A PULL, WHICH IS THE SHAPE §7.5 ITSELF DESCRIBES ------------------------------------------
 *
 * WHAT THIS IS FOR. A document parse is O(document) and not O(1), which is exactly the criterion the engine's
 * step machinery already uses to decide what may run inside one opcode: CLAUDE.md §C-stack states it as
 * "running no user code is not what makes a C span safe to leave un-parkable; being O(1) is". Every §7.5
 * subsection was reached through a single call that opened a parser, consumed the whole response and closed
 * it, so a page-sized document could not be preempted by a higher-value flow, could not give the thread back
 * for a cooperative quantum, and could not be parked to the IDB cold tier half-parsed. That is the
 * drive-to-completion CLAUDE.md §scheduler forbids at ANY depth.
 *
 * AND THE STANDARD AGREES, WHICH IS WHY THIS IS NOT AN ENGINE-SHAPED WRAPPER AROUND A SPEC-SHAPED CALL. §7.5.2
 * "Loading HTML documents" and §7.5.4 "Loading text documents" both say a TASK PER ARRIVAL of bytes fills the
 * parser's input byte stream, followed by a task for the implied EOF character; §7.5.3 "Loading XML documents"
 * reaches a parser this engine already built as a one-construct-per-call walk (core/xml/xml_tree.h). The
 * completing call was the approximation; the pull is the algorithm.
 *
 * THE DRIVER IS THE CALLER'S AND THERE IS NO SECOND SCHEDULER HERE. This component holds no loop, no queue and
 * no notion of when to yield — it holds a POSITION, and answers the one question a driver's loop asks. A driver
 * that is a flow steps it and returns to the one WFQ; a driver that is not steps it to the end. Which of those
 * a caller is, is a fact about the caller.
 *
 * EVERY STEP IS ONE REST UNIT, AND WHAT A REST UNIT IS, IS THE SCHEDULER'S TO SAY. The items are the
 * substrate's — bytes into the parser's input byte stream for §7.5.2 and §7.5.4, constructs of XML §2.1
 * "Well-Formed XML Documents"' [1] `document` for §7.5.3, and for §7.5.3 also the children of the partial tree
 * a failed parse left — but HOW MANY of them one step performs is solver/rest_unit.h's answer and not any
 * loader's. HTML §14.2 "Parsing XML documents"' preparation of a `script` element at its end tag is NOT such
 * an item: the standard puts a microtask checkpoint in front of it, so the step it takes is one the ORDER
 * demands rather than one a granularity may batch.
 *
 * THE FIRST VERSION OF THIS PULL RESTED AFTER ONE ITEM EVERYWHERE, and said here that a byte is the finest
 * unit lexbor offers and so needs no chosen quantum to invent and defend. That is a constant of 1 that nobody
 * argued for, and it is the expensive one: one full scheduler round trip — a step-machine yield, a frontier
 * re-rank, possibly a COW delta swap — per BYTE of every document this engine loads. CLAUDE.md §NO BOUNDS: a
 * bound decides work will not happen, a granularity decides only how often a flow OFFERS to rest, and the two
 * are not the same rule. And the standard names the unit outright: §7.5.2 and §7.5.4 both say "each task that
 * the networking task source places on the task queue while fetching runs must then fill the parser's input
 * byte stream with THE FETCHED BYTES" — a task's worth of them.
 *
 * WHAT IS PRESERVED EXACTLY IS THE GUARANTEE. The rest point is still OFFERED at every unit boundary, the
 * resume is still byte-identical, and no step's cost grows with the response — solver/rest_unit.h states the
 * two bounds an answer has to satisfy and asserts the one that is a choice rather than a fact.
 *
 * `text` IS BORROWED FOR THE LIFE OF THE LOAD. lexbor's chunked tokenizer holds pointers into whatever buffer
 * it was handed until the run terminates, so the caller owes the bytes until `document_load_finish` returns;
 * the XML arm's build takes its own copy at `begin` and owes nothing after it. A driver that parks ACROSS
 * SESSIONS owes more than that — a snapshot crosses a session and a borrowed pointer does not — and that is
 * the arm's own subproblem when a cold-tier resume of a half-parsed document is built. */
typedef struct DocumentLoad DocumentLoad;

/* OPEN THE §7.5 SUBSECTION `type` ROUTES TO. Returns NULL for an arm this build has no loader for, having
   already crashed by name in a dev build — the same two halves `document_load` returns a status for. */
DocumentLoad *document_load_begin(lxb_html_document_t *document, DomParseRootKind root_kind,
                                  HtmlScriptingMode scripting,
                                  const MimeType *type, int encoding,
                                  const lxb_char_t *text, size_t size);

/* IS THERE NOTHING LEFT TO DO? What a driver's loop tests; stepping past it is a DCHECK. */
bool document_load_ended(const DocumentLoad *load);

/* ONE REST UNIT — solver/rest_unit.h's count of the arm's own items. The status is LATCHED into the load
   rather than returned, for the reason core/xml/xml_parse.h
   states about its own step: a driver that must ask after every step is a driver that can forget to, and
   `document_load_ended` already answers the only question the loop has. */
void document_load_step(DocumentLoad *load);

/* CLOSE THE ARM and destroy the load. Returns the status the parse ended with — non-OK is the allocation floor
   and nothing else, since §13.2 rejects no input and §7.5.3 defines no failure for an ill-formed document. */
lxb_status_t document_load_finish(DocumentLoad *load);
/* ABANDON THE LOAD MID-ITEM — the flow driving it is gone. It closes whatever the arm has open (a stream that
   is still taking bytes; the tree build's own reader) and destroys the handle. The partially built tree is
   LEFT WHERE IT STANDS: whoever owns the Document decides what becomes of it, exactly as they do for a failed
   parse, and a loader that emptied it would be deciding a consequence that is not its own. */
void document_load_abort(DocumentLoad *load);

/* The same load for a driver whose Document has its realm, so the parser's scripts run at their end tags and the
   driver's flow can fork while the load stands (HTML §7.5.1 builds the Document before §7.5.2 creates the
   parser). `snap` and `epoch` are the driver's per-arm record of the HTML parser's state, held in its step state
   so a fork copies it (core/html/html_parser_snapshot.h); `arm_open` records the open, `step_to_script` puts the
   state back, fills one unit stopping after a `script` end tag whose preparation owes an immediate execution (its
   report in `script`, empty on entry), and records what it left, and `finish_arm` closes. The text arm takes the
   same record and stops at no script (HTML §13.2.5.5 PLAINTEXT state prepares none). The XML arm's record is its
   load, which a fork copies whole (core/loader/xml_document.h), so it leaves `snap` and `epoch` unwritten, and
   its step stops after HTML §14.2's preparation of a `script` element owes an immediate execution. */
void document_load_arm_open(JSContext *ctx, DocumentLoad *load, JSValue *snap, uint64_t *epoch);
void document_load_step_to_script(JSContext *ctx, DocumentLoad *load, JSValue *snap, uint64_t *epoch,
                                  ScriptImmediate *script);
/* step_to_script's fill over `text` instead of the response: characters a document.write inserted ahead of it
   that the tokenizer has not reached (html_parse.h's html_parse_run_step_input_to_script). The answer is how many
   were tokenized. HTML arm only: §8.4.3 throws for an XML document, and a text document's parser runs no script
   that could write. */
size_t document_load_step_input_to_script(JSContext *ctx, DocumentLoad *load, JSValue *snap, uint64_t *epoch,
                                          const lxb_char_t *text, size_t size, ScriptImmediate *script);
/* Whether the load's parser is an HTML parser, the one §8.4.3 inserts into (an XML document's write throws). */
bool document_load_is_html(const DocumentLoad *load);
/* Whether the load stands at a `script` element's end tag before its preparation, owing the microtask checkpoint
   HTML §13.2.6.4.8 (an end tag whose tag name is "script", step 1) and §14.2 put first: the driver performs it
   before its next step_to_script. The text arm never does. */
bool document_load_at_script_end(const DocumentLoad *load);
/* The `style` element whose pop stopped the last step, or NULL, taken (html_parse.h's
   html_parse_run_take_popped_style): the driver runs HTML §4.2.6's update a style block for it, resting
   inside, before its next step. The HTML arm alone stops there. */
lxb_dom_node_t *document_load_take_popped_style(DocumentLoad *load);
lxb_status_t document_load_finish_arm(JSContext *ctx, DocumentLoad *load, JSValue *snap, uint64_t *epoch);
/* HTML §13.2.7 "The end"'s abort a parser for this arm's parse, steps 3 and 8: the stream is stopped with no EOF
   and the load destroyed; an XML arm's copy of its parse stops where it stands. */
void document_load_abort_arm(JSContext *ctx, DocumentLoad *load, JSValue *snap, uint64_t *epoch);
/* Whether a load of arm `arm` has per-arm halves, which every arm with a loader (HTML, XML, text) has, so each
   timeline parses it from the baseline open. */
bool document_load_type_has_arms(DocumentLoadType arm);
/* A fork's copy of the load and an arm's release of it, which leaves the stream open for a sibling (the
   Document's destruction releases what no arm finished). */
extern const JSStepTreeOps document_load_step_ops;

/* THE COMPLETE LOAD — begin, step to the end, finish — FOR A CALLER ON THE HOST'S OWN TIME, and the DCHECK
   inside it is what holds that to being true. Its one caller is the WPT runner's top-level document, which
   drives flows under its own preempt policy with no frontier to be fair between. The production ABI fills its
   documents through the pull seam itself: main.c's `qjs_load` a work quantum per call for the root, and
   `qjs_join` inside its own call, which main.c names as a residual.
   THE CHILD NAVIGABLE IS NOT ONE OF THEM. core/frame/navigable.c's create-a-new-child-navigable is a step
   machine that uses the pull seam directly — it opens the load in `child_document_open` and its load job steps
   and closes it — so it has a driver to park in and never reaches this entry at all.
   AND WHAT THE DCHECK ASKS IS THE SLICE, NOT THE FLOW STAMP, because those are two questions and only one of
   them is "is the engine executing". `flow_running()` names whichever flow was last switched in and stays up
   across the whole of the host's time by design (a yielded flow's COW delta is still applied to the heap), so
   an assert on it is false exactly when the engine is working; solver/quantum.h's `quantum_slice_open` is
   this engine's one spelling of host time, asserted from both sides — by solver/engine.c's preempt_hook,
   which may only be reached inside a slice, and by `qjs_step`, which may never return holding one. The .c
   states the cost of getting that wrong.
   RETURNS non-OK for an arm this build has no loader for, having already crashed by name in a dev build. Both
   halves are load-bearing and they are for different builds: the `DFAIL` names the §7.5 subsection to BUILD,
   which is the dev forcing function, and it compiles out in release — where the status is what stops a
   response §7.4.5 does not load as HTML from being handed to the HTML parser anyway. The caller's own always-
   fatal CHECK on the status is what makes the release half real. */
lxb_status_t document_load(lxb_html_document_t *document, DomParseRootKind root_kind,
                           HtmlScriptingMode scripting,
                           const MimeType *type, int encoding,
                           const lxb_char_t *text, size_t size);

#endif
