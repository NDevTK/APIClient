/* A table with captions as CSSOM View measures it (core/dom/element_view.c): getClientRects() is the one rectangle of CSS 2.1
   §17.4's wrapper box, with its captions and their margins, and so are getBoundingClientRect(), the offset and client sizes
   and the resolved width and height. Each case's values are Chrome 159.0.8154.112's (captionrects.c). */
#ifndef ENGINE_HOST_FIXTURE_CAPTIONRECTS_H
#define ENGINE_HOST_FIXTURE_CAPTIONRECTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CAPTIONRECTS[] =
    "<!doctype html><html><head><meta charset=utf-8><style>i{display:inline-block;width:10px;height:20px;vertical-align"
    ":top}</style></head><body>\n"
    "<script>\n"
    "var D=document,T='<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i></i></caption>',U='<tr><td"
    "><i></i>';\n"
    "function put(h,c){var d=D.createElement('div'),e;d.innerHTML='<table>'+h+'</table>';e=d.firstChild;d.setAttribute("
    "'style','position:absolute;left:0;top:0;width:400px;line-height:10px');e.setAttribute('style',c);D.body.appendChil"
    "d(d);return e}\n"
    "function f(b){return [b.left,b.top,b.width,b.height].join(',')}\n"
    "function rects(h,c){var e=put(h,c),v=[e.getClientRects().length,f(e.getClientRects()[0]),f(e.getBoundingClientRect"
    "()),e.offsetLeft,e.offsetTop,e.offsetWidth,e.offsetHeight,e.clientLeft,e.clientTop,e.clientWidth,e.clientHeight,ge"
    "tComputedStyle(e).width,getComputedStyle(e).height,e.scrollWidth,e.scrollHeight];[].map.call(e.querySelectorAll('c"
    "aption,td'),function(k){v.push(f(k.getBoundingClientRect()),k.offsetTop)});e.parentNode.remove();return v.join(' '"
    ")}\n"
    "function say(k,f,L){fetch(k+'?v='+encodeURIComponent(L.map(function(c){return f(c[0],c[1])}).join('~')))}\n"
    "say('/api/captionrects/rects',rects,[\n"
    "['<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption><tr><td><i><\\/i>','bord"
    "er:3px solid;padding:4px;border-spacing:2px;margin:6px;width:80px;height:50px;'],\n"
    "['<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption><tr><td><i><\\/i>','bord"
    "er:3px solid;padding:4px;border-spacing:2px;margin:6px;width:80px;height:50px;caption-side:bottom'],\n"
    "['<tr><td><i><\\/i>','border:3px solid;padding:4px;border-spacing:2px;margin:6px;width:80px;height:50px;'],\n"
    "['<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption><tr><td><i><\\/i>','bord"
    "er:3px solid'],\n"
    "['<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption><caption style=\"margin:"
    "5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption><tr><td><i><\\/i>','border:3px solid;padding:4px;b"
    "order-spacing:2px;margin:6px;width:80px;height:50px;'],\n"
    "['<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption><tr><td><i><\\/i>','bord"
    "er:3px solid;padding:4px;border-spacing:2px;margin:6px;width:80px;height:50px;position:relative;top:3px'],\n"
    "['<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption><tr><td><i><\\/i>','bord"
    "er:3px solid;padding:4px;border-spacing:2px;margin:6px;width:80px;height:50px;transform:scale(2)'],\n"
    "['<caption style=\"width:200px\"><i><\\/i><\\/caption><tr><td><i><\\/i>','border:3px solid;padding:4px;border-spac"
    "ing:2px;margin:6px;width:80px;height:50px;'],\n"
    "['<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption><tr><td><i><\\/i>','bord"
    "er:3px solid;padding:4px;border-spacing:2px;margin:6px;width:80px;height:50px;height:auto;width:auto'],\n"
    "['<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption>','border:3px solid;padd"
    "ing:4px;border-spacing:2px;margin:6px;width:80px;height:50px;height:auto;width:auto'],\n"
    "['<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption><tr><td><div style=\"wid"
    "th:5px;height:5px\"><i style=\"width:90px;height:90px\"><\\/i><\\/div>','border:3px solid;padding:4px'],\n"
    "['<tr><td><i><\\/i>','border:3px solid;padding:4px;border-spacing:2px;margin:6px;width:80px;height:50px;box-sizing"
    ":content-box'],\n"
    "['<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption><tr><td><i><\\/i>','bord"
    "er:3px solid;padding:4px;border-spacing:2px;margin:6px;width:80px;height:50px;box-sizing:content-box'],\n"
    "['<caption style=\"width:90px\"><i><\\/i><\\/caption><tr><td><i><\\/i>','border:3px solid;padding:0 10%'],\n"
    "['<caption style=\"margin:5px 3px 7px;border:1px solid;padding:2px\"><i><\\/i><\\/caption><tr><td>','border:3px so"
    "lid;padding:4px;border-spacing:2px;margin:6px;width:80px;height:50px;height:100px']]);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
