#include "solver/observed_scripts.h"

#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/paged.h"
#include "solver/reclaim.h"

typedef struct {
    char   *src;                       /* owned; NULL for an inline script */
    int64_t work, own_work;
    int64_t sites;
    long    own[NOVELTY_KIND_N], rest[NOVELTY_KIND_N];
} ObservedScript;

PAGED_DEFINE(ObservedScripts, ObservedScript)
static ObservedScripts g_rows = { PAGED_INIT(ObservedScript, reclaim_calloc) };
static size_t g_rows_n;
static long g_own[NOVELTY_KIND_N], g_rest[NOVELTY_KIND_N];

static void observed_scripts_read(JSContext *ctx, ObservedScript *r)
{
    r->work = engine_work_retired();
    r->own_work = flow_share_work(FLOW_SHARE_OBSERVED);
    r->sites = (int64_t)JS_NetSitesHit(JS_GetRuntime(ctx));
    memcpy(r->own, g_own, sizeof g_own);
    memcpy(r->rest, g_rest, sizeof g_rest);
}

void observed_scripts_ended(JSContext *ctx, const char *src)
{
    ObservedScript *r;

    DCHECK(flow_running() != NULL, "a script of the page ended with no flow running it");
    if (!flow_observed(flow_running())) return;
    CHECK(ObservedScripts_grow(&g_rows, g_rows_n + 1), "observed_scripts: OOM recording a script the page's run ended");
    r = ObservedScripts_at(&g_rows, g_rows_n++);
    observed_scripts_read(ctx, r);
    r->src = NULL;
    if (src != NULL) {
        r->src = strdup(src);
        CHECK(r->src != NULL, "observed_scripts: OOM recording a script's address");
    }
}

void observed_scripts_found(NoveltyKind kind)
{
    DCHECK(flow_running() != NULL, "a novel identity was paid with no flow running");
    (flow_observed(flow_running()) ? g_own : g_rest)[kind]++;
}

static void observed_counts_json(JsonBuf *b, const char *key, const long *n)
{
    json_buf_printf(b, ",\"%s\":{", key);
    for (int k = 0, m = 0; k < NOVELTY_KIND_N; k++)
        if (n[k]) json_buf_printf(b, "%s\"%s\":%ld", m++ ? "," : "", novelty_kind_name((NoveltyKind)k), n[k]);
    json_buf_raw(b, "}");
}

static void observed_script_json(JsonBuf *b, const ObservedScript *r)
{
    json_buf_printf(b, "\"work\":%lld,\"ownWork\":%lld,\"sites\":%lld", (long long)r->work, (long long)r->own_work,
                    (long long)r->sites);
    observed_counts_json(b, "own", r->own);
    observed_counts_json(b, "rest", r->rest);
    json_buf_raw(b, "}");
}

int observed_scripts_json(JsonBuf *b, JSContext *ctx)
{
    ObservedScript now;

    memset(&now, 0, sizeof now);
    observed_scripts_read(ctx, &now);
    json_buf_raw(b, "{\"rows\":[");
    for (size_t i = 0; i < g_rows_n; i++) {
        const ObservedScript *r = ObservedScripts_at(&g_rows, i);

        json_buf_raw(b, i ? ",{\"src\":" : "{\"src\":");
        if (r->src) json_buf_str(b, r->src); else json_buf_raw(b, "null");
        json_buf_raw(b, ",");
        observed_script_json(b, r);
    }
    json_buf_raw(b, "],\"now\":{");
    observed_script_json(b, &now);
    json_buf_raw(b, "}");
    return !b->lost;
}

void observed_scripts_free(void)
{
    for (size_t i = 0; i < g_rows_n; i++) free(ObservedScripts_at(&g_rows, i)->src);
    ObservedScripts_free(&g_rows);
    g_rows_n = 0;
    memset(g_own, 0, sizeof g_own);
    memset(g_rest, 0, sizeof g_rest);
}
