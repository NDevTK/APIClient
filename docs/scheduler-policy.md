# Scheduler policy

The rules every policy keeps are in `docs/spec/scheduler.md`. This file holds the current policies. Their terms and
constants are heuristics under CLAUDE.md's disposition rule: a change to one is a change to this file, made with the
real-site evidence for it.

## Level 2: the paths of a page

`renderer/solver/src/queue.rs`, `explorer.rs` and `act.rs`. A turn is one quantum of work, given to a path or to a search for the text that leads one. Each rule is an order: nothing is dropped, and a path waits longer the less it can still show.

**The visit's own path has every second turn** while it can go on. It is a share and no rank (docs/spec/scheduler.md). A half is the split that names neither side.

**What is new beside the rest comes first.** An answer at a place in the page's code is an arm. What waits in the queue is there for an arm: a search for its text, the path that was led to it, and what goes on from there. Its place is

1. the least number of turns that its arm had beside any one arm that its path took before,
2. then how many questions its path was asked, the fewest first,
3. then its age.

An arm that no path had stands at 0 and so does an old one beside an arm that it was never seen with, so a page that needs two parameters at once is found by the second as fast as by the first. A path from the page's start and an attack are there for no arm, and stand by the turns that they had themselves. A place is looked at again when its item comes to the front: turns are only added, so nothing is ahead of where it stands.

Evidence (`renderer/solver/examples/explore.rs`, turns of 1,000 as in the product, one run each, 2026-12-26, pages saved from the sites; "served" are the arms that a path or a search was there for):

| page | work in millions | arms served, by age alone | arms served, by this order |
|---|---|---|---|
| vuejs.org | 60 | 90 | 116 |
| developer.mozilla.org | 60 | 50 | 60 |
| linear.app | 200 | 110 | 134 |

A request that needs two parameters at once came after 137 turns and not within 8M of work by age, and one behind a loop over a list of 500 rows at 0.2M of work and not within 30M. The addresses that the three sites' paths ask for were the same under both orders, so what it finds there rests on what lies behind acts, which this order does not reach. Two others were run beside it, by the turns of the arm alone and with unserved arms first of all, and were level with it on the sites; it was chosen for the two parameters, where it took the fewest turns.

**The next round of a loop waits.** A path that parts at calls where it parted in the same turn rests, and goes on by its place: one turn on Vue's page left up to 1,300 arms at one loop, and 349,620 of about 360,000 forks stood there (2026-12-24).

**A text that led astray twice** has its search go on behind all of the queue, by turns with the two below.

**Acts of others wait behind what the page does by itself.** Where a path stands, one more path goes on for each message, click or key that it takes there, a round of one act of each path that stands at a time. The order in which they were found is a placeholder.

**Where memory is short** the last in this order lets its world go first, and is made again from its answers when its turn comes.

What a path brought does not count yet: a record or a finding that no other path has earns its arm nothing. The next policy pays for it, as docs/spec/scheduler.md says of value, once two orders can be compared on real sites by what they found.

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

## Level 1: pages

Each page that is solved has a renderer of its own, which is given work in slices and rests behind each (host/src/solving, `give_work` in session.rs). As many work at once as there are processors, less one for the page the person sees. The page in view goes first, then the one that was given the fewest slices. A page is taken to have nothing left once it has no path that is new, no answer is owed to it, and its searches were given eight texts in vain. One that the person left ends then; when the system's room is short the oldest of those ends first, and the page in view last.

The slice, the number of texts and the order are placeholders without evidence from real sites. What a page found is not weighed yet: the next policy divides the work by it, and `docs/spec/scheduler.md` says what that one has to keep.
