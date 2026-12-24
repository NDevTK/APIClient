/* solver/env_record.h — the instance's environment record: every value the host environment supplies that no path
 * computes, named by API and call, so that a re-execution, a resume and a re-fire answer it from the record and
 * never draw it again.
 *
 * The first ask of a draw takes it from the host and records it; every later ask, in any flow, answers the record.
 * A value stated before the first ask (a resumed residue's, a re-fire recipe's `E` entry, a host's environment
 * document) is adopted and answers the first ask too. The record is the instance's, not a flow's: every flow of one
 * instance runs under one environment, so no entry is COW state. This file holds the engine's only reads of host
 * state that reaches a page; each sits under the draw that records it. */
#ifndef ENGINE_HOST_SOLVER_ENV_RECORD_H
#define ENGINE_HOST_SOLVER_ENV_RECORD_H

#include <stdint.h>

#include "core/json_buf.h"

typedef enum {
    /* HR-TIME §4's wall clock: its unsafe current time at the instance's first ask, floored to a millisecond, as a
       decimal count of milliseconds since the Unix epoch. Call 0 is the one reading; core/timing/hr_time.c is its
       reader, and Date.now() and performance.timeOrigin are derived from it. */
    ENV_WALL_CLOCK,
    /* The display a document is presented on, in CSS pixels (core/frame/display.h, their reader and the
       modelled display's draw): the viewport's size, the device pixel ratio, the client window's rectangle,
       the output device's area and available area, and its colour depth. Call 0 is the display as the instance
       started, drawn or stated; the viewport's size and the window's rectangle also have later readings, call k
       being the person's k-th resize of the window presenting the instance, which the zone states with the act
       and the record never draws. Named residual. Not covered: later readings of the device pixel ratio and the
       screen's rectangles, which a window moved to another monitor changes. Next diff builds them as the same
       stated readings. Absence shows as `screen.width` and `devicePixelRatio` keeping the first monitor's after
       the window moves to another. */
    ENV_VIEWPORT_SIZE,
    ENV_DEVICE_SCALE_FACTOR,
    ENV_WINDOW_RECT,
    ENV_SCREEN_RECT,
    ENV_SCREEN_AVAILABLE_RECT,
    ENV_SCREEN_DEPTH,
    /* The platform the host presents, as the key of the followed Chromium's measured row for it (core/frame/
       followed_chromium.h): the OS the host runs on, which decides the user agent and navigator.platform
       (core/frame/navigator.c, their reader). Call 0 is the one reading; a host or a fixture harness states it. */
    ENV_PLATFORM,
    /* The key of every random value of this instance (core/crypto/random_source.h, its reader), as 64 lower-case
       hexadecimal digits. Call 0 is the one reading, which a host or a fixture harness states and no engine draws. It is
       the instance's secret: no result, recipe or message states it, and the zone keeps it beside a residue itself. */
    ENV_RANDOM_KEY,
    /* The machine's fonts and their configuration, by their hash (core/fonts/font_platform.h, its reader): call 0 is the one
       table a visit's instances ask, and call 1, where there is one, states that it was lost, and that what was asked from then on
       is of ENV_FONT_TABLE_BUILT_IN. ENV_FONT_TABLE_BUILT_IN, the modelled draw, is the fonts compiled into this binary, and a
       recipe without the entry rests on those. */
    ENV_FONT_TABLE,
    ENV_API_N
} EnvApi;

#define ENV_FONT_TABLE_BUILT_IN "built-in"

/* Draw `call` of `api`: the record's value, else the host's draw, recorded. Borrowed for the instance's life. A
   later call is only ever stated, so it is asserted held. */
const char *env_record_answer(EnvApi api, uint32_t call);
/* The latest call of `api` the record holds: 0 until a later reading is stated. */
uint32_t env_record_latest(EnvApi api);
/* Adopts the person's next reading of the window's display, `text` being one `viewport-size k <size>` line and one
   `window-rect k <rect>` line with k one past the record's latest viewport reading: answers NULL with `*call` set
   to k, or why `text` is not that reading, having adopted nothing. The text is the zone's, so a refusal is
   answered, never asserted on. */
const char *env_record_adopt_display_reading(const char *text, uint32_t *call);
/* Why `value` cannot be adopted as draw `call` of the API named `api`, or NULL when it can: a name this build does
   not have, a value outside that API's form, or a value other than the one the record already holds. The three
   are input (a residue, a recipe, a host's document), so they are refused, never asserted on. */
const char *env_record_refusal(const char *api, uint32_t call, const char *value);
/* Whether draw 0 of `api` was stated before its first ask (adopted), rather than drawn by the record or not yet
   asked. */
int env_record_stated(EnvApi api);
/* Adopts `value` (asserted adoptable by env_record_refusal); one equal to the record's is no change. */
void env_record_adopt(const char *api, uint32_t call, const char *value);
/* The host states this instance's environment (main.c's qjs_adopt_environment): every value a host would draw
   is among what it states, so the instance and every other the zone stated the same lines to read one
   environment, and a draw of a host value here is a value no other instance read. */
void env_record_host_states(void);
/* Adopts each entry of `text` in order, one `api call value` line each (the result's `environment`, as a host
   stores it beside a residue): answers NULL, or why the first refused line cannot be adopted, the lines before it
   having been adopted. The refusal is borrowed; a caller refuses the instance on it. */
const char *env_record_adopt_lines(const char *text);
/* A read of `api`'s value by the running flow's path, or, with no flow running, by the host for state every flow
   reads (a cookie's expiry received at host time). */
void env_record_note_read(EnvApi api);
/* Each entry the running flow's path, or the host on every path's behalf, has read: what its recipe states. */
void env_record_each_read(void (*fn)(const char *api, uint32_t call, const char *value, void *ud), void *ud);
/* The record as a JSON array of {api, call, value}: the document a host hands a later instance to run under it,
   which adds the random key it kept.
   Answers 0 when `b` was lost to a refusal. */
int env_record_json(JsonBuf *b);

#endif
