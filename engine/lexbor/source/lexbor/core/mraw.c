/*
 * Copyright (C) 2018-2019 Alexander Borisov
 *
 * Author: Alexander Borisov <borisov@lexbor.com>
 */

#include "lexbor/core/mraw.h"


#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
    #include <sanitizer/asan_interface.h>
#endif


#define lexbor_mraw_meta_set(data, size)                                       \
    do {                                                                       \
        memcpy(data, size, sizeof(size_t));                                    \
    }                                                                          \
    while (0)

#define lexbor_mraw_data_begin(data)                                           \
    &((uint8_t *) (data))[ lexbor_mraw_meta_size() ]


lxb_inline void *
lexbor_mraw_realloc_tail(lexbor_mraw_t *mraw, void *data, void *begin,
                         size_t size, size_t begin_len, size_t new_size,
                         bool *is_valid);


/* The cache of free blocks (mraw.h's lexbor_mraw_free_t), kept in the blocks themselves. */

/* Under ASan a free block's node and header stay addressable and the rest of its data is poisoned. */
static void
lexbor_mraw_cache_poison(void *data, size_t size)
{
#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
    uint8_t *real_data = ((uint8_t *) data) - lexbor_mraw_meta_size();
    size_t node = size < sizeof(lexbor_mraw_free_t)
                  ? sizeof(void *) : sizeof(lexbor_mraw_free_t);

    ASAN_UNPOISON_MEMORY_REGION(real_data, lexbor_mraw_meta_size() + node);
    ASAN_POISON_MEMORY_REGION(((uint8_t *) data) + node, size - node);
#else
    (void) data;
    (void) size;
#endif
}

/* Moves `from`'s place in the tree to `to` (NULL leaves the place empty). */
static void
lexbor_mraw_cache_transplant(lexbor_mraw_t *mraw, lexbor_mraw_free_t *from,
                             lexbor_mraw_free_t *to)
{
    if (from->parent == NULL) {
        mraw->cache = to;
    }
    else if (from->parent->left == from) {
        from->parent->left = to;
    }
    else {
        from->parent->right = to;
    }

    if (to != NULL) {
        to->parent = from->parent;
    }
}

/* Keeps the free block `data` of data size `size` (at least one aligned step). */
static void
lexbor_mraw_cache_put(lexbor_mraw_t *mraw, void *data, size_t size)
{
    lexbor_mraw_free_t *node = data, *at, **slot;

    lexbor_mraw_cache_poison(data, size);
    mraw->cache_length++;

    if (size < sizeof(lexbor_mraw_free_t)) {
        slot = &mraw->cache_small[size / LEXBOR_MEM_ALIGN_STEP - 1];
        node->next = *slot;
        *slot = node;
        return;
    }

    node->next = node->left = node->right = node->parent = NULL;

    for (slot = &mraw->cache, at = NULL; *slot != NULL;) {
        size_t at_size = lexbor_mraw_data_size(*slot);

        if (size == at_size) {
            node->next = (*slot)->next;
            (*slot)->next = node;
            return;
        }

        at = *slot;
        slot = size > at_size ? &at->right : &at->left;
    }

    node->parent = at;
    *slot = node;
}

/* Takes the free block of data size `size` (aligned, at least one step), or else of the smallest larger size
   held; NULL when none is held. */
