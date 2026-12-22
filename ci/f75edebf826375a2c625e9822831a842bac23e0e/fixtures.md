# native fixture documents
revision: f75edebf826375a2c625e9822831a842bac23e0e
run: https://github.com/NDevTK/APIClient/actions/runs/51116404602 attempt 1

- plain FAIL: 2
- plain PASS: 6
- replay PASS: 1
- replay UNSCORED: 1
- NO ROW: 9

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | personact | FAIL | 6 | @H pa-acts-numbered=0 pa-click=0 => FAIL |
| plain | personpointer | FAIL | 3 | @H pp-1-move=0 pp-2-move=0 pp-3-move=0 pp-4-move=0 pp-5-press=0 pp-6-move=0 pp-7-release=0 pp-8-move=0 pp-9-press=0 pp-10-move=0 pp-11-release=0 pp-12-move=0 pp-13-press=0 pp-14-move=0 pp-15-release=0 pp-16-press=0 pp-17-release=0 pp-18-press=0 pp-19-release=0 pp-20-press=0 pp-21-press=0 pp-22-release=0 pp-23-release=0 pp-24-move=0 pp-25-press=0 pp-26-release=0 pp-27-move=0 pp-28-press=0 pp-29-release=0 pp-30-move=0 pp-leave=0 => FAIL |
| replay | personpointer | UNSCORED | 14 | UNSCORED, plain FAIL (FAIL: pp-1-move pp-2-move pp-3-move pp-4-move pp-5-press pp-6-move pp-7-release pp-8-move pp-9-press pp-10-move pp-11-release pp-12-move pp-13-press pp-14-move pp-15-release pp-16-press pp-17-release ) |
| plain | clickhash | NO ROW | | |
| plain | messaging | NO ROW | | |
| plain | storedreq | NO ROW | | |
| replay | controlpaint | NO ROW | | |
| replay | cssshadow | NO ROW | | |
| replay | fitcontrol | NO ROW | | |
| replay | imagescale | NO ROW | | |
| replay | personact | NO ROW | | |
| replay | webfont | NO ROW | | |

passes, with seconds:
plain:bgimage(21) plain:webfont(39) plain:fontload(8) plain:requestroute(138) plain:fitcontrol(5) plain:recordrank(69) replay:bgimage(83) 
