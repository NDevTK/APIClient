# native fixture documents
revision: f7936e9f0043e97743b84092f669eb860cfd4f10
run: https://github.com/NDevTK/APIClient/actions/runs/51325177281 attempt 1

- plain FAIL: 1
- plain PASS: 8
- replay UNSCORED: 1

BROKEN HERE: passes, or is not there, at main 4634ddba99fae6ffb8d27e095a93d47ba09037c4:
* plain:transformpaint FAIL
* replay:transformpaint UNSCORED

| mode | document | verdict | s | why |
|---|---|---|---|---|
| plain | transformpaint | FAIL | 10 | @H transformpaint-0=1 transformpaint-1=1 transformpaint-2=1 transformpaint-3=1 transformpaint-4=1 transformpaint-5=0 transformpaint-6=1 transformpaint-7=1 transformpaint-8=0 transformpaint-9=1 transformpaint-10=1 transformpaint-11=1 transformpaint-12=0 transformpaint-13=1 transformpaint-14=1 transformpaint-15=1 transformpaint-16=1 transformpaint-17=1 transformpaint-18=1 transformpaint-19=0 transformpaint-20=1 transformpaint-21=1 transformpaint-22=1 transformpaint-23=1 transformpaint-24=1 transformpaint-25=1 transformpaint-26=0 transformpaint-27=1 transformpaint-28=1 transformpaint-29=1 transfo |
| replay | transformpaint | UNSCORED | 59 | UNSCORED, plain FAIL (FAIL: transformpaint-5 transformpaint-8 transformpaint-12 transformpaint-19 transformpaint-26 — that is the whole of what this run left unanswered; each named row states its own claim where it is comp) |

passes, with seconds:
plain:personwheel(7) plain:inlinecontext(8) plain:interpolation(5) plain:varpaint(26) plain:domscroll(10) plain:framemoves(11) plain:shadowstyle(11) plain:inlineshift(12) 
