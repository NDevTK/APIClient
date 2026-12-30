# Scheduler policy

The rules every policy keeps are in `docs/spec/scheduler.md`. This file holds the current policies. Their terms and
constants are heuristics under CLAUDE.md's disposition rule: a change to one is a change to this file, made with the
real-site evidence for it.

## Level 2: the paths of a page

`renderer/solver/src/queue.rs`, `explorer.rs` and `act.rs`. A turn is one quantum of work, given to a path or to a search for the text that leads one. Each rule is an order: nothing is dropped, and a path waits longer the less it can still show.

**The turn** is 1000 units for a solver and 3000 for the person's visit, which runs in a process of its own and is one path. Between two turns the messages that came are taken, so a click waits for one turn. Measured on 2026-12-27 as a visit (3 runs of each, the least; the machine was loaded):

| units a turn | a loop of 40M units | react.dev: 99 % of turns, and those over 1 ms | vuejs.org | developer.mozilla.org |
|---|---|---|---|---|
| 1000 | 305 ms | 0.32 ms, 44 | 2.0 ms, 23 | 0.46 ms, 13 |
| 2000 | | 0.63 ms, 38 | 1.4 ms, 14 | 0.98 ms, 12 |
| 3000 | 212 ms | 1.02 ms, 46 | 2.4 ms, 15 | 1.8 ms, 20 |
| 5000 | | 1.7 ms, 53 | 3.1 ms, 22 | 2.4 ms, 26 |
| 10000 | 196 ms | 4.9 ms, 77 | 5.2 ms, 21 | 4.8 ms, 53 |

At 3000 as many turns take more than a millisecond as at 1000: those are single steps, up to 50 ms long, that no quantum parts. A turn costs about 2.6 microseconds beside its work, so a loop gains 30 % and a page as a whole nothing that shows. Nothing that a solver has of a visit says where the visit's turns ended: an input is taken between two tasks by the page's own clock, and a reply comes with its own time.

**The visit's own path has every second turn** while it can go on, and fifteen of sixteen until its page stands, which is when somebody first does something to the loaded page (below). It is a share and no rank (docs/spec/scheduler.md). A half is the split that names neither side. Once the path brings nothing new, it has fewer: one for two of the others' where it did as much since as before, one for three after twice as much, and so on. On a saved copy of tldraw.com it had half of 86M units until its own clock stood at 45 hours, and nothing came of all but the first 2M. The fifteen are a placeholder: all turns were as good on the pages below and leave nothing to the others where a script before the load never ends. Addresses without queries that a run had come to, by its work (`explore.rs`, one run each, 2026-12-27, with the share until the load alone):

| page | loaded after, of its own work | with half, at 5M, 10M, 40M | with fifteen of sixteen | with all until the load |
|---|---|---|---|---|
| vuejs.org | 2.1M | 26, 43, 49 | 52, 52, 53 | 56, 57, 58 |
| developer.mozilla.org | 2.2M | 49, 62, 92 | 57, 64, 105 | 57, 64, 103 |
| react.dev | 8.7M | 51, 54, 62 | 53, 53, 63 | 53, 53, 63 |

It made no difference on linear.app (326, 326, 334 addresses, 360 at 120M) nor on youtube.com, whose own path ended at a function that is not built.

**A request that a person has made again goes before all else** (`renderer/solver/src/compose.rs`): somebody waits for it, and it is one path, from which none parts. It goes on until it comes to the request, or its page has nothing left to do, or the person stops it. Behind twice the work that the path of the record had and a million units, a placeholder, it has every other turn, since a page whose timers never end would else hold up all other paths.

**What is left is shared by lanes, by their work.** A lane is what has so many acts of others on its path, a reply that no server sent counted as one (below), the attacks of those apart from the rest. Each lane has the same share of work, halved for each act: an act more is worth a turn of what has one less, twice over, so no depth of acts starves and none starves the page's own code. The attacks have a lane beside the paths because a place that an attacker's text has come to is proven while others are still found. The halves are the split that names no side; no site has spoken for them.

**A request that did not leave, and one that was refused, have another side.** Only the visit's requests leave and the scripts that a path loads, so a forced path that waits for another would end there, and a page that is seen logged out would show its login alone. Where a script reads the reply, another path goes on with one that is made up: JSON with nothing in it, whose text is sought by what the page asks of it as that of any source is. A reply that came with a status of 400 and above is such a one on the paths that go on as if it had succeeded; one that succeeded is what the server sent on every path. The fork stands where the page asks (its status, a member of its text) and not at the request, so a reply that is only passed on costs one path. Such a path is forced, and its lane has half the share of what stands on replies that came, half again for each further one. It comes 100 ms after the request by the path's clock, which is a placeholder: no site has shown an order of replies and timers that a forced path needs.

