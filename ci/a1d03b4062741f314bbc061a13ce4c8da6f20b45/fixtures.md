# native fixture documents
revision: a1d03b4062741f314bbc061a13ce4c8da6f20b45
run: https://github.com/NDevTK/APIClient/actions/runs/51475407039 attempt 1

- plain PASS: 5
- plain TIMEOUT: 1
- replay PASS: 9

BROKEN HERE: passes, or is not there, at main 14070f9d9fef39c68d01bf4d59753a8fed4f5fb4:
* plain:replytwice@60 TIMEOUT

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | replytwice@60 | TIMEOUT | 420 | @H reply-twice=0 => INCOMPLETE |

passes, with seconds:
plain:salemany(18) plain:declwake(18) plain:saleunfunded(54) replay:declwake(56) replay:pagerun(56) replay:mruid(48) replay:ownrun(114) replay:storedjson(159) plain:msgorigin(7) plain:sale(9) replay:determinism(17) replay:headerlist(24) replay:chainwrite(25) replay:msgorigin(149) 
