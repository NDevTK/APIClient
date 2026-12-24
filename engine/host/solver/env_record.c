/* solver/env_record.c — the environment record. See env_record.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "cutils.h"   /* js__gettimeofday_us: the wall clock, read only under env_record_draw */
#include "core/crypto/random_source.h"   /* the random key's form */
#include "core/frame/display.h"   /* the display's forms and the modelled display's draws */
#include "core/frame/navigator.h" /* the platform row's form and its draw */
#include "solver/concolic.h"   /* the running flow's read bits ride its constraint blob */
#include "solver/env_record.h"
#include "solver/flow.h"       /* flow_running: whose path a read is */
#include "solver/reclaim.h"
#include "core/layout/layout_job.h"   /* a layout read may grow the table here */

typedef struct {
    EnvApi api;
    uint32_t call;
    char *value;     /* owned */
    int stated;      /* adopted before the first ask, rather than drawn */
} EnvEntry;

static EnvEntry *g_env;
static int g_env_n, g_env_cap;
/* The API whose host draw is running, ENV_API_N for none: what the DCHECK at every host read asks. */
static EnvApi g_drawing = ENV_API_N;
/* The APIs read at host time, on every flow's behalf (1u << EnvApi). */
static unsigned g_host_read;
/* Whether the host states the environment (env_record_host_states). */
static int g_host_states;

/* ECMAScript §21.4.1.1 Time Values and Time Range: a time value's magnitude is at most 8.64e15 milliseconds. */
#define ENV_TIME_VALUE_MAX 8640000000000000LL

static const char *wall_clock_form(const char *v) {
    long long x = 0;

    if (!*v || (v[0] == '0' && v[1]) || strspn(v, "0123456789") != strlen(v))
        return "a wall-clock reading that is not a decimal count of milliseconds with no sign and no leading zero";
    for (; *v; v++) {
        if (x > (ENV_TIME_VALUE_MAX - (*v - '0')) / 10)
            return "a wall-clock reading outside ECMAScript's time range";
        x = x * 10 + (*v - '0');
    }
    return NULL;
}

/* HR-TIME §4's wall clock: its unsafe current time, floored to a millisecond. */
static char *wall_clock_draw(void) {
    char buf[24], *s;

    DCHECK(g_drawing == ENV_WALL_CLOCK,
           "the host's wall clock was read outside the environment record's draw, so the reading would reach a "
           "page without being recorded, and a re-execution could not answer it");
    snprintf(buf, sizeof buf, "%lld", (long long)(js__gettimeofday_us() / 1000));
    DCHECK(wall_clock_form(buf) == NULL, "the host's wall clock read before 1970 or past ECMAScript's time range");
    s = reclaim_strdup(buf);
    CHECK(s != NULL, "env_record: OOM recording the wall clock");
    return s;
}

static const char *font_table_form(const char *v)
{
    return strcmp(v, ENV_FONT_TABLE_BUILT_IN) == 0 || (strlen(v) == 64 && strspn(v, "0123456789abcdef") == 64)
               ? NULL : "a font table that is neither `" ENV_FONT_TABLE_BUILT_IN "` nor a SHA-256 in lower-case hexadecimal";
}

static char *font_table_draw(void)
{
    char *s = reclaim_strdup(ENV_FONT_TABLE_BUILT_IN);

    CHECK(s != NULL, "env_record: OOM recording the font table");
    return s;
}

/* The APIs by name, in EnvApi order: the recipe's and the host document's spelling, its form, its draw, whether
   the draw reads host state (a modelled draw answers one value in every instance), whether the zone states
   later readings of it (env_record.h), and whether it is a secret no document of the engine's states. */
static const struct {
    const char *name;
    const char *(*form)(const char *value);
    char *(*draw)(void);
    int reads_host;
    int later;
    int secret;
} ENV_APIS[ENV_API_N] = {
    [ENV_WALL_CLOCK] = { "wall-clock", wall_clock_form, wall_clock_draw, 1, 0 },
    [ENV_VIEWPORT_SIZE] = { "viewport-size", display_size_form, display_draw_viewport_size, 0, 1 },
    [ENV_DEVICE_SCALE_FACTOR] = { "device-scale-factor", display_scale_form, display_draw_device_scale_factor, 0, 0 },
    [ENV_WINDOW_RECT] = { "window-rect", display_rect_form, display_draw_window_rect, 0, 1 },
    [ENV_SCREEN_RECT] = { "screen-rect", display_rect_form, display_draw_screen_rect, 0 },
    [ENV_SCREEN_AVAILABLE_RECT] = { "screen-available-rect", display_rect_form,
                                    display_draw_screen_available_rect, 0, 0 },
    [ENV_SCREEN_DEPTH] = { "screen-depth", display_depth_form, display_draw_screen_depth, 0, 0 },
    [ENV_PLATFORM] = { "platform", navigator_platform_form, navigator_platform_draw, 1, 0 },
    [ENV_RANDOM_KEY] = { "random-key", random_key_form, random_key_draw, 1, 0, 1 },
    [ENV_FONT_TABLE] = { "font-table", font_table_form, font_table_draw, 0, 1 },
};

