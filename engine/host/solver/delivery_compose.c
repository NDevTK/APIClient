/* solver/delivery_compose.c — a delivery's compositions as a flow's first work (see delivery_compose.h). */
#include "solver/delivery_compose.h"
#include "check.h"
#include <stdlib.h>
#include <string.h>
#include "solver/reclaim.h"
#include "solver/c_alloc.h"

/* Slots composed in order: `at` is the one composing, `n` once composed. Each slot's composition is freed once
   composed, its value kept in `val` until taken. */
struct DeliveryCompose {
    int n, at, sealed;
    ConcolicCompose **c;          /* owned; NULL for none or once composed */
    char **label;                 /* owned; NULL for none */
    char **val;                   /* the values composed so far, owned; NULL for none */
    unsigned char *fallback;
    uint32_t owner;
    /* Parked (delivery_compose_park): the state as delivery_compose_write spells it, owned, and every field above
       but `n`, `sealed` and `owner` empty. */
    uint8_t *parked;
    size_t parked_n;
    /* The state before its first unit, owned: the recipe a rebuild by re-execution composes again from. */
    uint8_t *recipe;
    size_t recipe_n;
};
static long g_parks, g_unparks, g_restarts;

DeliveryCompose *delivery_compose_new(int n)
{
    DeliveryCompose *dc = reclaim_calloc(1, sizeof *dc);
    size_t k = (size_t)(n ? n : 1);

    DCHECK(n >= 0, "a delivery was asked for with a negative count of slots");
    CHECK(dc, "delivery_compose: OOM holding a delivery to compose");
    dc->n = n;
    dc->c = reclaim_calloc(k, sizeof *dc->c);
    dc->label = reclaim_calloc(k, sizeof *dc->label);
    dc->val = reclaim_calloc(k, sizeof *dc->val);
    dc->fallback = reclaim_calloc(k, 1);
    CHECK(dc->c && dc->label && dc->val && dc->fallback, "delivery_compose: OOM holding a delivery to compose");
    return dc;
}

void delivery_compose_set(DeliveryCompose *dc, int i, ConcolicCompose *c, const char *label, int fallback)
{
    DCHECKF(dc && !dc->sealed && i >= 0 && i < dc->n && !dc->c[i] && !dc->label[i] && (!fallback || i > 0),
            "slot %d of a delivery was set out of its %d, twice, after the seal, or as a fallback with none before",
            i, dc ? dc->n : -1);
    dc->c[i] = c;
    dc->fallback[i] = fallback != 0;
    if (label) {
        dc->label[i] = reclaim_strdup(label);
        CHECK(dc->label[i], "delivery_compose: OOM labelling a delivery's slot");
    }
}

void delivery_compose_seal(DeliveryCompose *dc)
{
    DCHECK(dc && !dc->sealed && dc->at == 0 && !dc->parked, "a delivery was sealed twice, or after it stepped");
    delivery_compose_write(dc, &dc->recipe, &dc->recipe_n);
    dc->sealed = 1;
}

void delivery_compose_set_owner(DeliveryCompose *dc, uint32_t owner) { dc->owner = owner; }
uint32_t delivery_compose_owner(const DeliveryCompose *dc) { return dc->owner; }
int delivery_compose_slots(const DeliveryCompose *dc) { return dc->n; }

/* What `dc` holds of its progress, given back; its count, seal, owner and recipe are kept. A parked composition
   holds its bytes alone, so it has no slots to walk. */
static void release(DeliveryCompose *dc)
{
    DCHECK((dc->parked != NULL) == (dc->c == NULL), "a delivery holds both its slots and their parked bytes, or neither");
    for (int i = 0; dc->parked == NULL && i < dc->n; i++) {
        concolic_compose_free(dc->c[i]);
        free(dc->label[i]);
        free(dc->val[i]);
    }
    free(dc->parked);
    free(dc->c); free(dc->label); free(dc->val); free(dc->fallback);
    *dc = (DeliveryCompose){ .n = dc->n, .sealed = dc->sealed, .owner = dc->owner, .recipe = dc->recipe,
                             .recipe_n = dc->recipe_n };
}

void delivery_compose_free(DeliveryCompose *dc)
{
    if (!dc) return;
    release(dc);
    free(dc->recipe);
    free(dc);
}

/* ---- The state as bytes. They are the host's own record of a composition: bytes this file did not write are a
   corrupted record. */

static void put(uint8_t **b, size_t *n, const void *p, size_t k)
{
    uint8_t *g = reclaim_realloc(*b, *n + k + 1);

    CHECK(g, "delivery_compose: OOM writing a delivery's composition");
    memcpy(g + *n, p, k);
    *n += k;
    *b = g;
}

static void put32(uint8_t **b, size_t *n, uint32_t v)
{
    uint8_t w[4] = { (uint8_t)v, (uint8_t)(v >> 8), (uint8_t)(v >> 16), (uint8_t)(v >> 24) };

    put(b, n, w, 4);
}

