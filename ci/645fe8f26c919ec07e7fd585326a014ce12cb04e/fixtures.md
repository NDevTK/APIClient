# native fixture documents
revision: 645fe8f26c919ec07e7fd585326a014ce12cb04e
run: https://github.com/NDevTK/APIClient/actions/runs/51102265098 attempt 1

- plain ABORT(134): 1
- plain PASS: 11
- plain TIMEOUT: 1
- replay PASS: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | modules | TIMEOUT | 420 | @H injected-script=1 injected-script-el=1 md-self=1 md-fork-ran=1 md-fork-reach=1 md-fork-both=1 md-fork-bind=1 mod-entered=1 mod-const=1 mod-default=1 mod-typeask=1 mod-type=1 im-ask=1 im-map=1 im-merge=1 im-skip=1 im-null=1 im-scope-out=1 im-scope-in=1 im-late1=1 im-late2=1 im-err=1 mod-spec-bare-ask=1 mod-spec-bare=1 mod-spec-same-ask=1 mod-spec-same=1 mod-spec-handler-ask=1 mod-spec-handler=1 mod-spec-eval-ask=1 mod-spec-eval=1 mod-world-reach=0 mod-world=0 cj-ran=1 cj-reach=1 cj-world=1 mod-drive-ran=1 mod-drive-fn=1 mod-drive-const=1 mh-ask=1 mh-dep=1 mh-host=1 mh-bind=1 mh-default=1 mh- |
| plain | orphan | ABORT(134) | 19 | @E {"phase":"assert","cond":"js","at":"engine/host/test_forced.c:11743","reason":"the fixture could not render the result document — its verdict AND its completion moment are both functions of that one string, so the run can neither report nor decide it is finished"} |

passes, with seconds:
plain:recordkind(5) plain:fetchreply(7) plain:svgres(20) replay:requestsite(12) plain:scripts(3) plain:requestsite(4) plain:forms(6) plain:grouppay(3) plain:xhrtext(4) plain:messaging(4) plain:checkclick(13) plain:lazyimg(36) 
