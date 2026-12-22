/* See cow_audit.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/cow_audit.h"

#if APICLIENT_DEV
/* One kind of difference: where it was, how often, and the first flow and object that showed it. */
typedef struct {
    uint32_t cls;
    const char *part;   /* a static string of the engine's */
    char *prop, *name;
    uint64_t serial;
    long turn, n;
} Leak;

static int g_on, g_skip;
static JSCowAudit *g_before;
static uint32_t g_fork_gen;
static uint64_t g_serial;
static long g_turns, g_things, g_owned;
static const void **g_wrote;   /* the objects this turn wrote as the engine's own records, any order, repeats kept */
static size_t g_wrote_n, g_wrote_cap;
static Leak *g_leaks;
static int g_leaks_n, g_leaks_cap;
static long *g_bare;       /* per class: the most objects one fingerprint met with no record it could read */
static uint32_t g_bare_n;

void cow_audit_enable(void) { g_on = 1; }
int  cow_audit_on(void) { return g_on; }

static char *audit_copy(const char *s)
{
    char *own = strdup(s);

    CHECK(own != NULL, "cow audit: OOM keeping a difference's name");
    return own;
}

void cow_audit_engine_wrote(const void *thing)
{
    if (g_before == NULL) return;
    if (g_wrote_n && g_wrote[g_wrote_n - 1] == thing) return;
    if (g_wrote_n == g_wrote_cap) {
        g_wrote_cap = g_wrote_cap ? 2 * g_wrote_cap : 256;
        g_wrote = realloc(g_wrote, g_wrote_cap * sizeof *g_wrote);
        CHECK(g_wrote != NULL, "cow audit: OOM keeping an engine record's write");
    }
    g_wrote[g_wrote_n++] = thing;
}

static void audit_differs(void *opaque, const void *thing, uint32_t cls, const char *part, const char *prop,
                          const char *name)
{
    (void)opaque;
    for (size_t i = 0; i < g_wrote_n; i++)
        if (g_wrote[i] == thing) { g_owned++; return; }
    for (int i = 0; i < g_leaks_n; i++)
        if (g_leaks[i].cls == cls && !strcmp(g_leaks[i].part, part) && !strcmp(g_leaks[i].prop, prop)) {
            g_leaks[i].n++;
            return;
        }
    if (g_leaks_n == g_leaks_cap) {
        g_leaks_cap = g_leaks_cap ? 2 * g_leaks_cap : 32;
        g_leaks = realloc(g_leaks, (size_t)g_leaks_cap * sizeof *g_leaks);
        CHECK(g_leaks != NULL, "cow audit: OOM keeping a difference");
    }
    g_leaks[g_leaks_n++] = (Leak){ cls, part, audit_copy(prop), audit_copy(name), g_serial, g_turns, 1 };
}

void cow_audit_open(JSContext *ctx, uint32_t fork_gen, uint64_t serial)
{
    DCHECK(g_on && g_before == NULL, "an audited turn opened inside another, or with the audit off");
    g_fork_gen = fork_gen;
    g_serial = serial;
    g_skip = g_turns >= 400;
    if (!g_skip) g_before = JS_CowAuditTake(ctx, fork_gen);
}

void cow_audit_close(JSContext *ctx)
{
    JSCowAudit *after;

    if (g_skip) return;
    DCHECK(g_on && g_before != NULL, "an audited turn closed that never opened");
    after = JS_CowAuditTake(ctx, g_fork_gen);
    g_turns++;
    g_things += JS_CowAuditThings(g_before);
    JS_CowAuditCompare(ctx, g_before, after, audit_differs, NULL);
    if (JS_CowAuditBareClasses(after) > g_bare_n) {
        const uint32_t n = JS_CowAuditBareClasses(after);

        g_bare = realloc(g_bare, n * sizeof *g_bare);
        CHECK(g_bare != NULL, "cow audit: OOM counting the classes it cannot read");
        memset(g_bare + g_bare_n, 0, (n - g_bare_n) * sizeof *g_bare);
        g_bare_n = n;
    }
    for (uint32_t c = 0; c < g_bare_n; c++)
        if (JS_CowAuditBare(after, c) > g_bare[c]) g_bare[c] = JS_CowAuditBare(after, c);
    JS_CowAuditFree(g_before);
    JS_CowAuditFree(after);
    g_before = NULL;
    g_wrote_n = 0;
}

/* A class id's name into `buf`; "-" for a closure cell or a body, which have none. */
static const char *audit_class(JSContext *ctx, uint32_t cls, char *buf, size_t cap)
{
    JSAtom a;
    const char *s;

    if (cls == 0) return "-";
    a = JS_GetClassName(JS_GetRuntime(ctx), cls);
    s = JS_AtomToCString(ctx, a);
    CHECK(s != NULL, "cow audit: OOM naming a class");
    snprintf(buf, cap, "%s", s);
    JS_FreeCString(ctx, s);
    JS_FreeAtom(ctx, a);
    return buf;
}

long cow_audit_report(JSContext *ctx)
{
    char nm[128];

    for (int i = 0; i < g_leaks_n; i++)
        printf("@COWLEAK class=%s part=\"%s\" property=\"%s\" times=%ld first={turn %ld, flow %llu, object \"%s\"}\n",
               audit_class(ctx, g_leaks[i].cls, nm, sizeof nm), g_leaks[i].part, g_leaks[i].prop, g_leaks[i].n,
               g_leaks[i].turn, (unsigned long long)g_leaks[i].serial, g_leaks[i].name);
    if (g_leaks_n) {   /* the survey's one line, which the run's table keeps */
        printf("@E COWLEAKS");
        for (int i = 0; i < g_leaks_n; i++)
            printf(" %s/%s/%s=%ld", audit_class(ctx, g_leaks[i].cls, nm, sizeof nm), g_leaks[i].part, g_leaks[i].prop,
                   g_leaks[i].n);
        printf("\n");
    }
    printf("@COWAUDIT turns=%ld things=%ld kinds=%d engine=%ld unread=", g_turns, g_things, g_leaks_n, g_owned);
    for (uint32_t c = 0; c < g_bare_n; c++)
        if (g_bare[c]) printf("%s:%ld,", audit_class(ctx, c, nm, sizeof nm), g_bare[c]);
    printf("\n");
    return g_leaks_n;
}
#endif
