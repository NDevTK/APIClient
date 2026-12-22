/* The generated-content document: css-pseudo-4 §4.1 "Generated Content Pseudo-elements: ::before and ::after"
   boxes laid out as their originating element's first and last children, and css-content-3 §1's `content`
   text in them. Each row compares the page's own readings (getBoundingClientRect of the originating element,
   getComputedStyle of the pseudo-element) with Chrome for Testing 159.0.8154.112's for this page in a window 1280
   CSS pixels wide, which is the run's. `gcbox` reads boxes whose sizes no
   glyph decides; `gctext` reads widths that text shaping decides. One of test_forced.c's exploring
   documents; it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GENCONTENT_H
#define ENGINE_HOST_FIXTURE_GENCONTENT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GENCONTENT[] =
    "<!doctype html><html><head><style> body { margin: 0; font: 16px/20px sans-serif } #gcb2::before { co"
    "ntent: \"x\"; display: block; height: 10px } #gcb3::after { content: \"\"; display: table; clear: both }"
    " #gcb3 > i { float: left; width: 30px; height: 50px } #gcb4 { display: flex } #gcb4::before { conten"
    "t: \"\"; width: 10px; height: 7px; margin-left: 3px } #gcb5 { position: relative } #gcb5::before { con"
    "tent: \"q\"; position: absolute; left: 3px; top: 4px; width: 11px } #gcb6::before { content: \"\"; float"
    ": left; width: 12px; height: 13px } #gcb7::before { content: \"w\"; display: none; width: 5px } #gcb8:"
    ":before { content: none; width: 7px } #gcb9::after { content: \"y\"; display: block; padding: 2px; bor"
    "der: 1px solid; height: 6px } .gcbs::before { content: \"\"; display: inline-block; padding-left: 10% "
    "} #gcb10 { display: contents } #gcb10::before { content: \"\"; display: block; width: 4px; height: 3px"
    " }  #gcbl1::before { content: \"\"; display: inline-block; width: 6px; height: 5px } #gcbl2::marker { "
    "content: none } #gcbl3::marker { content: \"x\" }</style><style> #gct1::before { content: \"Note: \" } #"
    "gct1::after { content: \"!\" } #gct2::before { content: \" a \" \" b \" } #gct3 { display: flex } #gct3::a"
    "fter { content: \"z\" } #gct4::before { content: \"AB\"; display: inline-block; padding: 0 2px } </style"
    "></head><body><div id=gcb2>y</div><div id=gcb3><i></i></div><div id=gcb4>m</div><div id=gcb5>r</div>"
    " <div id=gcb6>s</div><div id=gcb7>u</div><div id=gcb8>v</div><div id=gcb9>t</div> <div id=gcbw style"
    "=\"width:200px\"><div id=gcb10>k</div></div> <img class=gcbs id=gcbi><br class=gcbs id=gcbr><span clas"
    "s=gcbs id=gcbp></span><ul style=\"margin: 0\"><li id=gcbl1>i</li><li id=gcbl2>j</li><li id=gcbl3>k</li"
    "></ul><span id=gct1 style=\"display:inline-block\">abc</span><br><span id=gct2 style=\"display:inline-b"
    "lock\">c</span> <div id=gct3>m</div><span id=gct4 style=\"display:inline-block\"></span><script>functio"
    "n gcr(id) { var b = document.getElementById(id).getBoundingClientRect(); return b.width + 'x' + b.he"
    "ight; } function gcg(id, p, k) { return getComputedStyle(document.getElementById(id), p)[k]; } var g"
    "co = [gcr('gcb2'), gcg('gcb2', '::before', 'width'), gcg('gcb2', '::before', 'height'), gcr('gcb3'),"
    " gcg('gcb3', '::after', 'width'), gcg('gcb3', '::after', 'height'), gcr('gcb4'), gcg('gcb4', '::befo"
    "re', 'width'), gcg('gcb4', '::before', 'height'), gcg('gcb4', '::before', 'display'), gcr('gcb5'), g"
    "cg('gcb5', '::before', 'width'), gcg('gcb5', '::before', 'height'), gcg('gcb5', '::before', 'left'),"
    " gcg('gcb5', '::before', 'top'), gcr('gcb6'), gcg('gcb6', '::before', 'width'), gcg('gcb6', '::befor"
    "e', 'height'), gcr('gcb7'), gcg('gcb7', '::before', 'width'), gcr('gcb8'), gcg('gcb8', '::before', '"
    "width'), gcr('gcb9'), gcg('gcb9', '::after', 'width'), gcg('gcb9', '::after', 'height'), gcg('gcb10'"
    ", '::before', 'width'), gcg('gcb10', '::before', 'height'), gcr('gcbw'), gcg('gcbi', '::before', 'pa"
    "ddingLeft'), gcg('gcbr', '::before', 'paddingLeft'), gcg('gcbp', '::before', 'paddingLeft'), gcr('gc"
    "bl1'), gcg('gcbl1', '::before', 'width'), gcr('gcbl2'), gcr('gcbl3')];var gto = [gcr('gct1'), gcg('g"
    "ct1', '::before', 'width'), gcr('gct2'), gcr('gct3'), gcg('gct3', '::after', 'width'), gcr('gct4'), "
    "gcg('gct4', '::before', 'width')];var gcv = gco.join('|'), gtv = gto.join('|'); fetch('/api/gcbox?v="
    "' + (gcv === '1280x30|1280px|10px|1280x50|0px|0px|1280x20|10px|7px|block|1280x20|11px|20px|3px|4px|1"
    "280x20|12px|13px|1280x20|5px|1280x20|7px|1280x32|1274px|6px|4px|3px|200x23|10%|10%|128px|1240x20|6px"
    "|1240x20|1240x20' ? 'GCBOXOK' : 'GCBOXBAD:' + gcv)); fetch('/api/gctext?v=' + (gtv === '72.9375x20|a"
    "uto|34.6875x20|1280x20|8px|25.34375x20|21.3438px' ? 'GCTEXTOK' : 'GCTEXTBAD:' + gtv));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
