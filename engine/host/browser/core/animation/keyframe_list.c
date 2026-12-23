/* Web Animations §5.3's keyframes and their text. See keyframe_list.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/animation/keyframe_list.h"

static void *kl_checked(void *p)
{
    CHECK(p != NULL, "keyframe list: out of memory");
    return p;
}

KeyframeComposite keyframe_composite_of(const char *keyword)
{
    if (strcmp(keyword, "replace") == 0) return KEYFRAME_COMPOSITE_REPLACE;
    if (strcmp(keyword, "add") == 0) return KEYFRAME_COMPOSITE_ADD;
    if (strcmp(keyword, "accumulate") == 0) return KEYFRAME_COMPOSITE_ACCUMULATE;
    DCHECKF(strcmp(keyword, "auto") == 0, "`%s` is no composite operation", keyword);
    return KEYFRAME_COMPOSITE_AUTO;
}

Keyframe *keyframe_list_add(KeyframeList *l, double offset, const char *easing, KeyframeComposite composite)
{
    Keyframe *k;

    if (l->n == l->cap) {
        l->cap = l->cap ? l->cap * 2 : 4;
        l->v = kl_checked(realloc(l->v, l->cap * sizeof *l->v));
    }
    k = &l->v[l->n++];
    memset(k, 0, sizeof *k);
    k->offset = offset;
    k->easing = kl_checked(strdup(easing));
    k->composite = composite;
    return k;
}

void keyframe_declare(Keyframe *k, const char *name, const char *value)
{
    if (k->n + 2 > k->cap) {
        k->cap = k->cap ? k->cap * 2 : 8;
        k->decl = kl_checked(realloc(k->decl, k->cap * sizeof *k->decl));
    }
    k->decl[k->n++] = kl_checked(strdup(name));
    k->decl[k->n++] = kl_checked(strdup(value));
}

const char *keyframe_value(const Keyframe *k, const char *name)
{
    size_t i;

    for (i = 0; i < k->n; i += 2)
        if (strcmp(k->decl[i], name) == 0) return k->decl[i + 1];
    return NULL;
}

bool keyframe_list_animates(const KeyframeList *l, const char *name)
{
    size_t i;

    for (i = 0; i < l->n; i++)
        if (keyframe_value(&l->v[i], name) != NULL) return true;
    return false;
}

void keyframe_list_sort(KeyframeList *l)
{
    size_t i, j;

    for (i = 1; i < l->n; i++) {
        const Keyframe k = l->v[i];

        for (j = i; j > 0 && l->v[j - 1].offset > k.offset; j--) l->v[j] = l->v[j - 1];
        l->v[j] = k;
    }
}

/* The text is a run of fields, each its length in decimal, a colon and its bytes: the flags, the generated keyframe's easing,
   and for each keyframe its offset, composite, whether that offset is automatic, easing, count of strings and strings. No value needs an escape. */
typedef struct { char *v; size_t n, cap; } KlText;

static void kl_put(KlText *t, const char *s)
{
    const size_t n = strlen(s), room = n + 24;

    if (t->n + room > t->cap) {
        t->cap = (t->n + room) * 2;
        t->v = kl_checked(realloc(t->v, t->cap));
    }
    t->n += (size_t)snprintf(t->v + t->n, 24, "%zu:", n);
    memcpy(t->v + t->n, s, n + 1);
    t->n += n;
}

static void kl_put_number(KlText *t, double d)
{
    char b[32];

    snprintf(b, sizeof b, "%.17g", d);
    kl_put(t, b);
}

char *keyframe_list_text(const KeyframeList *l)
{
    KlText t = { NULL, 0, 0 };
    size_t i, j;

    kl_put(&t, l->computed ? "computed" : "");
    kl_put(&t, l->easing != NULL ? l->easing : "linear");
    for (i = 0; i < l->n; i++) {
        kl_put_number(&t, l->v[i].offset);
        kl_put_number(&t, l->v[i].composite);
        kl_put(&t, l->v[i].automatic ? "automatic" : "");
        kl_put(&t, l->v[i].easing);
        kl_put_number(&t, (double)l->v[i].n);
        for (j = 0; j < l->v[i].n; j++) kl_put(&t, l->v[i].decl[j]);
    }
    return t.v;
}

/* The field `*p` stands at, moving past it. OWNED. */
static char *kl_take(const char **p)
{
    char *colon, *s;
    const size_t n = strtoul(*p, &colon, 10);

    CHECK(*colon == ':' && strnlen(colon + 1, n) == n, "an effect's keyframes text is not a run of fields");
    s = kl_checked(strndup(colon + 1, n));
    *p = colon + 1 + n;
    return s;
}

static double kl_take_number(const char **p)
{
    char *s = kl_take(p);
    const double d = strtod(s, NULL);

    free(s);
    return d;
}

void keyframe_list_parse(const char *text, KeyframeList *out)
{
    const char *p = text;
    char *flags = kl_take(&p);

    memset(out, 0, sizeof *out);
    out->computed = flags[0] != '\0';
    free(flags);
    out->easing = kl_take(&p);
    while (*p != '\0') {
        const double offset = kl_take_number(&p), composite = kl_take_number(&p);
        char *automatic = kl_take(&p), *easing = kl_take(&p);
        Keyframe *k = keyframe_list_add(out, offset, easing, (KeyframeComposite)composite);

        k->automatic = automatic[0] != '\0';
        free(automatic);
        free(easing);
        k->n = k->cap = (size_t)kl_take_number(&p);
        k->decl = k->n ? kl_checked(malloc(k->n * sizeof *k->decl)) : NULL;
        for (size_t i = 0; i < k->n; i++) k->decl[i] = kl_take(&p);
    }
}

void keyframe_list_free(KeyframeList *l)
{
    size_t i, j;

    for (i = 0; i < l->n; i++) {
        for (j = 0; j < l->v[i].n; j++) free(l->v[i].decl[j]);
        free(l->v[i].decl);
        free(l->v[i].easing);
    }
    free(l->v);
    free(l->easing);
    memset(l, 0, sizeof *l);
}
