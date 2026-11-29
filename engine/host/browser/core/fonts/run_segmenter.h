/* Blink's RunSegmenter (third_party/blink/renderer/platform/fonts/shaping/run_segmenter.cc) for its script
 * dimension, ScriptRunIterator: the Unicode script of every code point of a text, with UAX #24's Common and
 * Inherited resolved into the run around them, so a shaper is handed runs of one script. A Common or
 * Inherited code point takes the script of the run it follows, or of the first run after it when none precedes;
 * a code point whose Script_Extensions holds the open run's script stays in it. Script properties are ICU's
 * (uscript_getScript, uscript_hasScript), the data Chromium reads.
 *
 * It is a step machine, one code point per step, so a caller rests between code points.
 *
 * Named residual. Not covered: ScriptRunIterator's paired-bracket rule (a closing bracket takes its opening
 * bracket's script) and RunSegmenter's orientation and emoji-presentation dimensions. Next diff builds: the
 * bracket stack over Bidi_Paired_Bracket. Absence shows as: a bracket between runs of two scripts shaped in
 * the run after it where Chrome shapes it with its partner. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_RUN_SEGMENTER_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_RUN_SEGMENTER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <unicode/uscript.h>

typedef struct {
    UScriptCode open;   /* the open run's script, or USCRIPT_COMMON before the first resolved one */
    size_t pending;     /* the first code point still waiting for a following script, or SIZE_MAX for none */
    size_t next;        /* the next code point to resolve */
} RunSegmenter;

void run_segmenter_begin(RunSegmenter *s);
/* Resolves `cps[s->next]`, writing `out[k]` for it and for any leading Common or Inherited code points it
   resolves; `n` is the text's length, and the step is taken while `s->next < n`. Past the last code point,
   a text that held no script resolves to Common throughout. */
void run_segmenter_step(RunSegmenter *s, const uint32_t *cps, size_t n, UScriptCode *out);
bool run_segmenter_done(const RunSegmenter *s, size_t n);

#endif
