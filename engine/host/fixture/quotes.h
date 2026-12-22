/* The quotes document: css-content-3 §4 "Quotation Marks", as open-quote, close-quote, no-open-quote and
   no-close-quote in ::before, ::after and ::marker text, HTML §15.3.4's UA `q::before` and `q::after`, and
   `quotes: auto` per content language. The page reports widths and computed values, compared with those of Chrome for
   Testing 159.0.8154.112 for this page. `qtdepth` reads the quote depth through quotes whose strings are runs of `x`,
   so each width counts the marks: nesting past the last pair, a close at depth 0, the no- keywords, boxes that
   are not generated (display: none, a replaced element), display: contents, visibility: hidden, a ::marker,
   ::after order, `quotes: none`, a counter beside a quote, and a shadow tree's slot. `qtauto` reads the marks
   of nested `q` elements per language and the parent's language a `q`'s or `blockquote`'s marks and their
   font take. `qtua` reads the UA rules' computed values. `qtcontain` reads css-contain-2 §3.4 "Style
   Containment"'s scope of the quote depth and of counters. One of
   test_forced.c's exploring documents; it ends with TF_CANVAS_INK, which test_forced.c defines before including
   it. */
#ifndef ENGINE_HOST_FIXTURE_QUOTES_H
#define ENGINE_HOST_FIXTURE_QUOTES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_QUOTES[] =
    "<!doctype html><html><head><style>body { margin: 0; font: 16px/20px sans-serif } .w { display: inlin"
    "e-block } #qd { quotes: \"x\" \"xx\" \"xxx\" \"xxxx\" \"xxxxx\" \"xxxxxx\" } .o::before { content: open-quote } "
    ".c::before { content: close-quote } .no::before { content: no-open-quote } .nc::before { content: no"
    "-close-quote } .mix::before { content: \"[\" open-quote close-quote \"]\" } .n { display: none } .nbo::b"
    "efore { content: open-quote; display: none } .vh { visibility: hidden } .dc { display: contents } .c"
    "b::before { content: close-quote } .cb::after { content: open-quote } .mk::marker { content: open-qu"
    "ote } .qn { quotes: none } .nq::before { content: none } .ctr { counter-reset: qc 7 } .ctr::before {"
    " content: open-quote counter(qc) close-quote } .oc::before { content: open-quote } .oc::after { cont"
    "ent: close-quote } q.blk { display: inline-block; margin: 0 } .cq { quotes: \"\\201C\" \"\\201D\" } #qs { "
    "quotes: \"x\" \"xx\" \"xxx\" \"xxxx\" \"xxxxx\" \"xxxxxx\" } .cs { contain: style } .pc::before { contain: style"
    "; content: open-quote } .dcs { display: contents; contain: style } .kr { counter-reset: k 5 } .ki::b"
    "efore { content: \"[\" counter(k, symbols(symbolic \"x\")) \"]\"; counter-increment: k } .kv::before { con"
    "tent: \"{\" counters(k, \"-\", symbols(symbolic \"x\")) \"}\" }</style></head><body><div id=qd><span class=\""
    "w o\"></span><span class=\"w o\"></span><span class=\"w o\"></span><span class=\"w o\"></span><span class=\""
    "w c\"></span><span class=\"w c\"></span><span class=\"w c\"></span><span class=\"w c\"></span><span class=\""
    "w c\"></span><span class=\"w no\"></span><span class=\"w c\"></span><span class=\"w o\"></span><span class="
    "\"w nc\"></span><span class=\"w mix\"></span><span class=n><span class=\"w o\"></span></span><span class=\""
    "w c\"></span><span class=\"w nbo\"></span><span class=\"w c\"></span><span class=\"w o vh\"></span><span cl"
    "ass=\"w c\"></span><span class=\"dc o\"></span><span class=\"w c\"></span><img class=o><span class=\"w c\"><"
    "/span><input class=o><span class=\"w c\"></span><input type=checkbox class=o><span class=\"w c\"></span>"
    "<span class=\"w o\"></span><span class=\"w cb\"><span class=\"w o\"></span></span><span class=\"w c\"></span"
    "><span class=\"w c\"></span><ul><li class=mk><span class=\"w c\"></span></li></ul><span class=\"w o qn\"><"
    "/span><span class=\"w c\"></span><span class=\"w ctr\"></span><span class=\"w nq\"><q class=nq></q></span>"
    "<span class=\"w o\"></span><span class=\"w c\"></span><span class=w><q><q><q><q></q></q></q></q></span><"
    "span class=w id=qsh><span class=w><q></q></span></span></div><div id=qa><span><q class=blk><q class="
    "blk></q></q></span><span lang=\"en\"><q class=blk><q class=blk></q></q></span><span lang=\"fr\"><q class"
    "=blk><q class=blk></q></q></span><span lang=\"de\"><q class=blk><q class=blk></q></q></span><span lang"
    "=\"de-CH\"><q class=blk><q class=blk></q></q></span><span lang=\"ja\"><q class=blk><q class=blk></q></q>"
    "</span><span lang=\"zh\"><q class=blk><q class=blk></q></q></span><span lang=\"zh-TW\"><q class=blk><q c"
    "lass=blk></q></q></span><span lang=\"zh-Hant-TW\"><q class=blk><q class=blk></q></q></span><span lang="
    "\"ko\"><q class=blk><q class=blk></q></q></span><span lang=\"ru\"><q class=blk><q class=blk></q></q></sp"
    "an><span lang=\"pl\"><q class=blk><q class=blk></q></q></span><span lang=\"fr-CA\"><q class=blk><q class"
    "=blk></q></q></span><span lang=\"he\"><q class=blk><q class=blk></q></q></span><span lang=\"sr-Latn\"><q"
    " class=blk><q class=blk></q></q></span><span lang=\"EN-gb\"><q class=blk><q class=blk></q></q></span><"
    "span lang=\"fr_FR\"><q class=blk><q class=blk></q></q></span><span lang=\"de-DE-1996\"><q class=blk><q c"
    "lass=blk></q></q></span><span lang=\"nb\"><q class=blk><q class=blk></q></q></span><span lang=\"da\"><q "
    "class=blk><q class=blk></q></q></span><span lang=\"fi\"><q class=blk><q class=blk></q></q></span><span"
    " lang=\"cs\"><q class=blk><q class=blk></q></q></span><span lang=\"it\"><q class=blk><q class=blk></q></"
    "q></span><span lang=\"xx\"><q class=blk><q class=blk></q></q></span><span lang=\"und\"><q class=blk><q c"
    "lass=blk></q></q></span><span lang=\"uk\"><q class=blk><q class=blk></q></q></span><span lang=\"el\"><q "
    "class=blk><q class=blk></q></q></span><span lang=\"hu\"><q class=blk><q class=blk></q></q></span><span"
    " lang=\"ar\"><q class=blk><q class=blk></q></q></span><span lang=\"es\"><q class=blk><q class=blk></q></"
    "q></span><span lang=\"pt\"><q class=blk><q class=blk></q></q></span><span lang=\"nl\"><q class=blk><q cl"
    "ass=blk></q></q></span><span lang=\"tr\"><q class=blk><q class=blk></q></q></span><span lang=\"sv\"><q c"
    "lass=blk><q class=blk></q></q></span><span lang=fr><span lang=\"\"><q class=blk></q></span></span><spa"
    "n lang=en><q class=blk lang=fr></q></span><span lang=fr><q class=blk lang=en></q></span><span lang=e"
    "n><span class=\"w oc\" lang=fr></span></span><span lang=fr><blockquote class=\"w oc\" lang=en style=\"mar"
    "gin: 0\"></blockquote></span><span lang=zh><q class=\"blk cq\" lang=en></q></span><span lang=en><q clas"
    "s=\"blk cq\" lang=zh></q></span></div><div id=qs><span class=\"w o\"></span><span class=cs><span class=\""
    "w o\"></span><span class=\"w o\"></span></span><span class=\"w c\"></span><span class=\"w pc\"></span><span"
    " class=\"w c\"></span><span class=dcs><span class=\"w o\"></span></span><span class=\"w c\"></span><span c"
    "lass=\"w o cs\"></span><span class=\"w c\"></span><div class=kr><span class=\"w ki\"></span><span class=cs"
    "><span class=\"w ki\"></span><span class=\"w kv\"></span><span class=\"w kr kv\"></span><span class=\"w ki\""
    "></span></span><span class=\"w ki\"></span><span class=\"w kv\"></span></div><div><span class=\"w cs ki\">"
    "</span><span class=\"w kv\"></span><span class=\"cs kr\"><span class=\"w kv\"></span></span><span class=\"w"
    " kv\"></span></div></div><script>var qsr = document.getElementById('qsh').attachShadow({ mode: 'open"
    "' }); qsr.innerHTML = '<q><slot></slot></q>'; function qtw(s) { return [].map.call(document.querySel"
    "ectorAll(s), function (e) { return e.getBoundingClientRect().width; }).join('|'); } function qtc(e, "
    "p) { return getComputedStyle(e, p).content; } var qdv = qtw('#qd .w'), qsv = qtw('#qs .w'), qav = qt"
    "w('#qa q, #qa .w'), qq = document.querySelector('#qa q'), qn = document.querySelector('q.nq'), qs = "
    "document.querySelector('.w'), quv = [qtc(qq, '::before'), qtc(qq, '::after'), qtc(qn, '::before'), q"
    "tc(qn, '::after'), qtc(qs, '::after'), qtc(qs, '::before'), getComputedStyle(qq).quotes, getComputed"
    "Style(document.getElementById('qd')).quotes].join('|');fetch('/api/qtdepth?v=' + (qdv === '8|24|40|4"
    "0|48|48|32|16|0|0|16|8|0|32.90625|0|0|0|0|8|16|16|0|0|16|8|48|8|32|16|16|0|16|32.90625|0|8|16|256|80"
    "|56' ? 'QTDEPTHOK' : 'QTDEPTHBAD:' + qdv)); fetch('/api/qtauto?v=' + (qav === '17.78125|7.125|17.781"
    "25|7.125|35.625|17.8125|17.78125|7.125|17.78125|7.125|64|32|17.78125|7.125|17.78125|7.125|64|32|17.7"
    "8125|7.125|28.46875|10.65625|28.46875|17.8125|28.46875|10.65625|17.484375|6.828125|17.484375|6.82812"
    "5|17.78125|7.125|35.625|17.8125|17.78125|7.125|24.9375|7.125|17.78125|7.125|17.484375|6.828125|17.78"
    "125|7.125|28.46875|10.65625|17.78125|7.125|17.78125|7.125|28.46875|10.65625|28.46875|10.65625|28.468"
    "75|17.8125|17.78125|7.125|17.78125|7.125|17.78125|7.125|14.25|7.125|17.78125|7.125|17.484375|6.82812"
    "5|10.65625|10.65625|17.8125|17.8125|17.8125|10.65625|10.65625' ? 'QTAUTOOK' : 'QTAUTOBAD:' + qav)); "
    "fetch('/api/qtua?v=' + (quv === 'open-quote|close-quote|none|close-quote|none|open-quote|auto|\"x\" "
    "\"xx\" \"xxx\" \"xxxx\" \"xxxxx\" \"xxxxxx\"' ? 'QTUAOK' : 'QTUABAD:' + quv)); fetch('/api/qtcontain"
    "?v=' + (qsv === '8|24|40|16|8|16|8|0|8|0|56.90625|16.90625|58.6875|104.015625|56.90625|64.90625|66.6"
    "875|16.90625|66.6875|112.015625|66.6875' ? 'QTCONTAINOK' : 'QTCONTAINBAD:' + qsv)); </script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