**A page has a visitor who was here before.** (`renderer/solver/src/kept.rs`.) What an app shows to who signed in stands behind an item of its storage that the visit does not have. At the first such item that the visit asks for, another path goes on that has it, and every further one that it asks for: `{}`, sought by what the page asks of it as a made-up reply is. Where the page has settings that are null until it knows better, and the item is copied over them, all of these hold a token, and so does an item in which the page looks for a point: a JWT whose time is to come, so that the page's own code decodes and reads it. What the server refused the visit is made up for this path, and what it answered stays. The paths without one of the items part from it, and any other path parts where it asks for one, for the arm of that item.

A reply that is made up for it is as full as an argument of a call is: what the page asks for is there, and a list has one element. What a built-in looks for among texts of the page's own, as `["user", "admin"].includes(me.role)` does, is the first of them: an app shows itself to who has one of the roles that it writes down (Open WebUI, 2026-12-30; it is wrong where such a list holds what is bad). What the page asks any value for is none of this: a site that read a property off values of four shapes that had it not looks for a mark of a library's own, as `value.__v_isRef` does. The four are from three apps (Airflow, NocoDB, Open WebUI, 2026-12-30), counted by the names that the visitor's path was asked for and not by the site: values of 4 to 22 shapes lacked a mark, and of none to three what an app has in its replies, but for `id`, `data`, `status`, `headers`, `body` and `timestamp` with 4 to 24, which libraries read off values of their own too. That is wrong wherever a page goes on only where something is not there: an app asks its settings for `status`, `statusText` and `headers` to see whether they are an error. So where the page asks first whether a member of such a reply is there, the path on which it is not goes on beside the first, as a path of the visitor too. One place, member and answer part them once; another path that would part there waits for the arm as any does. About nine such questions stand in a row in Airflow, and with each path parting at each of them hundreds differed by nothing but earlier answers. What that costs is not settled: one run without the rule opened the page at 122M units in place of 184M, and then had no dashboard by 200M.

These paths are one lane among the others, with the most that a lane may have (four shares, as one that brings four times as many requests as all): a page behind a sign-in is drawn for long before it asks for anything, and nothing says how far it is until then. Among them one leads until it ends, or is woken for nothing (below), when it is none of them: it has all turns but one in four, since a page asks for what it shows once it is drawn, and of two that are half drawn neither asks. The others have the fourth, that first which did the least since it was last in a function which no path without a call of ours had been in, or came to code or a request that no path had, and so does the next that leads; a path that parted counts as if it had done 50,000 units more. Where the page calls a member of a value in a made-up reply, which no server's reply lets it do, the path took that value for what it is not, though the page may catch what it throws and draw an error: the path that parted last at what is said of that value leads in its place. Airflow's router takes its settings for a response where they have `status`, `statusText`, `headers` and `body`, and calls `headers.get`. The fourth and the 50,000 are placeholders. Before, the one led that came to something new last: five half drawn pages of Airflow took the lead from one another, and the page behind the sign-in came at 119M units, at 184M, or not by 260M, by chance; with this it came at 86M, 86M and 87M in one run each of three builds. That no path at all had the code says too little here, since calls that nobody makes come to most functions before. What a function is worth beside a request is not said anywhere: counted as one, and as a sixteenth of one, NocoDB came to 200 endpoints at 40M in the one case, and to 269 at 100M in the other, where it has 271.

Endpoints named, usable and wrong (`testing/apps.mjs`, dev builds, one run each, 2026-12-28), with one path for the visitor and with these:

| | 40M before | 40M | 100M before | 100M |
|---|---|---|---|---|
| Directus | 13 / 8 / 3 | 17 / 10 / 3 | 46 / 29 / 8 | 47 / 29 / 7 |
| Open WebUI (memory ends it at 79M, now at 69M) | 554 / 159 / 7 | 559 / 164 / 7 | 574 / 170 / 13 | 575 / 172 / 11 |
| NocoDB | 270 / 44 / 2 | 269 / 45 / 1 | 271 / 45 / 6 | 271 / 45 / 2 |
| Airflow | 166 / 53 / 0 | 124 / 56 / 0 | 169 / 56 / 0 | 169 / 56 / 0 |

The cost is Airflow at 40M, where 47 addresses come later; at 100M it has all 144 that its scripts spell, as before. At 184M it draws its dashboard as for who signed in, which it did not before.

How many made up replies a path of the visitor rests on takes nothing from its share, since that is what the visitor is. What parted from these for another arm has a lane beside that of the page's own paths, with half a share. What a person can do first on what the visitor sees has the share of the page's own. What the visitor does not come to: an app that keeps its sign-in in a cookie or in IndexedDB.

**A function that no path called is called by us.** (`renderer/solver/src/uncalled.rs`.) Once a page stands, the functions that its world can reach and that nobody called are looked for, the first closure of each, and again where a path ran code that was new, as soon as others did four units of work for each record that the last look came to. (At 40M units, the mean of four seeds: a quarter of a unit, one and a half and four name 570, 570 and 571 endpoints on Open WebUI, 36, 36 and 36 on Directus, 145, 154 and 151 on Airflow; sixteen name 28 on Directus.) What came of such a call is there on its own path alone, so that is looked for when the path ends, among what was made since the call. Each is called in the world where it was found, by a path of its own, with arguments of which nothing is known: a JSON text with nothing in it, sought by what the function asks of it as a reply is. The path that goes on takes an argument, and a member of one, to be there where it is asked for the first time, since whoever calls the function gives it what it takes and a request has all its parts then; a list has one element, and a loop over what nobody knows the end of goes round once. The other answer waits, as each does, so nothing is left out by that. `this` is the object that holds the function, or one that inherits it from that. Such paths have lanes beside those of the page, each with the share that its acts and made up replies give it, the call counted as an act.

