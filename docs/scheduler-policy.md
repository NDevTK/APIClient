# Scheduler policy

The rules every policy keeps are in `docs/spec/scheduler.md`. This file holds the current policies. Their terms and
constants are heuristics under CLAUDE.md's disposition rule: a change to one is a change to this file, made with the
real-site evidence for it.

## Level 2: flows within a document

The thread is shared by halves between the observed class and the rest (docs/spec/scheduler.md) by a stride over work, the retired work, the price of what a search for uncalled code read, and 64 units a fork: the class in service keeps the thread until it leads by one work quantum, or, for the rest, until the lead is paid back, so a class that wakes is dispatched within one quantum. One half is the split that names neither side; the quantum is ENGINE_QUANTUM_WORK, the unit the thread is already handed out in. The fork's 64 is a placeholder read off one profile of the solving process (stackblitz at 1c98395b0, 45 s, one run): forks took 9.9% of the samples for 62,213 worlds and the page's code 48% for 19.9 M units, so a fork cost what 66 units of page code did.

Evidence for the halves (release host, twitch, 90 s backstop, one run each, 2026-12-22, load about 20): at 9efde58cd, whose order had no shares, 3 of the page's scripts were recorded, over 602 dispatches and 8.3 M work; at 775fcce56, whose only solver change over its base was the shares, 136, over 7,872 dispatches and 41.2 M work, of which the observed class received 20.1 M and the rest 21.0 M. The two revisions differ by more than the shares, neither run's page code composed a request on the page's own run, and the ratio of the halves has not been compared with another.

A search is on the half that runs it since 2026-12-22 (release host, twitch at 226507a40, 180 s, one run): 2,313 takes of uncalled bodies walked the whole heap each, 122 of 169 s of step time and no retired work, so the half that held them was never spent and the page's own run stood runnable and unserved. Most takes now read a list the path keeps of the closures it made, and a walk hands over everything it found.

The thread has three claims: the page's own run a half, and of the other half a proof search one half and the explored worlds the other, each by the same stride and each given to the others while it holds nobody runnable. The proof's claim is a placeholder set on the coordinator's judgment, not on a site: once a page's own run mints worlds from its half, a search standing among them in one order was not served (the fixtures candbase and refireclickmsg fired nothing in 420 s, and in 16 s before the halves). What the claim cost and gave on seven sites (eb596c755, release host, one run each; work in millions):

| site | proof | all | what the searches were |
|---|---|---|---|
| twitch | 16.5 | 62.2 | no payload: endpoint witnesses for `gql.twitch.tv/gql`, already verified, running on |
| figma | 13.0 | 77.9 | two navigation witnesses, and one search at a `location` sink whose scheme the page decides |
| nytimes | 3.5 | 7.5 | 22 at one `innerHTML` whose value rests on a `host` member |
| stackblitz | 2.0 | 15.8 | one endpoint witness |
| slack, booking, tldraw | 0 | | none opened |

No payload fired. Nearly all of twitch's was a witness that had been observed and was still served, which is a fault in ending it and not in the share: a witness's runs now end when its request is observed. The totals are the shares' charges, which hold the price of a search of the heap for uncalled code beside retired work (nytimes: 1,821 searches, 3.5 of the 7.5).

Two members the order ranks level go by date, the one whose path was shorter at its last fork first, and then the older. A path's length is its work and the price of a fork (64) for each decision it took: an engine loop over an unknown list runs in a unit or two a pass and makes several worlds in each, so by work alone every pass came before the arm beside the loop that was ten units further on (the fixture msglang made 86,000 worlds of one list and never ran the arm that proves its sink). The birth count alone filed everything a running path mints in one quantum ahead of what a shorter path minted a moment later, so a listener's second act waited behind every first act of a page with a timer; and a world that kept the date of its birth went round a loop over an unknown length for as long as it stood, ahead of every shorter path (idbkpinject read 0 of 3 rows in 10,000 worlds that way). The price in the date is a placeholder no site has spoken for. Evidence (release host at 357251d03 with it and at 0d3ff6bbb without it, twitch, linear, stackblitz and airbnb, 90 s, two runs each, the builds taken in turn, box load 13 to 29): read at the least work of each pair, the eight pairs recorded the same calls and the same scripts, so it neither cost nor gained a find in what a page does in its first 10 to 46M work. Forks at a loop over an unknown length were 4 without it and 699 with it in one pair on twitch, and 0 and 104 in one on airbnb, so the loop of the fixture was not seen shortened on a site either. No search opened in any of the runs, so the order of proofs was not exercised. The rest of the date rests on fixtures (refireclickmsg, idbkpinject) and awaits a site.

