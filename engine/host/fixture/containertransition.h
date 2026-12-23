/* Container queries and units where a style change event runs (`containertransition`): css-conditional-5 §5.4 "Container
 * Queries: the @container rule" and §7 "Container Relative Lengths: the cqw, cqh, cqi, cqb, cqmin, cqmax units" over css-
 * transitions-1 §3 "Starting of transitions". What each element computes to and the transitions it runs after its
 * container's width, bar and nesting change (a, n), as that width transitions (t), the events (f), and what of a container
 * with a bar or a gutter is queried (q). Chrome 159.0.8154.112's answers. One of test_forced.c's exploring documents (its
 * TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CONTAINERTRANSITION_H
#define ENGINE_HOST_FIXTURE_CONTAINERTRANSITION_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CONTAINERTRANSITION[] =
    "<!doctype html><html><head><style>body{margin:0;font:10px/10px \"DejaVu Sans Mono\"}.c{container-type:inline-size;widt"
    "h:100px;height:60px;overflow:auto}.x{color:red;margin-left:0;transition:color 9s linear,margin-left 9s linear}.y{width"
    ":10cqw;transition:width 9s linear}.z{height:200px}@container (min-width:150px){.x{color:blue;margin-left:20px}}@contai"
    "ner (min-width:90px){.w{opacity:.5;transition:opacity 9s}}</style></head><body>"
    "<script>"
    "var D=document.createElement('div');document.body.appendChild(D);var o=[],G=getComputedStyle,A=function(e){return e.ge"
    "tAnimations().map(function(a){return a.transitionProperty+':'+a.effect.getKeyframes().map(function(k){return k[a.trans"
    "itionProperty.replace('-l','L')]}).join('>')}).sort().join(',')},R=function(n,e,p){o.push(n+'='+G(e)[p]+' '+A(e))},S=f"
    "unction(k){fetch('/api/ct/'+k+'?v='+encodeURIComponent(o.join('|')));o=[]};D.innerHTML='<div class=c id=c><div class=x"
    " id=x>x</div><div class=y id=y>y</div><div class=w id=w>w</div></div>';R('x',x,'color');R('y',y,'width');R('w',w,'opac"
    "ity');c.style.width='200px';R('x wide',x,'color');R('margin',x,'marginLeft');R('y wide',y,'width');c.insertAdjacentHTM"
    "L('beforeend','<div class=z id=z></div>');R('y with bar',y,'width');z.remove();c.style.width='104px';c.insertAdjacentH"
    "TML('beforeend','<div class=z></div>');R('w beside bar',w,'opacity');R('x narrow',x,'color');S('a');D.innerHTML='<div "
    "class=c id=c style=\"width:300px\"><div class=c id=d style=\"width:auto\"><div class=x id=x>x</div><div class=y id=y>y"
    "</div></div></div>';R('x',x,'color');R('y',y,'width');d.style.width='50%';R('x half',x,'color');R('y half',y,'width');"
    "c.style.width='100px';R('x small',x,'color');R('y small',y,'width');d.style.containerType='normal';R('y outer',y,'widt"
    "h');S('n');D.innerHTML='<div class=c id=c style=\"transition:width 9s linear\"><div class=x id=x>x</div><div class=y i"
    "d=y>y</div></div>';R('y',y,'width');c.style.width='200px';R('c moves',c,'width');R('x still',x,'color');R('y still',y,"
    "'width');c.getAnimations()[0].currentTime=9000;R('x there',x,'color');R('y there',y,'width');S('t');['','overflow:scro"
    "ll','overflow:hidden;scrollbar-gutter:stable','container-type:size;overflow:auto scroll','container-type:size;height:4"
    "4px'].forEach(function(t){D.innerHTML='<div class=c style=\"width:104px;'+t+'\"><p class=q style=\"transition:none;wid"
    "th:10cqw;height:10cqh;margin:0\"></p><div class=w></div><div class=z></div></div>';var q=D.querySelector('.q');o.push("
    "[G(q).width,G(q).height,G(q.nextSibling).opacity,D.firstChild.clientWidth])});S('q');document.addEventListener('transi"
    "tionrun',function(e){o.push(e.target.id+' '+e.propertyName)});D.innerHTML='<div class=c id=c><div class=x id=x>x</div>"
    "<div class=w id=w>w</div></div>';G(x).color;c.style.width='200px';requestAnimationFrame(function(){requestAnimationFra"
    "me(function(){requestAnimationFrame(function(){o.sort();S('f')})})});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
