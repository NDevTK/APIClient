/* SVG 2 §11 "Text" as it is painted (`svgtext`): where the ink of `text` elements of block characters is, drawn from an SVG
 * image to a canvas, by its runs of columns and of rows: the anchors, the lists of places on a `text` and its `tspan`s, the
 * white space, the baselines, the sizes, `use`, and the paint. Chrome 159.0.8154.112's.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_SVGTEXT_H
#define ENGINE_HOST_FIXTURE_SVGTEXT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SVGTEXT[] =
    "<!doctype html><html><head><style>body{margin:0}</style></head><body>"
    "<script>"
    "var L=[],I=function(n,s,a){L.push([n,'<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/x"
    "link\" width=\"200\" height=\"100\" font-family=\"DejaVu Sans Mono\" font-size=\"20\" '+(a||'')+'>'+s+'</svg>'])},B='"
    "\\u2588';var T=function(n,at,s,a){I(n,'<text '+at+'>'+(s||B+B)+'</text>',a)};T('plain','x=\"10.3\" y=\"50\"');T('middl"
    "e','x=\"100.3\" y=\"50\" text-anchor=\"middle\"');T('end','x=\"100.3\" y=\"50\" text-anchor=\"end\"');T('origin','',''"
    ",'viewBox=\"-20.3 -50 200 100\"');T('list','x=\"10.3 40.3 80.3\" y=\"50 60\"',B+B+B+B);T('shift','x=\"10.3 100.3\" y="
    "\"50\" dx=\"1 2 3\" dy=\"0 10\"',B+B+B);T('percent','x=\"50%\" y=\"50%\" dx=\"1em\"',B);T('error','x=\"10 foo\" y=\"50"
    "\" dx=\"5.3,,9\"');T('tspan','x=\"10.3\" y=\"50\"',B+'<tspan dx=\"5\" dy=\"10\">'+B+'</tspan>'+B);T('nearest','x=\"10."
    "3 40.3 70.3 100.3\" y=\"50\"',B+'<tspan x=\"150.3\">'+B+B+'</tspan>'+B);T('chunks','x=\"60.3\" y=\"50\" text-anchor=\""
    "end\"',B+B+'<tspan x=\"150.3\" text-anchor=\"middle\">'+B+B+'</tspan>');T('turn','x=\"50.3\" y=\"50\" rotate=\"90\"',B"
    ");T('turns','x=\"20.3 60.3 100.3 140.3\" y=\"50\" rotate=\"0 90 45\"',B+B+B+B);T('space','x=\"10.3\" y=\"50\"','\\n  '"
    "+B+' \\n\\t '+B+'<tspan> '+B+' </tspan>\\n');T('kept','x=\"10.3\" y=\"50\" xml:space=\"preserve\"',' '+B+'\\n '+B+' ')"
    ";T('break','x=\"10.3\" y=\"50\" style=\"white-space:pre-line\"',B+'\\n'+B);'auto middle central hanging mathematical i"
    "deographic text-before-edge text-after-edge'.split(' ').forEach(function(b){T('db-'+b,'x=\"10.3\" y=\"50\" dominant-ba"
    "seline=\"'+b+'\"',B)});T('ab','x=\"10.3\" y=\"50\" alignment-baseline=\"hanging\"',B+'<tspan>'+B+'</tspan>');T('ab-tsp"
    "an','x=\"10.3\" y=\"50\" dominant-baseline=\"central\"',B+'<tspan alignment-baseline=\"text-before-edge\" font-size=\""
    "10\">'+B+'</tspan>');T('sub','x=\"10.3\" y=\"50\"',B+'<tspan baseline-shift=\"sub\">'+B+'<tspan baseline-shift=\"25%\""
    ">'+B+'</tspan></tspan>');T('super','x=\"10.3\" y=\"50\"','<tspan baseline-shift=\"super\">'+B+'</tspan><tspan baseline"
    "-shift=\"-7\">'+B+'</tspan>');T('spacing','x=\"10.3\" y=\"50\" letter-spacing=\"3\" word-spacing=\"4\"',B+' '+B);T('si"
    "ze','x=\"10.3\" y=\"50\" font-size=\"30\"',B+'<tspan font-size=\"10\">'+B+'</tspan>');T('scale','x=\"5.3\" y=\"25\"','"
    "','viewBox=\"0 0 100 50\"');T('hidden','x=\"10.3\" y=\"50\"',B+'<tspan visibility=\"hidden\">'+B+'</tspan><tspan displ"
    "ay=\"none\">'+B+'</tspan>'+B+'<title>'+B+'</title>');T('rtl','x=\"100.3\" y=\"50\" direction=\"rtl\"');T('rtl-end','x="
    "\"100.3\" y=\"50\" direction=\"rtl\" text-anchor=\"end\"');T('stroke','x=\"30.3\" y=\"50\" fill=\"none\" stroke=\"#000"
    "\" stroke-width=\"4\"',B);I('use','<defs><text id=\"t\" x=\"10.3\" y=\"50\">'+B+'<tspan dx=\"3\">'+B+'</tspan></text><"
    "/defs><use xlink:href=\"#t\" x=\"30\" y=\"10\"/>');T('move','x=\"10.3\" y=\"50\" transform=\"translate(20 10) scale(2)"
    "\"',B);T('fade','x=\"10.3\" y=\"50\"',B+'<tspan opacity=\".4\">'+B+'<tspan>'+B+'</tspan></tspan>'+B+'<tspan opacity=\""
    ".7\">'+B+'<tspan opacity=\".7\">'+B+'</tspan></tspan>');T('a','x=\"10.3\" y=\"50\"','<a href=\"#x\">'+B+'</a>');T('dis"
    "play','x=\"10.3\" y=\"50\" display=\"none\"');T('grey','x=\"10.3\" y=\"50\" fill=\"foo\"','','fill=\"none\"');var c=do"
    "cument.createElement('canvas'),g=c.getContext('2d');c.width=200;c.height=100;var runs=function(n,m,hit){var o=[],from="
    "-1;for(var i=0;i<=n;i++){var on=false;for(var j=0;i<n&&j<m&&!on;j++)on=hit(i,j);if(on&&from<0)from=i;if(!on&&from>=0){"
    "o.push(from+'-'+i);from=-1}}return o.join(',')};(function next(k){if(k==L.length)return;var i=new Image;i.onload=funct"
    "ion(){g.clearRect(0,0,200,100);g.drawImage(i,0,0);var d=g.getImageData(0,0,200,100).data;fetch('/api/svgtext/'+L[k][0]"
    "+'?v='+encodeURIComponent(runs(200,100,function(x,y){return d[(y*200+x)*4+3]>159})+'|'+runs(100,200,function(y,x){retu"
    "rn d[(y*200+x)*4+3]>159})));next(k+1)};i.src='data:image/svg+xml,'+encodeURIComponent(L[k][1])})(0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