The member dispatched keeps the thread for a turn: one work quantum (ENGINE_QUANTUM_WORK), what its forks cost included. A fork ends no turn, and its sibling waits like any other member. A turn ends earlier where the member can run no more, where its share is no longer due, where a member of its share is worth a finding more (FLOW_TURN_MARGIN; the optimism of a site no path has run is at most one, so it ends no turn), and where it asks again a question it has forked at in this turn from the same call path: that is a loop's next iteration, which reaches nothing the last one did not, and the arms the loop has already left behind go first. Evidence (release host at 924331ca1, 90 s, one run each): of the switches, 37,348 of 39,672 on twitch, 8,622 of 10,462 on stackblitz and 93,616 of 166,181 on tldraw left a member that could run on and had just forked, and at 678a0966a a switch on stackblitz installed 2,733 entries. The repeat rule rests on a fixture: without it a world went round a loop over an unknown length for its whole turn, at an arm an iteration, and idbkpinject read none of its rows in 200 s. The margin is a placeholder: at half a finding (99bf8da66, 90 s) an arm at a new site took the thread, and 15,584 of 17,392 switches on twitch and 28,134 of 28,593 on stackblitz still left a member that had forked, 3,655 and 11,748 of them at the repeat rule. What would replace it is the count of findings lost to a rival that waited a quantum, which nothing reads yet.

A rebuilt member dispatched before the point its park or sale took it at keeps the thread until it stands there or waits for the host, against any rival: its replay is charged to nobody and ends at a point its record fixes, and the moves it still owes there may retire no work. Evidence: the fixture msgorigin at ef096ee8b, resumed under another build, held 42 of 1,460 members one move short of their park for as long as it ran (150 s and 41,016 flows), all of them drive rows, which have no turn, behind the newer paths of the session; with this rule all 1,459 stood at their park after 82,458 events. No site has been read.

A turn that re-executed its member's path lasts, past that, as long as the re-execution did, and at least a quantum; the shares' clock waits for the same. Memory pressure sells the member a turn ends on, so where two members do not fit beside each other every turn re-executes a path before it goes on, and with turns of one length the re-executions sum to the square of the path. Evidence: the fixture ceupsale (two arms that each build 400,000 objects under a one per mille share of memory) sold 81 members in 159 s at 57566c13c, more than 288 in 420 s once a rebuilt member kept the thread to its park (63408ebf7), and took 20 s with turns this long, one run each. No site has been read.

A turn is one pull of the code site its member was dispatched at: what the member runs until the turn ends is that site's service, and a member that keeps the thread past its turn is charged where it stands. Charged to each site the turn passes, a member dispatched at a cheap site raised the count of every site it ran through while it left arms there it did not run, so those arms stood behind service none of them had received. Evidence: the fixture srcstring at ede65f2b7, whose loop over a split's unknown length passed the page's last read in 3,755 worlds and ran none of the arms that hold its value in 271,000 events (420 s); no site has been read.

The choices a task boundary offers beside the path's own work (an act on each listener's target, a scroll, a close request, an open of the address again, and a call of each function the page never called) stand as one member, a drive row, and not as a world each. A row makes one choice a dispatch, a world beside it, and acts and calls take turns while it holds both. It is ranked by a sixteenth of the drives that stand waiting, the share a waiting drive is ranked again by, so it makes the next one when those before it have run and not ahead of them, and it has no turn. A path leaves a row each time the count of programs and jobs it ran has doubled and once more where it has nothing left to run, and a function born since the path's last row is called before one an earlier row held. Evidence: at 37cdb25ae, which had turns and no rows, a world kept its turn to mint the calls of its page's functions, twitch 76,087 in 90 s against 13,575 before, and its call sites fell from 184 to 145 (one run each); the doubling and the sixteenth rest on fixtures (msgchain, actstimer, driverow).

