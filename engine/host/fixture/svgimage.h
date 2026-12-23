/* The SVG image document: an SVG file as an image (core/svg/svg_image.h). Each value is Chrome 159.0.8154.112's for this page's
   own bytes.
   - `sizes`: natural and laid out sizes over the root's `width`, `height`, `viewBox` and `preserveAspectRatio`.
   - `types`: what is an SVG image: another root, an ill-formed file and a type with a parameter.
   - `canvas`: drawImage() of one at its natural size and scaled.
   - `boxes`: an `img` and an Image Button laid out, a canvas as wide as its grid's one column, and links around a block
     and around a float.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SVGIMAGE_H
#define ENGINE_HOST_FIXTURE_SVGIMAGE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SVGIMAGE[] =
    "<!doctype html><html><head><style>"
    "body{margin:0}img,input{display:block}#z{width:800px}"
    "</style></head><body>"
    "<img src=\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='20' height='10'%3E%3Crect width='10' height="
    "'10' fill='red'/%3E%3Crect x='10' width='10' height='10' fill='blue'/%3E%3C/svg%3E\"><input type=image src=\"data:image/svg+"
    "xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='20' height='10'%3E%3Crect width='10' height='10' fill='red'/%3E%3Crec"
    "t x='10' width='10' height='10' fill='blue'/%3E%3C/svg%3E\" width=40><div id=z></div>"
    "<script>"
    "var D=document,Z=[\"width='10.6' height='7.4'\",\"viewBox='0 0 33 10'\",\"width='50%' height='30'\",\"viewBox='0 0 5 10' preserve"
    "AspectRatio='none'\",\"height='20' viewBox='0 0 5 10'\",\"width='-3' height='20'\"],X=[\"<html xmlns='http://www.w3.org/1999/xht"
    "ml'/>\",\"<svg xmlns='http://www.w3.org/2000/svg' width='20' height='10'><\\/svg><p>\"],U='/api/sgi/',N=\"xmlns='http://www.w3."
    "org/2000/svg'\",z=D.getElementById('z'),T=[],E=[],i,j,k;for(i=0;i<Z.length;i++){k=D.createElement('img');k.src='data:image/"
    "svg+xml,'+encodeURIComponent('<svg '+N+' '+Z[i]+'/>');T.push(k)}for(i=0;i<X.length;i++){k=new Image();k.src='data:image/sv"
    "g+xml,'+encodeURIComponent(X[i]);E.push(k)}k=new Image();k.src='data:IMAGE/SVG+XML;charset=utf-8,'+encodeURIComponent('<sv"
    "g '+N+'/>');E.push(k);onload=function(){var o=[],r,b,c=D.createElement('canvas'),g;for(i=0;i<T.length;i++){z.appendChild(T"
    "[i]);b=T[i].getBoundingClientRect();o.push(T[i].naturalWidth+'x'+T[i].naturalHeight+' '+Math.round(b.width)+'x'+Math.round"
    "(b.height))}fetch(U+'sizes?v='+encodeURIComponent(o.join('|')));o=[];for(i=0;i<E.length;i++)o.push(E[i].complete+' '+E[i]."
    "naturalWidth);fetch(U+'types?v='+encodeURIComponent(o.join('|')));o=[];g=c.getContext('2d');g.drawImage(D.images[0],0,0);g"
    ".drawImage(D.images[0],40,0,40,20);r=[[5,5],[15,5],[25,5],[50,10],[70,10],[50,30]];for(i=0;i<6;i++)o.push([].join.call(g.g"
    "etImageData(r[i][0],r[i][1],1,1).data));fetch(U+'canvas?v='+encodeURIComponent(o.join('|')));o=[];for(i=0;i<2;i++){b=D.bod"
    "y.children[i].getBoundingClientRect();o.push(b.width+'x'+b.height)}z.innerHTML='<div style=\"display:grid;width:200px\"><can"
    "vas width=480 height=300 style=\"width:100%\"></canvas></div><div style=\"display:grid;width:200px\"><canvas width=480 height="
    "300 style=\"max-width:100%\"></canvas></div><a><div style=\"height:9px\"></div></a><a><span style=\"float:left\">x</span></a>';j"
    "=z.querySelectorAll('canvas,a');for(i=0;i<j.length;i++){b=j[i].getBoundingClientRect();o.push(b.width+'x'+b.height)}fetch("
    "U+'boxes?v='+encodeURIComponent(o.join('|')))}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
