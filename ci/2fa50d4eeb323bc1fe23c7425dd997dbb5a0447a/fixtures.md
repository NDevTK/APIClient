# native fixture documents
revision: 2fa50d4eeb323bc1fe23c7425dd997dbb5a0447a
run: https://github.com/NDevTK/APIClient/actions/runs/51130016779 attempt 1

- plain ABORT(139): 5
- plain PASS: 4
- replay UNSCORED: 3

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | blankready | ABORT(139) | 9 | @H blankready=0 blankready-write=0 => INCOMPLETE |
| plain | closurekinds | ABORT(139) | 5 | @H ck-each-name=0 ck-each-object=0 ck-alike-once=0 => INCOMPLETE |
| plain | orphanlist | ABORT(139) | 6 | @H orphan-list-each=0 orphan-list-cost=0 => INCOMPLETE |
| plain | orphanrest | ABORT(139) | 11 | @H orphan-walk-rest=0 => INCOMPLETE |
| plain | ownsplit | ABORT(139) | 5 | @H ownsplit-end=0 ownsplit-one=1 ownsplit-throws=0 => INCOMPLETE |
| replay | closurekinds | UNSCORED | 15 | UNSCORED, plain FAIL (@H ck-each-name=0 ck-each-object=0 ck-alike-once=0 => INCOMPLETE) |
| replay | orphanlist | UNSCORED | 18 | UNSCORED, plain FAIL (@H orphan-list-each=0 orphan-list-cost=0 => INCOMPLETE) |
| replay | ownsplit | UNSCORED | 18 | UNSCORED, plain FAIL (@H ownsplit-end=0 ownsplit-one=1 ownsplit-throws=0 => INCOMPLETE) |

passes, with seconds:
plain:looplen(7) plain:ownrun(18) plain:linktwice(7) plain:reachwrap(12) 