A drive's optimism falls with the drives of its body already explored, and a drive an act calls counts apart for each set of acts its path took before it, so a message after a click is new when only messages alone were tried. Its evidence is the same fixture.

Inside each share the current Level 2 policy is one WFQ: accumulated emitted value, the flow's search fitness, a UCB optimism bonus counting service at the code site a flow stands at on the family's account (so arms minted at one site share one count and an arm reaching unserved code outranks a crowd; a running flow stands at the code it executes, re-read at each quantum of the service it gives under a page frame, never where a slice ends), minus work aging; a flow resting on an assumption ranks behind the observed world by a price per assumption.

The price is a floor under the service count of the optimism bonus: the site a priced flow stands at reads as served at least that much per assumption, and a thousandth of the site's own service more, so among priced flows the site served least is first (evidence: the fixture splitunits, whose last branch waited behind every earlier one's arms while they read as level). It ranks such a flow by the one order every flow is ranked by, so it is no tier by construction, but the price is of the size of a minute's work and has no measured basis, so on many sites a run ends before an assumed flow is first dispatched.

Evidence (release host at 43ed782ac, eight seeds, two alternating rounds of 60 s, 2026-12-21; discord left out, since the same arm answered 10 or 237 endpoints on it):

- Under this policy no assumed flow was dispatched on notion or bbc, and 4 and 8 on twitch, where 1188 and 3542 stood at the end; on linear 12 and 8 were, with 20 and 12 standing. A run's whole service was from half the price of one assumption (notion) to eleven times it (twitch).
- Two arms started them earlier. Arm A let the service a family receives after a flow's birth pay its price; arm B priced an assumption at no more than its family had been served. Endpoints that rest on no assumption, round by round:

| seed | this policy | arm A | arm B |
|---|---|---|---|
| twitch | 142, 144 | 24, 24 | 29, 29 |
| slack | 28, 30 | 30, 26 | 6, 6 |
| bbc | 581, 574 | 581, 581 | 537, 418 |
| notion | 178, 178 | 181, 181 | 228, 228 |

Starting assumed flows earlier cost observed endpoints on twitch in both arms, and on slack and bbc in arm B, which started the most; notion gained in arm B. linear, vercel and airbnb were level. So the price stands, and its size stays a placeholder.

## What a unit of work costs

`core/timing/thread_work.h` prices each kind of engine work in the opcode unit. The rates come from the solver's thread on three saved sites (helix, linear, react.dev), sampled every 10 ms of its CPU, one release run of 150 s each at 63408ebf7 with a load of 6 to 11, on 2026-12-23. The interpreter, with the property reads, calls and concolic operations its opcodes make, came to 0.12 to 0.26 us a unit; 0.2 is the divisor.

| kind | helix | linear | react.dev | units before | units now |
|---|---|---|---|---|---|
| compile, us a source byte or codegen input | 0.046 | 0.068 | 0.084 | 1 | 0.33 |
| HTML parse, us a byte | 0.034 | 0.013 | 0.026 | 0.076 | 0.12 |
| CSS parse, us a byte | 0.021 | 0.028 | 0.025 | 0.48 | 0.12 |
| CSSOM build, us a byte | 0.086 | 0.22 | 0.25 | 0.35 | 0.92 |
| XML parse, us a byte | | | 0.089 | 0.36 | 0.44 |
| decode, us a byte | 0.005 | 0.010 | 0.008 | 0.04 | 0.04 |
| layout question, us each | | 73 | 120 | 191 | 480 |
| text shape, us a code point | | 0.51 | 0.47 | 1 | 2.4 |
| style ask, us each | | 37 | 95 | 1 | 300 |
| sheet emission, us a rule | 1.8 | 1.4 | 2.4 | 4.5 | 9 |
| image decode, us an encoded byte | | | 0.035 | 0.09 | 0.18 |
| Intl question, us a byte | | 0.29 | | 0.71 | 1.5 |
| orphan take, us an entry | 0.26 | 0.19 | | 0.26 | 1.1 |
| string domain, us a word | | | 0.003 | 0.026 | 0.016 |

