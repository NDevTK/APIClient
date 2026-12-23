/* HTML §13.4 "Parsing HTML fragments" — THE FRAGMENT PARSE, as one step machine. See fragment_parser.c.
 *
 * WHY IT IS A COMPONENT AND NOT A BLOCK INSIDE core/dom/element.c, WHERE IT WAS: the same sentence
 * core/dom/element.c already carries about §13.3's serialiser, one algorithm later. That file held the
 * SERIALISING walk until a second interface needed it, and the answer was a component (core/html/
 * fragment_serializer.c) rather than a second copy. §13.4's PARSE reached the same point the moment HTML §8.5.8
 * "The createContextualFragment() method" needed it: a Range is not an Element, so the machine could no longer
 * be reached through an Element member's magic, and the two ways out were to export a lexbor parser handle and a
 * SanitizerWalk through core/dom/element.h — a header most of core/dom includes — or to put §13.4 where §13.4
 * belongs. One algorithm, one component; the six members that parse markup are declarations over it and hold
 * no parse of their own.
 *
 * WHAT A MEMBER OWES IT: a state block whose FIRST FIELD is a FragmentParse (an IdlStepDecl's size is a
 * compile-time constant, which is the same contract core/dom/range.h's two exported machines state), the
 * stages below in its `steps` list, and `fragment_parse_visit` / `_release` / `_unforkable` on its
 * declaration. A member that names one of those and not the others has half a declaration. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_FRAGMENT_PARSER_H
#define ENGINE_HOST_BROWSER_CORE_HTML_FRAGMENT_PARSER_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/html/html.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/idl_args.h"
#include "core/html/trusted_types.h"
#include "core/html/sanitizer.h"
#include "core/html/xml_fragment.h"
#include "core/dom/node_insert.h"
#include "core/dom/node_replace.h"
#include "core/svg/svg_load_event.h"

/* Where the parsed nodes go: the DOM §4.2.3 algorithm each member runs over the fragment, around `anchor`.
   REPLACE_ALL is replace all within anchor (§8.5.5 step 5, §8.6.4 set and filter HTML's last step); REPLACE is
   replace anchor within its parent (§8.5.6 step 7); BEFORE, AFTER and FIRST_CHILD are §8.5.7 step 6's inserts
   and CHILDREN its append; RETURN places nothing (§8.5.8 returns the fragment). */
enum { FRAG_INTO_CHILDREN = 0, FRAG_INTO_BEFORE, FRAG_INTO_AFTER, FRAG_INTO_FIRST_CHILD, FRAG_INTO_REPLACE,
       FRAG_INTO_REPLACE_ALL, FRAG_INTO_RETURN };

/* HTML §13.2.4.5 "Other parsing state flags"' PARSER SCRIPTING MODE — the two values §13.4 admits, which its
   own first step asserts ("Assert: scriptingMode is either Inert or Fragment"). Normal and Disabled are the
   other two and belong to a DOCUMENT parse, which is why they are not here: a member reaching this machine is
   invoking the fragment parsing algorithm steps, whose signature is
   `(target, markup, scriptingMode = Inert)` — HTML §8.5.5 "The innerHTML property".
     INERT — §13.2.4.5 verbatim: "Scripts are enabled, however they are marked as already started, essentially
   preventing them from executing. This is the default mode of the HTML fragment parsing algorithm." Four of
   the six members pass nothing and get it.
     FRAGMENT — §13.2.4.5 verbatim: "Scripts are executed as soon as they are inserted into the document as
   part of a the HTML fragment parsing algorithm, ignoring async and defer attributes. This mode is used by
   createContextualFragment()." Two members reach it: HTML §8.5.8 "The createContextualFragment() method" step
   7 passes it outright, and HTML §8.6.4 "Sanitization algorithms"' set and filter HTML step 6 passes it when
   `options["runScripts"]` is true (step 5 is what sets scriptingMode to Inert; step 6 is what overrides it).
   IT IS THE MEMBER'S TO STATE AND NEVER THE MACHINE'S TO INFER. A predicate here — "is this parse the one
   whose scripts run?" — would be one fact answered from one place for every caller, and the two callers'
   answers come from different sections. */
