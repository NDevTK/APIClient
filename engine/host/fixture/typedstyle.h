/* The typed style document: css-cascade-5 §4.4 "Computed Values" held per element and read by layout (css-grid-1 §8.3's
   grid lines, css-transforms-1 §3's transform and css-transforms-2 §5's translate). One read of each box is made before
   the page forks on `location.hash`, so every value is held typed when the two worlds' declarations part; each world
   then reads its own boxes, writes again and reads again. In a grid of three 100px columns the item is at 0, then at
   200 in the `#three` world and at 100 in the other, then at 0; the moved box is at 0, then at 40 or 7, then at 5.
   `inherit` reads the parent's value, and a value outside the grammar computes to the initial one.
   One of test_forced.c's exploring documents (TF_DOCS); it ends with TF_CANVAS_INK. */
#ifndef ENGINE_HOST_FIXTURE_TYPEDSTYLE_H
#define ENGINE_HOST_FIXTURE_TYPEDSTYLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TYPEDSTYLE[] =
    "<!doctype html><html><body>"
    "<div id=tsG style=\"display:grid;width:300px;grid-template-columns:100px 100px 100px\">"
    "<div id=tsI style=\"height:10px\"></div></div>"
    "<div id=tsP style=\"width:300px;perspective:100px;transform-style:preserve-3d;grid-row-start:named 2\">"
    "<div id=tsT style=\"width:100px;height:10px;rotate:var(--none)\"></div></div>"
    "<script>"
    "var tsG = document.getElementById('tsG'), tsI = document.getElementById('tsI');"
    "var tsT = document.getElementById('tsT'), tsP = document.getElementById('tsP');"
    "function tsAt(el, of) {"
    "  return Math.round(el.getBoundingClientRect().left - of.getBoundingClientRect().left);"
    "}"
    "var tsBefore = tsAt(tsI, tsG) + ',' + tsAt(tsT, tsP);"
    "var tsArm = location.hash === '#three' ? 'three' : 'two';"
    "tsI.style.gridColumnStart = tsArm === 'three' ? '3' : '2';"
    "if (tsArm === 'three') tsT.style.translate = '40px'; else tsT.style.transform = 'translateX(7px)';"
    "var tsMid = tsAt(tsI, tsG) + ',' + tsAt(tsT, tsP);"
    "var tsText = getComputedStyle(tsI).gridColumnStart + ',' + getComputedStyle(tsT).translate + ',' +"
    "             getComputedStyle(tsT).transform.split(',')[0];"
    "tsI.style.gridColumnStart = 'auto';"
    "tsT.style.translate = '5px'; tsT.style.transform = 'none';"
    "var tsAfter = tsAt(tsI, tsG) + ',' + tsAt(tsT, tsP);"
    "tsT.style.perspective = 'inherit'; tsT.style.transformStyle = 'inherit';"
    "tsT.style.gridRowStart = 'inherit';"
    "var tsC = getComputedStyle(tsT);"
    "fetch('/api/typedstyle/' + tsArm + '?before=' + tsBefore + '&mid=' + tsMid + '&text=' +"
    "      encodeURIComponent(tsText) + '&after=' + tsAfter + '&inherit=' + encodeURIComponent(tsC.perspective +"
    "      ',' + tsC.transformStyle + ',' + tsC.gridRowStart + ',' + tsC.rotate));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