static void *
lexbor_mraw_cache_take(lexbor_mraw_t *mraw, size_t size)
{
    lexbor_mraw_free_t *at, *best = NULL, *min;

    if (size < sizeof(lexbor_mraw_free_t)) {
        for (size_t k = size / LEXBOR_MEM_ALIGN_STEP - 1;
             k < LEXBOR_MRAW_FREE_SMALL; k++)
        {
            if (mraw->cache_small[k] != NULL) {
                at = mraw->cache_small[k];
                mraw->cache_small[k] = at->next;
                mraw->cache_length--;
                return at;
            }
        }
    }

    for (at = mraw->cache; at != NULL;) {
        size_t at_size = lexbor_mraw_data_size(at);

        if (size == at_size) {
            best = at;
            break;
        }

        if (size > at_size) {
            at = at->right;
        }
        else {
            best = at;
            at = at->left;
        }
    }

    if (best == NULL) {
        return NULL;
    }

    mraw->cache_length--;

    if (best->next != NULL) {
        at = best->next;
        best->next = at->next;
        return at;
    }

    if (best->left == NULL) {
        lexbor_mraw_cache_transplant(mraw, best, best->right);
    }
    else if (best->right == NULL) {
        lexbor_mraw_cache_transplant(mraw, best, best->left);
    }
    else {
        for (min = best->right; min->left != NULL; min = min->left) {}

        if (min->parent != best) {
            lexbor_mraw_cache_transplant(mraw, min, min->right);
            min->right = best->right;
            min->right->parent = min;
        }

        lexbor_mraw_cache_transplant(mraw, best, min);
        min->left = best->left;
        min->left->parent = min;
    }

    return best;
}


lexbor_mraw_t *
lexbor_mraw_create(void)
{
    return lexbor_calloc(1, sizeof(lexbor_mraw_t));
}

lxb_status_t
lexbor_mraw_init(lexbor_mraw_t *mraw, size_t chunk_size)
{
    lxb_status_t status;

    if (mraw == NULL) {
        return LXB_STATUS_ERROR_OBJECT_IS_NULL;
    }

    if (chunk_size == 0) {
        return LXB_STATUS_ERROR_WRONG_ARGS;
    }

    /* Init memory */
    mraw->mem = lexbor_mem_create();

    status = lexbor_mem_init(mraw->mem, chunk_size + lexbor_mraw_meta_size());
    if (status) {
        return status;
    }

#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
    ASAN_POISON_MEMORY_REGION(mraw->mem->chunk->data, mraw->mem->chunk->size);
#endif

    mraw->cache = NULL;
    memset(mraw->cache_small, 0, sizeof(mraw->cache_small));
    mraw->cache_length = 0;
    mraw->ref_count = 0;

    return LXB_STATUS_OK;
}

void
lexbor_mraw_clean(lexbor_mraw_t *mraw)
{
    if (mraw != NULL) {
        lexbor_mem_clean(mraw->mem);

        mraw->cache = NULL;
        memset(mraw->cache_small, 0, sizeof(mraw->cache_small));
        mraw->cache_length = 0;
        mraw->ref_count = 0;
    }
}

lexbor_mraw_t *
lexbor_mraw_destroy(lexbor_mraw_t *mraw, bool destroy_self)
{
    if (mraw == NULL) {
        return NULL;
    }

    mraw->mem = lexbor_mem_destroy(mraw->mem, true);
    mraw->cache = NULL;
    mraw->cache_length = 0;

    if (destroy_self) {
        return lexbor_free(mraw);
    }

    return mraw;
}

