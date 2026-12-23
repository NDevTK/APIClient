/* The user agent sheet of HTML §15.3 "Non-replaced elements" (core/css/css_style_declaration.c): what each element computes that an
   unknown element does not. The values are Chrome 159.0.8154.112's (uasheet.c). */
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
    "4 h5 h6 header hgroup hr i input ins kbd label legend li listing main map mark menu meter nav nobr noframes ol opt"
    "group option output p param picture plaintext pre progress q rb rp rt rtc s samp search section select slot small "
    "source span strike strong sub summary sup table tbody td textarea tfoot th thead time tr track tt u ul var wbr xmp"
    " foo'.split(' '),P='display fontStyle fontWeight fontSize fontFamily textDecorationLine textDecorationStyle vertic"
    "alAlign whiteSpace color backgroundColor unicodeBidi textAlign textIndent textTransform listStyleType cursor boxSi"
    "zing marginTop marginLeft paddingTop paddingLeft'.split(' ');\n"
    "function own(k,title){var d=D.createElement('div'),e=D.createElement(k),s,u;if(title)e.title=title;d.appendChild(e"
    ");d.appendChild(D.createElement('foo'));D.body.appendChild(d);s=getComputedStyle(e);u=getComputedStyle(d.lastChild"
    ");k=k+P.filter(function(p){return s[p]!==u[p]}).map(function(p){return ' '+p+':'+s[p]}).join('');d.remove();return"
    " k}\n"
    "function say(k,f,L){fetch(k+'?v='+encodeURIComponent(L.map(function(c){return f(c[0],c[1])}).join('~')))}\n"
    "say('/api/uasheet/tags',own,T.map(function(t){return [t,'']}));\n"
    "say('/api/uasheet/titled',own,[\n"
    "['abbr','a'],\n"
    "['acronym','a']]);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
