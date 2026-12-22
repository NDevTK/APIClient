/* The table members document: HTML §4.9 "Tabular data"'s collections, indices, insertions and deletions over a table
   whose sections stand out of the rows collection's order, then a fork on the fragment whose arms insert a row at an
   index of their own, and an unknown index that forks over the rows. Chrome for Testing 159.0.8154.112 gives every known
   value expected.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TABLEMEMBERS_H
#define ENGINE_HOST_FIXTURE_TABLEMEMBERS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TABLEMEMBERS[] =
    "<!doctype html><html><body><script>"
    "function mk(){var t=document.createElement('table');"
    "t.innerHTML='<tfoot><tr id=f1></tfoot><tr id=d1><td>x<th>y<thead><tr id=h1></thead><tbody><tr id=b1><tr id=b2>';"
    "document.body.appendChild(t);return t;}"
    "function ids(c){var v=[];for(var i=0;i<c.length;i++)v.push(c[i].id||c[i].tagName.toLowerCase());return v.join('.');}"
    "function put(u,s){fetch(u+'?v='+s);}"
    "var t=mk();put('/api/tmRows',ids(t.rows)+'_'+t.tBodies.length+t.rows.namedItem('b1').rowIndex+"
    "t.rows[3].sectionRowIndex+t.rows[1].cells[1].cellIndex);"
    "t=mk();var r=t.insertRow();r.id='n';put('/api/tmInsert',ids(t.rows)+'_'+r.parentNode.tagName);"
    "t=mk();t.insertRow(2).id='n';t.deleteRow(0);t.deleteRow(-1);put('/api/tmEdit',ids(t.rows));"
    "t=mk();t.textContent='';t.insertRow();put('/api/tmEmpty',ids(t.children)+'_'+t.rows.length);"
    "t=mk();var c=t.createCaption(),h=t.createTHead();t.deleteTFoot();var f=t.createTFoot(),b=t.createTBody();"
    "put('/api/tmCreate',ids(t.children)+'_'+(t.caption===c)+(h.rows.length)+(t.tFoot===f)+(t.tBodies[2]===b));"
    "t=mk();t.tHead=document.createElement('thead');t.tFoot=null;put('/api/tmSet',ids(t.children)+'_'+t.tFoot);"
    "t=mk();r=t.rows[1];r.insertCell();r.insertCell(1).id='n';r.deleteCell(0);put('/api/tmCell',ids(r.cells));"
    "t=mk();var e=[];[function(){t.insertRow(6)},function(){t.deleteRow(5)},function(){t.tHead=t.tBodies[0]},"
    "function(){t.caption=t}].forEach(function(g){try{g()}catch(x){e.push(x.name)}});put('/api/tmThrow',e.join('.'));"
    "t=mk();if(location.hash.length>4)t.insertRow(0).id='long';else t.insertRow(5).id='short';"
    "put('/api/tmFork/'+t.rows[0].id,ids(t.rows));"
    "t=mk();t.deleteRow(location.hash.slice(1));fetch('/api/tmUnknown/'+ids(t.rows));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
