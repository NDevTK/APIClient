/*
 * The tree's record of its own writes, for an embedder that keeps undo state over a document (the engine's
 * per-flow time travel). Each lexbor mutator of an existing node calls the member for its write before making
 * it, so the state the write replaces is still readable. The embedder defines every member at link time: one
 * definition per program, so there is no table to swap, no default and no write that can skip it.
 */

#ifndef LEXBOR_DOM_CAPTURE_H
#define LEXBOR_DOM_CAPTURE_H

#ifdef __cplusplus
extern "C" {
#endif

#include "lexbor/dom/interfaces/character_data.h"
#include "lexbor/dom/interfaces/element.h"


/* `node` was just made: the embedder writes its creation stamps (lxb_dom_node_t's `generation` and `timeline`), so
   it can tell a node its running writer created from one that another reader of the document shares, and which of
   its readers hold the node at all. */
LXB_API void
lxb_dom_capture_stamp(lxb_dom_node_t *node);

/* `element` was just made by an element dispatcher (lexbor's html and dom interface creates and the dom clone), in
   no tree and with its names set: the embedder writes its creation name. */
LXB_API void
lxb_dom_capture_element_created(lxb_dom_element_t *element);

/* DOM §4.10 Interface CharacterData: `ch_data`'s data is about to be replaced or appended to. */
LXB_API void
lxb_dom_capture_character_data(lxb_dom_character_data_t *ch_data);

/* DOM §4.2.3 Mutation algorithms: `node`, in no tree, is about to be linked as a child of `parent`. */
LXB_API void
lxb_dom_capture_insert(lxb_dom_node_t *parent, lxb_dom_node_t *node);

/* DOM §4.2.3 Mutation algorithms: `node` is about to be unlinked from its parent, whose child list still holds
   it. A destroy's unlink (lxb_dom_node_destroy_unlink) is not a removal and calls no member. */
LXB_API void
lxb_dom_capture_remove(lxb_dom_node_t *node);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LEXBOR_DOM_CAPTURE_H */
