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

## Level 1: documents, site then document

The current Level 1 policy is UCB1 over that tree: a node's index is an upper confidence bound on its novel value per pull (counts, so a Poisson KL bound, unit-free), over its pulls against its parent's, discounted so value the product has since absorbed stops predicting.
