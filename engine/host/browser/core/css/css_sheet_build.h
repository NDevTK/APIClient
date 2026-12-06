/* A CSS style sheet's rules built from its text a rest unit at a time: CSS Syntax 3 §5.4.3 "Parse a stylesheet"
 * over the text, resting at every REST_UNIT_CSS_PARSE_BYTES of it, then the rules built as CSSOM §6.4 rule
 * objects, resting at every REST_UNIT_CSSOM_INPUT of rule build input. A step machine that creates a sheet from
 * text (HTML §4.6.8.23's process the linked resource, HTML §4.2.6's update a style block) holds one in its state
 * and steps it between two rests; between them the flow is parked with that machine on its chain, so no script
 * of its world reads the partly built sheet.
 * The parse is a cache over the text and the count of rules built: a fork or a cold park sheds it, and the next
 * step parses the text again and passes over the rules already built. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_SHEET_BUILD_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_SHEET_BUILD_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"

typedef struct CssSheetBuildRun CssSheetBuildRun;

typedef struct {
    char             *text;    /* js_malloc'd, `text_n + 1` bytes (owned) */
    size_t            text_n;
    uint32_t          built;   /* rules, at any depth, built into the sheet */
    size_t            paid;    /* the input the next rule's partly built block has charged */
    JSValue           chain;   /* the enclosing-rule chain (css_rule.h's), owned; JS_UNDEFINED before the build */
    CssSheetBuildRun *pc;      /* re-derivable from `text` and `built` */
} CssSheetBuild;

/* Takes `text` (js_malloc'd in `ctx`, `text_n + 1` bytes, NUL-terminated). */
void css_sheet_build_init(CssSheetBuild *b, char *text, size_t text_n);
/* One rest unit of the build into `sheet`, whose rules list is empty before the first: true while more remain. */
bool css_sheet_build_step(JSContext *ctx, CssSheetBuild *b, JSValueConst sheet);
/* The whole build in one call, bracketing no rest unit, for a caller that cannot rest. */
void css_sheet_build_whole(JSContext *ctx, CssSheetBuild *b, JSValueConst sheet);
/* What an initialised build owns, for its machine's visit. */
void css_sheet_build_visit(JSContext *ctx, CssSheetBuild *b, JSStepVisit *v);
/* Frees what an initialised build owns, finished or not. */
void css_sheet_build_release(JSContext *ctx, CssSheetBuild *b);

#endif
