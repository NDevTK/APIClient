/* What the body's attributes give its page (core/css/css_flow_hints.h), and HTML §15.3.8 "Tables"' quirks rules, in a
   quirks mode document.
   Each case's computed values are beside Chrome 159.0.8154.112's; the document says how many agree and names the others. */
#ifndef ENGINE_HOST_FIXTURE_QUIRKHINTS_H
#define ENGINE_HOST_FIXTURE_QUIRKHINTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_QUIRKHINTS[] =
    "<html><head><meta charset=utf-8></head><body bgcolor=#010203 text=red link=lime><a href=x id=l>a</a>\n"
    "<script>\n"
    "var W=['borderTopWidth','borderRightWidth','borderBottomWidth','borderLeftWidth'],\n"
    "S=['borderTopStyle','borderRightStyle','borderBottomStyle','borderLeftStyle'],\n"
    "C=['borderTopColor','borderLeftColor'],\n"
    "M=['marginTop','marginRight','marginBottom','marginLeft'],\n"
    "P=['paddingTop','paddingLeft'];\n"
    "function at(h,p){var d=document.createElement('div'),e,s,v;d.style.cssText='width:400px;color:#123456';document.bo"
    "dy.appendChild(d);d.innerHTML=h;e=d.querySelector('#x');s=getComputedStyle(e);v=[].concat.apply([],p).map(function"
    "(k){return s[k]}).join('|');d.remove();return v}\n"
    "function say(k,T){var ok=0,bad=[];T.concat([['control','wrong','right']]).forEach(function(t){t[1]===t[2]?ok++:bad"
    ".push(t[0]+' is '+t[1])});fetch('/api/hint/'+k+'?ok='+ok+'&bad='+encodeURIComponent(bad.join('; ')))}\n"
    "function css(T){return T.map(function(t){return [t[0],at(t[0],t[1]),t[2]]})}\n"
    "function body(X){var s=getComputedStyle(document.body);return [['text',s.color,X[0]],['bgcolor',s.backgroundColor,"
    "X[1]],['mode',document.compatMode,X[2]]]}\n"
    "say('quirks',css([\n"
    "['<div style=\"font:italic bold 30px/40px serif;white-space:pre;font-variant:small-caps;text-align:right\"><table "
    "id=x><tr><td>a</table></div>',['color','fontSize','fontWeight','fontStyle','lineHeight','whiteSpace','fontVariantC"
    "aps','textAlign'],'rgb(255, 0, 0)|16px|400|normal|normal|normal|normal|start'],\n"
    "['<table><tr><td><a id=x href=y>a</a></table>',['color'],'rgb(0, 255, 0)'],\n"
    "['<table><tr><td id=x>a</table>',['color'],'rgb(255, 0, 0)'],\n"
    "['<a id=x>a</a>',['color'],'rgb(18, 52, 86)']]).concat(body([\"rgb(255, 0, 0)\",\"rgb(1, 2, 3)\",\"BackCompat\"]))"
    ");\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
