/* core/frame/display.c — the display the environment record states. See display.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/frame/display.h"
#include "solver/env_record.h"
#include "solver/reclaim.h"

/* The largest magnitude a length or coordinate may state: a CSSOM View `long` member reports it unchanged. */
#define DISPLAY_LENGTH_MAX 1000000L
/* The largest colour depth a display states: 16 bits for each of three components, alpha excluded. */
#define DISPLAY_DEPTH_MAX 48L

/* One decimal integer at `*p`, advancing past it: no leading zero, a sign only where `sign` allows one, and a
   magnitude of at most `max`. Answers whether one was there. */
static bool display_int(const char **p, bool sign, long max, long *out)
{
    const char *s = *p;
    bool neg = sign && *s == '-';
    long v = 0;

    if (neg) s++;
    if (*s < '0' || *s > '9' || (s[0] == '0' && s[1] >= '0' && s[1] <= '9') || (neg && s[0] == '0')) return false;
    for (; *s >= '0' && *s <= '9'; s++) {
        v = v * 10 + (*s - '0');
        if (v > max) return false;
    }
    *out = neg ? -v : v;
    *p = s;
    return true;
}

/* `n` comma-separated integers filling `v` whole; the first `signed_n` may carry a sign, and the rest are
   lengths, which are positive. */
static bool display_ints(const char *v, int n, int signed_n, long *out)
{
    for (int i = 0; i < n; i++) {
        if (i && *v++ != ',') return false;
        if (!display_int(&v, i < signed_n, DISPLAY_LENGTH_MAX, &out[i])) return false;
        if (i >= signed_n && out[i] == 0) return false;
    }
    return *v == '\0';
}

const char *display_size_form(const char *v)
{
    long n[2];

    return display_ints(v, 2, 0, n) ? NULL : "a size that is not `width,height` in positive whole CSS pixels";
}

const char *display_rect_form(const char *v)
{
    long n[4];

    return display_ints(v, 4, 2, n) ? NULL
                                    : "a rectangle that is not `x,y,width,height` in whole CSS pixels with a "
                                      "positive width and height";
}

/* A positive decimal in its one spelling: no leading zero but the units of a fraction below one, and no
   trailing zero in the fraction, so two equal ratios are one string the record compares. */
const char *display_scale_form(const char *v)
{
    const char *p = v;
    long whole;
    const char *dot;

    if (!display_int(&p, false, 64, &whole)) return "a device pixel ratio that is not a decimal of at most 64";
    if (!*p) return whole > 0 ? NULL : "a device pixel ratio of zero";
    dot = p;
    if (*p++ != '.' || *p < '0' || *p > '9') return "a device pixel ratio that is not a decimal";
    while (*p >= '0' && *p <= '9') p++;
    if (*p || p[-1] == '0' || p - dot > 7) return "a device pixel ratio not in its shortest decimal of six places";
    return NULL;
}

const char *display_depth_form(const char *v)
{
    long d;

    return display_int(&v, false, DISPLAY_DEPTH_MAX, &d) && !*v && d > 0
               ? NULL
               : "a colour depth that is not a positive whole number of bits of at most 48";
}

static char *display_draw(const char *v)
{
    char *s = reclaim_strdup(v);

    CHECK(s != NULL, "display: OOM drawing the modelled display");
    return s;
}

/* The modelled display: a 1920 by 1080 output device at a ratio of 1, whose operating system reserves 40 CSS
   pixels at its foot, with a 1280 by 794 client window centred in the available area around a 1280 by 720
   viewport and 74 pixels of chrome. */
char *display_draw_viewport_size(void)          { return display_draw("1280,720"); }
char *display_draw_device_scale_factor(void)    { return display_draw("1"); }
char *display_draw_window_rect(void)            { return display_draw("320,123,1280,794"); }
char *display_draw_screen_rect(void)            { return display_draw("0,0,1920,1080"); }
char *display_draw_screen_available_rect(void)  { return display_draw("0,0,1920,1040"); }
char *display_draw_screen_depth(void)           { return display_draw("24"); }

/* The record's value of reading `call` of `api`, read by the running path. */
static const char *display_answer(EnvApi api, uint32_t call)
{
    env_record_note_read(api);
    return env_record_answer(api, call);
}

static DisplayRect display_rect_of(EnvApi api, uint32_t call)
{
    long n[4];
    const char *v = display_answer(api, call);

    /* The parse is the value, so it runs in release too; adoption held the record to display_rect_form. */
    CHECK(display_ints(v, 4, 2, n), "the environment record holds a display rectangle outside its form");
    return (DisplayRect){ (double)n[0], (double)n[1], (double)n[2], (double)n[3] };
}

DisplayRect display_viewport(uint32_t call)
{
    long n[2];
    const char *v = display_answer(ENV_VIEWPORT_SIZE, call);

    /* The parse is the value, so it runs in release too; adoption held the record to display_size_form. */
    CHECK(display_ints(v, 2, 0, n), "the environment record holds a viewport size outside its form");
    return (DisplayRect){ 0.0, 0.0, (double)n[0], (double)n[1] };
}

double display_device_scale_factor(void)
{
    return strtod(display_answer(ENV_DEVICE_SCALE_FACTOR, 0), NULL);
}

DisplayRect display_window(uint32_t call)   { return display_rect_of(ENV_WINDOW_RECT, call); }
DisplayRect display_screen(void)            { return display_rect_of(ENV_SCREEN_RECT, 0); }
DisplayRect display_screen_available(void)  { return display_rect_of(ENV_SCREEN_AVAILABLE_RECT, 0); }

int display_screen_depth(void)
{
    return atoi(display_answer(ENV_SCREEN_DEPTH, 0));
}