What the page was about to do itself waits while a call goes on, since a path of a call is there for what comes of that alone: on Directus each call paid 30 to 60 turns of the page's own timers. A call that asked for nothing and owes a promise at its end has them go on, once.

Which function is next, and how long one goes on that asked for nothing yet, is said by what the calls brought so far (`tally.rs`):

1. The first turns are spread: of each script the function in the middle, then those in the middle of the halves, and so on, all scripts by turns. The place is that of the function among all of its script, whatever was called or found before, so that two loads of a page have one order.
2. One that asked for something has those beside it in the script called next, on both sides, and beyond one that asked for nothing the next, up to 16. Those that were called already and asked for nothing yet go on for the same reason.
3. A function is one item with all its paths. One path goes on to its end or its request before those that were led to one arm more, since a request by axios takes 29 turns, and four paths half way there have brought nothing. After 64 turns, a placeholder, the next has its turns.
4. The functions that have an address, or a part of one, among the texts of their own code are kinds for themselves, one for each moment of the page at which they were found, and those that make one that does are another. Being read off the text it says no more than who is in the kind: what its calls bring says what its turns are worth, so on a page where it means nothing it costs what every kind does that brings nothing. A call of one that names an address has 32 turns as one, since a method of NocoDB's interface takes 17 to 22 to its request: cut into stages, 860 such methods had their first turns at a moment where one in three asks, and none its last. Three of them are taken to have asked before the first did.
5. The next turn goes to the kind and the stage (its first turn, up to 3, 15, 63 and so on) that brought most requests for the work of that stage or on the way to a later one. One request more than came is counted for the turns of one call, so what was not tried is tried, and stages of which nothing is known get the same work each. Of a path that was led to another arm the kind says little: all such paths are one.
6. A page has few ways to a server, and who asks holds one (`readers.rs`). So each thing that a function reads by a name of a scope around it, or that it is a member of, is a kind too, of which every call of a reader is one, for whatever reason it is called; once one that led to a request read it, those that read it and wait are called for that, the thing first that brought most by point 5, and behind it those in which another function reads it. Nothing says beforehand which of them is the way: a helper that five hundred read, of whom forty were called for nothing, is behind it by its own count. Of the functions that nobody had called, and the endpoints that their scripts spell (testing/apps.mjs, 2026-12-29): on Directus 134 of 23,159 read the one that holds 72 of 89, on NocoDB 310 of 11,995 all 272, on Airflow 200 of 10,347 141 of 144, on crates.io 47 of 1,330 6 of 22; Open WebUI calls the global `fetch` and has none, nor was one found on bsky.app, whose client is the `this` of a class.
7. A request that was asked for before is none that a call brought, by whatever kind: many functions may ask for the same.

What point 6, the order of point 1 and the loops below brought (`testing/apps.mjs`, builds with asserts, 100M units, the mean of three runs whose replies take other times, 2026-12-29): endpoints that the scripts spell and are named, how many are usable, and fields with a value that the page names, of all fields. The first column has none of them, the second the loops alone, the third all.

| | none | loops | all |
|---|---|---|---|
| Open WebUI | 417, 157, 119 of 513 | 418, 158, 116 of 521 | 419, 164, 134 of 549 |
| NocoDB | 267, 25, 15 of 27 | 268, 26, 15 of 26 | 270, 26, 15 of 26 |
| Airflow | 144, 42, 4 of 681 | 144, 42, 3 of 677 | 144, 42, 2 of 677 |
| Directus | 31, 14, 38 of 55 | 35, 16, 48 of 68 | 42, 19, 77 of 105 |
| MLflow | 64, 44, 57 of 217 | 63, 47, 49 of 215 | 67, 48, 54 of 243 |
| TensorBoard | 3, 3, none | 3, 4, none | 3, 3, none |

Of the questions about a parameter of the page's address the other arm ran for about as many with each of the three. Single runs lie up to 10 endpoints of Directus and 6 of its usable ones apart.

**One that asked for nothing is called on other grounds.** (`renderer/solver/src/in_place.rs`.) No name of a framework is known here; what is looked at is what the visit did.

