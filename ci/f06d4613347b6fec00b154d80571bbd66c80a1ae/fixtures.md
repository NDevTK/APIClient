# native fixture documents
revision: f06d4613347b6fec00b154d80571bbd66c80a1ae
run: https://github.com/NDevTK/APIClient/actions/runs/51456253149 attempt 1

- plain PASS: 17
- replay PASS: 5
- replay UNSCORED: 2

BROKEN HERE: passes, or is not there, at main 57566c13c7664355feb531f10748ac9866ca4641:
* replay:chainwrite UNSCORED
* replay:replytwice UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| replay | chainwrite | UNSCORED | 62 | UNSCORED, plain FAIL (FAIL: chain-local chain-no-other — that is the whole of what this run left unanswered; each named row states its own claim where it is computed, and the @H stream above carries its diagnostic) |
| replay | replytwice | UNSCORED | 484 | UNSCORED, plain unscored (timed out at 120 s) |

passes, with seconds:
plain:compilelookstrrest(4) plain:compilearrayrest(5) plain:compiledirectrest(6) plain:compilelabelrest(6) plain:cqsheetrest(5) plain:compilererest(6) plain:paintdecode(5) plain:codegenrest(5) plain:importmap(3) replay:ownrun(74) replay:pagerun(22) replay:msgorigin(154) plain:compileparenrest(21) plain:compileasyncrest(21) plain:compilestrrest(21) plain:compiletplrest(22) plain:jsonstrrest(18) plain:decodecharge(18) plain:csstokenrest(18) plain:linkrest(18) replay:declwake(47) replay:headerlist(52) 