A picture that host/images decodes is charged 7 units a KiB read and made. The rate is of its own processor time over the PNGs of three saved pages, the least of seven decodes each, natively at 1802f89bc with a load of 9, on 2026-12-24: 1.4 us a KiB on deno.com (2 files), 0.6 on getbootstrap.com's (1) and 2.1 on a page of 212 made for the tests, many of them small or with a colour profile; their mean over 0.2 is 6.9. The host's call around each step is not in it.

The collector took 0.035 us a unit of its work, 0.18 units where 0.23 was charged; its work per birth was 8 and 14 units on two of the sites and 293 on helix, so a birth is charged 1.9 units where 0.38 was. The style ask is the CPU of the style change event's walk over the asks charged. A fork took 23, 72 and 380 us (react.dev, linear, helix, whose worlds stand on deep async frames), 117 to 1900 units, against the 64 charged; that charge is also how the path's length counts, so it stands until the two are told apart. Not measured on a site: a sale's items, a park's bytes and visits, a box read, a header pair, a canvas pixel.

## For the next scheduler: what one uncalled function forked on

The Firing Range's `angular_post_message_parse/1.6.0` (release host at 4a53a21a4, 61 s, one run) made 159,614 worlds and no finding. The two counters that name a fork's site hold 80,779 forks, and 57,492 of them stand in one function nobody calls, AngularJS's `$$animateQueue.push(element, event, options, domOperation)`, called with invented arguments. Any page with jQuery-like class handling holds such a function.

It read `options.addClass` and `options.removeClass`, split each at spaces and went over the parts, asking of each value: is it a string, a function, an array; has the list at least n parts (16,296 forks); is part n empty (7,724); is part n already a name of the private map (7,929). A list of n parts answers these in more than 2^n ways, and the worlds of the two options multiply: about 3,400 of the one stand beside about 3,000 of the other.

What those forks could teach was little, and it was known early:
- From the third part of a list on, each part met the same branches with the same outcomes as the one before. The questions differ only in the part's index, so a site's outcome under the same call path is old, whatever the index says.
- Every write went to a map the function made itself. Nothing after the loops read a part, only whether the map had changed. A fork whose arms leave state that nothing outside the call can tell apart teaches nothing past the call's end.
- The two options are never read together, so every pair of their answers holds what each answer held alone. A sum of the two sets of worlds would have covered what the product did.
- The arguments were invented. No path of the page gives them, so nothing found there is a finding, while the page's own message listener waited with a real attacker behind it.

So a world is worth what its last fork can still show: a branch outcome new for its site and call path. This is an order and no bound: the later parts stay in the frontier, behind everything that can still teach.

## Level 1: documents, site then document

Where a window shows a page, the person's attention orders the solving instances before Level 1 does (session.rs's `stage`): one whose frontier is being written down goes first, since it gives memory back; then the page in view and the routes; and one that solves a page the person left only where nothing else is ready to step. With four steps out at once, the pages left take the steps the page in view leaves free. An older page's processes end, its frontier written to the park store, once the system's room is short (process.rs's `room_is_short`), the oldest first, and a page come back to resumes it. The order and the division of the room (DiskTier::room_parts: each process that serves the person one part, all that work one part between them) are the coordinator's judgment, with no site evidence yet. That they hold memory level is shown by testing/page_visits_native.mjs.

The current Level 1 policy is UCB1 over that tree: a node's index is an upper confidence bound on its novel value per pull (counts, so a Poisson KL bound, unit-free), over its pulls against its parent's, discounted so value the product has since absorbed stops predicting.