typedef enum { FRAG_SCRIPTING_INERT = 0, FRAG_SCRIPTING_FRAGMENT = 1 } FragScriptingMode;

/* WHERE THIS MACHINE RESTS. The six members that parse markup are the same shape — a few leading steps of
   their own, then "let fragment be the result of invoking the fragment parsing algorithm steps", then either a
   placement or a return — so the stages after the entry belong to those two operations and each member's
   declaration names them in ITS OWN numbering. The placement's DOM §4.2.3 blocks follow these, insert first:
   createContextualFragment declares none of them and insertAdjacentHTML only the insert block, and the
   driver's check is what says so if the shared machine ever reaches a stage past a member's list.
   ONE LIST FOR ONE MACHINE. A stage of a shared machine is ONE rest point, so it carries ONE label naming
   every section that reaches it; which member a parked flow is in is what the declaration's `algorithm` says.
   Splitting the wording per member would be two statements of one stage, which is the drift the X-list exists
   to prevent. */
#define FRAG_STAGES(X) \
    X(FRAG_TRUSTED, "HTML §8.5.5 / §8.5.6 / §8.5.7 step 1 / §8.5.2 setHTMLUnsafe step 1 / §8.5.8 " \
                    "createContextualFragment step 1 (get trusted type compliant string with TrustedHTML and " \
                    "this sink), which is where Trusted Types §3.7's default-policy callback runs") \
    X(FRAG_START, "HTML §8.5.5 innerHTML setter steps 2-3 / §8.5.6 outerHTML setter steps 2-5 / §8.5.7 " \
                  "insertAdjacentHTML steps 2-4 / §8.5.8 createContextualFragment steps 2-6 / §8.5.2 " \
                  "setHTMLUnsafe step 2 and §8.6.4 \"Sanitization algorithms\"' set and filter HTML " \
                  "steps 1-6 (the target the fragment is parsed against)") \
    X(FRAG_FEED,  "HTML §8.5.5 step 4 / §8.5.6 step 6 / §8.5.7 step 5 / §8.5.8 step 7 / §8.6.4 " \
                  "\"Sanitization algorithms\"' set and filter HTML step 7 " \
                  "(the fragment parsing algorithm), one byte per step") \
    X(FRAG_XML,   "HTML §14.4 \"Parsing XML fragments\"' XML fragment parsing algorithm steps 5-11, which " \
                  "§8.5.5's fragment parsing algorithm steps step 2 sends every one of those members to when " \
                  "the target's node document is an XML document (one parse item, or one of step 9's " \
                  "newChildren, per step)") \
    X(FRAG_FRAGMENT, "HTML §13.4 \"Parsing HTML fragments\" step 17 (the parser's root insertion target is " \
                     "step 16's fragment: one of root's children into it per step)") \
    X(FRAG_SVG_LOAD, "SVG 2 §15.2 \"Supported events\"' `load`, which Chrome sends each nested `svg` element " \
                     "the parse popped, before the fragment is placed (core/svg/svg_load_event.c)") \
    X(FRAG_DONE,  "HTML §8.5.5 step 5 / §8.5.6 step 7 / §8.5.7 step 6 / §8.5.8 step 7 / §8.6.4 " \
                  "\"Sanitization algorithms\"' set and filter HTML step 9 (the fragment is placed or returned)")
/* THE PLACEMENT'S STAGES, after the shared ones: insertAdjacentHTML declares the insert block, and the members
   that replace declare both lists. */
#define FRAG_INSERT_STAGES(X) \
    NODE_INSERT_ALGO_STAGES(X, FRAG_IN, "HTML §8.5.7 insertAdjacentHTML step 6 (insert fragment, or append " \
                                        "fragment's pre-insert step 4)")
