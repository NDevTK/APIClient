# State isolation: a path owns its world

`docs/renderer-design.md` sections 1 to 4 are the mechanism. These are the rules it gives a component.

- All that a path can read or write is a record of the one heap under its world: JavaScript's objects, frames and environments, the DOM, styles that scripts set, timers, queues, storage as the page sees it. A write copies the block that another world shares, so no component captures, restores or swaps anything, and none keeps state of a page in a static, in a map beside the heap or in the thread.
- Four things lie outside of a world, each in its one place: contents (reply bytes, code, sheets, names, shapes), found by what they are; what is derived (styles, boxes, layout, shaped text); what the solver learned from other worlds; and the solver's own work on a path, in a fork that is thrown away. A new kind of state is one of the five, and its first diff says which.
- What is derived may be missing at any moment, and the answer is the same: it is found by its inputs, charged by the question and not by the computing, and never named by a record. State that the page's own tree cannot make again is no derived state: it is a record, or it is written when the path parks.
- A read that makes something (a wrapper, a realm's object, a document's first style) is charged and named so that which path asked first is no fact that another path can see.
- A path that ends gives back what only its world held, and writes into no other.
- An iteration over what is unknown parts one step at a time. What a loop gathers grows by the blocks it writes, never by a copy of the whole a turn.