- *Another moment of the page.* What a function needs may be there only later, or no more. The moments are those where functions were found on paths of the page's own, and the visit as it stood last.
- *In the place of another.* Where the visit calls functions that it did not call before, more than one from the same place in its code, that place is a site, one for each name under which it took them from an object: it takes any function of a kind, as the one in React that calls components and the one in Vue that calls `setup`. A function that threw when it was called by itself is called there in the place of the one that the page was about to call: with its `this`, those of its arguments that are functions or hold one, and unknowns for the others, since what is data is that other function's. Where both are members of objects under one name, the object of the other takes over the members of this one's, so that who looks at the rest of it later finds what belongs together. Those that have the name of a site and those that have not are two kinds, since the name says much: in 60M units on Directus 90 of the `setup` that threw were called where the visit calls `setup`, and one while the names were not kept apart, which is 45 endpoints for 26. Of 27 components that Directus's visit sets up, each comes to `setup` by the one place in Vue.
- When such a function returns, what it made is called from there at once, and what the page would do with what it gave is left out on those paths: 322 components of Directus were rendered to 35 ends in 100M units, and named three endpoints more. The path that goes on with what the page does then is a kind of its own.
- Ten functions of one name that threw, and nine in ten of all that ended, say that the others will: where a site has functions of that name, they are not called by themselves.
- Which ground is next goes by how many went further there, asking for something or returning where they had thrown; one that nobody tried counts as five calls that went as on all grounds of its sort.

All these numbers are placeholders: they were seen on Directus, NocoDB and MLflow, and on no live site.

**A function that nobody made is called too, where it calls one that sent what it was given.** (`renderer/solver/src/callers.rs`, `inside.rs`, `renderer/js/src/inside.rs`.) A method of an interface's client sends its argument, so its request has a body of which no field is known. Who calls it makes the body, mostly in a function inside a component's `setup`, which did not come so far, or which is behind a guard whose value is known there. When a request sends an argument whole, those that call its function are looked for in the texts: by the name that the module gives it, an import among them, or by the member that it is, where the object has the same name in both places or no other function of the page is held by that name. Each is made with the scopes around it made up, and is called once so, and once more where somebody makes it later: a name that is declared as a function is that function, one that is written once with a constant has it, what stands outside of all functions is the page's own, and any other is a value of which nothing is known, named by the property that the text takes it from. A call of such a value goes to the page's function of that name, if one led to a request before, and gives else one more unknown. The record names these as variables of the function, apart from arguments.

What it brought (`testing/apps.mjs`, dev builds, one run each, 2026-12-28), bodies that name a field at 100M units, and in brackets the fields:

| | before | with it |
|---|---|---|
| Open WebUI | 143 of 239 (271) | 154 of 241 (326) |
| NocoDB | 6 of 116 (12) | 11 of 116 (28) |
| Directus | 16 of 22 (49) | 17 of 23 (51) |
| Airflow | 2 of 41 (3) | 4 of 41 (15) |

Of NocoDB's 116, 65 are called by no script of the app, and 25 by scripts whose functions no path had made by then. Tried and dropped: going on behind what throws in a function that we call (Airflow 51 usable for 55, no field more on NocoDB), and calls of what a caller gave (NocoDB 4 of 116). The second hung on that figure alone, and NocoDB's figures hung on a chance then (the one lane, below): whoever takes it up measures it anew.

**The calls that asked for nothing yet are one lane**, whatever acts the path has on which a function is called, with the share that the calls on a page without an act have. A function that nobody called is called on the first path that holds what it needs, and which that is is chance: the 270 functions of NocoDB's client are called where that client stands first, on a path without an act or behind one, and a question more or less that some script is asked early turns it. A call is no act of anybody, so the acts of that path say nothing of what the function asks for. With a lane for each count of acts the calls behind one had half a share. Endpoints named at 40M units (`testing/apps.mjs`, builds with asserts, 2026-12-30), where nothing of the four builds has to do with NocoDB's client:

| NocoDB, 40M units | a lane for each count of acts | one lane |
|---|---|---|
| the build before, two seeds | 271, 266 | |
| with a table's look-up that asks for two of the names of built-in prototypes, two seeds | 208 (one) | 267, 267 |
| the same, asking for all of them | 268 (an earlier build of that row) | 267 |
| the same as the second, with a question whether a script's unknown address is empty | 214 | 267 |

Beside the calls each lane has what it had. The calls behind an act no longer have a share of their own beside the first, so what only calls bring can come later where both had work: Open WebUI names 567 for 572 at 40M. The five are called by scripts that had come in both; two of them come at 53M and three not by 60M, where 578 are named. Directus at 100M, three seeds: 50, 48 and 47 named for 46, 47 and 50, and 94, 93 and 95 fields with a value for 65, 85 and 86.

A call that asked goes on in the lane of what came of calls, beside that of the calls.

**A lane that brings more has more.** The requests by scripts that no path had made are counted for the work of each lane, the last two million units for the most. A lane that brings more for its work than all together has up to four times its share; the four is a placeholder. The lane of the calls begins as one that brings 700 for two million units, which is what Open WebUI's first two million gave. A request that differs in its query alone from one that was made is new the first time and then each time that there are twice as many: a poll with the time in its address is not news each minute.

**A visit whose page waits for its own clock alone is a lane like the others**, until it brings something new again. NocoDB's page wakes each second for a poll in the hour, and had two thirds of all work for it.

