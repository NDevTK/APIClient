/* css-text-3 §4.1.1 "Phase I: Collapsing and Transformation", one character at a time: what the `white-space` of a
 * character's element makes of it, for the readers that collect an inline formatting context's text
 * (core/layout/text_run.h, which measures it, and core/html/inner_text.h, which returns it). Phase II's trimming at a
 * line's ends is each reader's own, since only the measurement has lines. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_WHITE_SPACE_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_WHITE_SPACE_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

/* What css-text-3 §4.1 makes of a white space character (a space or a tab; a segment break is a forced break or
   a space by then), which decides how it meets a line's two ends in §4.1.2:
     COLLAPSIBLE  §4.1.1's surviving space of a collapsed run: removed at the beginning and at the end of a line.
     PRESERVED    preserved in text that does not wrap (`pre`): content like any other character.
     HANGS        `preserve` in text that wraps (`pre-wrap`): kept at the beginning of a line; at the end it hangs, so it keeps its advance and
                  is left out of the line's size (its fit, and min-content). §4.1.2 hangs it conditionally before
                  a forced break, which counts it in max-content.
     BREAKS       `break-spaces`: "cannot hang nor have their advance width collapsed", and there is a soft wrap
                  opportunity after each one. */
typedef enum {
    TEXT_RUN_SPACE_NONE = 0,
    TEXT_RUN_SPACE_COLLAPSIBLE,
    TEXT_RUN_SPACE_PRESERVED,
    TEXT_RUN_SPACE_HANGS,
    TEXT_RUN_SPACE_BREAKS,
} TextRunSpace;

/* css-text-3 §3 "White Space and Wrapping: the white-space property"'s value on one element. */
typedef struct {
    TextRunSpace space;     /* what a space or a tab is under this value */
    bool preserve_breaks;   /* §4.1.3: "segment breaks are not collapsible" */
    bool wraps;             /* §3: "lines may wrap at allowed soft wrap opportunities" */
} WhiteSpaceRules;
WhiteSpaceRules white_space_rules(lxb_dom_element_t *el);

typedef enum {
    WHITE_SPACE_CHARACTER = 0,   /* not white space: the character itself */
    WHITE_SPACE_SPACE,           /* a surviving space of the rules' `space` kind */
    WHITE_SPACE_COLLAPSED,       /* collapsed into the space before it */
    WHITE_SPACE_FORCED_BREAK     /* §4.1.3's preserved line feed */
} WhiteSpaceStep;

/* What Phase I makes of `cp` under `r`. `*in_run` says whether the character before it, in this inline formatting
   context and whatever its element, was in a collapsible run; it is updated, and the reader clears it at any content
   that is not text. */
WhiteSpaceStep white_space_step(const WhiteSpaceRules *r, uint32_t cp, bool *in_run);

#endif
