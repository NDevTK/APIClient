/* HTML §3.2.7 "The innerText and outerText properties", on HTMLElement.prototype.
 *
 * The getters return text as rendered, which is a fact of the box tree and the computed styles and of no used
 * length: which nodes generate boxes, each box's level, and css-text-3 §4.1's white space processing over each
 * inline formatting context. They run the style change event first, as any CSSOM View read does. The setters build
 * the rendered text fragment and place it through DOM §4.2.3's replace and replace all.
 *
 * Where Chrome 159.0.8154.112 and the section differ, the getters follow Chrome (Blink's
 * element_inner_text.cc): an element with `display: contents` is walked as a rendered one, a `select` or an
 * `option` contributes each option's `text` between line breaks whatever the options' display, and an `optgroup`'s
 * and an `option`'s boxes are block-level. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_INNER_TEXT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_INNER_TEXT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/animation/style_change_event.h"
#include "core/dom/selection.h"
#include "core/layout/box_tree.h"
#include "core/layout/layout_job.h"
#include "core/layout/text_transform.h"
#include "core/layout/white_space.h"

/* The members' declarations, once per agent, and their release. */
void inner_text_declare(JSContext *ctx);
void inner_text_free(void);
/* innerText and outerText on this realm's HTMLElement.prototype. */
void inner_text_install(JSContext *ctx, JSValueConst proto);
/* Trusted Types' partial interface HTMLScriptElement: `innerText` whose setter takes a TrustedScript, on this
   realm's HTMLScriptElement.prototype. */
void inner_text_install_script(JSContext *ctx, JSValueConst proto);

/* One Text node's rendered text: `[off, off + len)` of the context bytes. `len` is 0 for a node whose characters
   all collapsed away. */
typedef struct {
    const lxb_dom_node_t *node;
    size_t off, len;
} InnerTextItem;

/* The walk of the section's rendered text collection steps, held between rests, and of the inline formatting
   context a Text node's characters are processed in. */
typedef struct {
    StyleChangeWalk *walk;    /* the style change event's walk, a cache */
    LayoutJob *job;           /* owned; the walk's styles are asked on it */
    lxb_dom_node_t *root, *cur;
    bool begun, leaving;
    bool bounded;             /* only the text between `range`'s points is collected, as a selection copies it */
    SelectionPoints range;
    uint32_t unit;            /* the code units of `text` before `pos` */
    bool raw;                 /* step 1: the element is not being rendered, so its descendant text content */

    /* The results list, joined as it is made: `out` after `acc` (JS_UNDEFINED while nothing unknown was met),
       and the largest required line break count waiting for the next string. */
    char *out;
    size_t out_n, out_cap;
    bool any;
    uint8_t required;
    JSValue acc;

    /* The texts processed so far, by node: `tab` is an open-addressed index (position + 1) into `texts`. */
    InnerTextItem *texts;
    size_t texts_n, texts_cap;
    uint32_t *tab;
    size_t tab_cap;
    char *bytes;
    size_t bytes_n, bytes_cap;

    /* The context being processed: its block container (NULL for none), the box the walk is in and the next
       member of that box's sequence. */
    lxb_dom_element_t *container, *in;
    BoxTreeChild at;
    bool first;               /* `at` is not read yet: the first member of `in` */
    /* The characters being processed: a Text node (`text`, its record at `texts_n - 1`) or a generated box's. */
    const lxb_dom_node_t *text;
    lxb_dom_element_t *generated;
    size_t pos;
    WhiteSpaceRules rules;
    TextTransform transform;
    uint32_t last_cp;         /* the context's character before, for text_transform_piece */
    bool in_run;              /* css-text-3 §4.1.1: the character before was a collapsible space */
    bool line_start;          /* nothing rendered since the line's beginning */
    bool pending;             /* the context's last byte is a collapsible space no content has followed */
    size_t pending_text;      /* the record holding that byte, or SIZE_MAX for a generated box's */
} InnerTextRun;

void inner_text_run_visit(JSContext *ctx, InnerTextRun *s, JSStepVisit *v);
/* The rendered text between the points of `range`, a selection of a page's text, as a copy takes it (Blink's TextIterator):
   `s` is zeroed but for `acc`, JS_UNDEFINED, and is so again at the end. A step code to return, or 0 with `*text` a string or
   an unknown one (owned). */
int inner_text_selection_run(JSContext *ctx, JSStepHdr *hdr, InnerTextRun *s, const SelectionPoints *range, JSValue *text);

#endif
