/* The phrasing break document (`phrasingbreak`): HTML §15.3.4 "Phrasing content"'s `br` and `wbr` as boxes. A `br` is a
   zero-width rectangle at its line's end with its parent's font and baseline, and its own font, `line-height`,
   `vertical-align`, margins, padding and border reach nothing. A `wbr` has no rectangle and wraps whatever
   `white-space` says. Both are asked by a scrolling area's walk. Chrome 159.0.8154.112 gives every value expected. One of
   test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_PHRASINGBREAK_H
#define ENGINE_HOST_FIXTURE_PHRASINGBREAK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PHRASINGBREAK[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>phrasingbreak</title><style>"
    "body { margin: 0; } .c { width: 100px; font-size: 0; line-height: 10px; position: relative; } b { display: inline-block; width: 40px; height: 10px; vertical-align: top; }"
    ".t { width: 200px; font-size: 16px; line-height: 20px; }"
    "</style></head><body>"
    "<div class=\"c\"><b></b><br id=\"a\" style=\"margin:5px;padding:7px;border:2px solid;font-size:32px;line-height:40px;vertical-align:10px\"><b id=\"a2\"></b></div>"
    "<div class=\"c\" id=\"W\"><b></b><wbr id=\"w\"><b></b></div>"
    "<div class=\"c\" id=\"N\" style=\"width:60px;white-space:nowrap\"><b></b><wbr><b></b></div>"
    "<div class=\"c\" id=\"M\" style=\"width:min-content;white-space:nowrap\"><b></b><wbr><b></b></div>"
    "<div class=\"c\" id=\"X\" style=\"width:max-content\"><b></b><wbr><b></b></div>"
    "<div class=\"c\" id=\"O\" style=\"overflow:auto;height:10px\"><b></b><br><b></b><wbr><b></b><wbr><b></b></div>"
    "<div class=\"t\" id=\"L\"><wbr></div>"
    "<div class=\"t\"><span id=\"s\">ab</span><br id=\"b\">cd</div>"
    "<div class=\"c\" style=\"width:200px;direction:rtl\"><b></b><br id=\"r\"><b></b></div>"
    "<script>"
    "function E(i){return document.getElementById(i);}"
    "function R(i){var r=E(i).getBoundingClientRect();return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "var q=[];['a','a2','w','W','N','M','X','L','r'].forEach(function(k){q.push(k+'='+R(k));});"
    "q.push('ca='+E('a').getClientRects().length+'&cw='+E('w').getClientRects().length);"
    "q.push('oa='+E('b').offsetWidth+'_'+E('b').offsetHeight+'_'+E('b').offsetLeft+'_'+E('b').offsetTop);"
    "q.push('sh='+E('O').scrollHeight+'&sw='+E('O').scrollWidth);"
    "var s=E('s').getBoundingClientRect(),b=E('b').getBoundingClientRect();"
    "q.push('b='+(b.width===0&&b.left===s.right&&b.top===s.top&&b.height===s.height));"
    "fetch('/api/phrasingbreak?'+q.join('&'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
