/* The select members document: HTML §4.10.7 "The select element", §4.10.10 "The option element" and §2.6.4.3 "The
   HTMLOptionsCollection interface". Each statement edits a select of three options through one member and sends its
   options' values, the selected index and the value; then a fork on the fragment appends an option of its own in each
   arm, and an unknown assigned as `value` forks over the options it can match. Chrome for Testing 159.0.8154.112
   gives every known value expected. The selects are in no box, so none is laid out.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SELECTMEMBERS_H
#define ENGINE_HOST_FIXTURE_SELECTMEMBERS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SELECTMEMBERS[] =
    "<!doctype html><html><body><script>"
    "var box=document.body.appendChild(document.createElement('div'));box.hidden=true;"
    "function mk(){var s=document.createElement('select');s.innerHTML='<option>a<option value=b>B<option>c';"
    "box.appendChild(s);return s;}"
    "function put(u,s,x){var v=[];for(var i=0;i<s.options.length;i++)v.push(s.options[i].value);"
    "fetch(u+'?v='+v.join('.')+'_'+s.selectedIndex+'_'+s.value+(x===undefined?'':'_'+x));}"
    "var s=mk();s.value='b';put('/api/smValue',s,s.type+s.selectedOptions.length+s.selectedOptions[0].text);"
    "s=mk();s.selectedIndex=2;put('/api/smIndex',s,s.options[2].index);"
    "s=mk();s.value='zz';put('/api/smNone',s,s.selectedOptions.length);"
    "s=mk();s.value='zz';s.add(new Option('n'));put('/api/smReset',s,s.item(3).text+s.item(4));"
    "s=mk();s.length=5;put('/api/smGrow',s,s.length);"
    "s=mk();s.options.length=0;put('/api/smClear',s,s.length);"
    "s=mk();s.options[s.options.length]=new Option('t','d',false,true);put('/api/smAppend',s);"
    "s=mk();s[1]=new Option('r');s.options[0]=null;put('/api/smSet',s);"
    "s=mk();s.add(new Option('n'),1);s.options.add(new Option('m'),s[0]);s.remove(3);put('/api/smAdd',s);"
    "s=mk();s.multiple=true;s[1].selected=s[2].selected=true;"
    "put('/api/smMultiple',s,s.type+s.selectedOptions.length+s.size);"
    "s=mk();s[2].selected=true;s[0].selected=true;put('/api/smExclusive',s);"
    "s=mk();s[0].text=' x  y ';s[0].id='zed';"
    "put('/api/smText',s,s[0].text.length+s.namedItem('zed').textContent.length+(s.options.zed===s[0]));"
    "s=mk();try{s[0]='q'}catch(e){put('/api/smType',s,e.name);}"
    "s=mk();if(location.hash.length>4)s.add(new Option('long'));else s.add(new Option('short'),0);"
    "put('/api/smFork/'+s.options.length+s[0].value,s);"
    "s=mk();s.value=location.hash.slice(1);fetch('/api/smUnknown/'+s.selectedIndex);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
