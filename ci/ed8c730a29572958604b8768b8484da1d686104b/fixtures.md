# native fixture documents
revision: ed8c730a29572958604b8768b8484da1d686104b
run: https://github.com/NDevTK/APIClient/actions/runs/51124740511 attempt 1

- plain ABORT(134): 1
- plain PASS: 13
- replay PASS: 1
- replay UNSCORED: 1

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | persontype | ABORT(134) | 11 | @WHY {"phase":"assert","cond":"s <= e && e <= len","at":"engine/host/browser/core/html/text_control_selection.c:895","reason":"a text control's stored selection is outside its relevant value — every write of the value clamps it"} |
| replay | persontype | UNSCORED | 136 | UNSCORED, plain FAIL (@WHY {"phase":"assert","cond":"s <= e && e <= len","at":"engine/host/browser/core/html/text_control_selection.c:895","reason":"a text control's stored selection is outside its relevant value — every w) |

passes, with seconds:
plain:framefocusin(6) plain:personrelay(6) plain:focusring(7) plain:focusbox(8) plain:validity(5) plain:controlpaint(4) plain:refireact(7) plain:framefocus(9) plain:typedinput(11) plain:refire(13) plain:personwheel(8) plain:inputparts(6) plain:forms(9) replay:focusring(32) 
