# Scheduler policy

The scheduler's rules (its currency, what Level 1 and Level 2 order, the invariants every policy keeps, and how a
policy is compared) are in CLAUDE.md's Scheduler section. This file holds the current policies themselves. Their terms
and constants are heuristics under CLAUDE.md's disposition rule: a change to one is a change to this file, made with
the real-site evidence for it.

## Level 2: flows within a document

The current Level 2 policy is one WFQ: accumulated emitted value, the flow's search fitness, a UCB optimism bonus counting service at the code site a flow stands at on the family's account (so arms minted at one site share one count and an arm reaching unserved code outranks a crowd; a running flow stands at the code it executes, re-read at each quantum of the service it gives under a page frame, never where a slice ends), minus work aging; a flow resting on an assumption ranks behind the observed world by a price per assumption, a floor of service at its code site, never a separate tier. Its terms and constants are heuristics under the disposition rule.

## Level 1: documents, site then document

The current Level 1 policy is UCB1 over that tree: a node's index is an upper confidence bound on its novel value per pull (counts, so a Poisson KL bound, unit-free), over its pulls against its parent's, discounted so value the product has since absorbed stops predicting. Its terms and constants are heuristics under the disposition rule.
