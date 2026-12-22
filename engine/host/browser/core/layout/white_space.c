/* See core/layout/white_space.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/layout/control_text.h"
#include "core/layout/white_space.h"

/* §3's value on `el`, as those three answers. `normal` collapses and wraps; `nowrap` "collapses white space;
   but like pre, it does not allow wrapping"; `pre-line` collapses spaces and tabs while §4.1.3 preserves its
   segment breaks, and wraps; `pre` "prevents user agents from collapsing sequences of white space", preserves
   segment breaks "as forced line breaks", and "lines only break at forced line breaks"; `pre-wrap` "preserves
   white space; but like normal, it allows wrapping"; `break-spaces` is pre-wrap except that preserved white
   space "always takes up space, including at the end of the line" and a "soft wrap opportunity exists after
   every preserved white space character". */
WhiteSpaceRules white_space_rules(lxb_dom_element_t *el)
{
    char *ws;
    WhiteSpaceRules w = { TEXT_RUN_SPACE_COLLAPSIBLE, false, true };
    bool known = true;

    /* The one text of a field or a drop-down box is its inner element's, which Chrome's sheet makes `white-space: pre`. */
    if (control_text_kind(el) == CONTROL_TEXT_FIELD || control_text_kind(el) == CONTROL_TEXT_MENU_LIST)
        return (WhiteSpaceRules){ TEXT_RUN_SPACE_PRESERVED, true, false };
    ws = css_computed_value(el, "white-space");

    if (strcmp(ws, "nowrap") == 0) w.wraps = false;
    else if (strcmp(ws, "pre-line") == 0) w.preserve_breaks = true;
    else if (strcmp(ws, "pre") == 0) { w.space = TEXT_RUN_SPACE_PRESERVED; w.preserve_breaks = true; w.wraps = false; }
    else if (strcmp(ws, "pre-wrap") == 0) { w.space = TEXT_RUN_SPACE_HANGS; w.preserve_breaks = true; }
    else if (strcmp(ws, "break-spaces") == 0) { w.space = TEXT_RUN_SPACE_BREAKS; w.preserve_breaks = true; }
    else if (strcmp(ws, "normal") != 0) known = false;
    /* Freed before the crash, not inside it: a DFAIL is compiled out in release and control falls through it,
       so a `free` on each side would be a double free only a release build reaches. */
    free(ws);
    if (!known)
        DFAIL("a computed `white-space` is none of css-text-3 §3's six values. The cascade computes this "
              "property to a keyword of its own row, so a seventh spelling is a value that row gained and "
              "this component must give its three answers for");
    return w;
}

/* Whether §4.1.1 collapses this character, for an element whose white space collapses. The four have
   different reasons:
     U+0020 SPACE: §4.1.1's "collapsible spaces".
     U+0009 TAB: §4.1.1 step 3, "every collapsible tab is converted to a collapsible space (U+0020)".
     U+000A LF: the segment break. css-text-3 §4 "White Space Processing & Control Characters": "each line feed
       (U+000A) is treated as a segment break"; step 1 and §4.1.3 then reduce it to a space.
     U+000D CR: not a segment break ("they are not treated as segment breaks") but "treated identically to
       spaces (U+0020) in all respects" (§4); reachable only through the DOM API, since HTML §13.2.3.5
       "Preprocessing the input stream" normalises it away in a parse.
   U+000C FORM FEED is content: §4's other control characters "must be rendered as a visible glyph", and its
   [UAX14] class BK makes the break after it forced (§5.5). This is not a Line_Break class test because the two
   questions differ per character: TAB is collapsible and class BA, CR collapsible and class CR, FF content and
   class BK. */
static bool ws_is_collapsible(uint32_t cp)
{
    return cp == 0x0020 || cp == 0x0009 || cp == 0x000A || cp == 0x000D;
}

WhiteSpaceStep white_space_step(const WhiteSpaceRules *r, uint32_t cp, bool *in_run)
{
    /* §4.1.3: under `pre` and `pre-line` "segment breaks are not collapsible and are instead transformed into a
       preserved line feed (U+000A)", which §3 makes a forced line break. */
    if (cp == 0x000A && r->preserve_breaks) {
        *in_run = false;
        return WHITE_SPACE_FORCED_BREAK;
    }
    if (!ws_is_collapsible(cp)) {
        *in_run = false;
        return WHITE_SPACE_CHARACTER;
    }
    /* §4.1.1's second bullet, for the three preserving values. A CR is "treated identically to spaces (U+0020) in
       all respects" (§4). */
    if (r->space != TEXT_RUN_SPACE_COLLAPSIBLE) {
        *in_run = false;
        return WHITE_SPACE_SPACE;
    }
    /* §4.1.1 step 4: "any collapsible space immediately following another collapsible space … is collapsed to have
       zero advance width". */
    if (*in_run) return WHITE_SPACE_COLLAPSED;
    *in_run = true;
    return WHITE_SPACE_SPACE;
}