#define FRAG_REPLACE_STAGES(X) \
    NODE_REPLACE_ALL_ALGO_STAGES(X, FRAG_RA, "HTML §8.5.5 innerHTML setter step 5 / §8.6.4 set and filter " \
                                             "HTML (replace all with fragment within target)") \
    NODE_REPLACE_ALGO_STAGES(X, FRAG_RP, "HTML §8.5.6 outerHTML setter step 7 (replace this with fragment " \
                                         "within this's parent)")
/* AND §8.6.4 set and filter HTML's FILTER, whose stages are sanitizer.h's own X-list. They belong to the members that FILTER —
   §8.5.2's setHTML and setHTMLUnsafe — and are numbered after this machine's because the walk runs between the
   parse and the placement. The base travels to the walk as SAN_CHILD so neither file states the offset. */
enum { IDL_STEP_STAGE_BASE(FRAG_STAGES)
       FRAG_STAGES(JS_STEP_STAGE_ENUM) FRAG_INSERT_STAGES(JS_STEP_STAGE_ENUM)
       FRAG_REPLACE_STAGES(JS_STEP_STAGE_ENUM) SANITIZE_STAGES(JS_STEP_STAGE_ENUM) };

/* The parse in progress, a cache over the markup — see fragment_parser.c. */
typedef struct FragParseCache FragParseCache;

typedef struct {
    uint8_t where;
    /* HTML §13.4's `allowDeclarativeShadowRoots`, which the two Unsafe members pass TRUE and every other
       fragment parse passes false. It rides the state because the step that acts on it — §13.2.6.4.4's
       template start tag, run over the finished fragment — is stages away from the one that read it. */
    uint8_t allow_declarative;
    /* §13.2.4.5's PARSER SCRIPTING MODE, one of the two values above, for the same reason
       `allow_declarative` rides here: the step that acts on it is §13.2.6.4.4's `script` start tag, run over
       the finished fragment at the FRAG_FEED boundary, and the member that chose it is stages behind. */
    uint8_t scripting;
    /* STEP 1's ANSWER, held across the stage boundary (owned). It is the compliant string and not the
       argument: step 1 unwraps a TrustedHTML, and Trusted Types §3.7's default policy returns a value different
       from the one passed in. */
    JSValue compliant;
    TrustedTypesCompliantRun tt;  /* step 1's request, until FRAG_START */
    FragParseCache *pc;           /* THIS parse's parser and position, NULL until FRAG_FEED builds it */
    char   *html;                 /* the markup, owned: the parser is handed slices of it across suspensions */
    size_t  len;
    lxb_dom_element_t *context;
    /* §8.5.6 STEP 5's / §8.5.7 STEP 4's / §8.5.8 STEP 6's `body`, when there is one: an element this machine
       CREATED to be the parse context and that is in no tree, so this machine has to destroy it. Owned, and
       released on the throw path too. The three steps differ in WHEN they create one — a DocumentFragment
       parent for §8.5.6, a non-Element or `<html>` context for §8.5.7, a null or `<html>` element for §8.5.8 —
       and agree exactly on what it is, which is why one field carries all three. */
    lxb_dom_element_t *own_context;
    lxb_dom_node_t *anchor;
    lxb_dom_node_t *frag;         /* the parse's private root (owned), until FRAG_FRAGMENT has emptied it */
    lxb_dom_node_t *fragment;     /* §13.4 step 16's DocumentFragment; the flow's delta owns it */
    uint8_t fragment_baseline;    /* `fragment` was made with capture off, so no delta owns it and this does */
    NodeInsertState in;           /* FRAG_IN's insert */
    NodeReplaceAllState ra;       /* FRAG_RA's replace all */
    NodeReplaceState rp;          /* FRAG_RP's replace */
    /* §8.6.4 set and filter HTML's STEPS 4 AND 8. `san_config` is the canonical configuration the options resolved to, held from
       step 4 (which reads the options, before the parse) until step 8 hands it to the walk that consumes it;
       `sanitize` is whether this member filters at all, which is what tells §8.5.5's innerHTML setter,
       §8.5.7's insertAdjacentHTML and §8.5.8's createContextualFragment — none of which is
       `set and filter HTML` — from the three that are. */
    JSValue san_config;
    uint8_t sanitize;
    uint8_t safe;               /* §8.6.4 set and filter HTML's own `safe` argument — true for the two `setHTML` members */
    SanitizerWalk san;
    /* HTML §8.5.5's fragment parsing algorithm steps STEP 2 — "If target's node document is an XML document,
       then return the result of invoking the XML fragment parsing algorithm given target and markup". The
       answer is taken at fragment_parse_begin, which is the one point all six members converge on, and RIDES
       the state because the step that acts on it is a stage away. `xf` is §14.4's own machine and is inert
       (all-zero, owning nothing) for every HTML parse. */
    uint8_t          is_xml;
    XmlFragmentParse xf;
    /* Whether this member's parse sends the nested svg elements' `load` (FRAG_SVG_LOAD): true from
       fragment_parse_begin, cleared by a member Chrome parses without sending it. */
    uint8_t       svg_load;
    SvgParseLoads svg;
} FragmentParse;