lxb_inline void *
lexbor_mraw_mem_alloc(lexbor_mraw_t *mraw, size_t length)
{
    uint8_t *data;
    lexbor_mem_t *mem = mraw->mem;

    if (length == 0) {
        return NULL;
    }

    if ((mem->chunk->length + length) > mem->chunk->size) {
        lexbor_mem_chunk_t *chunk = mem->chunk;

        if ((SIZE_MAX - mem->chunk_length) == 0) {
            return NULL;
        }

        if (chunk->length == 0) {
            lexbor_mem_chunk_destroy(mem, chunk, false);
            lexbor_mem_chunk_init(mem, chunk, length);

            chunk->length = length;

#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
            ASAN_POISON_MEMORY_REGION(chunk->data, chunk->size);
#endif

            return chunk->data;
        }

        size_t diff = lexbor_mem_align_floor(chunk->size - chunk->length);

        /* Save tail to cache */
        if (diff > lexbor_mraw_meta_size()) {
            diff -= lexbor_mraw_meta_size();

#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
            ASAN_UNPOISON_MEMORY_REGION(&chunk->data[chunk->length],
                                        lexbor_mraw_meta_size());
#endif

            lexbor_mraw_meta_set(&chunk->data[chunk->length], &diff);

#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
            ASAN_POISON_MEMORY_REGION(&chunk->data[chunk->length],
                                      diff + lexbor_mraw_meta_size());
#endif

            lexbor_mraw_cache_put(mraw,
                                  lexbor_mraw_data_begin(&chunk->data[chunk->length]),
                                  diff);

            chunk->length = chunk->size;
        }

        chunk->next = lexbor_mem_chunk_make(mem, length);
        if (chunk->next == NULL) {
            return NULL;
        }

        chunk->next->prev = chunk;
        mem->chunk = chunk->next;

        mem->chunk_length++;

#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
        ASAN_POISON_MEMORY_REGION(mem->chunk->data, mem->chunk->size);
#endif
    }

    data = &mem->chunk->data[ mem->chunk->length ];
    mem->chunk->length += length;

    return data;
}

void *
lexbor_mraw_alloc(lexbor_mraw_t *mraw, size_t size)
{
    void *data;

    /* Every block's data holds at least a free block's `next`. */
    size = size != 0 ? lexbor_mem_align(size) : LEXBOR_MEM_ALIGN_STEP;

    if (mraw->cache_length != 0) {
        data = lexbor_mraw_cache_take(mraw, size);
        if (data != NULL) {

#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
            uint8_t *real_data = ((uint8_t *) data) - lexbor_mraw_meta_size();

            /* Set unpoison for current data size */
            ASAN_UNPOISON_MEMORY_REGION(real_data, lexbor_mraw_meta_size());

            size_t cur_size = lexbor_mraw_data_size(data);

            ASAN_UNPOISON_MEMORY_REGION(real_data,
                                        (cur_size + lexbor_mraw_meta_size()));
#endif

            mraw->ref_count++;

            return data;
        }
    }

    data = lexbor_mraw_mem_alloc(mraw, (size + lexbor_mraw_meta_size()));

    if (data == NULL) {
        return NULL;
    }

#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
    ASAN_UNPOISON_MEMORY_REGION(data, (size + lexbor_mraw_meta_size()));
#endif

    mraw->ref_count++;

    lexbor_mraw_meta_set(data, &size);
    return lexbor_mraw_data_begin(data);
}

void *
lexbor_mraw_calloc(lexbor_mraw_t *mraw, size_t size)
{
    void *data = lexbor_mraw_alloc(mraw, size);

    if (data != NULL) {
        memset(data, 0, lexbor_mraw_data_size(data));
    }

    return data;
}

/*
 * TODO: I don't really like this interface. Perhaps need to simplify.
 */
lxb_inline void *
lexbor_mraw_realloc_tail(lexbor_mraw_t *mraw, void *data, void *begin,
                         size_t size, size_t begin_len, size_t new_size,
                         bool *is_valid)
{
    size_t length;
    uint8_t *tmp;
    lexbor_mem_chunk_t *chunk = mraw->mem->chunk;

    if (chunk->size > (begin_len + new_size)) {
        *is_valid = true;

        if (new_size == 0) {
            chunk->length = begin_len - lexbor_mraw_meta_size();
            return NULL;
        }

#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
        ASAN_UNPOISON_MEMORY_REGION(begin, new_size + lexbor_mraw_meta_size());
#endif

        chunk->length = begin_len + new_size;
        memcpy(begin, &new_size, sizeof(size_t));

        return data;
    }

    /*
     * If the tail is short then we increase the current data.
     */
    if (begin_len == lexbor_mraw_meta_size()) {
#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
        ASAN_UNPOISON_MEMORY_REGION(chunk->data, chunk->size);
#endif
        *is_valid = true;

        length = lexbor_mem_align(new_size + lexbor_mraw_meta_size()
                                  + mraw->mem->chunk_min_size);

        tmp = lexbor_realloc(chunk->data, length);
        if (tmp == NULL) {
            return NULL;
        }

        chunk->data = tmp;
        chunk->size = length;
        chunk->length = new_size + lexbor_mraw_meta_size();

        lexbor_mraw_meta_set(tmp, &new_size);

        return lexbor_mraw_data_begin(tmp);
    }

    *is_valid = false;

    /*
     * Next, this piece will go into the cache.
     */
    size = lexbor_mem_align_floor(size + (chunk->size - chunk->length));
    memcpy(begin, &size, sizeof(size_t));

    chunk->length = chunk->size;

    return NULL;
}

