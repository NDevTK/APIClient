/* HTML §4.12.1 "The script element"'s data blocks: "Setting the attribute to any other value means that the script is
   a data block, which is not processed by the user agent, but instead by author script or other tools."

   The document's response carries a data block's text, rendered for this visitor, and the bundle parses it. So a
   read of it is minted as a loaded reply's value is: a source named after the block, with the served bytes as its
   example. `JSON.parse` over it forks its two completions, a member the block holds has the server's bytes as its
   example, one it lacks is unknown and not undefined, and a branch on either forks.

   Only text the page's program did not write is that source. The load's parser marks a block at its end tag, and
   any later change of its children clears the mark: a text the page composed is its own bytes. A block in unknown
   markup is a derivation of that markup.

   Named residual. Not covered: a clone of a marked block, a block in an XML DOMParser document or XML fragment made
   from unknown markup, and one in the rest of a `document.write` markup after a pause, which the load's parser
   reads. Next diff builds: the mark in the cloning steps, and the markup's provenance on the parser's input, asked
   at the end tag. Absence shows as: a gate over the first two deciding one way, and a value the page wrote named
   `script[n]`. */
#ifndef ENGINE_HOST_BROWSER_LOADER_DATA_BLOCK_H
#define ENGINE_HOST_BROWSER_LOADER_DATA_BLOCK_H
#include <lexbor/dom/dom.h>
#include "quickjs.h"

/* Whether `el` is a data block: a `script` element whose `type` is none of §4.12.1.1's (document_scripts.h's
   script_block_type). */
int data_block_is(lxb_dom_element_t *el);

/* The load's parser reached the end tag of `script`, a `script` element of the realm's Document. Every one is
   counted, since a data block with no id is named by its position in the served markup. */
void data_block_served(JSContext *ctx, lxb_dom_node_t *script);
/* The parse of `markup` (borrowed), a String or an unknown, made `script`, its `i`th `script` element. */
void data_block_parsed(JSContext *ctx, lxb_dom_node_t *script, JSValueConst markup, int i);

/* The value of `text` (consumed), the child text content of `el`, for a read by the page: the unknown above where
   `el` is a data block whose text the page did not write, else `text`. Every read of that text asks it: §4.12.1's
   and DOM §4.4's on the element, DOM §4.10's on its Text node, and the element's HTML serialization, which appends a
   `script`'s text as it is. */
JSValue data_block_wrap_text(JSContext *ctx, lxb_dom_element_t *el, JSValue text);

void data_block_init(JSContext *ctx);              /* once per agent, from document_init */
void data_block_install_document(JSContext *ctx);  /* each realm's record */
void data_block_free(JSRuntime *rt);

#endif
