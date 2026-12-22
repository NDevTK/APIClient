/* HTML §2.6.4.3 "The HTMLOptionsCollection interface": the edits of a select's list of options, which
 * HTMLSelectElement's length, add, remove and indexed setter act like (HTML §4.10.7 "The select element").
 *
 * One step machine holds the four algorithms, over DOM §4.2.3's insert and remove machines; a member of either
 * interface names the algorithm by its magic. The collection object itself is core/dom/collections.h's. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_HTML_OPTIONS_COLLECTION_H
#define ENGINE_HOST_BROWSER_CORE_HTML_HTML_OPTIONS_COLLECTION_H

#include <stdbool.h>

#include "quickjs.h"

/* The declarations of the agent, once per runtime, before any realm; html_select_declare calls it. */
void html_options_collection_declare(JSContext *ctx);
void html_options_collection_free(void);
/* HTMLOptionsCollection.prototype of `ctx`'s realm. Owned. */
JSValue html_options_collection_proto(JSContext *ctx);
/* The interface object as a global. */
void html_options_collection_install(JSContext *ctx, JSValueConst global);

/* The indexed property setter both interfaces declare, as IdlIndexedDecl.set_step hands it to the keyed entry:
   f(undefined, key, value, receiver). Owned. */
JSValue html_options_indexed_setter(JSContext *ctx);

/* The edits of one interface: `length`'s setter, `add` and `remove`. `remove` takes HTMLSelectElement's second,
   argument-less entry when `child_node_remove`, which acts like DOM §4.2.8's ChildNode remove. */
typedef struct { int set_length, add, remove; } HtmlOptionsEdits;
void html_options_declare_edits(JSContext *ctx, bool (*is)(JSValueConst), const char *iface, bool child_node_remove,
                                HtmlOptionsEdits *out);

#endif
