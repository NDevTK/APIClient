/* A Document's name index: the id and name values of the elements in its document tree — see
   document_name_index.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_DOCUMENT_NAME_INDEX_H
#define ENGINE_HOST_BROWSER_CORE_DOM_DOCUMENT_NAME_INDEX_H
#include <stdbool.h>
#include <stddef.h>
#include <lexbor/dom/dom.h>

/* Install the index as lexbor's tree observer, before any document holds a node; idempotent. */
void document_name_index_install(void);

/* Whether an element in `doc`'s document tree has a null-namespace `id` or `name` attribute whose value is the
   `n` bytes of `name`. HTML §3.1.7's supported property names of a Document and HTML §7.2.2.3's of a Window are
   among these values, so false answers "not a supported property name" with no walk. */
bool document_name_index_holds(lxb_dom_node_t *doc, const char *name, size_t n);

/* Those elements, one entry per attribute carrying the name (an element whose id and name both carry it is listed
   twice, adjacently), in tree order: their count, and the list at `*out`, borrowed until the next tree write. */
size_t document_name_index_list(lxb_dom_node_t *doc, const char *name, size_t n, lxb_dom_element_t *const **out);

/* The values some element of `doc`'s tree carries, ordered by their bytes, a function of the tree: how many, and
   the `i`th (`*len` bytes, borrowed until the next tree write). */
size_t document_name_index_values(lxb_dom_node_t *doc);
const char *document_name_index_value_at(lxb_dom_node_t *doc, size_t i, size_t *len);

/* `n` is being freed: the index's memo of the last insert stops naming it (core/dom/node_interface.c's
   destroy dispatcher, which every node death passes). */
void document_name_index_node_destroying(const lxb_dom_node_t *n);

/* The document whose document tree `n` is in, or NULL. */
lxb_dom_document_t *document_name_index_tree_document(lxb_dom_node_t *n);

/* One element's id and name values enter (`delta` +1) or leave (-1) `doc`'s index while it is linked in `doc`'s
   tree, for a link whose subtree upkeep solver/dom_cow.c carries per element; whether it carries any. */
bool document_name_index_element(lxb_dom_document_t *doc, lxb_dom_element_t *el, int delta);

/* Dev builds: recount every live document's id and name values from its tree and assert each equals its
   index, naming the first value that differs and the caller's site. The index's correctness rests on every
   tree write passing an observed primitive; this states it at rest points (a session's close, a cold resume). */
void document_name_index_verify_all_at(const char *file, int line);
#define document_name_index_verify_all() document_name_index_verify_all_at(__FILE__, __LINE__)

#endif
