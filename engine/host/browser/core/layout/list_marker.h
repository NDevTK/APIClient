/* css-lists-3 §3 "Markers": whether a list item's ::marker generates a box (css-lists-3 §3.2 "Generating Marker
 * Contents"), where that box is placed (§3.5 "Positioning Markers: The list-style-position property") and what it draws.
 * core/layout/box_tree.h yields a marker member for exactly the items this answers true for.
 *
 * It is asked of any element: css-lists-3 §3.1 "The ::marker Pseudo-Element" says "Marker boxes only exist for
 * list items". An unknown <counter-style-name> acts as `decimal` (css-counter-styles-3 §5), so every `list-style-type`
 * but `none` defines a marker string.
 *
 * An inside marker is its ::marker record as the first node of the item's sequence, an inline box laid out and painted as a
 * ::before is; an outside one is on no line, and core/paint/box_paint.c places it by the measures below. Blink's ListMarker
 * draws `disc`, `circle`, `square` and the two disclosure styles as symbols of the marker's font and every other style as
 * text. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LIST_MARKER_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LIST_MARKER_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

/* Whether `el`'s ::marker generates a box: false for a non-list-item, for a list item whose ::marker computes
   `content: none`, and for one on §3.2's last arm ("The marker box has no contents and ::marker does not
   generate a box"); true on one of its first three. */
bool list_marker_box_generated(lxb_dom_element_t *el);

/* The styles the entry above reads, asked under the caller's resting drive: `el`'s, and its ::marker's where
   `el` is a list item. False ("not yet") at the first that parked. */
bool list_marker_box_generated_ask(lxb_dom_element_t *el);

/* `el`'s ::marker as a style subject (core/dom/pseudo_element.h), borrowed from the held cascade record. */
lxb_dom_element_t *list_marker_pseudo_element(lxb_dom_element_t *el);

/* css-lists-3 §3.5's two values. `inside`: "The ::marker is an inline element at the start of the list item’s
   contents." `outside`, for a list item that is a block container: "the marker box is a block container and
   is placed outside the principal block box". */
typedef enum {
    LIST_MARKER_POSITION_INSIDE,
    LIST_MARKER_POSITION_OUTSIDE
} ListMarkerPosition;

/* Where `list_item`'s marker box is placed — §3.5 read off the list item's computed `list-style-position`,
   after the property's own arm "If the list item is an inline box: this value is equivalent to inside".
   `list_marker_box_generated(list_item)` must be true; asserted. */
ListMarkerPosition list_marker_position(lxb_dom_element_t *list_item);

/* `el`'s ::marker record where it is a box inside `el`, NULL where `el` has no marker or an outside one. The ask reads what it
   and list_marker_is_outside read, and the record's own style. */
lxb_dom_element_t *list_marker_inside(lxb_dom_element_t *el);
bool list_marker_is_outside(lxb_dom_element_t *el);
bool list_marker_ask(lxb_dom_element_t *el);

/* Of ::marker record `marker`: whether its computed `content` is `normal`, so that its item's list style fills it, and then
   the text that style gives it, empty for a symbol. The text is OWNED (free). A list item's style counts where that text shows
   the item's number, which the counters walk reads (core/layout/counters_attachment_context.h). */
bool list_marker_content_is_normal(lxb_dom_element_t *marker);
char *list_marker_text(lxb_dom_element_t *marker);
bool list_marker_counts(lxb_dom_element_t *list_item);

/* The symbol a marker is drawn as, and the box it fills: from the marker box's start edge, from the baseline up, and as wide
   as it is high. */
typedef enum {
    LIST_MARKER_SYMBOL_NONE,
    LIST_MARKER_SYMBOL_DISC,
    LIST_MARKER_SYMBOL_CIRCLE,
    LIST_MARKER_SYMBOL_SQUARE,
    LIST_MARKER_SYMBOL_DISCLOSURE_OPEN,
    LIST_MARKER_SYMBOL_DISCLOSURE_CLOSED
} ListMarkerSymbol;
typedef struct { CssPx start, above, size; } ListMarkerSymbolBox;
ListMarkerSymbol list_marker_symbol(lxb_dom_element_t *marker);
ListMarkerSymbolBox list_marker_symbol_box(lxb_dom_element_t *marker);

/* The image of ::marker record `marker` where its item's `list-style-image` gives it one, which has no size while it loads.
   It stands on the baseline, LIST_MARKER_IMAGE_PADDING before the item's text. */
#define LIST_MARKER_IMAGE_PADDING 7
typedef struct {
    char *url;   /* OWNED (free) where the answer is true */
    CssPx width, height;
} ListMarkerImage;
bool list_marker_image(lxb_dom_element_t *marker, ListMarkerImage *out);

/* How wide an inside symbol marker is between its margins' outer edges, its natural width as a replaced box on the line. */
CssPx list_marker_symbol_inside_width(lxb_dom_element_t *marker);
/* How far before the list item's border edge an outside marker's box begins, whose text is `width` wide. */
CssPx list_marker_outside_offset(lxb_dom_element_t *marker, CssPx width);

#endif
