#include "solver/world.h"

#include "check.h"
#include "test_forced_selftest.h"

/* THE CROSS-INSTANCE HALF OF THE COW DELTA. One WASM instance is one ORIGIN-KEYED AGENT CLUSTER, so a flow
   that scripts a CROSS-ORIGIN iframe or popup owns segments in two instances (a same-origin child is a second
   realm in this same heap and needs none of this); the delta cannot travel — it names its targets by live heap
   pointers — so the world's NAME travels and the peer builds its own segment.
   This exercises the peer's half against worlds minted as if by another document — the sender's half is
   exercised by every fork the fixture below performs, since flow_add mints and engine_fork_finalize forks. */
static void world_registry_selftest(JSContext *ctx)
{
    /* THE PEER'S DOCUMENT, INTERNED THROUGH THE ONE DOOR THAT MINTS A HANDLE. A `WorldId.doc` is this
       instance's INDEX into its own name table (solver/world.h), never a number a caller picks: every real
       arrival reaches world_segment through world_parse, which interns the NAME the wire form carries. This
       fixture wrote `{ 7, 1 }` — a handle into a table holding exactly one document — and it survived only
       because nothing ever asked the handle what it named. The park asks: a segment now keeps the VECTOR it
       was materialized from, and writing one resolves every handle in it. So this was not a fixture that
       exercised a rare state, it was a fixture MODELLING A DOCUMENT THAT DOES NOT EXIST, and the assert that
       caught it is the one that makes the wire form mean anything. */
    const uint32_t peer = world_doc_intern("peer");
    WorldId root = { peer, 1, 0 }, parent = { peer, 2, 0 }, child = { peer, 3, 0 }, stranger = { peer, 99, 0 };
    WorldId anc_child[2], anc_parent[1];
    /* The coordinates the chain left each ancestor at, nearest first, so falling toward the root. */
    const int64_t at_child[2] = { 20, 10 }, at_parent[1] = { 10 };
    CowDelta *d_root, *d_parent, *d_child, *d_stranger;

    anc_child[0] = parent; anc_child[1] = root;   /* NEAREST FIRST, as world_ancestry writes it */
    anc_parent[0] = root;

    /* A world that has never written in this document starts from its BASELINE. That is the truth rather than
       a default: an empty delta over the baseline is exactly what "wrote nothing here" means. */
    CHECK(!world_has_segment(root), "a world that never reached this instance must have no segment");
    d_root = world_segment(ctx, root, NULL, NULL, 0);
    CHECK(d_root != NULL && world_has_segment(root), "a segment must be materialized on first use");
    /* MATERIALIZED ONCE. A second lookup that built a second delta would give one world two timelines here,
       and the writes captured into the first would vanish at the next context switch. */
    CHECK(world_segment(ctx, root, NULL, NULL, 0) == d_root, "a world's segment must be materialized exactly once");

    d_parent = world_segment(ctx, parent, anc_parent, at_parent, 1);
    CHECK(d_parent != d_root, "a child world must get its OWN segment, forked from its ancestor's");

    /* THE RULE THAT FAILS SILENTLY. With BOTH the parent and the grandparent present, forking the grandparent
       loses the parent's writes — and nothing reports it: the flow simply reads an older document than the one
       it wrote. So the scan must stop at the NEAREST ancestor, which is why world_ancestry's nearest-first
       ordering is asserted where it is produced. */
    d_child = world_segment(ctx, child, anc_child, at_child, 2);
    CHECK(d_child != d_parent && d_child != d_root, "a materialized world must not alias an ancestor's segment");

    /* An ancestry naming only worlds this instance has never seen is not an error — that flow wrote nothing
       here, so it starts from the baseline like any other. */
    d_stranger = world_segment(ctx, stranger, anc_parent, at_parent, 1);
    CHECK(d_stranger != NULL, "an unknown ancestry must still yield a baseline segment");

    /* THE PARK'S HALF, AND THIS IS THE ONLY PLACE IN THE SMOKE IT CAN RUN — a foreign segment needs a peer,
     * and this fixture is one instance. What a park writes for a segment is the VECTOR it was materialized
     * from (solver/world.h), so two things have to be true and neither is visible from the record count:
     *   - THE VECTOR NAMES THE WORLD BACK. world_parse is world_serialize's inverse and the park's rebuild is
     *     exactly `world_parse` then `world_segment`, so a vector that round-trips to a different world
     *     rebuilds a segment under a name no sender uses.
     *   - THE ORDER IS MATERIALIZATION ORDER. A segment forks the nearest ancestor PRESENT when it is built,
     *     so an ancestor is always earlier, and the resumed session rebuilds in one forward pass. */
    {
        WorldId want[4]; const char *const *v; const WorldId *banc; WorldId back; int n, i;

        want[0] = root; want[1] = parent; want[2] = child; want[3] = stranger;
        n = world_segments_park(&v);
        CHECK(n == 4, "the park must carry every foreign segment this instance holds — one dropped here is a "
                      "peer document's timeline lost at the tier that exists to save it");
        for (i = 0; i < n; i++) {
            const int64_t *bat;
            int nb;

            CHECK(world_vec_well_formed(v[i]), "a parked segment's vector is not one a peer edge would accept");
            nb = world_parse(v[i], &back, &banc, &bat);
            /* The child's vector keeps both coordinates it arrived with, so a resume relates the same points. */
            CHECK(i != 2 || (nb == 2 && bat[0] == at_child[0] && bat[1] == at_child[1]),
                  "a parked segment's vector lost the coordinates its ancestors were left at");
            CHECK(world_eq(back, want[i]),
                  "a parked segment's vector must name the world it was materialized for, in materialization "
                  "order — the rebuild is world_parse then world_segment, so a vector that names something "
                  "else rebuilds a segment under a name no sender will ever use");
        }
        /* AND REMOVING A MIDDLE ONE MUST NOT MOVE A DESCENDANT ABOVE ITS OWN ANCESTOR. A swap-remove from the
           tail would put `stranger` where `parent` was, and the resumed session's forward pass would then meet
           `child` before `root` and rebuild it from the baseline — losing the ancestor's writes silently, the
           same loss a truncated vector causes, arriving from the other side. */
        world_release(ctx, parent);
        n = world_segments_park(&v);
        CHECK(n == 3, "releasing one segment must remove exactly one");
        world_parse(v[0], &back, &banc, NULL);
        CHECK(world_eq(back, root), "the segment table's order is materialization order and a release keeps it");
        world_parse(v[1], &back, &banc, NULL);
        CHECK(world_eq(back, child),
              "a released segment was swapped out from the tail rather than removed in place, so a descendant "
              "now stands above its own ancestor and a resumed session would rebuild it from the baseline");
    }

    /* The peer edge's grammar test: one accepted vector and each refusal, read side by side. */
    CHECK(world_vec_well_formed("peer:0:3,peer:0:2@9,peer:0:1@5") && world_vec_well_formed("a@b:c:0:3"),
          "a vector world_serialize writes was refused at the peer edge");
    CHECK(!world_vec_well_formed("peer:0:3,peer:0:1") && !world_vec_well_formed("peer:0:3,peer:0:2@5,peer:0:1@9") &&
              !world_vec_well_formed("peer:0:0") && !world_vec_well_formed("peer:0:3,other:0:1@2") &&
              !world_vec_well_formed("peer:0:3@4") && !world_vec_well_formed("peer:0:3,,peer:0:1@2") &&
              !world_vec_well_formed("peer:0:3,peer:1:1@2") && !world_vec_well_formed(""),
          "a vector with a missing or rising coordinate, a zero serial, a mixed chain, a stamped head or an empty "
          "field was accepted at the peer edge");
    /* A record's stated clock is at or after its vector's nearest coordinate, the largest. */
    CHECK(world_vec_point_ok("peer:0:3,peer:0:2@9,peer:0:1@5", 9) && world_vec_point_ok("peer:0:3", 0) &&
              !world_vec_point_ok("peer:0:3,peer:0:2@9,peer:0:1@5", 8) && !world_vec_point_ok("peer:0:3,peer:0:1", 9),
          "a record's clock was judged against the wrong coordinate of its world vector");
    /* The relation reads the points: world 2's record is in world 3's history iff it was emitted at or before 9,
       where 3's chain left 2, in either argument order; one world at two points is one timeline. */
    CHECK(world_vec_relate("peer:0:2,peer:0:1@5", 9, "peer:0:3,peer:0:2@9,peer:0:1@5", 12) == WORLD_REL_ANCESTOR &&
              world_vec_relate("peer:0:2,peer:0:1@5", 10, "peer:0:3,peer:0:2@9,peer:0:1@5", 12) == WORLD_REL_CONTRADICT &&
              world_vec_relate("peer:0:3,peer:0:2@9,peer:0:1@5", 12, "peer:0:2,peer:0:1@5", 9) == WORLD_REL_DESCENDANT &&
              world_vec_relate("peer:0:3,peer:0:2@9,peer:0:1@5", 12, "peer:0:2,peer:0:1@5", 10) ==
                  WORLD_REL_CONTRADICT &&
              world_vec_relate("peer:0:2,peer:0:1@5", 5, "peer:0:2,peer:0:1@5", 30) == WORLD_REL_SAME,
          "a history point after the coordinate at which a descendant's chain left its world was read as in that "
          "descendant's history, or one at or before it was not");
    /* A history point on the wire: the point, `@`, and a vector that can be at it. */
    {
        int64_t pat = -1;
        const char *pvec = NULL;
        char *w = world_point_write("peer:0:3,peer:0:2@9", 9);

        CHECK(!strcmp(w, "9@peer:0:3,peer:0:2@9") && world_point_parse(w, &pat, &pvec) && pat == 9 &&
                  !strcmp(pvec, "peer:0:3,peer:0:2@9") && world_point_parse("0@a@b:c:0:3", &pat, &pvec) &&
                  !strcmp(pvec, "a@b:c:0:3") && !world_point_parse("8@peer:0:3,peer:0:2@9", &pat, &pvec) &&
                  !world_point_parse("peer:0:3", &pat, &pvec) && !world_point_parse("x@peer:0:3", &pat, &pvec) &&
                  !world_point_parse("@peer:0:3", &pat, &pvec),
              "a history point did not round-trip, or one whose vector cannot be at its point was accepted");
        free(w);
    }

    world_release(ctx, child);
    CHECK(!world_has_segment(child), "a released world must no longer hold a segment");
    /* Releasing a world that never wrote here is a no-op: the sender cannot know which peers a flow reached,
       and tracking that only to avoid a no-op is state kept for nothing. */
    world_release(ctx, child);
    world_release(ctx, root);
    world_release(ctx, parent);
    world_release(ctx, stranger);
    CHECK(!world_has_segment(root) && !world_has_segment(parent), "every segment must be released");
}

TF_SELFTEST_CTX(world_registry_selftest);
