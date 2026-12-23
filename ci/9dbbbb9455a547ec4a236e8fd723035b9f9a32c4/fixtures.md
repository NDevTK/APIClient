# native fixture documents
revision: 9dbbbb9455a547ec4a236e8fd723035b9f9a32c4
run: https://github.com/NDevTK/APIClient/actions/runs/51465524028 attempt 1

- plain ABORT(134): 3
- plain FAIL: 1
- plain PASS: 19

BROKEN HERE: passes, or is not there, at main 14070f9d9fef39c68d01bf4d59753a8fed4f5fb4:
* plain:fdunkname ABORT(134)
* plain:idbkeypath ABORT(134)
* plain:storedjson ABORT(134)
* plain:typetag FAIL

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | fdunkname | ABORT(134) | 17 | @WHY JS_GetTypedArrayType was asked of an unknown at engine/host/solver/cow.c:1261: the class test answers for its cell and not for the value; ask the solver, or say there that an unknown is none (engine/qjs/quickjs.c:28656) |
| plain | idbkeypath | ABORT(134) | 4 | @WHY JS_IsArray was asked of an unknown at engine/host/browser/core/indexeddb/idb_object_store.c:1746: the class test answers for its cell and not for the value; ask the solver, or say there that an unknown is none (engine/qjs/quickjs.c:28656) |
| plain | storedjson | ABORT(134) | 4 | @WHY JS_GetTypedArrayType was asked of an unknown at engine/host/solver/cow.c:1261: the class test answers for its cell and not for the value; ask the solver, or say there that an unknown is none (engine/qjs/quickjs.c:28656) |
| plain | typetag | FAIL | 18 | @H type-tag-number=1 type-tag-string=0 type-tag-arms=1 => FAIL |

passes, with seconds:
plain:idbscopefork(5) plain:srcmessage(5) plain:messaging(5) plain:bodydoors(6) plain:bigintunk(6) plain:reflectunk(6) plain:forms(8) plain:blobunk(4) plain:repost(3) plain:idbkpwalk(20) plain:isarraytype(21) plain:typeoffacet(21) plain:idbstorefork(22) plain:msgjson(19) plain:b64coerce(18) plain:srcmember(19) plain:statesinks(21) plain:clonehandler(14) plain:decoder(17) 
