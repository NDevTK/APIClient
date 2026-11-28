/*
 * Copyright (C) 2018 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#ifndef LEXBOR_MRAW_H
#define LEXBOR_MRAW_H

#ifdef __cplusplus
extern "C" {
#endif

#include <string.h>

#include "lexbor/core/base.h"
#include "lexbor/core/mem.h"


#define lexbor_mraw_meta_size()                                                \
    (((sizeof(size_t) % LEXBOR_MEM_ALIGN_STEP) != 0)                           \
    ? sizeof(size_t)                                                           \
        + (LEXBOR_MEM_ALIGN_STEP - (sizeof(size_t) % LEXBOR_MEM_ALIGN_STEP))   \
    : sizeof(size_t))


/* A free block's node, written into the block's own data bytes, so a free asks no allocator: a free inside a
   reclaim at the RAM floor gives memory back rather than asking for it. `next` links the other free blocks of
   one size; a block at least as large as the node is also a member of the tree of free sizes (`left`, `right`,
   `parent`), one member per size, keyed by the size in its header. A smaller block holds `next` alone and is
   kept on its size's list in `cache_small`. */
typedef struct lexbor_mraw_free lexbor_mraw_free_t;

struct lexbor_mraw_free {
    lexbor_mraw_free_t *next;
    lexbor_mraw_free_t *left;
    lexbor_mraw_free_t *right;
    lexbor_mraw_free_t *parent;
};

/* The sizes below the node's, one aligned step apart from the first step: a block's data is at least one step
   (lexbor_mraw_alloc rounds a request of none up to it). */
#define LEXBOR_MRAW_FREE_SMALL                                                 \
    (sizeof(lexbor_mraw_free_t) / LEXBOR_MEM_ALIGN_STEP - 1)

typedef struct {
    lexbor_mem_t       *mem;
    lexbor_mraw_free_t *cache;
    lexbor_mraw_free_t *cache_small[LEXBOR_MRAW_FREE_SMALL];
    size_t             cache_length;   /* the free blocks held, on the tree and the lists */
    size_t             ref_count;
}
lexbor_mraw_t;


LXB_API lexbor_mraw_t *
lexbor_mraw_create(void);

LXB_API lxb_status_t
lexbor_mraw_init(lexbor_mraw_t *mraw, size_t chunk_size);

LXB_API void
lexbor_mraw_clean(lexbor_mraw_t *mraw);

LXB_API lexbor_mraw_t *
lexbor_mraw_destroy(lexbor_mraw_t *mraw, bool destroy_self);


LXB_API void *
lexbor_mraw_alloc(lexbor_mraw_t *mraw, size_t size);

LXB_API void *
lexbor_mraw_calloc(lexbor_mraw_t *mraw, size_t size);

LXB_API void *
lexbor_mraw_realloc(lexbor_mraw_t *mraw, void *data, size_t new_size);

LXB_API void *
lexbor_mraw_free(lexbor_mraw_t *mraw, void *data);


/*
 * Inline functions
 */
lxb_inline size_t
lexbor_mraw_data_size(void *data)
{
    return *((size_t *) (((uint8_t *) data) - lexbor_mraw_meta_size()));
}

lxb_inline void
lexbor_mraw_data_size_set(void *data, size_t size)
{
    data = (((uint8_t *) data) - lexbor_mraw_meta_size());
    memcpy(data, &size, sizeof(size_t));
}

lxb_inline void *
lexbor_mraw_dup(lexbor_mraw_t *mraw, const void *src, size_t size)
{
    void *data = lexbor_mraw_alloc(mraw, size);

    if (data != NULL) {
        memcpy(data, src, size);
    }

    return data;
}

lxb_inline size_t
lexbor_mraw_reference_count(lexbor_mraw_t *mraw)
{
    return mraw->ref_count;
}


/*
 * No inline functions for ABI.
 */
LXB_API size_t
lexbor_mraw_data_size_noi(void *data);

LXB_API void
lexbor_mraw_data_size_set_noi(void *data, size_t size);

LXB_API void *
lexbor_mraw_dup_noi(lexbor_mraw_t *mraw, const void *src, size_t size);


#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* LEXBOR_MRAW_H */
