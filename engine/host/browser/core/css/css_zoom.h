/* css-viewport-1 §4 "The zoom property": its grammar and computed value. The effective zoom scales each length where
   core/css/css_length.c makes it absolute, so layout and paint read scaled lengths; css_computed_value.h's readers for a page
   unscale them (§4.1 "DOM and CSSOM interaction").
   Named residual. Not covered: the document of a zoomed `iframe`, which Chrome 159.0.8154.112 lays out in a viewport divided by
   the zoom at a device pixel ratio multiplied by it; a size container query and `cqw` over a zoomed container; and a zoom that
   changes between two keyframes on an ancestor of lengths they set. Next diff builds: the container's effective zoom as an
   operand of the child navigable's viewport (core/frame/viewport.c). Absence shows as: a frame in a `zoom: 2` box showing twice
   as much of its page at its own size. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_ZOOM_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_ZOOM_H

/* `value` as the specified value of `zoom`, `<number [0,∞]> | <percentage [0,∞]>` and Chrome 159.0.8154.112's `normal`, or
   NULL outside that grammar. Owned by the caller. */
char *css_zoom_specified(const char *value);

#endif
