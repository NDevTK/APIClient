/* THE SVG TRANSFORMABLE DOCUMENT (`svgtransformable`): css-transforms-1 §2 Terminology's second category of
   transformable element and §4's used transform-origin, read through getComputedStyle. `#r` and `#g` are SVG
   renderable elements and `#lg` a paint server, so §4's `Applies to: transformable elements` holds and the
   resolved value is the used one, `0 0` by §4's UA rule for SVG elements without a CSS layout box. `#ts` is a
   descendant of a text content element (inside `defs`, so the painter's unbuilt SVG text is not reached when the
   viewport reads below wait for layout) and `#d` a never-rendered `desc`, outside both categories, so theirs is
   the computed value, the same UA rule's. The outermost `#s` and the `div` `#b` are the first category: the
   initial `50% 50%` of a 100px square, and `10px 25%` of a 40x20 border box. `#c1` to `#g1` resolve percentages
   against css-transforms-1 §5's reference box of an SVG element: a fill box, the nearest viewport (an outermost
   one and a viewBox), a content box used as a fill box, an unstroked stroke box, and a group's fill box around a
   scaled child. Spaces are written as `_`.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SVGTRANSFORMABLE_H
#define ENGINE_HOST_FIXTURE_SVGTRANSFORMABLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SVGTRANSFORMABLE[] =
    "<!doctype html><html><body style=\"margin:0\">"
    "<svg id=s width=\"100\" height=\"100\">"
    "<g id=g><rect id=r width=\"10\" height=\"10\" style=\"transform:rotate(10deg)\"/></g>"
    "<defs><text>x<tspan id=ts style=\"transform:scale(2)\">y</tspan></text></defs>"
    "<linearGradient id=lg style=\"transform:scale(2)\"/>"
    "<desc id=d style=\"transform:scale(2)\"></desc>"
    "<circle id=c1 cx=\"30\" cy=\"40\" r=\"10\" style=\"transform-box:fill-box;transform-origin:50%\"/>"
    "<rect id=r1 x=\"10\" y=\"20\" width=\"20\" height=\"10\" style=\"transform-origin:50% 50%\"/>"
    "<rect id=r2 x=\"10\" y=\"20\" width=\"20\" height=\"10\" style=\"transform-box:content-box;"
    "transform-origin:25% 100%\"/>"
    "<svg x=\"10\" y=\"10\" width=\"50\" height=\"40\" viewBox=\"5 5 100 80\">"
    "<rect id=r4 width=\"10\" height=\"10\" style=\"transform-origin:50% 50%\"/></svg>"
    "<rect id=r6 x=\"10\" y=\"20\" width=\"20\" height=\"10\" style=\"transform-box:stroke-box;"
    "transform-origin:50% 50%\"/>"
    "<g id=g1 style=\"transform-box:fill-box;transform-origin:50% 50%\">"
    "<rect x=\"10\" y=\"20\" width=\"20\" height=\"10\" style=\"transform:scale(2)\"/></g>"
    "</svg>"
    "<div id=b style=\"width:40px;height:20px;transform-origin:10px 25%\"></div>"
    "<script>"
    "function so(id) { return getComputedStyle(document.getElementById(id)).transformOrigin.replace(/ /g, '_'); }"
    "fetch('/api/svgtransformable?r=' + so('r') + '&g=' + so('g') + '&lg=' + so('lg') + '&ts=' + so('ts') +"
    "      '&d=' + so('d') + '&s=' + so('s') + '&b=' + so('b') + '&c1=' + so('c1') + '&r1=' + so('r1') +"
    "      '&r2=' + so('r2') + '&r4=' + so('r4') + '&r6=' + so('r6') + '&g1=' + so('g1'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
