# native fixture documents
revision: b7cc3ead3aa5fe760180c1b010f6cb7f1f4cb36d
run: https://github.com/NDevTK/APIClient/actions/runs/51251137762 attempt 1

- plain PASS: 22
- replay FAIL: 1
- replay NOT: 1

BROKEN HERE: passes, or is not there, at main 6d4153c13068297a488788e9d582840e1710b844:
* replay:cssfilter FAIL
* replay:hiddenpaint NOT

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | cssfilter | FAIL | 61 | FAIL — ram OK; park OK; resume OK; same FAIL (@WHY a COW key-order restore found the object's keys are not the set its layout entry saved: saved [], live [prototype]. Every change to a shared object's key list is captured before it happens (add_p); slice OK |
| replay | hiddenpaint | NOT | 516 | NOT REPLAYED — ram OK; park OK; resume unscored (timed out at 120 s); same unscored (timed out at 120 s); slice unscored (timed out at 120 s) |

passes, with seconds:
plain:tablepaint(22) plain:cssfilter(26) plain:svgimagepaint(33) plain:tablecolumns(16) plain:flextable(16) plain:tablews(13) plain:maskimage(50) plain:tablemembers(14) plain:gridnest4(14) plain:willchange(11) plain:listimage(29) plain:tableanon(5) plain:svgimage(6) plain:cellalign(6) plain:anontable(5) plain:tablerows(6) plain:floattable(6) plain:tablehints(5) plain:cssshadow(6) plain:clippath(19) plain:csstransition(7) plain:hiddenpaint(41) 
