/* See css_sheet_build.h. */
#include "core/css/css_sheet_build.h"

#include "check.h"
#include "core/css/css_style_declaration.h"   /* CssomRulesRun, the parse a resting build steps */
#include "core/css/css_style_sheet.h"
#include "solver/rest_unit.h"

/* The cache: a parse of the build's text, and how many of its rules it has passed. */
struct CssSheetBuildRun {
    CssomRulesRun *run;
    uint32_t       at;
};

static void css_sheet_build_run_destroy(JSContext *ctx, void *p)
{
    CssSheetBuildRun *c = p;

    cssom_rules_run_end(c->run);
    js_free(ctx, c);
}

void css_sheet_build_init(CssSheetBuild *b, char *text, size_t text_n)
{
    DCHECK(b != NULL && text != NULL && text[text_n] == '\0',
           "a sheet build was given no state, or text that is not NUL-terminated at its length");
    b->text = text;
    b->text_n = text_n;
    b->built = 0;
    b->chain = JS_UNDEFINED;
    b->pc = NULL;
}

/* One parse rest unit, or when the parse has ended one build rest unit; `rests` brackets each in its unit, and
   a caller that cannot rest runs the build with no bound on a unit. */
static bool css_sheet_build_unit(JSContext *ctx, CssSheetBuild *b, JSValueConst sheet, bool rests)
{
    size_t k, input = 0;
    bool more = true;

    DCHECK(b != NULL && b->text != NULL, "a sheet build was stepped before css_sheet_build_init or after its release");
    if (b->pc == NULL) {
        b->pc = js_malloc(ctx, sizeof *b->pc);
        CHECK(b->pc != NULL, "OOM holding a style sheet's parse");
        b->pc->run = cssom_rules_run_begin(b->text, b->text_n);
        b->pc->at = 0;
    }
    if (!cssom_rules_run_parsed(b->pc->run)) {
        bool more_text;

        if (rests) rest_unit_begin(REST_UNIT_CSS_PARSE_BYTES);
        more_text = cssom_rules_run_parse_step(b->pc->run);
        if (rests) rest_unit_end();
        if (more_text) return true;
    }
    /* A cache re-derived after a fork or a cold park passes over what this build already made. */
    while (b->pc->at < b->built) {
        bool had = cssom_rules_run_emit_next(b->pc->run, NULL, NULL);

        DCHECK(had, "a re-derived style sheet parse holds fewer rules than the build had already made from the same "
                    "text — a parse is a function of its text, so the two cannot disagree");
        b->pc->at++;
    }
    if (JS_IsUndefined(b->chain)) {
        b->chain = JS_NewArray(ctx);
        CHECK(!JS_IsException(b->chain), "OOM holding a style sheet's rule build");
    }
    if (rests) rest_unit_begin(REST_UNIT_CSSOM_INPUT);
    for (k = 0; more && (!rests || k < rest_unit_items(REST_UNIT_CSSOM_INPUT)); k += input) {
        more = css_style_sheet_build_rules_step(ctx, sheet, b->chain, b->pc->run, &input);
        if (more) {
            b->built++;
            b->pc->at++;
        }
    }
    if (rests) rest_unit_end();
    if (more) return true;
    css_sheet_build_run_destroy(ctx, b->pc);
    b->pc = NULL;
    return false;
}

bool css_sheet_build_step(JSContext *ctx, CssSheetBuild *b, JSValueConst sheet)
{
    return css_sheet_build_unit(ctx, b, sheet, true);
}

void css_sheet_build_whole(JSContext *ctx, CssSheetBuild *b, JSValueConst sheet)
{
    while (css_sheet_build_unit(ctx, b, sheet, false)) {}
}

void css_sheet_build_visit(JSContext *ctx, CssSheetBuild *b, JSStepVisit *v)
{
    v->val(ctx, &b->chain);
    v->buf(ctx, (void **)&b->text, b->text ? b->text_n + 1 : 0);
    v->cache(ctx, (void **)&b->pc, css_sheet_build_run_destroy);
}

void css_sheet_build_release(JSContext *ctx, CssSheetBuild *b)
{
    if (b->pc) css_sheet_build_run_destroy(ctx, b->pc);
    b->pc = NULL;
    JS_FreeValue(ctx, b->chain);
    b->chain = JS_UNDEFINED;
    js_free(ctx, b->text);
    b->text = NULL;
}