void *
lexbor_mraw_realloc(lexbor_mraw_t *mraw, void *data, size_t new_size)
{
    void *begin;
    size_t size, begin_len;
    lexbor_mem_chunk_t *chunk = mraw->mem->chunk;

    begin = ((uint8_t *) data) - lexbor_mraw_meta_size();
    memcpy(&size, begin, sizeof(size_t));

    new_size = lexbor_mem_align(new_size);

    /*
     * Look, whether there is an opportunity
     * to prolong the current data in chunk?
     */
    if (chunk->length >= size) {
        begin_len = chunk->length - size;

        if (&chunk->data[begin_len] == data) {
            bool is_valid;
            void *ptr = lexbor_mraw_realloc_tail(mraw, data, begin,
                                                 size, begin_len, new_size,
                                                 &is_valid);
            if (is_valid == true) {
                return ptr;
            }
        }
    }

    if (new_size < size) {
        if (new_size == 0) {

#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
            ASAN_POISON_MEMORY_REGION(begin, size + lexbor_mraw_meta_size());
#endif
            mraw->ref_count--;

            lexbor_mraw_cache_put(mraw, data, size);
            return NULL;
        }

        size_t diff = lexbor_mem_align_floor(size - new_size);

        /* The kept block is [data, data + new_size); the piece after it, its header first, goes to the cache. */
        if (diff > lexbor_mraw_meta_size()) {
            memcpy(begin, &new_size, sizeof(size_t));

            begin = &((uint8_t *) data)[new_size];
            new_size = diff - lexbor_mraw_meta_size();

            lexbor_mraw_meta_set(begin, &new_size);

#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
            ASAN_POISON_MEMORY_REGION(begin, new_size + lexbor_mraw_meta_size());
#endif
            lexbor_mraw_cache_put(mraw, lexbor_mraw_data_begin(begin),
                                  new_size);
        }

        return data;
    }

    begin = lexbor_mraw_alloc(mraw, new_size);
    if (begin == NULL) {
        return NULL;
    }

    if (size != 0) {
        memcpy(begin, data, sizeof(uint8_t) * size);
    }

    lexbor_mraw_free(mraw, data);

    return begin;
}

void *
lexbor_mraw_free(lexbor_mraw_t *mraw, void *data)
{
    size_t size = lexbor_mraw_data_size(data);

#if defined(LEXBOR_HAVE_ADDRESS_SANITIZER)
    uint8_t *real_data = ((uint8_t *) data) - lexbor_mraw_meta_size();
    ASAN_POISON_MEMORY_REGION(real_data, size + lexbor_mraw_meta_size());
#endif

    lexbor_mraw_cache_put(mraw, data, size);

    mraw->ref_count--;

    return NULL;
}

/*
 * No inline functions for ABI.
 */
size_t
lexbor_mraw_data_size_noi(void *data)
{
    return lexbor_mraw_data_size(data);
}

void
lexbor_mraw_data_size_set_noi(void *data, size_t size)
{
    lexbor_mraw_data_size_set(data, size);
}

void *
lexbor_mraw_dup_noi(lexbor_mraw_t *mraw, const void *src, size_t size)
{
    return lexbor_mraw_dup(mraw, src, size);
}
