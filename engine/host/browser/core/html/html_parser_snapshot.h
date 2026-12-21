/* The state an HTML parser holds between two writes into its input stream, taken as a value and put back.
 *
 * HTML §8.4.1 document.open() leaves one lxb_html_parser_t on the Document across script execution, and so does
 * a §7.5.2 load whose scripts run at their end tags; a fork between two writes gives each arm its own continuation
 * of that parser. The parser's state is not in the per-flow delta, so the arm that writes takes its own state back
 * from the snapshot its last write left (core/html/document_open.c keeps it in a JS slot, which time-travels; a
 * load's driver keeps it in its step state).
 *
 * A snapshot is an ArrayBuffer, so it is a JS value the engine owns and frees, and it is hot-only: it holds
 * node and function addresses, valid within one heap. The cold tier resumes by replay, which re-derives the
 * parse (solver/cold.h). */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_PARSER_SNAPSHOT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_PARSER_SNAPSHOT_H

#include <lexbor/html/html.h>

#include "quickjs.h"

/* The tree builder's insertion modes, its three stacks, its form pointer and flags and its pending table text,
   and the tokenizer's whole state between two chunks: its states, the temporary buffer, the character reference
   state and the token under construction with its attributes, so a write that ended mid-token resumes
   byte-identically. OWNED by the caller. */
JSValue html_parser_snapshot_take(JSContext *ctx, const lxb_html_parser_t *parser);

/* Puts `snap` back into `parser`, replacing whatever another timeline left there. */
void html_parser_snapshot_restore(JSContext *ctx, lxb_html_parser_t *parser, JSValueConst snap);

/* One flow's turn at a parser several flows fill: a fork's arms each continue one §7.5.2 load of a Document that
   has its realm. `snap` and `epoch` are that arm's record of the state its last write left, held in the arm's own
   step state so a fork copies it. Enter puts the state back when another arm has written since; leave counts this
   arm's write (the open, a fill or the close) and records the state it left, releasing the previous record. */
void html_parser_arm_enter(JSContext *ctx, lxb_html_document_t *document, JSValueConst snap, uint64_t epoch);
void html_parser_arm_leave(JSContext *ctx, lxb_html_document_t *document, JSValue *snap, uint64_t *epoch);
/* …and the close one arm performed, counted so a sibling still filling puts its own open state back. */
void html_parser_arm_closed(lxb_html_document_t *document);
/* The parser a sibling arm holds open, closed for an arm that holds none and opens its own (HTML §8.4.1 step 16).
   Nothing is popped: the open elements are the sibling's, whose own record puts them back at its next turn. */
void html_parser_arm_set_aside(JSContext *ctx, lxb_html_document_t *document);

#endif /* ENGINE_HOST_BROWSER_CORE_HTML_HTML_PARSER_SNAPSHOT_H */