**What is woken for nothing has fewer and fewer turns.** A path that went on by its own clock in each of eight turns in a row, or by the answer to a request that it had made before, and that came to no new code and no new request, leaves its lane for one of the timers, which has an eighth of a share, and half of that each time the count of such turns has doubled. With the first that comes to something new it is back where it was. The answer to a request that the path had made before counts as its clock does, since a page that renews its session with each one does so for ever, and a path of the visitor leaves its lane too: where one renewed, what another found in 0.48M units came at 1.52M, and at 0.97M with this (`renderer/solver/tests/kept.rs`). Not every reply counts: the page that somebody signed in to on Open WebUI loads for more than eight turns on replies to requests that others had made, and with these counted 572 endpoints were named in place of 590. A turn that only computes begins the count anew: a page that works long between its timers is on its way, and on another small page such a path came to its request at 40.9M in place of 0.8M where these turns kept the count. A call leaves timers behind whose callback nobody gave (`setInterval(() => then())`), which throw for ever, and a lane where nothing else waited kept its whole share for them. A lane of their own is what keeps the others from paying: with the count taken from the lane that the path is in, a timer in the lane of the calls held up all calls. The eight is a placeholder.

Evidence: published apps whose server refuses all but its files (`testing/apps.mjs`, one run each, 2026-12-27), by the endpoints that the scripts spell. All five were looked at while the last column was built, MLflow the least. How many are named after 10, 20, 30, 40 and 60M units of work, where each function was called on one ground, and where one that asked for nothing is called on others, without the kinds for addresses and with them:

| app, functions | loaded after | endpoints | one ground | others, no kinds for addresses | others, with those kinds |
|---|---|---|---|---|---|
| Open WebUI 0.14.3, 8,700 | 6.8M | 452 | 398, 417, 418, 418, 418 | 399, 402, 404, 404, 418 | 400, 407, 411, 418, 419 |
| Airflow 3.4.1, 10,400 | 16M | 144 | 0, 40, 144, 144, 144 | 0, 36, 143, 143, 143 | 0, 51, 104, 144, 144 |
| Directus 19.3.0, 22,000 | 24.5M | 89 | 0, 0, 2, 2, 21 | 0, 0, 2, 2, 13 | 0, 0, 14, 43, 45 |
| NocoDB 0.301.3, 11,000 | 9M | 272 | 2, 118, 266, 266, 267 | 2, 2, 2, 3, 3 | 37, 216, 270, 271, 271 |
| MLflow 3.19.0 | | 98 | 49, 59, 61, 64, 65 | 39, 53, 62, 62, 64 | 51, 61, 63, 64, 67 |

So the kinds for addresses bring in NocoDB and half of Directus. What the other grounds cost is seen on the two apps that had nearly all without them, which come to it up to 10M units later. How many a run names in the middle hangs on the moment at which its first look at the functions falls: one before this named 22 of Directus's at 40M, and the next 2.

Tried and dropped: every call from where the visit stood last (Directus 5 at 40M, NocoDB 91), the function with the fewest turns first (NocoDB 3 at 60M), and turns by the function of the page that a call stands beneath (NocoDB 3 at 40M). What has an address in its text is one or two of a hundred functions, and a third to nearly a half of those that asked on Open WebUI and Airflow.

Of Directus's 24.5M units 14M are 32,000 calls of the `cloneDeep` that it does before it shows anything, as many as in Chrome 159.

**What had the fewest turns comes first in a lane.** An answer at a place in the page's code is an arm, and so is a click on an element of a kind (its name and its classes), one behind an entry in the fields beside it, and a message to the page. What waits is there for an arm: a search for its text, the path that was led to it, and what goes on from there. Its place is

1. whether the arm never had a turn, or the path came in its last turn to a function that no path had called or made a request that none had made,
2. then how many turns its arm had,
3. then how many questions its path was asked and how many arms it was led to on its way, the fewest first,
4. then its age.

A path from the page's start is there for no arm, and stands by the turns that it had. An attack is there for the place that the attacker's text came to: the oldest at a place goes first, and after sixteen turns behind those that had fewer. The sixteen is a placeholder: a proof on the pages of the tests takes fewer.

Each step of the order is of the logarithm of how many wait, so an arm's turns are counted for the arm alone. An order by the turns of an arm beside each other arm of its path found a request that needs two parameters after 137 turns, where this one takes 323; on the saved sites it was level, and it had to look at every item again as the counts rose, which was two thirds of the time on a page of short turns.

**Acts of others are done between two tasks of the page**, where a browser takes an input whatever else is queued, and where the page has nothing left to do. There one more path goes on with one of the messages, clicks and entries that the page takes, whose arm was served least, and leaves the others to the next. An entry fills all the fields of a form, or those that stand with the same buttons in none, each with a text that passes the field's own validation, and then clicks one of the buttons or presses Enter: one act for each button and one for the key, and none for each field or value, since what the page asks of a text makes the arms. Entries stand before clicks: a page's form is what most of the first page of an app is for, and a click may lead away from it.