/* THE THREE HALVES OF THE OWNERSHIP DECLARATION a member puts on its IdlStepDecl. See core/idl_args.h for why
   `visit` is the ONE list and `release` is only what a declaration cannot name: the parse's private tree and its
   XML parse, which no world but this machine's holds, so a member declares it as its `dropped` too. */
void fragment_parse_visit(JSContext *ctx, void *st, JSStepVisit *v);
void fragment_parse_release(JSContext *ctx, void *st);
const char *fragment_parse_unforkable(const void *st);
/* Why the page's code must not run at `stage`: every stage between FRAG_START and FRAG_DONE is inside HTML
   §8.5.5's operation, whose parse runs no script and whose placement runs the page's code only in DOM §4.2.3
   insert's post-connection steps, after every node is inserted — that is, after FRAG_DONE. FRAG_SVG_LOAD is
   the one exception: Chrome runs the nested svg elements' `load` listeners there. */
const char *fragment_parse_script_forbidden(int stage, const void *st);

/* The markup a fragment parse runs over: a string's own bytes, or for an unknown its example's (the real
   operation runs on the example), or the empty string where the unknown carries none. `markup` is a String or a
   concolic, which the member's IDL conversion guarantees. Freed with JS_FreeCString; NULL with a throw live. */
const char *fragment_markup_cstr(JSContext *ctx, JSValueConst markup);

/* Set the machine up for a parse of `html` into `where` around `anchor`, parsed in `context`'s tree-building
   context, under §13.2.4.5's `scripting` mode, and create §13.4 step 16's fragment in context's node document.
   `html` is COPIED because the JSString it came from is released before the first suspension. The member sets
   `hdr->stage = FRAG_FEED` and yields. */
void fragment_parse_begin(JSContext *ctx, FragmentParse *s, lxb_dom_element_t *context, lxb_dom_node_t *anchor,
                          int where, const char *html, bool allow_declarative, FragScriptingMode scripting);

/* The end of the parse, and of §8.6.4's filter, which resumes into it from the sanitizer walk: FRAG_FRAGMENT
   next. */
void fragment_parse_placement(FragmentParse *s, JSStepHdr *hdr);

/* ONE STEP of the parse-and-place. Returns JS_STEP_YIELD while there is more, JS_STEP_CALL at FRAG_SVG_LOAD's
   dispatch, 0 when the fragment is placed (or, for FRAG_INTO_RETURN, is `fragment`), or JS_STEP_ABRUPT having
   thrown. Every caller is a member body that returns whatever this returns; `cb_result` is the answer its last
   request delivered, and is consumed. */
int fragment_parse_step(JSContext *ctx, JSStepHdr *hdr, FragmentParse *s, JSValue cb_result, JSValue **out_cb,
                        int *out_argc);

#endif
