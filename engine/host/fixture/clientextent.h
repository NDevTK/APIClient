/* THE CLIENT EXTENT DOCUMENT. One of test_forced.c's exploring documents (its TF_DOCS table). CSSOM VIEW §6's
   `clientHeight` of a box with a hundred and twenty 10px children and 5px of padding is its padding edge, 1210px,
   and that box's §10.6.3 content-based height lays out boxes whose work is more than one activation of a resting
   drive spends (solver/rest_unit.h's REST_UNIT_LAYOUT_WORK), so the read rests at least once
   (`_layoutClientExtentRests`); each read whose rest is counted follows a write (`wrote`), so it lays out anew. An `inline-block` holding children 10px to 80px wide with 3px of padding is 86px
   wide by §10.3.9's shrink-to-fit. A `span` is inline, so step 1 answers 0. §6's getBoundingClientRect() of the
   first box is its 1210px border area, on a job of its own, so it rests at least once too
   (`_layoutClientRectsRests`), and the `span`'s getClientRects() is its one line fragment. CSSOM VIEW §9's Range
   members over the first box rest on a job of their own (`_layoutRangeRectsRests`): a range selecting the box has
   its one 1210px rectangle, and a range selecting its contents has the hundred and twenty rows', whose bounding
   box is 1200px tall. CSSOM VIEW §10's offsetX/offsetY, read in a click listener during dispatch at client
   (50, 1240), are 17 and 17 from the padding edge of the box after the first one, which sits below its 1210px and
   rests on a job of its own (`_layoutMouseOffsetRests`); read outside dispatch, offsetX is pageX, 50. Chrome for
   Testing 155.0.8059.84 (FONTCONFIG_FILE the paint6 profile) gives these numbers for the same markup. It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CLIENTEXTENT_H
#define ENGINE_HOST_FIXTURE_CLIENTEXTENT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define CE_ROW "<div style=\"height:10px\"></div>"
#define CE_ROW10 CE_ROW CE_ROW CE_ROW CE_ROW CE_ROW CE_ROW CE_ROW CE_ROW CE_ROW CE_ROW
#define CE_COL(w) "<div style=\"width:" w "px;height:5px\"></div>"

static const char HTML_CLIENTEXTENT[] =
    "<!doctype html><html>"
    "<body>"
    "<div id=ce1 style=\"padding:5px\">" CE_ROW10 CE_ROW10 CE_ROW10 CE_ROW10 CE_ROW10 CE_ROW10 CE_ROW10 CE_ROW10
    CE_ROW10 CE_ROW10 CE_ROW10 CE_ROW10 "</div>"
    "<div id=mo style=\"margin-left:25px;margin-top:5px;padding:3px;height:10px\"></div>"
    "<div><div id=ce2 style=\"display:inline-block;padding:3px\">" CE_COL("10") CE_COL("20") CE_COL("30")
    CE_COL("40") CE_COL("50") CE_COL("60") CE_COL("70") CE_COL("80") "</div></div>"
    "<p><span id=ce3>x</span></p>"
    "<script>var mo = document.getElementById('mo'), mox, moy;"
    "mo.addEventListener('click', function (e) { mox = e.offsetX; moy = e.offsetY; });"
    "mo.dispatchEvent(new MouseEvent('click', { clientX: 50, clientY: 1240 }));"
    "var rg = document.createRange(), rc = document.createRange();"
    "rg.selectNode(document.getElementById('ce1'));"
    "rc.selectNodeContents(document.getElementById('ce1'));"
    "function wrote(id) { document.body.id = id; return document.getElementById('ce1'); }"
    "fetch('/api/cext?h=' + wrote('b1').clientHeight"
    " + '&w=' + document.getElementById('ce2').clientWidth + '&s=' + document.getElementById('ce3').clientWidth"
    " + '&bh=' + wrote('b2').getBoundingClientRect().height"
    " + '&rl=' + document.getElementById('ce3').getClientRects().length"
    " + '&rgh=' + (wrote('b3'), rg.getBoundingClientRect().height) + '&rgn=' + rg.getClientRects().length"
    " + '&rch=' + rc.getBoundingClientRect().height + '&rcn=' + rc.getClientRects().length"
    " + '&ox=' + mox + '&oy=' + moy + '&ux=' + new MouseEvent('click', { clientX: 50 }).offsetX);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#undef CE_ROW
#undef CE_ROW10
#undef CE_COL

#endif