- What the page does at an act is one turn in the order of its lane, however long it is: to the end of its task where the page had more to do, and until the page waits where it stood, since all that comes then comes of the act. An act that is half done has brought nothing, and one that lays a page out between two fields, or renders another route, takes hundreds of turns where an answer to a question takes one. The act that began first goes on to its end. After 256 turns, a placeholder, it is of the next stage, up to twice as many, and so on; each stage has as many turns as another, the first together with all else in the lane, so that a listener that never ends holds up nobody. A turn that rests in the making of what is derived from the page's records goes on before all others, as the same turn with what is left of its work: how often it rests goes by what the instance had made for other paths.
- A path that asked for a script which no path had asked for goes on as an act does until that has run and the page waits: half a script brings nothing, and a whole one brings functions that nobody knew. It does not go before the rest of its lane, but has as many turns as all that together. At 100M units the recorded visits of two real sites name 43 and 93 endpoints where such a path stands among the others, 61 and 102 where it goes first, and 60 and 96 with this share; an app that loads 600 files has 142 whole requests where it goes first and 151 with this share (means of three seeds).
- An act on the page as the visit has it, with nothing told to the path and no other text, is what a person can do there now, and what it asks for is whole. Such paths have lanes of their own, by the number of acts, the first with the share of the page's own.
- Where a page takes the same from a person as it took when this was looked at last, behind an act or as time went by, what is done to it then is an act deeper: a button that changes nothing would else be clicked for ever, with the share of the first click.

Evidence (testing/apps.mjs with what the servers say before a sign-in, 2026-12-28, one run each), the kinds of act that a page takes and those that had a turn, by the units of work, with all of these and without: NocoDB 24 of 24 at 15M, and 8 of 24 at 60M; MLflow 19 of 44 at 40M, and 6 of 45; Directus 16 of 16 at 30M in both, its sign-in with typed fields sent at 29M, and 33M, and NocoDB's at 28M where entries stand before clicks, and 51M where not; TensorBoard 14 of 25 at 40M, and 2 of 12 at 20M. The endpoints named at 40M moved by one or two, as another order moves them.

- Once the page is loaded, a second later or a second after the act before, by its own clock, and then after two seconds, four, and so on. The second is a placeholder; what settles it is when the last listener of a load stands on the live pages, by their own clocks. The doubling keeps the acts of a page whose timers never end to a share of its paths.
- Before it is loaded, from when it is shown and something hears an act, between any two tasks once its path has done twice the work of the last time. By work, because the page's clock stands while its scripts run. Each of these rounds has arms of its own, and the loaded page has: an act that nothing came of, since the scripts had not taken up their markup, is done again and waits behind no turn of the first. The doubling is the same split as above.
- The same goes for a loaded page, by the work of its path: one that renders on and on, or waits for an answer, comes to no second of its own clock.

On none of nine live sites (airbnb, bbc, Google Maps, outlook, slack, spotify, tldraw, vercel, youtube; 60 s each, 2026-12-26 and 27) did a click have a turn while acts waited for the load and a second more: after 180M units the visit's clock stood at 484 ms on slack.com, and after 80M at 983 ms on open.spotify.com. On saved copies youtube.com is loaded after about 70M units and bbc.com renders for more than 45M behind its load. With the acts before the load the first clicks on youtube.com came within 60M. In the same 60M linear.app had 4,434 functions called for 4,274, vercel.com 4,413 for 4,274 and vuejs.org 724 for 702, and 20M units showed 13 addresses of calls and pages on linear.app for 2. On developer.mozilla.org 21 of 83 such addresses were not reached within the 60M: links of long lists, whose kinds have an arm more to share the turns with, and each is only the address of a page.

