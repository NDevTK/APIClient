# native fixture documents
revision: 959d3b7411ccce466df0d08bfade953e77381c38
run: https://github.com/NDevTK/APIClient/actions/runs/51373532016 attempt 1

- plain PASS: 14
- replay FAIL: 3
- replay PASS: 5

BROKEN HERE: passes, or is not there, at main 4d05e85873a41f3277d931ba923a8620026ebc9f:
* replay:arrstoresale FAIL
* replay:cowkeyordersale FAIL
* replay:wirebody FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | arrstoresale | FAIL | 20 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"tf_ram_share_arg(argc, argv) == 0    tf_doc_share(doc_name) == 0","at":"engine/host/test_forced.c:22014","reason":"`--ram-share` was given for a document whose TF_DOCS r); park OK; resume OK; same OK; slice OK |
| replay | cowkeyordersale | FAIL | 18 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"tf_ram_share_arg(argc, argv) == 0    tf_doc_share(doc_name) == 0","at":"engine/host/test_forced.c:22014","reason":"`--ram-share` was given for a document whose TF_DOCS r); park OK; resume OK; same OK; slice OK |
| replay | wirebody | FAIL | 44 | FAIL — ram OK; park OK; resume FAIL (@WHY 23.2.3.26.2 steps 21-22 past an unknown-length target's example bytes: build a store past the example window that a read past it answers (engine/qjs/quickjs-builtin-typedarray.inc.h:1823)); same FAIL (@WHY 23.2.3.26.2 steps 21-22 past an unknown-length target's example bytes: build a store past the example window that a read past it answers (engine/qjs/quickjs-builtin-typedarray.inc.h:1823)); slice OK |

passes, with seconds:
plain:arrstore(5) plain:wirebody(6) plain:clockbytes(6) plain:taindex(6) plain:cowkeyordersale(5) plain:xhrtext(5) plain:fetchreply(6) replay:tacount(26) plain:tabytes(5) plain:bodyread(6) plain:arrstoresale(6) plain:tacount(7) plain:xhrsink(6) plain:domundosale(6) plain:refirexhr(9) replay:arrstore(22) replay:clockbytes(22) replay:fetchreply(20) replay:refirexhr(48) 
