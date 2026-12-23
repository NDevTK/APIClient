# native fixture documents
revision: 6f67a0ba325554a99bd4b1fd45b9bbb12d423adb
run: https://github.com/NDevTK/APIClient/actions/runs/51300427819 attempt 1

- plain PASS: 8
- plain TIMEOUT: 1
- replay FAIL: 1
- replay PASS: 4

Nothing broken against main d2c3e9176417b75a1d63ca6823cf61d72ca048b5.

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | candbase | TIMEOUT | 421 | @H cbase-fired=0 => INCOMPLETE |
| replay | parkmarks | FAIL | 35 | FAIL — ram FAIL (@WHY {"phase":"assert","cond":"tf_ram_share_arg(argc, argv) == 0    tf_doc_share(doc_name) == 0","at":"engine/host/test_forced.c:21905","reason":"`--ram-share` was given for a document whose TF_DOCS r); park OK; resume OK; same OK; slice OK |

passes, with seconds:
plain:idbkpinject(5) plain:parkmarks(8) plain:deferstarve(22) plain:linkfork(33) replay:worker(26) replay:messaging(89) replay:cuthold(208) plain:msglang(6) plain:worker(6) plain:messaging(7) plain:cuthold(12) replay:linkfork(129) 
