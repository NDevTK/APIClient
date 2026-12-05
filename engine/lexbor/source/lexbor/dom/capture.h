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


/* The embedder's generation now. Every node records it at creation, so the embedder can tell a node its running
   writer created from one that another reader of the document shares. */
LXB_API uint32_t
lxb_dom_capture_generation(void);

/* DOM §4.10 Interface CharacterData: `ch_data`'s data is about to be replaced or appended to. */
LXB_API void
lxb_dom_capture_character_data(lxb_dom_character_data_t *ch_data);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LEXBOR_DOM_CAPTURE_H */