static void put_str(uint8_t **b, size_t *n, const char *s)
{
    put32(b, n, s ? (uint32_t)strlen(s) : UINT32_MAX);
    if (s) put(b, n, s, strlen(s));
}

void delivery_compose_write(const DeliveryCompose *dc, uint8_t **buf, size_t *len)
{
    DCHECK(dc != NULL, "a delivery's composition was written from no composition");
    if (dc->parked) { put(buf, len, dc->parked, dc->parked_n); return; }
    put32(buf, len, 0x31434456u);   /* "VDC1" */
    put32(buf, len, (uint32_t)dc->n);
    put32(buf, len, (uint32_t)dc->at);
    for (int i = 0; i < dc->n; i++) {
        put32(buf, len, dc->fallback[i]);
        put_str(buf, len, dc->label[i]);
        put_str(buf, len, dc->val[i]);
        put32(buf, len, dc->c[i] != NULL);
        if (dc->c[i]) concolic_compose_write(dc->c[i], buf, len);
    }
}

static uint32_t get32(const uint8_t **p, const uint8_t *end)
{
    uint32_t v;

    CHECK(end - *p >= 4, "delivery_compose: a delivery's composition ends inside a field");
    v = (uint32_t)(*p)[0] | (uint32_t)(*p)[1] << 8 | (uint32_t)(*p)[2] << 16 | (uint32_t)(*p)[3] << 24;
    *p += 4;
    return v;
}

static char *get_str(const uint8_t **p, const uint8_t *end)
{
    uint32_t n = get32(p, end);
    char *s;

    if (n == UINT32_MAX) return NULL;
    CHECK((size_t)(end - *p) >= n, "delivery_compose: a delivery's composition ends inside a string");
    s = reclaim_malloc((size_t)n + 1);
    CHECK(s, "delivery_compose: OOM reading a delivery's composition");
    memcpy(s, *p, n);
    s[n] = 0;
    *p += n;
    return s;
}

DeliveryCompose *delivery_compose_read(const uint8_t *b, size_t n)
{
    const uint8_t *p = b, *end = b + n;
    DeliveryCompose *dc;
    uint32_t ns, at;

    CHECK(get32(&p, end) == 0x31434456u, "delivery_compose: bytes read as a delivery's composition are not one");
    ns = get32(&p, end);
    at = get32(&p, end);
    CHECK(ns <= n / 16 && at <= ns, "delivery_compose: a delivery's composition stands at no slot it has");
    dc = delivery_compose_new((int)ns);
    dc->at = (int)at;
    dc->sealed = 1;
    for (uint32_t i = 0; i < ns; i++) {
        dc->fallback[i] = (unsigned char)get32(&p, end);
        dc->label[i] = get_str(&p, end);
        dc->val[i] = get_str(&p, end);
        dc->c[i] = get32(&p, end) ? concolic_compose_read(&p, end) : NULL;
        CHECK(dc->fallback[i] <= 1 && (!dc->fallback[i] || i > 0) && (!dc->val[i] || i < at) &&
                  (!dc->c[i] || i >= at),
              "delivery_compose: a delivery's slot holds a value it has not composed or a composition it has");
    }
    CHECK(p == end, "delivery_compose: a delivery's composition has bytes past its last field");
    return dc;
}

DeliveryCompose *delivery_compose_from_recipe(const uint8_t *b, size_t n)
{
    DeliveryCompose *dc = delivery_compose_read(b, n);

    CHECK(dc->at == 0, "delivery_compose: a recorded recipe stands past its first unit");
    dc->recipe = reclaim_malloc(n);
    CHECK(dc->recipe, "delivery_compose: OOM reading a delivery's recipe");
    memcpy(dc->recipe, b, n);
    dc->recipe_n = n;
    return dc;
}

DeliveryCompose *delivery_compose_copy(const DeliveryCompose *dc)
{
    DCHECK(dc && dc->recipe, "a delivery was copied that holds no recipe");
    return delivery_compose_from_recipe(dc->recipe, dc->recipe_n);
}

DeliveryCompose *delivery_compose_beside(const DeliveryCompose *dc, ConcolicCompose *c)
{
    DeliveryCompose *from = dc ? delivery_compose_copy(dc) : NULL, *to = delivery_compose_new(1 + (from ? from->n : 0));
    const int headed = from && !from->label[0];
    int k = 0;

    if (headed) { delivery_compose_set(to, k++, from->c[0], NULL, 0); from->c[0] = NULL; }
    delivery_compose_set(to, k++, c, NULL, headed);
    for (int i = headed; from && i < from->n; i++) {
        DCHECK(from->label[i], "a route's delivery holds a second head of the payload's own base");
        delivery_compose_set(to, k++, from->c[i], from->label[i], from->fallback[i]);
        from->c[i] = NULL;
    }
    if (from) delivery_compose_free(from);
    delivery_compose_seal(to);
    return to;
}