/* The index of the first entry at or after (api, call) in (API, call) order. A binary search, since every resize
   the person makes adds a reading and a display read asks the record at every viewport length. */
static int env_lower_bound(EnvApi api, uint32_t call) {
    int lo = 0, hi = g_env_n;

    while (lo < hi) {
        int mid = lo + (hi - lo) / 2;

        if (g_env[mid].api < api || (g_env[mid].api == api && g_env[mid].call < call)) lo = mid + 1;
        else hi = mid;
    }
    return lo;
}

static EnvEntry *env_find(EnvApi api, uint32_t call) {
    int at = env_lower_bound(api, call);

    return at < g_env_n && g_env[at].api == api && g_env[at].call == call ? &g_env[at] : NULL;
}

/* Inserts an entry for (api, call), which the record does not hold, keeping (API, call) order. */
static EnvEntry *env_insert(EnvApi api, uint32_t call, char *value) {
    int at = env_lower_bound(api, call);

    DCHECK(env_find(api, call) == NULL, "an environment draw was recorded twice");
    if (g_env_n == g_env_cap) {
        int cap = g_env_cap ? 2 * g_env_cap : 4;
        EnvEntry *g = realloc(g_env, (size_t)cap * sizeof *g);

        CHECK(g != NULL, "env_record: OOM growing the record");
        g_env = g; g_env_cap = cap;
    }
    memmove(&g_env[at + 1], &g_env[at], (size_t)(g_env_n - at) * sizeof *g_env);
    g_env_n++;
    g_env[at] = (EnvEntry){ .api = api, .call = call, .value = value };
    return &g_env[at];
}

const char *env_record_answer(EnvApi api, uint32_t call) {
    LayoutJobCommit commit;
    EnvEntry *e;

    DCHECK((unsigned)api < ENV_API_N, "an environment draw of an API the record does not enumerate");
    DCHECK(g_drawing == ENV_API_N, "an environment draw was asked from inside another's host draw");
    if (!(e = env_find(api, call))) {
        char *v;

        DCHECKF(call == 0, "a later reading of `%s` was asked that the zone never stated — it states each one "
                "with the act that makes a flow read it", ENV_APIS[api].name);
        DCHECKF(!g_host_states || !ENV_APIS[api].reads_host,
                "this instance runs under the environment the zone stated and drew `%s` itself, so the person's "
                "instance and the solving one re-executing it read two values where one was stated",
                ENV_APIS[api].name);
        /* The record outlives a layout job whose read draws. */
        layout_job_commit_begin(&commit, NULL, NULL);
        g_drawing = api;
        v = ENV_APIS[api].draw();
        g_drawing = ENV_API_N;
        DCHECK(ENV_APIS[api].form(v) == NULL, "an environment API's host draw answered outside its own form");
        e = env_insert(api, call, v);
        layout_job_commit_end(&commit);
    }
    return e->value;
}

static int env_api_of(const char *name) {
    for (int i = 0; i < ENV_API_N; i++)
        if (!strcmp(ENV_APIS[i].name, name)) return i;
    return -1;
}

const char *env_record_refusal(const char *api, uint32_t call, const char *value) {
    int a = env_api_of(api);
    const char *why;
    const EnvEntry *e;

    if (a < 0) return "an environment entry names an API this build does not record";
    if (call != 0 && !ENV_APIS[a].later) return "an environment entry names a later call of an API with one reading";
    if (call != 0 && !env_find((EnvApi)a, call - 1))
        return "an environment entry states a later reading whose reading before it the record does not hold";
    if ((why = ENV_APIS[a].form(value))) return why;
    e = env_find((EnvApi)a, call);
    return e && strcmp(e->value, value) ? "an environment entry disagrees with the value this instance runs under"
                                        : NULL;
}

void env_record_adopt(const char *api, uint32_t call, const char *value) {
    const char *why = env_record_refusal(api, call, value);
    char *v;

    DCHECKF(why == NULL, "an environment entry was adopted past its refusal: %s", why ? why : "");
    if (env_find((EnvApi)env_api_of(api), call)) return;
    v = reclaim_strdup(value);
    CHECK(v != NULL, "env_record: OOM adopting an entry");
    env_insert((EnvApi)env_api_of(api), call, v)->stated = 1;
}

uint32_t env_record_latest(EnvApi api) {
    int at;

    DCHECK((unsigned)api < ENV_API_N, "the latest reading of an environment API the record does not enumerate");
    at = env_lower_bound((EnvApi)(api + 1), 0);
    return at > 0 && g_env[at - 1].api == api ? g_env[at - 1].call : 0;
}

void env_record_host_states(void) {
    g_host_states = 1;
}

int env_record_stated(EnvApi api) {
    const EnvEntry *e;

    DCHECK((unsigned)api < ENV_API_N, "a statement of an environment API the record does not enumerate");
    e = env_find(api, 0);
    return e && e->stated;
}

