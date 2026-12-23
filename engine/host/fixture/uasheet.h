/* The user agent sheet of HTML §15.3 "Non-replaced elements" (core/css/css_style_declaration.c): 15 computed values of each
   element. The values are Chrome 159.0.8154.112's (uasheet.c). */
#ifndef ENGINE_HOST_FIXTURE_UASHEET_H
#define ENGINE_HOST_FIXTURE_UASHEET_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_UASHEET[] =
    "<!doctype html><html><head><meta charset=utf-8></head><body>\n"
    "<script>\n"
    "var D=document,T='a abbr acronym address article aside b bdi bdo big blink blockquote br button center cite code c"
    "ol colgroup data datalist dd del details dfn dialog dir div dl dt em figcaption figure font footer form h1 h2 h3 h"
    "4 h5 h6 header hgroup hr i input ins kbd label legend li listing main map mark menu nav nobr noframes ol optgroup "
    "option output p param picture plaintext pre q rb rp rt rtc s samp search section select slot small source span str"
    "ike strong sub summary sup table tbody td textarea tfoot th thead time tr track tt u ul var wbr xmp foo'.split(' '"
    "),P='display fontStyle fontWeight textDecorationLine textDecorationStyle verticalAlign whiteSpace backgroundColor "
    "unicodeBidi listStyleType fontSize marginTop marginLeft paddingTop paddingLeft'.split(' ');\n"
    "function own(k,title){var d=D.createElement('div'),e=D.createElement(k),s;if(title)e.title=title;d.appendChild(e);"
    "D.body.appendChild(d);s=getComputedStyle(e);k=k+' '+P.map(function(p){return s[p]}).join(' ');d.remove();return k}"
    "\n"
    "function say(k,f,L){fetch(k+'?v='+encodeURIComponent(L.map(function(c){return f(c[0],c[1])}).join('~')))}\n"
    "say('/api/uasheet/tags',own,T.map(function(t){return [t,'']}));\n"
    "say('/api/uasheet/titled',own,[\n"
    "['abbr','a'],\n"
    "['acronym','a']]);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