Evidence (`renderer/solver/examples/explore.rs`, turns of 1,000 as in the product, one run each, 2026-12-26, pages saved from the sites, replies to linear.app's requests written by hand). "Before" is the same order with the acts behind all that the page does by itself: none ever had a turn.

| page | work in millions | kinds of element clicked | functions called, before and with acts | addresses without queries, before and with acts |
|---|---|---|---|---|
| vuejs.org | 60 | 23 of 23 | 622, 665 | 30, 46 |
| developer.mozilla.org | 60 | 13 of 13 | 746, 749 | 51, 84 |
| react.dev | 60 | 33 of 33 | 2,704, 2,676 | 62, 68 |
| linear.app | 200 | 56 of 56 | 4,316, 4,586 | 353, 360 |

Every address of a run before is in the one with acts. How many of them no visit asks for is another count, and small where a visit asks for much: of linear.app's at 175M they are eight, five scripts and three addresses of calls and pages, since the live page asks for the others by itself. The first proof on a saved page of the Firing Range came at less work on 30 of the 35 that have one, and later on the five that check an origin or a referrer, where names of attacker.test are tried before others: at 238,000 units for 162,000 at the most.

By age alone a request that needs two parameters at once was not made within 8M of work and one behind a loop over a list of 500 rows not within 30M; by the arms they came after 323 turns and at 0.3M.

**The next round of a loop waits.** A path that parts at calls where it parted in the same turn rests, and goes on by its place: one turn on Vue's page left up to 1,300 arms at one loop, and 349,620 of about 360,000 forks stood there (2026-12-24).

**One that went round eight times goes round twice as often the next time** (`Leap` in `renderer/solver/src/way.rs`), at once, and where a text or a number is sought for one more round it is one for twice as many. At each round the path that leaves there waits as before; of these the first, the second, the fourth and so on have the places of the first ones, and each other stands as many places behind as it is rounds from the start, and is made again as its turn comes. Before, each round had its turn behind all paths that had left the loop, which each did all rounds again: to the 678th round of a loop over the length of an unknown list took 1M units, and to the 4,837th 64M, and one run of Directus stood at such a loop (2026-12-29). Eight is a placeholder, and so are the 64 last questions that are looked at for a loop.

**A text that led astray twice** has its search go on behind all of these.

**The way to a question is the path's own work, and there is no cheaper one.** A text that was found goes back to the first read of its source, and the page does all again from there: of 1,800 to 2,400 texts at 100M a third to a half of their paths come to their question, and all ways together are 74M units on NocoDB and 186M on Directus, 2.9M for one text of NocoDB's `location.hash` (2026-12-30). Tried and dropped, named at 40M on NocoDB and Directus, 266 and 36 as it is:

- one on its way between every two turns of the others: 173 and 24;
- a lane of their own, on two seeds: Open WebUI 589.5 for 597.5 at 200M, Directus 54 for 51.5, NocoDB 184 with one seed at 40M.

Two more were bounded and not built. **A route of the page's own table sought in one search**, by the question about it alone where an earlier answer, as whether there is a `#`, has no text beside it: a page that is opened at the route has that for nothing, and logged out it brings nothing. NocoDB at five routes names 266 to 270 at 40M for 266, Directus at five 36 to 37 for 36, Open WebUI at two 307 and 576 for 575. It says nothing of the sinks that a route leads to, nor of a route behind a session that is made up. **The new text put where the path stands**, with the examples made of it anew: it saves the ways at the most, about half of the work on Directus and less elsewhere, and twice the work, from 100M to 200M, is worth 1.6 % of the names on Open WebUI, 6 % on Directus and none on Airflow.

**Where memory is short** those go first that have their turn last, as far as that is known (`renderer/solver/src/warm.rs`): of the lane with the most of them, the last place of the arm with the most turns. What goes is the world and all that the driver knows of the path but what makes both again (`gone.rs`): the texts, the answers and the replies that it had, nearly all of which it shares with those that it parted from; and of the other side of a question no more than which question it is of. When its turn comes the page runs again, and is told that. It does so from the last station on its way that stands (`station.rs`), a world that each path leaves behind every 65,536 units, a placeholder. Where one of these went, a path that is made again leaves its world there once more. At the question that a side is of it parts as it did before, and the other sides that the page comes by have their worlds again where one that kept its own stands behind them. In a build with asserts each question has to stand where it stood in the page's code, behind as many units.

- What a path leaves at each round of a loop, the other sides of one question with one answer, waits as one where the worlds are gone (`rounds.rs`): the last has what each is made of, since the path that it parted from came by all of the others, and one before it is told by how far the path was then. Each has its turn where it would have it by itself, and there is no bound on their number.
- Of the stations those go first without which the least is made again: the units to the one before, for each path behind it.
- A sixteenth of the memory is won back at once, a placeholder.
- The way back is nobody's turn: no lane pays for it, and nothing is recorded on it. What came back goes on before all others until it has done as much as the way took, since two that push each other out would else both stay where they are; that is all that the order knows of what went.
- What makes a path again stays in memory. Where that and what is no path's, as the code of the page, take more than there is, the solver of the page ends, what it found stays, and the panel says why it ended.

**All solvers together have a quarter of the machine's memory**, or what the machine has left for them where that is less (`share` in host/src/solving/mod.rs). The page that the person sees has half of that for its solver and the others the rest, each as much as another (`part`). So on a machine of 8, 16 or 32 GB a page alone has 2, 4 or 8, and with five tabs the one in view 1, 2 or 4 and each of the others 0.25, 0.5 or 1. The quarter is the judgement of who leads the project, 2026-12-29: a person works beside the browser, and at 1 GB the solver of Open WebUI named 589 endpoints behind 300M units where it named 598 with no limit. The zone asks what is free again as it gives work, and states the share with each slice, so the solvers let worlds go as another program takes memory or a page comes to view (`Explorer::limit`), and not only once the system pages.

**A solver whose page nobody sees stands still where its memory is too little**: where its paths take all of it, or where half of its work, over 16 million units, went into making paths again. It keeps what it has and goes on as the person comes to its page or as it may take more, and the panel says so. In view it goes on, however much is made again, and ends only where its paths take all. The half and the units are placeholders.

**No solver has less than 64 MB**: where the share of each would be less, the oldest ends, or the new one is not begun, both said as @SOLVERPAUSED. A placeholder as well: a heap stands in 21 MB, and what a page needs beyond that was measured on no real site.

**A document that a page leads back to has one solver** (`same` in host/src/solving/mod.rs). A page that loads itself again, or that goes in circles with others, began a solver with each load, of which none came far: 31 renderers and 1.7 GB after 20 seconds of a page that reloads itself every half second (2026-12-27). Among the pages that lead to one another by their own acts, or by a person's reload, the solver at an address goes on where the same document came again, and ends for the new one's where another came. Addresses that differ in their query or fragment alone are one place, so a page that adds the time to its address has one solver too, begun anew with each load. A document is the same where nothing but tokens differs (host/src/solving/again.rs, with what 18 public pages did). What the ended one found stays in the records.

**A page that its own script left, with no press of the person in the 5 seconds before, is worth less than where the script went**: its solver ends once it did 8 million units without a new record or finding, and of the pages that led to one another so the last eight have one at the most. Both are placeholders: how late a solver finds something behind so much work without was measured on no real site. Without them a page that goes on to ever new addresses had a solver for each until the memory was short.

A new function and a new request count for one turn alone, and a finding for nothing beyond its place. A request is new where none went to its address by its method, or where a parameter, a header or a member of its body has a name that none had there, or it names another operation of its server; another value makes a record and nothing new. Before that each of 45 envelopes that error reports of forced paths sent to one address on the saved tldraw.com brought its path a turn before all others. Value as docs/spec/scheduler.md has it, against what all documents and sessions have shown, comes with the frontier.

## The agents of one path

`renderer/page/src/workers.rs`. The rules are in docs/renderer-design.md section 3. Two numbers are placeholders:

- **A slice of 50,000 units** for an agent that computes while another can go on. It is short beside a task that a person would notice, and long beside the change of stacks. What settles it is how pages that compute in workers divide their work, by a count of the changes on real sites.
- **100,000 units for a millisecond** of the clock that another agent's may pass by beside one that computes. On the solver's paths alone: the visit has real time. A page that gives its worker up after some seconds should do so where Chrome's would, so what settles it is the units that such tasks take here beside their time in Chrome.

Acts of others come to a page whose worker computes as to one that waits for an answer: by the work of its path.

## What a unit of work costs

`renderer/base/src/work.rs` has the unit: an instruction of the interpreter. Each machine charges for a piece as it does it, by its input alone, so that a path costs the same on every computer and when it is made again:

| what | units |
|---|---|
| an instruction (`js/src/interpret.rs`), a step of a pattern or of a text's domain, an element or a unit that a built-in goes over | 1 |
| compiling: a goal of the parser; the units of the source; a list | 1; 1 for 64; 1 for 16 |
| a node of the HTML parser, a token of a style sheet | 1 |
| an element that is styled | 8 |
| laying out: a box; its text as it is taken, measured and cut into lines; a change behind which a place is asked for, and each node of the document then | 1; 1 for 16, for 4 and for 16 units; 64, 2 |
| a byte of a body that is read | 1 |

One was measured against the others: on the saved react.dev, styling and laying out the page took 1.5 microseconds for each of 45,000 units, three times what a unit of linear.app's scripts takes (`explore` built with its checks, 2026-12-27). So its boxes rest behind 1,024 units, a third of the visit's turn (`PIECE`, web/src/boxes.rs). What the rest take for a unit is unknown, and the first of them that is far off shows as a page whose turns last long at little work.

What a script or a frame asks of a layout is charged by the document, whether another path had the boxes made or not: a page of 10,500 nodes took 1,700 instructions of the processor for each where a text had changed, 3,500 where all widths had and 13,600 where every style had, and a unit of Open WebUI's pages 1,300 (2026-12-29).

Three things that take time are charged to nobody: a fork, the collector, and the compiling of a function at its first call, which the solver has done in one go. They depend on which path came first, so they are no part of a path's work (CLAUDE.md, "Scheduler"). Against the host's budget and a lane's share a turn costs 400 units beside what it did: 0.2 ms went for a turn of a page that does 70 units in each, half a microsecond for a unit of linear.app, whose turns do thousands (`explore` built with its checks, 2026-12-26).

## A lesson: a function that nobody calls

On the Firing Range's Angular page the C engine spent 57,492 of 80,779 forks in one function that the page never calls, with arguments that it made up. Each part of a made-up list met the questions that the part before had met, so a fork is worth what its place in the code and its callers have not shown yet, whatever the index. Nothing found there was the page's own, while its message listener waited with a real attacker behind it: what the page can be brought to do by itself or by somebody comes before what it could do if it were called.

## Level 1: pages

Each page that is solved has a renderer of its own, which is given work in slices and rests behind each (host/src/solving, `give_work` in session.rs). As many work at once as there are processors, less one for the page the person sees. The page in view goes first, then the one that did the least work. A page is taken to have nothing left once it has no path that is new, no answer is owed to it, and its searches were given eight texts in vain. One that the person left ends then; when the system's room is short the oldest of those ends first, and the page in view last.

The slice, the number of texts and the order are placeholders without evidence from real sites. What a page found is not weighed yet: the next policy divides the work by it, and `docs/spec/scheduler.md` says what that one has to keep.