/* The longest value a line states, a SHA-256 in hexadecimal, and its NUL. */
enum { ENV_VALUE_CAP = 65 };

/* One `api call value` line of `text` at `*at`, advancing past it: 1, 0 at the end, or -1 when malformed. */
static int env_line(const char **at, char *api, size_t api_n, uint32_t *call, char *value, size_t value_n) {
    const char *p = *at, *end = strchr(p, '\n');
    const char *sp1, *sp2;
    char *stop;
    unsigned long c;

    if (!*p) return 0;
    if (!end) end = p + strlen(p);
    *at = *end ? end + 1 : end;
    sp1 = memchr(p, ' ', (size_t)(end - p));
    sp2 = sp1 ? memchr(sp1 + 1, ' ', (size_t)(end - sp1 - 1)) : NULL;
    if (!sp2 || sp1 == p || sp2 == sp1 + 1 || sp2 + 1 == end || memchr(sp2 + 1, ' ', (size_t)(end - sp2 - 1)) ||
        (size_t)(sp1 - p) >= api_n || (size_t)(end - sp2 - 1) >= value_n || sp1[1] < '0' || sp1[1] > '9')
        return -1;
    c = strtoul(sp1 + 1, &stop, 10);
    if (stop != sp2 || c > UINT32_MAX) return -1;
    memcpy(api, p, (size_t)(sp1 - p)); api[sp1 - p] = 0;
    memcpy(value, sp2 + 1, (size_t)(end - sp2 - 1)); value[end - sp2 - 1] = 0;
    *call = (uint32_t)c;
    return 1;
}

const char *env_record_adopt_lines(const char *text) {
    char api[64], value[ENV_VALUE_CAP];
    uint32_t call;
    const char *at, *why;
    int r;

    DCHECK(text != NULL, "an environment's lines were adopted from no text");
    for (at = text; (r = env_line(&at, api, sizeof api, &call, value, sizeof value)) != 0;) {
        if (r < 0) return "an environment line is not `api call value`";
        if ((why = env_record_refusal(api, call, value))) return why;
        env_record_adopt(api, call, value);
    }
    return NULL;
}

const char *env_record_adopt_display_reading(const char *text, uint32_t *call) {
    char api[2][64], value[2][ENV_VALUE_CAP];
    uint32_t c[2];
    const char *at = text, *why;
    uint32_t k;

    DCHECK(text != NULL && call != NULL, "a display reading was adopted from no text, or into no call");
    k = env_record_latest(ENV_VIEWPORT_SIZE) + 1;
    DCHECK(k > 1 || env_find(ENV_VIEWPORT_SIZE, 0), "a later display reading was stated to an instance whose "
                                                     "display the zone never stated");
    for (int i = 0; i < 2; i++)
        if (env_line(&at, api[i], sizeof api[i], &c[i], value[i], sizeof value[i]) != 1)
            return "a display reading is not two `api call value` lines";
    if (*at) return "a display reading holds more than its two lines";
    if (strcmp(api[0], ENV_APIS[ENV_VIEWPORT_SIZE].name) || strcmp(api[1], ENV_APIS[ENV_WINDOW_RECT].name))
        return "a display reading is not the viewport's size and then the window's rectangle";
    if (c[0] != k || c[1] != k) return "a display reading is not the call after the latest the record holds";
    for (int i = 0; i < 2; i++)
        if ((why = env_record_refusal(api[i], c[i], value[i]))) return why;
    for (int i = 0; i < 2; i++) env_record_adopt(api[i], c[i], value[i]);
    *call = k;
    return NULL;
}

void env_record_note_read(EnvApi api) {
    DCHECK((unsigned)api < ENV_API_N && !ENV_APIS[api].secret,
           "a read of an environment API the record does not enumerate, or of a secret, which a recipe would then state");
    if (flow_running()) concolic_note_env_read(1u << api);
    else g_host_read |= 1u << api;
}

void env_record_each_read(void (*fn)(const char *api, uint32_t call, const char *value, void *ud), void *ud) {
    const unsigned read = g_host_read | (flow_running() ? concolic_env_read() : 0);

    for (int i = 0; i < g_env_n; i++)
        if (read & (1u << g_env[i].api)) fn(ENV_APIS[g_env[i].api].name, g_env[i].call, g_env[i].value, ud);
}

int env_record_json(JsonBuf *b) {
    char num[16];

    json_buf_raw(b, "[");
    for (int i = 0, n = 0; i < g_env_n; i++) {
        if (ENV_APIS[g_env[i].api].secret) continue;
        json_buf_raw(b, n++ ? ",{" : "{");
        json_buf_key(b, "api"); json_buf_str(b, ENV_APIS[g_env[i].api].name);
        snprintf(num, sizeof num, "%u", g_env[i].call);
        json_buf_raw(b, ","); json_buf_key(b, "call"); json_buf_raw(b, num);
        json_buf_raw(b, ","); json_buf_key(b, "value"); json_buf_str(b, g_env[i].value);
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
    return !b->lost;
}
