/* The table row heights document (`tablerows`): tables whose used height exceeds their rows, by a declared
   `height` or by stretching as a flex item, and how css-tables-3 §3.10.5 "Distribution algorithm" gives the
   surplus to row groups and rows as Chrome does: auto rows in proportion, a fixed row kept, empty rows equally,
   a percentage row toward its percentage, a body group before a header group, a percentage group toward its
   percentage. One of test_forced.c's exploring documents (its TF_DOCS table). Each row reports a box's height
   and its top in the viewport, H@Y; Chrome for Testing 155.0.8059.84 gives every value expected. It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TABLEROWS_H
#define ENGINE_HOST_FIXTURE_TABLEROWS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TABLEROWS[] =
    "<!doctype html><html><body style=\"margin:0\">"
    "<table id=t1 style=\"height:100px;border-spacing:0\">"
    "<tr id=r1><td style=\"padding:0\"><div style=\"height:10px;width:5px\"></div></td></tr>"
    "<tr id=r2><td style=\"padding:0\"><div style=\"height:30px;width:5px\"></div></td></tr></table><div "
    "style=\"display:flex;height:100px\"><table id=t2 style=\"border-spacing:0\">"
    "<tr id=r3><td id=c3 style=\"padding:0\"><div style=\"height:10px;width:5px\"></div></td></tr>"
    "<tr id=r4><td style=\"padding:0\"><div style=\"height:30px;width:5px\"></div></td></tr></table></div"
    "><table id=t3 style=\"height:100px;border-spacing:0\">"
    "<tr id=r5 style=\"height:20px\"><td style=\"padding:0\"><div style=\"height:10px;width:5px\"></div><"
    "/td></tr>"
    "<tr id=r6><td style=\"padding:0\"><div style=\"height:30px;width:5px\"></div></td></tr></table>"
    "<table id=t4 style=\"height:100px;border-spacing:0\">"
    "<tr id=r7 style=\"height:20px\"><td style=\"padding:0\"><div style=\"height:10px;width:5px\"></div><"
    "/td></tr>"
    "<tr id=r8 style=\"height:30px\"><td style=\"padding:0\"><div style=\"height:30px;width:5px\"></div><"
    "/td></tr></table><table id=t5 style=\"height:100px;border-spacing:4px\">"
    "<tr id=r9><td style=\"padding:0\"></td></tr><tr id=r10><td style=\"padding:0\"></td></tr></table>"
    "<table id=t6 style=\"height:100px;border-spacing:0\"><thead>"
    "<tr id=r11><td style=\"padding:0\"><div style=\"height:10px;width:5px\"></div></td></tr></thead><tbo"
    "dy>"
    "<tr id=r12><td style=\"padding:0\"><div style=\"height:30px;width:5px\"></div></td></tr></tbody></ta"
    "ble><table id=t7 style=\"height:100px;border-spacing:0\">"
    "<tr id=r13 style=\"height:50%\"><td style=\"padding:0\"><div style=\"height:10px;width:5px\"></div><"
    "/td></tr>"
    "<tr id=r14><td style=\"padding:0\"><div style=\"height:30px;width:5px\"></div></td></tr></table>"
    "<table id=t8 style=\"height:100px;border-spacing:0\"><tbody>"
    "<tr id=r15><td style=\"padding:0\"><div style=\"height:10px;width:5px\"></div></td></tr></tbody><tbo"
    "dy>"
    "<tr id=r16><td style=\"padding:0\"><div style=\"height:30px;width:5px\"></div></td></tr></tbody></ta"
    "ble><table id=t9 style=\"height:100px;border-spacing:0\"><tbody style=\"height:60%\">"
    "<tr id=r17><td style=\"padding:0\"><div style=\"height:10px;width:5px\"></div></td></tr></tbody><tbo"
    "dy>"
    "<tr id=r18><td style=\"padding:0\"><div style=\"height:30px;width:5px\"></div></td></tr></tbody></ta"
    "ble><table id=t10 style=\"height:100px;border-spacing:0\">"
    "<tr id=r19><td style=\"padding:0\"><div style=\"height:10px;width:5px\"></div></td><td style=\"paddi"
    "ng:0;height:15px\"></td></tr><tr id=r20><td style=\"padding:0\"></td></tr></table>"
    "<script>"
    "function H(i){var r=document.getElementById(i).getBoundingClientRect();return r.height+'@'+r.top;}fe"
    "tch('/api/tablerows?r1='+H('r1')+'&r2='+H('r2')+'&r3='+H('r3')+'&r4='+H('r4')+'&r5='+H('r5')+'&r6='+"
    "H('r6')+'&r7='+H('r7')+'&r8='+H('r8')+'&r9='+H('r9')+'&r10='+H('r10')+'&r11='+H('r11')+'&r12='+H('r1"
    "2')+'&r13='+H('r13')+'&r14='+H('r14')+'&r15='+H('r15')+'&r16='+H('r16')+'&r17='+H('r17')+'&r18='+H('"
    "r18')+'&r19='+H('r19')+'&r20='+H('r20')+'&c3='+H('c3'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