void delivery_compose_recipe(const DeliveryCompose *dc, uint8_t **buf, size_t *len)
{
    DCHECK(dc != NULL && dc->recipe != NULL, "a delivery's recipe was asked of one that holds none");
    put(buf, len, dc->recipe, dc->recipe_n);
}

void delivery_compose_park(DeliveryCompose *dc)
{
    uint8_t *b = NULL;
    size_t n = 0;

    DCHECK(dc != NULL && dc->sealed, "no composition was parked, or one that never sealed");
    if (dc->parked) return;
    delivery_compose_write(dc, &b, &n);
    release(dc);
    dc->parked = b;
    dc->parked_n = n;
    g_parks++;
}

void delivery_compose_restart(DeliveryCompose *dc)
{
    uint8_t *b;

    DCHECK(dc != NULL && dc->recipe != NULL && dc->recipe_n > 0, "a composition was restarted that holds no recipe");
    b = reclaim_malloc(dc->recipe_n);
    CHECK(b, "delivery_compose: OOM restarting a delivery's composition");
    memcpy(b, dc->recipe, dc->recipe_n);
    release(dc);
    dc->parked = b;
    dc->parked_n = dc->recipe_n;
    g_restarts++;
}

/* The parked state read back in place. A resume continues at the unit the park stood at, so the state read spells
   the bytes it was read from. */
static void unpark(DeliveryCompose *dc)
{
    DeliveryCompose *live = delivery_compose_read(dc->parked, dc->parked_n);
    uint8_t *b = dc->parked;
    size_t n = dc->parked_n;

    (void)n;   /* read by the dev build's statement below */
#if APICLIENT_DEV
    {
        uint8_t *again = NULL;
        size_t an = 0;

        delivery_compose_write(live, &again, &an);
        DCHECKF(an == n && !memcmp(again, b, n),
                "a parked composition read back spells %zu bytes other than the %zu it was read from — a field a "
                "step reads did not cross the park", an, n);
        free(again);
    }
#endif
    DCHECKF(live->n == dc->n, "a parked delivery of %d slots read back as %d", dc->n, live->n);
    live->owner = dc->owner;
    live->recipe = dc->recipe;
    live->recipe_n = dc->recipe_n;
    *dc = *live;
    free(live);
    free(b);
    g_unparks++;
}

/* Whether slot `i` is passed over: a slot its run of fallbacks follows delivered a value. */
static int passed_over(const DeliveryCompose *dc, int i)
{
    for (; dc->fallback[i]; i--)
        if (dc->val[i - 1] && *dc->val[i - 1]) return 1;
    return 0;
}

int delivery_compose_step(DeliveryCompose *dc)
{
    DCHECK(dc && dc->sealed, "a delivery was composed that holds no recipe");
    if (dc->parked) unpark(dc);
    while (dc->at < dc->n) {
        ConcolicCompose *c = dc->c[dc->at];

        if (c && !passed_over(dc, dc->at)) {
            if (!concolic_compose_done(c) && !concolic_compose_step(c)) return 0;
            dc->val[dc->at] = concolic_compose_result(c);
        }
        concolic_compose_free(c);
        dc->c[dc->at] = NULL;
        dc->at++;
    }
    return 1;
}

const char *delivery_compose_label(const DeliveryCompose *dc, int i)
{
    DCHECKF(dc && !dc->parked && i >= 0 && i < dc->n, "the label of slot %d of a delivery of %d was asked while "
            "it is parked or out of its slots", i, dc ? dc->n : -1);
    return dc->label[i];
}

int delivery_compose_fallback(const DeliveryCompose *dc, int i)
{
    DCHECK(dc && !dc->parked && i >= 0 && i < dc->n, "a slot a parked delivery holds, or none, was asked for");
    return dc->fallback[i];
}

char *delivery_compose_take(DeliveryCompose *dc, int i, int delivered)
{
    char *v;

    DCHECKF(dc && !dc->parked && dc->at == dc->n && i >= 0 && i < dc->n,
            "slot %d of a delivery of %d was taken before the delivery composed", i, dc ? dc->n : -1);
    v = dc->val[i];
    dc->val[i] = NULL;
    if (delivered && v && !*v) { free(v); v = NULL; }
    return v;
}

void delivery_compose_census(long *parks, long *unparks, long *restarts)
{
    *parks = g_parks;
    *unparks = g_unparks;
    *restarts = g_restarts;
}

size_t delivery_compose_bytes(const DeliveryCompose *dc)
{
    size_t n;

    if (!dc) return 0;
    n = c_alloc_block(dc) + c_alloc_block(dc->recipe);
    if (dc->parked) return n + c_alloc_block(dc->parked);
    n += c_alloc_block(dc->c) + c_alloc_block(dc->label) + c_alloc_block(dc->val) + c_alloc_block(dc->fallback);
    for (int i = 0; i < dc->n; i++) {
        n += c_alloc_block(dc->label[i]) + c_alloc_block(dc->val[i]);
        if (dc->c[i]) n += concolic_compose_bytes(dc->c[i]);
    }
    return n;
}
